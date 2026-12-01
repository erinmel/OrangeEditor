//! A viewport-local popup chain. Each nested popup shares its ancestor's click boundary.
use egui::{Context, Id, InnerResponse, Key, LayerId, Modifiers, Order, Popup, Rect, Response, Ui};
use std::collections::HashMap;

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

type Chains = HashMap<LayerId, Vec<OpenOverlay>>;

#[derive(Clone, Copy)]
struct Owner {
    id: Id,
    scope: LayerId,
    base: LayerId,
}

fn stack_id(ctx: &Context) -> Id {
    Id::unique(OWNER).with(ctx.viewport_id())
}

fn owner(ui: &Ui) -> Option<Owner> {
    ui.stack()
        .iter()
        .find_map(|stack| stack.tags().get_downcast::<Owner>(OWNER).copied())
}

fn live(entry: &OpenOverlay, frame: u64) -> bool {
    entry.last_seen_frame.saturating_add(2) >= frame
}

pub(crate) fn has_children(ctx: &Context, layer: LayerId) -> bool {
    let frame = ctx.cumulative_frame_nr();
    ctx.data(|data| {
        data.get_temp::<Chains>(stack_id(ctx))
            .is_some_and(|chains| {
                chains
                    .get(&layer)
                    .and_then(|chain| chain.first())
                    .is_some_and(|entry| live(entry, frame))
            })
    })
}

pub(crate) fn pointer_drag_active(ctx: &Context) -> bool {
    ctx.dragged_id().is_some() || ctx.drag_stopped_id().is_some()
}

fn truncate(stack: &mut Vec<OpenOverlay>, owner: Option<Id>) {
    let keep = owner.and_then(|id| stack.iter().position(|entry| entry.id == id));
    stack.truncate(keep.map_or(0, |index| index + 1));
}

/// Applies an item's close behavior to the currently owned popup chain.
pub fn close(ui: &mut Ui, behavior: MenuCloseBehavior) {
    if behavior == MenuCloseBehavior::KeepOpen {
        return;
    }
    let ctx = ui.ctx();
    let key = stack_id(ctx);
    let Some(owner) = owner(ui) else {
        return;
    };
    let changed = ctx.data_mut(|data| {
        let chains = data.get_temp_mut_or_default::<Chains>(key);
        let Some(stack) = chains.get_mut(&owner.scope) else {
            return false;
        };
        let Some(index) = stack.iter().position(|entry| entry.id == owner.id) else {
            return false;
        };
        stack.truncate(if behavior == MenuCloseBehavior::CloseAll {
            0
        } else {
            index
        });
        true
    });
    if changed {
        ctx.request_repaint();
    }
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
    show_popup(ui, anchor, popup, toggled, false, contents)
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
    show_context_menu(ui, anchor, id, width, true, contents)
}

/// Context menu for controls whose Enter/Space performs a separate primary action.
pub fn secondary_context_menu<R>(
    ui: &Ui,
    anchor: &Response,
    id: Id,
    contents: impl FnOnce(&mut Ui) -> R,
) -> Option<InnerResponse<R>> {
    show_context_menu(ui, anchor, id, None, false, contents)
}

fn show_context_menu<R>(
    ui: &Ui,
    anchor: &Response,
    id: Id,
    width: Option<f32>,
    activate: bool,
    contents: impl FnOnce(&mut Ui) -> R,
) -> Option<InnerResponse<R>> {
    let keyboard_activate =
        activate && anchor.clicked() && !anchor.clicked_by(egui::PointerButton::Primary);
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
    show_popup(ui, anchor, popup, pointer || keyboard, true, contents)
}

fn show_popup<R>(
    ui: &Ui,
    anchor: &Response,
    popup: Popup<'_>,
    toggled: bool,
    context_menu: bool,
    contents: impl FnOnce(&mut Ui) -> R,
) -> Option<InnerResponse<R>> {
    let id = popup.get_id();
    let ctx = ui.ctx();
    let key = stack_id(ctx);
    let ancestor = owner(ui);
    let parent = ancestor.map(|owner| owner.id);
    let scope = ancestor.map_or(anchor.layer_id, |owner| owner.scope);
    let base = ancestor.map_or_else(
        || {
            if scope.order == Order::Foreground {
                scope
            } else {
                LayerId::new(Order::Foreground, id)
            }
        },
        |owner| owner.base,
    );
    let frame = ctx.cumulative_frame_nr();
    let click = ctx
        .input(|input| {
            input
                .pointer
                .any_click()
                .then(|| input.pointer.interact_pos())
                .flatten()
        })
        .filter(|_| !pointer_drag_active(ctx));
    let click_layer = click.and_then(|point| ctx.layer_id_at(point));
    let native_open = Popup::is_any_open(ctx);
    let native_click = click_layer.is_some_and(|layer| Popup::is_id_open(ctx, layer.id));
    let wheel = context_menu
        .then(|| {
            ctx.input(|input| {
                input.raw.events.iter().any(|event| {
                matches!(event, egui::Event::MouseWheel { delta, .. } if *delta != egui::Vec2::ZERO)
            }).then(|| input.pointer.hover_pos()).flatten()
            })
        })
        .flatten();
    let wheel_layer = wheel.and_then(|point| ctx.layer_id_at(point));
    let escape_pressed = ctx.input(|input| input.key_pressed(Key::Escape));
    let interactive = ctx.memory(|memory| memory.allows_interaction(scope));
    let (open, escape, native_descendant) = ctx.data_mut(|data| {
        let chains = data.get_temp_mut_or_default::<Chains>(key);
        chains.retain(|_, chain| chain.first().is_some_and(|entry| live(entry, frame)));
        let stack = if toggled && interactive {
            chains.entry(scope).or_default()
        } else if let Some(stack) = chains.get_mut(&scope) {
            stack
        } else {
            return (false, false, false);
        };
        if !interactive {
            // A newer modal covers this chain. Keep its state until the owner is reachable.
            for entry in stack {
                entry.last_seen_frame = frame;
            }
            return (false, false, false);
        }
        if let Some(stale) = stack.iter().position(|item| !live(item, frame)) {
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
        if context_menu
            && (!anchor.interact_rect.is_positive()
                || wheel.is_some_and(|point| {
                    !native_descendant
                        && !stack[index..]
                            .iter()
                            .any(|entry| entry.layer == wheel_layer && entry.rect.contains(point))
                }))
        {
            stack.truncate(index);
            return (false, false, false);
        }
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
            if let Some(stack) = data.get_temp_mut_or_default::<Chains>(key).get_mut(&scope) {
                truncate(stack, parent);
            }
        });
        anchor.request_focus();
        return None;
    }
    let tokens = crate::UiTokens::for_surface(ui, crate::Surface::Dialog);
    let style = ui.style().clone();
    let popup = popup
        .open(true)
        .info(
            egui::UiStackInfo::new(egui::UiKind::Popup)
                .with_tag_value(OWNER, Owner { id, scope, base }),
        )
        .close_behavior(egui::PopupCloseBehavior::IgnoreClicks)
        .frame(crate::popup_frame(ui))
        .style(move |target: &mut egui::Style| *target = (*style).clone());
    let result = popup.show(|ui| tokens.scope(ui, None, |ui, _| contents(ui)))?;
    // egui only orders one level of sublayers. Keep the entire chain under one base.
    if base != result.response.layer_id {
        ctx.set_sublayer(base, result.response.layer_id);
    }
    let native_still_open = Popup::is_any_open(ctx);
    let closed = result.response.should_close() && !(escape_pressed && native_descendant);
    ctx.data_mut(|data| {
        let chains = data.get_temp_mut_or_default::<Chains>(key);
        if let Some(stack) = chains.get_mut(&scope)
            && let Some(index) = stack.iter().position(|entry| entry.id == id)
        {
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
    let changed = ctx.data_mut(|data| {
        let mut changed = false;
        for chain in data.get_temp_mut_or_default::<Chains>(key).values_mut() {
            if let Some(index) = chain.iter().position(|entry| entry.id == id) {
                chain.truncate(index);
                changed = true;
            }
        }
        changed
    });
    if changed {
        ctx.request_repaint();
    }
}

pub fn is_open(ctx: &Context, id: Id) -> bool {
    let frame = ctx.cumulative_frame_nr();
    ctx.data(|data| {
        data.get_temp::<Chains>(stack_id(ctx))
            .is_some_and(|chains| {
                chains.values().any(|chain| {
                    chain
                        .iter()
                        .take_while(|item| live(item, frame))
                        .any(|entry| entry.id == id)
                })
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
fn wheel_inside_a_context_menu_scrolls_it_and_wheel_outside_closes_it() {
    use orange_testkit::ui::{click, text_center};
    let ctx = Context::default();
    let popup = Id::unique("wheel-context-menu");
    let frame = |events| {
        let output = ctx.run_ui(
            egui::RawInput {
                events,
                ..Default::default()
            },
            |ui| {
                let anchor = ui.button("Open context menu");
                context_menu(ui, &anchor, popup, |ui| {
                    ui.label("Context command");
                });
            },
        );
        let shapes = output.shapes.clone();
        output.drop_without_applying_deltas();
        shapes
    };
    let anchor = text_center(&frame(vec![]), "Open context menu").unwrap();
    click(anchor, egui::PointerButton::Secondary, |events| {
        frame(events);
    });
    let inside = text_center(&frame(vec![]), "Context command").unwrap();
    let scroll = |at| {
        vec![
            egui::Event::PointerMoved(at),
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0.0, -32.0),
                modifiers: Modifiers::NONE,
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Unknown,
            },
        ]
    };
    frame(scroll(inside));
    assert!(is_open(&ctx, popup));
    frame(scroll(inside + egui::vec2(160.0, 110.0)));
    assert!(!is_open(&ctx, popup));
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

#[cfg(test)]
#[test]
fn nested_popups_and_resize_drags_do_not_dismiss_the_modal() {
    use orange_testkit::ui::{click, text_center};

    let ctx = Context::default();
    let modal = Id::unique("test-modal-owner");
    let root = modal.with("root");
    let child = root.with("child");
    let grandchild = child.with("grandchild");
    let field = grandchild.with("field");
    let frame = |events| {
        let mut closed = false;
        let mut grip_center = None;
        let mut text = String::from("Editable text");
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(700.0, 600.0),
                )),
                events,
                ..Default::default()
            },
            |ui| {
                let dialog = crate::modal(ui.ctx(), modal).show(ui.ctx(), |ui| {
                    let anchor = ui.button("Open parent");
                    show(ui, &anchor, root, Some(180.0), |ui| {
                        let anchor = ui.button("Open child");
                        show(ui, &anchor, child, Some(160.0), |ui| {
                            let anchor = ui.button("Open grandchild");
                            show(ui, &anchor, grandchild, Some(140.0), |ui| {
                                crate::text_area_with_options(
                                    ui,
                                    crate::Surface::Dialog,
                                    field,
                                    &mut text,
                                    "",
                                    crate::TextAreaOptions {
                                        resize: egui::Vec2b::new(true, true),
                                        ..Default::default()
                                    },
                                );
                                grip_center = ui
                                    .read_response(field.with("grip"))
                                    .map(|grip| grip.rect.center());
                            });
                        });
                    });
                });
                closed = dialog.should_close();
            },
        );
        let shapes = std::mem::take(&mut output.shapes);
        output.drop_without_applying_deltas();
        (shapes, closed, grip_center)
    };
    frame(vec![]);
    for label in ["Open parent", "Open child", "Open grandchild"] {
        let (shapes, _, _) = frame(vec![]);
        click(
            text_center(&shapes, label).unwrap_or_else(|| panic!("{label} is visible")),
            egui::PointerButton::Primary,
            |events| {
                assert!(!frame(events).1);
            },
        );
    }
    assert!(is_open(&ctx, root) && is_open(&ctx, child) && is_open(&ctx, grandchild));

    let (_, _, grip) = frame(vec![]);
    let grip = grip.unwrap();
    let outside = egui::pos2(20.0, 20.0);
    let button = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    for event in [
        egui::Event::PointerMoved(grip),
        button(grip, true),
        egui::Event::PointerMoved(outside),
        button(outside, false),
    ] {
        assert!(!frame(vec![event]).1);
    }
    assert!(is_open(&ctx, grandchild));
    let size = ctx.data(|data| data.get_temp::<egui::Vec2>(field.with("area-size")));
    assert!(size.is_some_and(|size| size.y < 94.0));

    let escaped = frame(vec![egui::Event::Key {
        key: Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }]);
    assert!(!escaped.1);
    assert!(is_open(&ctx, root) && is_open(&ctx, child));
    assert!(!is_open(&ctx, grandchild));

    click(outside, egui::PointerButton::Primary, |events| {
        assert!(!frame(events).1);
    });
    assert!(!is_open(&ctx, root));
    let mut closed = false;
    click(outside, egui::PointerButton::Primary, |events| {
        closed |= frame(events).1;
    });
    assert!(closed);
}
