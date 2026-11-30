//! Menus: trigger and context menus built from item lists, the rows they draw, and an
//! owned popup for hosts that compose their own menu content. Positioning, dismissal and
//! focus return live in [`crate::overlay`].
use crate::UiTokens;
use egui::{Button, Color32, Rect, Response, Role, Sense, Stroke, Ui, WidgetInfo, vec2};

#[derive(Clone, Copy, Debug)]
pub struct MenuItem<'a, T> {
    pub id: T,
    pub label: &'a str,
    pub icon: Option<&'a str>,
    pub shortcut: Option<&'a str>,
    pub enabled: bool,
}

#[derive(Clone, Copy, Debug)]
pub enum MenuTrigger {
    Button,
    Context,
}

#[derive(Clone, Copy, Debug, Default)]
pub enum MenuLayout {
    #[default]
    List,
    Wrap,
}

/// The caller can edit the item list between frames. Returns the selected ID.
pub fn show<T: Copy + std::hash::Hash + std::fmt::Debug>(
    ui: &Ui,
    tokens: UiTokens,
    trigger: &Response,
    kind: MenuTrigger,
    layout: MenuLayout,
    items: &[MenuItem<'_, T>],
) -> Option<T> {
    let has_icons = items.iter().any(|item| item.icon.is_some());
    show_items(
        ui,
        tokens,
        trigger,
        (kind, layout, has_icons),
        items,
        |ui, tokens, item| match layout {
            MenuLayout::List => text_row(
                ui,
                tokens,
                item.label,
                item.icon,
                item.shortcut,
                false,
                has_icons,
            ),
            MenuLayout::Wrap => {
                let text = [item.icon, Some(item.label), item.shortcut]
                    .into_iter()
                    .flatten()
                    .collect::<Vec<_>>()
                    .join("  ");
                ui.add(Button::new(text).frame(false).truncate())
            }
        },
    )
}

/// Vertical menu using a host painter for the fixed icon column.
pub fn show_with_icons<T: Copy + std::hash::Hash + std::fmt::Debug>(
    ui: &Ui,
    tokens: UiTokens,
    trigger: &Response,
    kind: MenuTrigger,
    items: &[MenuItem<'_, T>],
    draw: impl Fn(T, &Ui, Rect, Color32),
) -> Option<T> {
    show_items(
        ui,
        tokens,
        trigger,
        (kind, MenuLayout::List, true),
        items,
        |ui, tokens, item| {
            row_with_icon(
                ui,
                tokens,
                item.label,
                item.shortcut,
                false,
                |ui, rect, ink| draw(item.id, ui, rect, ink),
            )
        },
    )
}

fn show_items<T: Copy + std::hash::Hash + std::fmt::Debug>(
    ui: &Ui,
    tokens: UiTokens,
    trigger: &Response,
    (kind, layout, has_icons): (MenuTrigger, MenuLayout, bool),
    items: &[MenuItem<'_, T>],
    render: impl Fn(&mut Ui, UiTokens, &MenuItem<'_, T>) -> Response,
) -> Option<T> {
    let keyboard_open = trigger.clicked() && !trigger.clicked_by(egui::PointerButton::Primary)
        || (trigger.has_focus()
            && ui.input(|input| {
                input.key_pressed(egui::Key::Menu)
                    || (input.modifiers.shift && input.key_pressed(egui::Key::F10))
            }));
    let popup_id = egui::Popup::default_response_id(trigger);
    let pending_focus = popup_id.with("menu-keyboard-entry");
    if keyboard_open && !crate::overlay::is_open(ui.ctx(), popup_id) {
        ui.data_mut(|data| data.insert_temp(pending_focus, true));
    }
    let width = menu_width(ui, tokens, items, has_icons, layout);
    let open = content(ui, trigger, kind, popup_id, Some(width), |ui| {
        let tokens = UiTokens::for_surface(ui, crate::Surface::Dialog);
        ui.set_width(width);
        let mut choices = Vec::with_capacity(items.len());
        let mut selected = None;
        let max_height = (ui.ctx().content_rect().height() - 24.0).clamp(1.0, 420.0);
        crate::scroll_view::ScrollView::default().show_with_middle_pan(
            ui,
            tokens,
            egui::ScrollArea::vertical().max_height(max_height),
            false,
            |ui| {
                let rows = |ui: &mut Ui| {
                    for item in items {
                        ui.push_id(item.id, |ui| {
                            ui.add_enabled_ui(item.enabled, |ui| {
                                let response = render(ui, tokens, item);
                                response.widget_info(|| {
                                    WidgetInfo::labeled(
                                        Role::MenuItem,
                                        response.enabled(),
                                        item.label,
                                    )
                                });
                                if let Some(shortcut) = item.shortcut {
                                    ui.ctx().accesskit_node_builder(response.id, |node| {
                                        node.set_keyboard_shortcut(shortcut)
                                    });
                                }
                                if response.clicked() {
                                    selected = Some(item.id);
                                }
                                if response.enabled() {
                                    choices.push(response);
                                }
                            });
                        });
                    }
                };
                match layout {
                    MenuLayout::List => {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.vertical(rows);
                    }
                    MenuLayout::Wrap => {
                        ui.horizontal_wrapped(rows);
                    }
                }
                if ui.is_sizing_pass() {
                    return;
                }
                let enter =
                    ui.data_mut(|data| data.remove_temp::<bool>(pending_focus).unwrap_or(false));
                let [up, down, left, right, first, last] = crate::consume_plain_keys(
                    ui,
                    [
                        egui::Key::ArrowUp,
                        egui::Key::ArrowDown,
                        egui::Key::ArrowLeft,
                        egui::Key::ArrowRight,
                        egui::Key::Home,
                        egui::Key::End,
                    ],
                );
                let (back, forward) = (up || left, down || right);
                if !choices.is_empty() && (back || forward || first || last) {
                    let current = choices.iter().position(Response::has_focus);
                    let next = if first {
                        0
                    } else if last {
                        choices.len() - 1
                    } else {
                        match (current, back) {
                            (Some(i), false) => (i + 1) % choices.len(),
                            (Some(i), true) => (i + choices.len() - 1) % choices.len(),
                            (None, true) => choices.len() - 1,
                            (None, false) => 0,
                        }
                    };
                    ui.memory_mut(|memory| memory.move_focus(egui::FocusDirection::None));
                    choices[next].request_focus();
                    choices[next]
                        .scroll_to_me_animation(None, egui::style::ScrollAnimation::none());
                } else if enter && let Some(first) = choices.first() {
                    first.request_focus();
                    first.scroll_to_me_animation(None, egui::style::ScrollAnimation::none());
                }
            },
        );
        if selected.is_some() {
            crate::overlay::close(ui, crate::overlay::MenuCloseBehavior::CloseSelf);
            trigger.request_focus();
        }
        selected
    });
    let is_open = crate::overlay::is_open(ui.ctx(), popup_id);
    ui.ctx()
        .accesskit_node_builder(trigger.id, |node| node.set_expanded(is_open));
    open.and_then(|response| response.inner)
}

fn menu_width<T>(
    ui: &Ui,
    tokens: UiTokens,
    items: &[MenuItem<'_, T>],
    has_icons: bool,
    layout: MenuLayout,
) -> f32 {
    let font = egui::TextStyle::Body.resolve(ui.style());
    let measure = |label: &str| {
        ui.painter()
            .layout_no_wrap(label.to_owned(), font.clone(), tokens.theme.text_primary())
            .size()
            .x
    };
    let labels = items
        .iter()
        .map(|item| measure(item.label))
        .fold(0.0, f32::max);
    let shortcuts = items
        .iter()
        .filter_map(|item| item.shortcut)
        .map(measure)
        .fold(0.0, f32::max);
    let padding = 2.0 * tokens.density.spacing().sm;
    let icon = if has_icons { 22.0 } else { 0.0 };
    let shortcut_gap = if shortcuts > 0.0 { padding } else { 0.0 };
    let preferred = match layout {
        MenuLayout::List => (labels + shortcuts + shortcut_gap + icon + padding).clamp(92.0, 280.0),
        MenuLayout::Wrap => 216.0,
    };
    preferred.min((ui.ctx().content_rect().width() - 24.0).max(1.0))
}

#[cfg(test)]
#[test]
fn narrow_context_menus_grow_only_for_content() {
    egui::Context::default()
        .run_ui(egui::RawInput::default(), |ui| {
            let tokens = UiTokens::resolve(ui.ctx());
            let short = MenuItem {
                id: 0,
                label: "Copy",
                icon: None,
                shortcut: None,
                enabled: true,
            };
            let wide = MenuItem {
                label: "Copy project name",
                shortcut: Some("Ctrl+Shift+C"),
                ..short
            };
            let compact = menu_width(ui, tokens, &[short], false, MenuLayout::List);
            assert!(compact < 140.0);
            assert!(menu_width(ui, tokens, &[wide], true, MenuLayout::List) > compact);
        })
        .drop_without_applying_deltas();
}

#[cfg(test)]
#[test]
fn tall_context_menu_scrolls_keyboard_selection_into_view() {
    use egui::{Event, Modifiers, PointerButton, Pos2, RawInput};
    let ctx = egui::Context::default();
    let names = (0..20)
        .map(|index| format!("Command {index}"))
        .collect::<Vec<_>>();
    let items = names
        .iter()
        .enumerate()
        .map(|(id, label)| MenuItem {
            id,
            label,
            icon: None,
            shortcut: None,
            enabled: id != 19,
        })
        .collect::<Vec<_>>();
    let frame = |events| {
        let mut info = None;
        let output = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(240.0, 180.0))),
                events,
                ..Default::default()
            },
            |ui| {
                let anchor = ui.button("Open");
                let selected = show(
                    ui,
                    UiTokens::resolve(ui.ctx()),
                    &anchor,
                    MenuTrigger::Context,
                    MenuLayout::List,
                    &items,
                );
                info = Some((anchor.rect.center(), selected));
            },
        );
        (info.unwrap(), output)
    };
    let ((at, _), output) = frame(Vec::new());
    output.drop_without_applying_deltas();
    orange_testkit::ui::click(at, PointerButton::Secondary, |events| {
        frame(events).1.drop_without_applying_deltas();
    });
    let key = |key| Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    frame(vec![key(egui::Key::End)])
        .1
        .drop_without_applying_deltas();
    let mut visible = false;
    for _ in 0..6 {
        let (_, output) = frame(Vec::new());
        visible |= output.shapes.iter().any(|shape| {
            matches!(&shape.shape, egui::Shape::Text(text)
                if text.galley.text() == "Command 18"
                    && shape.clip_rect.contains(text.pos + text.galley.size() * 0.5))
        });
        output.drop_without_applying_deltas();
    }
    assert!(visible);
    let ((_, selected), output) = frame(vec![key(egui::Key::Enter)]);
    output.drop_without_applying_deltas();
    assert_eq!(selected, Some(18));
}

/// Opens an owned menu with caller-provided widgets and explicit action semantics.
/// `width` is the preferred width; `None` fits the content.
pub fn content<R>(
    ui: &Ui,
    trigger: &Response,
    kind: MenuTrigger,
    id: egui::Id,
    width: Option<f32>,
    contents: impl FnOnce(&mut Ui) -> R,
) -> Option<egui::InnerResponse<R>> {
    match kind {
        MenuTrigger::Button => crate::overlay::show(ui, trigger, id, width, contents),
        MenuTrigger::Context => {
            crate::overlay::context_menu_with_width(ui, trigger, id, width, contents)
        }
    }
}

/// A borderless row for floating menus. The caller owns submenu and command state.
pub fn row(
    ui: &mut Ui,
    tokens: UiTokens,
    label: &str,
    icon: Option<&str>,
    shortcut: Option<&str>,
    submenu: bool,
) -> Response {
    text_row(ui, tokens, label, icon, shortcut, submenu, icon.is_some())
}

fn text_row(
    ui: &mut Ui,
    tokens: UiTokens,
    label: &str,
    icon: Option<&str>,
    shortcut: Option<&str>,
    submenu: bool,
    has_icons: bool,
) -> Response {
    row_inner(
        ui,
        tokens,
        label,
        shortcut,
        (submenu, has_icons),
        |ui, rect, ink| {
            if let Some(icon) = icon {
                ui.painter_at(rect).text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    icon,
                    egui::TextStyle::Body.resolve(ui.style()),
                    ink,
                );
            }
        },
    )
}

/// Borderless menu row with a fixed icon slot for a centered vector or glyph.
pub fn row_with_icon(
    ui: &mut Ui,
    tokens: UiTokens,
    label: &str,
    shortcut: Option<&str>,
    submenu: bool,
    draw: impl FnOnce(&Ui, Rect, Color32),
) -> Response {
    row_inner(ui, tokens, label, shortcut, (submenu, true), draw)
}

fn row_inner(
    ui: &mut Ui,
    tokens: UiTokens,
    label: &str,
    shortcut: Option<&str>,
    (submenu, has_icons): (bool, bool),
    draw: impl FnOnce(&Ui, Rect, Color32),
) -> Response {
    use egui::pos2;
    let theme = tokens.theme;
    let (rect, response) = ui.allocate_exact_size(
        vec2(
            crate::layout::fill_width(ui, None),
            tokens.density.row_height(),
        ),
        Sense::click(),
    );
    let painter = ui.painter_at(rect);
    let hovering = response.hovered() || response.has_focus();
    let base = theme.layer(crate::SurfaceLayer::Overlay);
    let fill = if hovering {
        base.lerp_to_gamma(theme.accent_primary(), 0.15)
    } else {
        base
    };
    if hovering {
        painter.rect_filled(rect.shrink(1.0), theme.radii().radius_sm, fill);
    }
    theme.focus(ui, &response);
    let pad = tokens.density.spacing().sm.min(rect.width() * 0.12);
    let has_icons = has_icons && rect.width() >= 50.0;
    let font = egui::TextStyle::Body.resolve(ui.style());
    let mut right = rect.right() - pad;
    if submenu && rect.width() >= 18.0 {
        let y = rect.center().y;
        painter.add(egui::Shape::line(
            vec![
                pos2(right - 5.0, y - 4.0),
                pos2(right - 1.0, y),
                pos2(right - 5.0, y + 4.0),
            ],
            Stroke::new(1.25, theme.text_muted),
        ));
        right -= 12.0;
    }
    if let Some(shortcut) = shortcut {
        let galley = painter.layout_no_wrap(shortcut.to_owned(), font.clone(), theme.text_muted);
        let label_room = right - rect.left() - pad * 2.0 - if has_icons { 22.0 } else { 0.0 };
        if galley.size().x + 20.0 <= label_room {
            let size = galley.size();
            painter.galley(
                pos2(right - size.x, rect.center().y - size.y * 0.5),
                galley,
                theme.text_muted,
            );
            right -= size.x + pad;
        }
    }
    let left = rect.left() + pad + if has_icons { 22.0 } else { 0.0 };
    if has_icons {
        let icon_rect = Rect::from_center_size(
            pos2(rect.left() + pad + 9.0, rect.center().y),
            vec2(18.0, rect.height()),
        );
        draw(ui, icon_rect.intersect(rect), theme.text_muted);
    }
    let ink = if response.enabled() {
        theme.text_primary()
    } else {
        theme.text_muted
    };
    let ink = if response.enabled() {
        crate::theme::ensure_contrast(ink, fill, crate::theme::TEXT_CONTRAST)
    } else {
        ink
    };
    let mut job = egui::text::LayoutJob::simple_singleline(label.to_owned(), font, ink);
    job.wrap.max_width = (right - left).max(1.0);
    job.wrap.max_rows = 1;
    let galley = painter.layout_job(job);
    let truncated = galley.elided;
    painter.galley(
        pos2(left, rect.center().y - galley.size().y * 0.5),
        galley,
        ink,
    );
    response.widget_info(|| WidgetInfo::labeled(Role::MenuItem, response.enabled(), label));
    if let Some(shortcut) = shortcut {
        ui.ctx()
            .accesskit_node_builder(response.id, |node| node.set_keyboard_shortcut(shortcut));
    }
    if truncated {
        response.on_hover_text(label)
    } else {
        response
    }
}

/// Inserts a single physical pixel separator between menu groups.
pub fn separator(ui: &mut Ui, tokens: UiTokens) {
    let pixel = ui.ctx().pixels_per_point().recip();
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), pixel), Sense::hover());
    ui.painter().hline(
        rect.x_range(),
        rect.center().y,
        Stroke::new(pixel, tokens.theme.divider),
    );
}
