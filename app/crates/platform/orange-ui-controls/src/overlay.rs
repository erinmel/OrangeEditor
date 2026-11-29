//! A viewport-local popup chain. Each nested popup shares its ancestor's click boundary.
use egui::{Context, Id, InnerResponse, Key, LayerId, Modifiers, Popup, Rect, Response, Ui};

const OWNER: &str = "orange-overlay-owner";

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum MenuCloseBehavior {
    #[default]
    CloseAll,
    CloseSelf,
    KeepOpen,
}

#[derive(Clone)]
struct OpenOverlay {
    id: Id,
    parent: Option<Id>,
    last_seen_frame: u64,
    layer: Option<LayerId>,
    rect: Rect,
    native_child: bool,
}

fn stack_id(ctx: &Context) -> Id {
    Id::unique(OWNER).with(ctx.viewport_id())
}

fn owner(ui: &Ui) -> Option<Id> {
    ui.stack()
        .iter()
        .find_map(|stack| stack.tags().get_downcast::<Id>(OWNER).copied())
}

fn truncate(stack: &mut Vec<OpenOverlay>, owner: Option<Id>) {
    let keep = owner.and_then(|id| stack.iter().position(|entry| entry.id == id));
    stack.truncate(keep.map_or(0, |index| index + 1));
}

/// Applies an item's close behavior to the currently owned popup chain.
pub fn close(ui: &mut Ui, behavior: MenuCloseBehavior) {
    let ctx = ui.ctx();
    let key = stack_id(ctx);
    let id = owner(ui);
    ctx.data_mut(|data| {
        let stack = data.get_temp_mut_or_default::<Vec<OpenOverlay>>(key);
        if let Some(index) = id.and_then(|id| stack.iter().position(|entry| entry.id == id)) {
            match behavior {
                MenuCloseBehavior::CloseAll => stack.clear(),
                MenuCloseBehavior::CloseSelf => stack.truncate(index),
                MenuCloseBehavior::KeepOpen => {}
            }
        }
    });
    ctx.request_repaint();
}

/// Draws a toggle-anchored popup. Call from its parent's content to make it a child.
pub fn show<R>(
    ui: &Ui,
    anchor: &Response,
    id: Id,
    width: Option<f32>,
    contents: impl FnOnce(&mut Ui) -> R,
) -> Option<InnerResponse<R>> {
    show_toggled(ui, anchor, id, width, anchor.clicked(), contents)
}

pub(crate) fn show_toggled<R>(
    ui: &Ui,
    anchor: &Response,
    id: Id,
    width: Option<f32>,
    toggled: bool,
    contents: impl FnOnce(&mut Ui) -> R,
) -> Option<InnerResponse<R>> {
    let mut popup = Popup::from_response(anchor).id(id);
    if let Some(width) = width {
        popup = popup.width(width);
    }
    show_popup(ui, anchor, popup, toggled, contents)
}

/// Right click, the Menu key and Shift+F10 open the owned context menu.
pub fn context_menu<R>(
    ui: &Ui,
    anchor: &Response,
    id: Id,
    contents: impl FnOnce(&mut Ui) -> R,
) -> Option<InnerResponse<R>> {
    context_menu_with_width(ui, anchor, id, None, contents)
}

/// Position an owned context menu at the pointer or focused trigger, with a preferred width.
pub fn context_menu_with_width<R>(
    ui: &Ui,
    anchor: &Response,
    id: Id,
    width: Option<f32>,
    contents: impl FnOnce(&mut Ui) -> R,
) -> Option<InnerResponse<R>> {
    let keyboard_activate = anchor.clicked() && !anchor.clicked_by(egui::PointerButton::Primary);
    let keyboard = keyboard_activate
        || (anchor.has_focus()
            && ui.input_mut(|input| {
                input.consume_key(Modifiers::NONE, Key::Menu)
                    || input.consume_key(Modifiers::SHIFT, Key::F10)
            }));
    let pointer = anchor.secondary_clicked();
    let position = ui.data(|data| data.get_temp::<egui::Pos2>(id));
    let position = if pointer {
        anchor
            .interact_pointer_pos()
            .unwrap_or(anchor.rect.center())
    } else if keyboard {
        anchor.rect.left_bottom()
    } else {
        position.unwrap_or(anchor.rect.left_bottom())
    };
    if pointer || keyboard {
        ui.data_mut(|data| data.insert_temp(id, position));
    }
    let mut popup = Popup::from_response(anchor).id(id).at_position(position);
    if let Some(width) = width {
        popup = popup.width(width);
    }
    show_popup(ui, anchor, popup, pointer || keyboard, contents)
}

fn show_popup<R>(
    ui: &Ui,
    anchor: &Response,
    popup: Popup<'_>,
    toggled: bool,
    contents: impl FnOnce(&mut Ui) -> R,
) -> Option<InnerResponse<R>> {
    let id = popup.get_id();
    let ctx = ui.ctx();
    let key = stack_id(ctx);
    let parent = owner(ui);
    let frame = ctx.cumulative_frame_nr();
    let click = ctx.input(|input| {
        input
            .pointer
            .any_click()
            .then(|| input.pointer.interact_pos())
            .flatten()
    });
    let click_layer = click.and_then(|point| ctx.layer_id_at(point));
    let native_open = Popup::is_any_open(ctx);
    let native_click = click_layer.is_some_and(|layer| Popup::is_id_open(ctx, layer.id));
    let escape_pressed = ctx.input(|input| input.key_pressed(Key::Escape));
    let (open, escape, native_descendant) = ctx.data_mut(|data| {
        let stack = data.get_temp_mut_or_default::<Vec<OpenOverlay>>(key);
        if let Some(stale) = stack
            .iter()
            .position(|item| item.last_seen_frame.saturating_add(2) < frame)
        {
            stack.truncate(stale);
        }
        let index = stack.iter().position(|entry| entry.id == id);
        if toggled {
            truncate(stack, parent);
            if index.is_some() {
                return (false, false, false);
            }
            stack.push(OpenOverlay {
                id,
                parent,
                last_seen_frame: frame,
                layer: None,
                rect: Rect::NOTHING,
                native_child: false,
            });
            return (true, false, false);
        }
        let Some(index) = index else {
            return (false, false, false);
        };
        if stack[index].parent != parent {
            stack.truncate(index);
            return (false, false, false);
        }
        let native_descendant =
            native_open && stack[index..].iter().any(|entry| entry.native_child);
        if let Some(click) = click
            && !(native_click && native_descendant)
            && !stack[index..]
                .iter()
                .any(|entry| entry.layer == click_layer && entry.rect.contains(click))
        {
            stack.truncate(index);
            return (false, false, false);
        }
        stack[index].last_seen_frame = frame;
        (
            true,
            !native_descendant && index + 1 == stack.len(),
            native_descendant,
        )
    });
    if !open {
        return None;
    }
    if escape && ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape)) {
        ctx.data_mut(|data| {
            truncate(
                data.get_temp_mut_or_default::<Vec<OpenOverlay>>(key),
                parent,
            )
        });
        anchor.request_focus();
        return None;
    }
    let tokens = crate::UiTokens::for_surface(ui, crate::Surface::Dialog);
    let style = ui.style().clone();
    let popup = popup
        .open(true)
        .info(egui::UiStackInfo::new(egui::UiKind::Popup).with_tag_value(OWNER, id))
        .close_behavior(egui::PopupCloseBehavior::IgnoreClicks)
        .frame(crate::popup_frame(ui))
        .style(move |target: &mut egui::Style| *target = (*style).clone());
    let result = popup.show(|ui| tokens.scope(ui, None, |ui, _| contents(ui)))?;
    if parent.is_some() {
        ctx.set_sublayer(anchor.layer_id, result.response.layer_id);
    }
    let native_still_open = Popup::is_any_open(ctx);
    let closed = result.response.should_close() && !(escape_pressed && native_descendant);
    ctx.data_mut(|data| {
        let stack = data.get_temp_mut_or_default::<Vec<OpenOverlay>>(key);
        if let Some(index) = stack.iter().position(|entry| entry.id == id) {
            if closed {
                stack.truncate(index);
            } else {
                if !native_still_open {
                    stack[index].native_child = false;
                } else if !native_open && !stack[index + 1..].iter().any(|child| child.native_child)
                {
                    stack[index].native_child = true;
                }
                stack[index].layer = Some(result.response.layer_id);
                stack[index].rect = result.response.rect;
            }
        }
    });
    Some(result)
}

/// Closes the identified overlay and its descendants.
pub fn close_id(ctx: &Context, id: Id) {
    let key = stack_id(ctx);
    ctx.data_mut(|data| {
        let stack = data.get_temp_mut_or_default::<Vec<OpenOverlay>>(key);
        if let Some(index) = stack.iter().position(|entry| entry.id == id) {
            stack.truncate(index);
        }
    });
    ctx.request_repaint();
}

pub fn is_open(ctx: &Context, id: Id) -> bool {
    let frame = ctx.cumulative_frame_nr();
    ctx.data(|data| {
        data.get_temp::<Vec<OpenOverlay>>(stack_id(ctx))
            .is_some_and(|stack| {
                stack
                    .iter()
                    .take_while(|item| item.last_seen_frame.saturating_add(2) >= frame)
                    .any(|entry| entry.id == id)
            })
    })
}

#[cfg(test)]
#[test]
fn child_escape_and_leaf_actions_preserve_the_parent() {
    use orange_testkit::ui::{click, text_center};

    let ctx = Context::default();
    let root = Id::unique("test-overlay-root");
    let child = root.with("child");
    let mut frame = |events| {
        let output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(600.0, 500.0),
                )),
                events,
                ..Default::default()
            },
            |ui| {
                let anchor = ui.button("Parent");
                show(ui, &anchor, root, Some(180.0), |ui| {
                    let trigger = ui.button("Child");
                    show(ui, &trigger, child, Some(130.0), |ui| {
                        for (label, behavior) in [
                            ("Keep", MenuCloseBehavior::KeepOpen),
                            ("Close child", MenuCloseBehavior::CloseSelf),
                            ("Close entire menu", MenuCloseBehavior::CloseAll),
                        ] {
                            if ui.button(label).clicked() {
                                close(ui, behavior);
                            }
                        }
                    });
                });
            },
        );
        let shapes = output.shapes.clone();
        output.drop_without_applying_deltas();
        shapes
    };
    let click_text =
        |frame: &mut dyn FnMut(Vec<egui::Event>) -> Vec<egui::epaint::ClippedShape>, label| {
            let shapes = frame(vec![]);
            let at = text_center(&shapes, label).expect(label);
            click(at, egui::PointerButton::Primary, |events| {
                frame(events);
            });
        };
    click_text(&mut frame, "Parent");
    click_text(&mut frame, "Child");
    click_text(&mut frame, "Keep");
    assert!(is_open(&ctx, child));
    frame(vec![egui::Event::Key {
        key: Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }]);
    assert!(is_open(&ctx, root));
    assert!(!is_open(&ctx, child));
    frame(vec![egui::Event::Key {
        key: Key::Escape,
        physical_key: None,
        pressed: false,
        repeat: false,
        modifiers: Modifiers::NONE,
    }]);
    click_text(&mut frame, "Child");
    click_text(&mut frame, "Close child");
    assert!(is_open(&ctx, root));
    assert!(!is_open(&ctx, child));
    click_text(&mut frame, "Child");
    click_text(&mut frame, "Close entire menu");
    assert!(!is_open(&ctx, root));
    assert!(!is_open(&ctx, child));
}

#[cfg(test)]
#[test]
fn a_native_combo_owns_clicks_beyond_the_menu_boundary() {
    use orange_testkit::ui::{click, text_center};
    let ctx = Context::default();
    let root = Id::unique("combo-owner");
    let mut selected = 0;
    let mut frame = |events| {
        let output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(600.0, 500.0),
                )),
                events,
                ..Default::default()
            },
            |ui| {
                let anchor = ui.button("Open options");
                show(ui, &anchor, root, Some(130.0), |ui| {
                    egui::ComboBox::from_id_salt("native-child")
                        .selected_text("Choose item")
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut selected, 1, "Native child row");
                            ui.selectable_value(&mut selected, 2, "Last native child row");
                        });
                });
            },
        );
        let shapes = output.shapes.clone();
        output.drop_without_applying_deltas();
        shapes
    };
    for label in ["Open options", "Choose item", "Last native child row"] {
        let shapes = frame(vec![]);
        let at = text_center(&shapes, label).expect(label);
        click(at, egui::PointerButton::Primary, |events| {
            frame(events);
        });
    }
    assert_eq!(selected, 2);
    assert!(is_open(&ctx, root));
}
