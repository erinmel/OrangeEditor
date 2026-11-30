use egui::{Button, Response, Stroke, Ui};

use crate::{Action, Surface, UiTokens, button, fields::TextField};

/// Full-width sidebar destination. A disclosure row also exposes its expanded
/// state to accessibility clients. The host supplies the icon and localized name.
pub fn sidebar_row(
    ui: &mut Ui,
    label: &str,
    selected: bool,
    expanded: Option<bool>,
    icon: impl FnOnce(&Ui, egui::Rect, egui::Color32),
) -> Response {
    sidebar_row_styled(ui, label, selected, expanded, TreeRowStyle::default(), icon)
}

/// Position of the disclosure indicator in a tree row.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum DisclosureArrow {
    Leading,
    #[default]
    Trailing,
    Hidden,
}

/// Presentation of a compact tree row.
#[derive(Debug, Clone, Copy, Default)]
pub struct TreeRowStyle {
    pub arrow: DisclosureArrow,
    pub background: Option<egui::Color32>,
    pub pill: bool,
}

pub fn sidebar_row_styled(
    ui: &mut Ui,
    label: &str,
    selected: bool,
    expanded: Option<bool>,
    style: TreeRowStyle,
    icon: impl FnOnce(&Ui, egui::Rect, egui::Color32),
) -> Response {
    let response = crate::tree::tree_row(
        ui,
        ui.spacing().interact_size.y.max(28.0),
        label,
        selected,
        egui::Sense::click(),
    );
    let rect = response.rect;
    if let Some(open) = expanded {
        ui.ctx()
            .accesskit_node_builder(response.id, |node| node.set_expanded(open));
    }
    if ui.is_rect_visible(rect) {
        let palette = crate::ControlColors::of(ui);
        let base = style.background.unwrap_or(palette.panel);
        let fill = if selected {
            base.lerp_to_gamma(palette.primary, 0.18)
        } else if response.hovered() {
            base.lerp_to_gamma(palette.text, 0.09)
        } else {
            base
        };
        let ink = crate::theme::ensure_contrast(palette.text, fill, crate::theme::TEXT_CONTRAST);
        let painter = ui.painter_at(rect);
        let radius = if style.pill {
            u8::MAX
        } else {
            super::control_radius(ui.ctx())
        };
        if selected || response.hovered() || style.background.is_some() {
            painter.rect_filled(rect, radius, fill);
        }
        if selected {
            painter
                .with_clip_rect(egui::Rect::from_min_max(
                    rect.min,
                    egui::pos2(rect.left() + 3.0, rect.bottom()),
                ))
                .rect_filled(rect, radius, palette.primary);
        }
        let leading = expanded.is_some() && style.arrow == DisclosureArrow::Leading;
        let inset = if leading { 16.0 } else { 0.0 };
        let center = egui::pos2(rect.left() + 15.0 + inset, rect.center().y);
        icon(
            ui,
            egui::Rect::from_center_size(center, egui::Vec2::splat(18.0)),
            ink,
        );
        if let Some(open) = expanded
            && style.arrow != DisclosureArrow::Hidden
        {
            crate::paint_chevron(
                ui,
                egui::pos2(
                    if leading {
                        rect.left() + 10.0
                    } else {
                        rect.right() - 10.0
                    },
                    center.y,
                ),
                if open {
                    0.0
                } else {
                    -std::f32::consts::FRAC_PI_2
                },
                ink,
            );
        }
        let trailing = expanded.is_some() && style.arrow == DisclosureArrow::Trailing;
        let end = rect.right() - if trailing { 21.0 } else { 4.0 };
        let left = rect.left() + 30.0 + inset;
        if end > left {
            painter
                .with_clip_rect(egui::Rect::from_min_max(
                    egui::pos2(left, rect.top()),
                    egui::pos2(end, rect.bottom()),
                ))
                .text(
                    egui::pos2(left, center.y),
                    egui::Align2::LEFT_CENTER,
                    label,
                    egui::TextStyle::Body.resolve(ui.style()),
                    ink,
                );
        }
        if response.has_focus() {
            painter.rect_stroke(
                rect,
                0,
                egui::Stroke::new(2.0, palette.focus),
                egui::StrokeKind::Inside,
            );
        }
    }
    response
}
/// A full-width row with vertically centered content and trailing controls.
pub fn settings_row(
    ui: &mut Ui,
    height: f32,
    trailing_width: f32,
    leading: impl FnOnce(&mut Ui),
    trailing: impl FnOnce(&mut Ui),
) -> egui::Rect {
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_size_before_wrap().x, height),
        egui::Sense::hover(),
    );
    let split = rect.right() - trailing_width.clamp(0.0, rect.width());
    let mut cell = |index, bounds, layout| {
        crate::layout::clipped_child(
            ui,
            egui::UiBuilder::new().id_salt(index).layout(layout),
            bounds,
            bounds,
        )
    };
    leading(&mut cell(
        0,
        egui::Rect::from_min_max(rect.min, egui::pos2(split, rect.bottom())),
        egui::Layout::left_to_right(egui::Align::Center),
    ));
    trailing(&mut cell(
        1,
        egui::Rect::from_min_max(egui::pos2(split, rect.top()), rect.max),
        egui::Layout::right_to_left(egui::Align::Center),
    ));
    rect
}

/// A large drag target with a centered grip, painted using the bundled icon font.
#[cfg(feature = "icons")]
pub fn drag_grip(ui: &mut Ui, glyph: char, label: &str) -> Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(30.0, 32.0), egui::Sense::drag());
    let theme = crate::ControlColors::of(ui);
    let ink = ui.visuals().weak_text_color();
    let idle = theme.background(Surface::Dialog);
    let (fill, edge) = crate::interaction_face(ui, &response, idle, ink);
    if fill != idle || !edge.is_empty() {
        ui.painter().rect(
            rect.shrink(2.0),
            super::control_radius(ui.ctx()),
            fill,
            edge,
            egui::StrokeKind::Inside,
        );
    }
    crate::icons::paint_centered(ui.painter(), rect.center(), glyph, 18.0, ink);
    let cursor = if response.dragged() {
        egui::CursorIcon::Grabbing
    } else {
        egui::CursorIcon::Grab
    };
    response
        .on_hover_and_drag_cursor(cursor)
        .on_hover_text(label)
}

/// A splitter with a wide hit area across the edge and a slim grip inside it.
/// Pass a cardinal unit vector pointing from the edge into the panel.
pub fn splitter(
    ui: &Ui,
    id: egui::Id,
    edge: egui::Rect,
    inward: egui::Vec2,
    label: &str,
) -> Response {
    let vertical = inward.x != 0.0;
    let thickness = 3.0;
    let length = 40.0;
    let hit = edge.expand2(if vertical {
        egui::vec2(8.0, 0.0)
    } else {
        egui::vec2(0.0, 8.0)
    });
    let response = ui
        .interact(hit, id, egui::Sense::click_and_drag())
        .on_hover_and_drag_cursor(if vertical {
            egui::CursorIcon::ResizeHorizontal
        } else {
            egui::CursorIcon::ResizeVertical
        });
    response
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Splitter, ui.is_enabled(), label));
    let size = if vertical {
        egui::vec2(thickness, edge.height().min(length))
    } else {
        egui::vec2(edge.width().min(length), thickness)
    };
    let color = if response.hovered() || response.dragged() || response.has_focus() {
        ui.visuals().selection.stroke.color
    } else {
        ui.visuals().weak_text_color().gamma_multiply(0.48)
    };
    let center = edge.center() + inward * (2.0 + thickness / 2.0);
    let mark = if vertical {
        Grip::Vertical
    } else {
        Grip::Horizontal
    };
    mark.paint(
        ui.painter(),
        egui::Rect::from_center_size(center, size),
        Stroke::new(thickness, color),
    );
    response
}

pub fn breadcrumbs(ui: &mut Ui, labels: &[&str]) -> Option<usize> {
    let mut clicked = None;
    ui.horizontal_wrapped(|ui| {
        for (index, &label) in labels.iter().enumerate() {
            if index > 0 {
                ui.weak("›");
            }
            if index + 1 == labels.len() {
                ui.strong(label);
            } else if button(
                ui,
                Surface::Panel,
                Action::Tertiary,
                true,
                Button::new(label),
            )
            .clicked()
            {
                clicked = Some(index);
            }
        }
    });
    clicked
}

pub fn pagination(
    ui: &mut Ui,
    page: &mut usize,
    pages: usize,
    previous: &str,
    next: &str,
) -> Response {
    let before = *page;
    *page = (*page).min(pages.saturating_sub(1));
    let mut response = ui
        .horizontal_wrapped(|ui| {
            if arrow_button(ui, false, *page > 0 && pages > 0, previous).clicked() {
                *page -= 1;
            }
            let start = page.saturating_sub(2).min(pages.saturating_sub(5));
            for index in start..start.saturating_add(pages.min(5)) {
                if button(
                    ui,
                    Surface::Panel,
                    if *page == index {
                        Action::Primary
                    } else {
                        Action::Secondary
                    },
                    true,
                    Button::new((index + 1).to_string())
                        .min_size(egui::vec2(ui.spacing().interact_size.y, 0.0)),
                )
                .clicked()
                {
                    *page = index;
                }
            }
            if arrow_button(ui, true, page.saturating_add(1) < pages, next).clicked() {
                *page += 1;
            }
        })
        .response;
    if before != *page {
        response.mark_changed();
    }
    response
}

/// Compact pagination with an editable page number, suitable for large collections.
/// The stored page index is zero-based. Labels are supplied by the host.
pub fn pagination_jump(
    ui: &mut Ui,
    page: &mut usize,
    pages: usize,
    previous: &str,
    next: &str,
    page_label: &str,
) -> Response {
    page_strip(
        ui,
        page,
        pages,
        PageLabels {
            first: "",
            previous,
            next,
            last: "",
            page: page_label,
            jump: page_label,
            of: "/",
        },
        false,
    )
}

#[derive(Clone, Copy, Debug)]
pub struct PageLabels<'a> {
    pub first: &'a str,
    pub previous: &'a str,
    pub next: &'a str,
    pub last: &'a str,
    pub page: &'a str,
    pub jump: &'a str,
    pub of: &'a str,
}

pub fn pagination_full(
    ui: &mut Ui,
    page: &mut usize,
    pages: usize,
    labels: PageLabels<'_>,
) -> Response {
    page_strip(ui, page, pages, labels, true)
}

fn page_strip(
    ui: &mut Ui,
    page: &mut usize,
    pages: usize,
    labels: PageLabels<'_>,
    boundaries: bool,
) -> Response {
    let before = *page;
    *page = (*page).min(pages.saturating_sub(1));
    let width = ui.available_size_before_wrap().x;
    let padding = ui.spacing().button_padding.x * 2.0;
    let gap = ui.spacing().item_spacing.x;
    let arrow_space = (14.0 + padding).max(ui.spacing().interact_size.y) + gap;
    let font = egui::TextStyle::Button.resolve(ui.style());
    let measure = |caption| {
        ui.fonts_mut(|fonts| {
            fonts
                .layout_no_wrap(caption, font.clone(), egui::Color32::PLACEHOLDER)
                .size()
                .x
        }) + padding
    };
    let caption_width = measure(format!("{} {pages} {} {pages}", labels.page, labels.of));
    let show_boundaries = boundaries && width >= caption_width + 4.0 * arrow_space;
    let wide_caption = width >= caption_width + 2.0 * arrow_space;
    let counter_width = if wide_caption {
        caption_width
    } else {
        measure(format!("{pages} / {pages}"))
    };
    let id = ui.next_auto_id().with("page-strip");
    let mut row = ui
        .horizontal_wrapped(|ui| {
            if show_boundaries && page_arrow(ui, false, true, *page > 0, labels.first).clicked() {
                *page = 0;
            }
            if arrow_button(ui, false, *page > 0, labels.previous).clicked() {
                *page -= 1;
            }
            let current = if pages == 0 { 0 } else { *page + 1 };
            let caption = format!("{} {current} {} {pages}", labels.page, labels.of);
            let visible_caption = if wide_caption {
                caption.clone()
            } else {
                format!("{current} / {pages}")
            };
            let trigger = ui
                .scope_builder(egui::UiBuilder::new().scope_id(id), |ui| {
                    crate::outline_button(
                        ui,
                        Surface::Panel,
                        pages > 1,
                        Button::new(visible_caption)
                            .min_size(egui::vec2(counter_width, 0.0))
                            .truncate(),
                    )
                    .accessible_name(caption)
                    .on_hover_text(labels.jump)
                })
                .inner;
            if pages > 1 {
                let popup = trigger.id.with("jump");
                let field = popup.with("value");
                let pending = popup.with("focus");
                let opening = trigger.clicked() && !crate::overlay::is_open(ui.ctx(), popup);
                if opening {
                    ui.data_mut(|data| {
                        data.insert_temp(field, current.to_string());
                        data.insert_temp(pending, true);
                    });
                }
                crate::overlay::show(ui, &trigger, popup, Some(170.0), |ui| {
                    let mut draft = ui
                        .data(|data| data.get_temp::<String>(field))
                        .unwrap_or_else(|| current.to_string());
                    let caption = ui.label(format!("{} (1–{pages})", labels.jump));
                    let entering = !ui.is_sizing_pass()
                        && ui
                            .data_mut(|data| data.remove_temp::<bool>(pending))
                            .unwrap_or(false);
                    let response = crate::fields::TextField {
                        char_limit: Some(20),
                        surface: Some(Surface::Dialog),
                        ..Default::default()
                    }
                    .show(ui, field, &mut draft)
                    .labelled_by(caption.id);
                    if entering {
                        crate::fields::focus_and_select_all(&response, &draft);
                    }
                    let target = draft
                        .trim()
                        .parse::<usize>()
                        .ok()
                        .filter(|p| (1..=pages).contains(p));
                    ui.data_mut(|data| data.insert_temp(field, draft));
                    let apply = button(
                        ui,
                        Surface::Dialog,
                        Action::Primary,
                        target.is_some(),
                        Button::new(labels.jump),
                    );
                    let endpoint = if boundaries && !show_boundaries {
                        ui.horizontal(|ui| {
                            let first =
                                page_arrow(ui, false, true, *page > 0, labels.first).clicked();
                            let last = page_arrow(ui, true, true, *page + 1 < pages, labels.last)
                                .clicked();
                            first.then_some(1).or_else(|| last.then_some(pages))
                        })
                        .inner
                    } else {
                        None
                    };
                    let enter = !opening
                        && !entering
                        && (response.has_focus() || response.lost_focus())
                        && ui.input(|input| input.key_pressed(egui::Key::Enter));
                    if let Some(target) = endpoint.or(target.filter(|_| apply.clicked() || enter)) {
                        *page = target - 1;
                        trigger.request_focus();
                        crate::overlay::close(ui, crate::overlay::MenuCloseBehavior::CloseSelf);
                    }
                });
            }
            if arrow_button(ui, true, page.saturating_add(1) < pages, labels.next).clicked() {
                *page += 1;
            }
            if show_boundaries
                && page_arrow(ui, true, true, page.saturating_add(1) < pages, labels.last).clicked()
            {
                *page = pages - 1;
            }
        })
        .response;

    if before != *page {
        row.mark_changed();
    }
    row
}

#[test]
fn pagination_jump_commits_a_valid_page_on_enter() {
    use orange_testkit::ui::{click, text_center};
    let ctx = egui::Context::default();
    let mut page = 0;
    let mut frame = |width, events| {
        let mut output = ctx.run_ui(
            egui::RawInput {
                events,
                ..Default::default()
            },
            |ui| {
                ui.set_width(width);
                let response = pagination_full(
                    ui,
                    &mut page,
                    200,
                    PageLabels {
                        first: "First page",
                        previous: "Previous page",
                        next: "Next page",
                        last: "Last page",
                        page: "Page",
                        jump: "Jump to page",
                        of: "of",
                    },
                );
                assert!(response.rect.width() <= width + 0.5);
            },
        );
        let shapes = std::mem::take(&mut output.shapes);
        output.drop_without_applying_deltas();
        (shapes, page)
    };
    let (shapes, _) = frame(340.0, vec![]);
    click(
        text_center(&shapes, "Page 1 of 200").unwrap(),
        egui::PointerButton::Primary,
        |events| {
            frame(340.0, events);
        },
    );
    frame(150.0, vec![]);
    let key = |key, modifiers| egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    };
    assert_eq!(frame(150.0, vec![egui::Event::Paste("137".into())]).1, 0);
    assert_eq!(
        frame(150.0, vec![key(egui::Key::Enter, egui::Modifiers::NONE)]).1,
        136
    );
}

#[test]
fn empty_pagination_clears_a_stale_index() {
    let ctx = egui::Context::default();
    let mut page = 999;
    ctx.run_ui(Default::default(), |ui| {
        let response = pagination_jump(ui, &mut page, 0, "Previous", "Next", "Page");
        assert!(response.changed());
    })
    .drop_without_applying_deltas();
    assert_eq!(page, 0);
}

fn arrow_button(ui: &mut Ui, forward: bool, enabled: bool, name: &str) -> Response {
    page_arrow(ui, forward, false, enabled, name)
}

fn page_arrow(ui: &mut Ui, forward: bool, boundary: bool, enabled: bool, name: &str) -> Response {
    let atom = egui::Atom::paint(egui::Vec2::splat(14.0), move |ui, args| {
        #[cfg(feature = "icons")]
        {
            use crate::icons::ControlIcon;
            let role = match (forward, boundary) {
                (false, false) => ControlIcon::Previous,
                (true, false) => ControlIcon::Next,
                (false, true) => ControlIcon::First,
                (true, true) => ControlIcon::Last,
            };
            if role.draw_override(ui, args.rect, args.fallback_text_color) {
                return;
            }
        }
        let center = args.rect.center();
        let x = if forward { -2.0 } else { 2.0 };
        let stroke = egui::Stroke::new(1.6, args.fallback_text_color);
        if boundary {
            let edge = center - egui::vec2(x * 2.5, 0.0);
            ui.painter().line_segment(
                [edge - egui::vec2(0.0, 4.0), edge + egui::vec2(0.0, 4.0)],
                stroke,
            );
        }
        ui.painter().add(egui::Shape::line(
            vec![
                center + egui::vec2(x, -4.0),
                center + egui::vec2(-x, 0.0),
                center + egui::vec2(x, 4.0),
            ],
            stroke,
        ));
    });
    crate::outline_button(ui, Surface::Panel, enabled, Button::new(atom))
        .accessible_name(name)
        .on_hover_text(name)
}

pub fn stepper(ui: &mut Ui, tokens: UiTokens, labels: &[&str], active: &mut usize) -> Response {
    let mut changed = false;
    let mut response = ui
        .horizontal_wrapped(|ui| {
            for (i, &label) in labels.iter().enumerate() {
                if i > 0 {
                    let (rect, _) =
                        ui.allocate_exact_size(egui::vec2(12.0, 2.0), egui::Sense::hover());
                    let color = if i <= *active {
                        tokens.theme.accent_primary()
                    } else {
                        tokens.theme.border_subtle().color
                    };
                    ui.painter().hline(
                        rect.x_range(),
                        rect.center().y,
                        egui::Stroke::new(1.0, color),
                    );
                }
                let marked = i < *active;
                let display = format!("{}  {label}", i + 1);
                let response = button(
                    ui,
                    Surface::Panel,
                    if i == *active {
                        Action::Primary
                    } else if marked {
                        Action::Toggle(true)
                    } else {
                        Action::Secondary
                    },
                    true,
                    Button::new(display),
                );
                if response.clicked() {
                    changed |= *active != i;
                    *active = i;
                }
                response.widget_info(|| {
                    egui::WidgetInfo::selected(
                        egui::Role::RadioButton,
                        response.enabled(),
                        *active == i,
                        label,
                    )
                });
            }
        })
        .response;
    if changed {
        response.mark_changed();
    }
    response
}
#[derive(Debug, Default)]
pub struct SearchDropdown {
    query: String,
    highlighted: Option<usize>,
    was_open: bool,
    composing: bool,
}

impl SearchDropdown {
    /// A single-choice dropdown. With a search hint it filters by words.
    /// Without one, repeated letters cycle through options starting with that letter.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        id: egui::Id,
        selected: &mut usize,
        options: &[&str],
        search_hint: Option<&str>,
        matches: impl Fn(&str, &str) -> bool,
    ) -> Response {
        self.show_styled(
            ui,
            id,
            selected,
            options,
            search_hint,
            matches,
            crate::ButtonSpec::new(crate::ButtonStyle::Tonal, crate::ButtonTone::Menu),
        )
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "the host supplies localization, matching and button style"
    )]
    pub fn show_styled(
        &mut self,
        ui: &mut Ui,
        id: egui::Id,
        selected: &mut usize,
        options: &[&str],
        search_hint: Option<&str>,
        matches: impl Fn(&str, &str) -> bool,
        spec: crate::ButtonSpec,
    ) -> Response {
        let before = *selected;
        let mut opened = false;
        let mut accepted = false;
        let mut response = ui
            .push_id(id, |ui| {
                crate::dropdown_button(
                    ui,
                    Surface::Card,
                    spec.enabled(spec.enabled && !options.is_empty()),
                    options.get(*selected).copied().unwrap_or_default(),
                    |ui| {
                        opened = !ui.is_sizing_pass();
                        let mut keyboard = [false; 3];
                        if let Some(hint) = search_hint {
                            let filter_id = id.with("filter");
                            if opened && !self.was_open {
                                ui.memory_mut(|memory| memory.request_focus(filter_id));
                                self.highlighted = None;
                            }
                            if ui.memory(|memory| memory.has_focus(filter_id)) {
                                let ime_event = ui.input(|input| {
                                    let mut used = false;
                                    for event in &input.events {
                                        if let egui::Event::Ime(event) = event {
                                            self.composing = matches!(
                                                event, egui::ImeEvent::Preedit { text, .. } if !text.is_empty()
                                            );
                                            used = true;
                                        }
                                    }
                                    used
                                });
                                if !ime_event && !self.composing {
                                    keyboard = crate::consume_plain_keys(
                                        ui, [egui::Key::ArrowUp, egui::Key::ArrowDown, egui::Key::Enter],
                                    );
                                    if keyboard[0] || keyboard[1] {
                                        ui.memory_mut(|memory| memory.move_focus(egui::FocusDirection::None));
                                    }
                                }
                            }
                            let field = TextField {
                                placeholder: hint,
                                clear_label: Some(hint),
                                char_limit: Some(128),
                                ..TextField::default()
                            }
                            .show(
                                ui,
                                filter_id,
                                &mut self.query,
                            );
                            if field.changed() {
                                self.highlighted = None;
                            }
                        } else {
                            ui.input_mut(|input| {
                                input.events.retain(|event| {
                                    if let egui::Event::Text(text) | egui::Event::Paste(text) =
                                        event
                                        && let Some(index) = next_prefix(options, *selected, text)
                                    {
                                        *selected = index;
                                        false
                                    } else {
                                        true
                                    }
                                });
                            });
                        }
                        let [up, down, enter] = keyboard;
                        egui::ScrollArea::vertical()
                            .max_height(200.0)
                            .show(ui, |ui| {
                                let mut visible: Vec<_> = options
                                    .iter()
                                    .copied()
                                    .enumerate()
                                    .filter(|(_, option)| {
                                        search_hint.is_none() || matches(&self.query, option)
                                    })
                                    .collect();
                                if search_hint.is_some() && !self.query.trim().is_empty() {
                                    let query = self.query.to_lowercase();
                                    visible.sort_by_cached_key(|(_, option)| {
                                        search_rank_folded(&query, option).unwrap_or(usize::MAX)
                                    });
                                }
                                if search_hint.is_some() {
                                    let position = self.highlighted.and_then(|index| {
                                        visible.iter().position(|&(candidate, _)| candidate == index)
                                    });
                                    let next = match position {
                                        Some(position) if down => position.saturating_add(1).min(visible.len().saturating_sub(1)),
                                        Some(position) if up => position.saturating_sub(1),
                                        None if up => visible.len().saturating_sub(1),
                                        _ => position.unwrap_or_default(),
                                    };
                                    self.highlighted = visible.get(next).map(|&(index, _)| index);
                                }
                                for (index, option) in visible {
                                    let highlighted = self.highlighted == Some(index);
                                    let row = ui.selectable_label(
                                        if search_hint.is_some() { highlighted } else { *selected == index },
                                        option,
                                    );
                                    if (highlighted && (up || down)) || (before != *selected && *selected == index) {
                                        row.scroll_to_me(Some(egui::Align::Center));
                                    }
                                    if row.clicked() || (enter && highlighted) {
                                        *selected = index;
                                        accepted = true;
                                        self.query.clear();
                                        ui.close();
                                    }
                                }
                            });
                    },
                )
            })
            .inner
            .response;
        self.was_open = opened;
        if !opened {
            self.composing = false;
            self.highlighted = None;
            self.query.clear();
        }
        if *selected != before {
            response.mark_changed();
        }
        if accepted {
            response.request_focus();
        }
        response
    }
}

/// Prefix, substring and ordered-character matching. Lower values rank first.
pub fn search_rank(query: &str, caption: &str) -> Option<usize> {
    search_rank_folded(&query.to_lowercase(), caption)
}

pub(crate) fn search_rank_folded(query: &str, caption: &str) -> Option<usize> {
    let word = |c: char| c.is_alphanumeric();
    let mut terms = query
        .split(|c| !word(c))
        .filter(|term| !term.is_empty())
        .peekable();
    if terms.peek().is_none() {
        return Some(0);
    }
    let caption = caption.to_lowercase();
    let mut rank: usize = 0;
    for term in terms {
        if caption.starts_with(term) {
            continue;
        }
        if caption
            .split(|c| !word(c))
            .any(|part| part.starts_with(term))
        {
            rank = rank.saturating_add(1);
        } else if let Some(index) = caption.find(term) {
            rank = rank.saturating_add(4 + index.min(16));
        } else {
            let mut chars = caption.chars();
            let mut gaps: usize = 0;
            for c in term.chars() {
                gaps = gaps.saturating_add(chars.position(|candidate| candidate == c)?);
            }
            rank = rank.saturating_add(32 + gaps.min(128));
        }
    }
    Some(rank)
}

#[test]
fn dropdown_match_prefers_prefixes_and_accepts_separators_and_missing_letters() {
    assert_eq!(search_rank("PRE", "Presets"), Some(0));
    assert!(search_rank("pre", "Session presets") < search_rank("prst", "Session presets"));
    assert!(search_rank("studio-prst", "Studio preset").is_some());
    assert_eq!(search_rank("morocco", "Mexico"), None);
}

fn next_prefix(options: &[&str], current: usize, prefix: &str) -> Option<usize> {
    let prefix = prefix.trim();
    if !prefix.starts_with(char::is_alphanumeric) {
        return None;
    }
    let prefix = prefix.to_lowercase();
    let starts = |text: &str| text.trim_start().to_lowercase().starts_with(&prefix);
    let after = if options.get(current).is_some_and(|text| starts(text)) {
        current + 1
    } else {
        0
    };
    (after..options.len())
        .chain(0..after)
        .find(|&index| starts(options[index]))
}

/// Sort state shared by table headers and caller-owned rows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TableSort(Option<(usize, bool)>);

/// Shared column widths for headers and rows. Flexible columns share the space left
/// after the trailing action column and inter-column gaps.
#[derive(Clone, Copy, Debug)]
pub struct TableColumnWidths {
    flexible: f32,
    trailing: Option<f32>,
}

impl TableColumnWidths {
    pub fn new(width: f32, gap: f32, flexible_columns: usize, trailing: Option<f32>) -> Self {
        let gaps = (flexible_columns + usize::from(trailing.is_some())).saturating_sub(1);
        let content_width = (width - gap.max(0.0) * gaps as f32).max(0.0);
        let limit = if flexible_columns == 0 {
            content_width
        } else {
            content_width / 3.0
        };
        let trailing = trailing.map(|preferred| preferred.clamp(0.0, limit));
        let flexible = if flexible_columns == 0 {
            0.0
        } else {
            (content_width - trailing.unwrap_or(0.0)) / flexible_columns as f32
        };
        Self { flexible, trailing }
    }

    pub fn flexible(self) -> f32 {
        self.flexible
    }
    pub fn trailing(self) -> Option<f32> {
        self.trailing
    }
}

/// Places a cell's widget inside a reserved row height and column width.
pub fn table_cell(
    ui: &mut Ui,
    size: egui::Vec2,
    alignment: egui::Align,
    widget: impl egui::Widget,
) -> Response {
    table_cell_styled(
        ui,
        size,
        TableCellStyle {
            alignment,
            fill: None,
        },
        |ui| ui.add(widget),
    )
    .inner
}

/// A column's alignment and optional fill, reusable across its cells.
#[derive(Clone, Copy, Debug)]
pub struct TableCellStyle {
    pub alignment: egui::Align,
    pub fill: Option<egui::Color32>,
}

/// Reserves space for custom cell content and paints its background underneath.
pub fn table_cell_styled<R>(
    ui: &mut Ui,
    size: egui::Vec2,
    style: TableCellStyle,
    content: impl FnOnce(&mut Ui) -> R,
) -> egui::InnerResponse<R> {
    let layout = match style.alignment {
        egui::Align::Min => egui::Layout::left_to_right(egui::Align::Center),
        egui::Align::Center => egui::Layout::centered_and_justified(egui::Direction::LeftToRight),
        egui::Align::Max => egui::Layout::right_to_left(egui::Align::Center),
    };
    let backdrop = style.fill.map(|_| ui.painter().add(egui::Shape::Noop));
    let result = crate::layout::slot(ui, size, layout, |ui| (ui.max_rect(), content(ui)));
    let (rect, inner) = result.inner;
    if let Some((backdrop, fill)) = backdrop.zip(style.fill) {
        ui.painter()
            .set(backdrop, egui::Shape::rect_filled(rect, 0.0, fill));
    }
    egui::InnerResponse::new(inner, result.response)
}

#[cfg(test)]
#[test]
fn table_cells_align_contents_to_their_own_column_edges() {
    let ctx = egui::Context::default();
    ctx.run_ui(egui::RawInput::default(), |ui| {
        let mut left = egui::Rect::NOTHING;
        let mut right = egui::Rect::NOTHING;
        let size = egui::vec2(140.0, 28.0);
        ui.horizontal(|ui| {
            left = table_cell(ui, size, egui::Align::Min, egui::Label::new("Track")).rect;
            right = table_cell(ui, size, egui::Align::Max, egui::Label::new("1:12")).rect;
        });
        let span = right.right() - left.left();
        assert!(
            span >= 2.0 * size.x,
            "cells should reserve both columns: {span}"
        );
    })
    .drop_without_applying_deltas();
}

#[cfg(test)]
#[test]
fn oversized_cells_keep_neighboring_columns_and_row_height_fixed() {
    let ctx = egui::Context::default();
    ctx.run_ui(egui::RawInput::default(), |ui| {
        let mut next_columns = Vec::new();
        let size = egui::vec2(100.0, 28.0);
        let gap = ui.spacing().item_spacing;
        for child_size in [size, egui::vec2(180.0, 50.0)] {
            let row = ui.horizontal(|ui| {
                let cell = table_cell_styled(
                    ui,
                    size,
                    TableCellStyle {
                        alignment: egui::Align::Min,
                        fill: None,
                    },
                    |ui| {
                        ui.allocate_exact_size(child_size, egui::Sense::hover());
                        ui.clip_rect()
                    },
                );
                assert_eq!(cell.inner, cell.response.rect);
                let next = ui.allocate_exact_size(size, egui::Sense::hover()).0;
                assert!((next.left() - cell.response.rect.right() - gap.x).abs() < 0.5);
                next_columns.push(next);
            });
            assert!((row.response.rect.height() - size.y).abs() < 0.5);
        }
        assert_eq!(next_columns[0].left(), next_columns[1].left());
    })
    .drop_without_applying_deltas();
}

impl TableSort {
    pub fn active(&self) -> Option<(usize, bool)> {
        self.0
    }

    pub fn clear(&mut self) {
        self.0 = None;
    }

    pub fn header(&mut self, ui: &mut Ui, column: usize, label: &str) -> Response {
        let direction = self.0.filter(|&(key, _)| key == column);
        let sort_icon = egui::Atom::paint(egui::vec2(10.0, 12.0), move |ui, args| {
            let center = args.rect.center();
            let paint = |offset: f32, down: bool, active: bool| {
                let y = if down { 1.0 } else { -1.0 };
                let at = center + egui::vec2(0.0, offset);
                let color =
                    args.fallback_text_color
                        .gamma_multiply(if active { 1.0 } else { 0.55 });
                ui.painter().add(egui::Shape::convex_polygon(
                    [(-3.0, -y), (3.0, -y), (0.0, 2.0 * y)]
                        .map(|(x, y)| at + egui::vec2(x, y))
                        .to_vec(),
                    color,
                    egui::Stroke::NONE,
                ));
            };
            match direction {
                Some((_, down)) => paint(0.0, down, true),
                None => {
                    paint(-3.0, false, false);
                    paint(3.0, true, false);
                }
            }
        });
        let mut response = button(
            ui,
            Surface::Panel,
            Action::Tertiary,
            true,
            Button::new((label, egui::Atom::grow(), sort_icon))
                .truncate()
                .min_size(egui::vec2(ui.available_width(), 0.0)),
        );
        if response.clicked() {
            self.0 = Some((column, direction == Some((column, false))));
            response.mark_changed();
        }
        ui.ctx().accesskit_node_builder(response.id, |node| {
            if let Some((_, descending)) = self.0.filter(|&(key, _)| key == column) {
                let direction = if descending {
                    egui::accesskit::SortDirection::Descending
                } else {
                    egui::accesskit::SortDirection::Ascending
                };
                node.set_sort_direction(direction);
            } else {
                node.clear_sort_direction();
            }
        });
        response
    }

    pub fn set(&mut self, column: usize, descending: bool) {
        self.0 = Some((column, descending));
    }

    /// Applies the active column and direction using the host's typed comparator.
    pub fn order<T>(&self, rows: &mut [T], compare: impl Fn(usize, &T, &T) -> std::cmp::Ordering) {
        if let Some((column, descending)) = self.0 {
            rows.sort_by(|a, b| {
                let order = compare(column, a, b);
                if descending { order.reverse() } else { order }
            });
        }
    }
}

#[test]
fn typeahead_cycles_initials_in_display_order() {
    let choices = ["Brazil", "Mexico", "Morocco", "Peru"];
    assert_eq!(next_prefix(&choices, 3, "m"), Some(1));
    assert_eq!(next_prefix(&choices, 1, "M"), Some(2));
    assert_eq!(next_prefix(&choices, 2, "m"), Some(1));
    assert_eq!(next_prefix(&choices, 3, "mor"), Some(2));
    assert_eq!(next_prefix(&choices, 3, "mars"), None);
}

#[test]
fn opening_typeahead_and_typing_again_selects_the_next_match() {
    let ctx = egui::Context::default();
    let options = ["Brazil", "Mexico", "Morocco", "Peru"];
    let mut selected = 0;
    let mut dropdown = SearchDropdown::default();
    let mut frame = |events| {
        let mut rect = egui::Rect::NOTHING;
        let mut remaining = Vec::new();
        ctx.run_ui(
            egui::RawInput {
                events,
                ..Default::default()
            },
            |ui| {
                rect = dropdown
                    .show(
                        ui,
                        egui::Id::unique("regions"),
                        &mut selected,
                        &options,
                        None,
                        |_, _| true,
                    )
                    .rect;
                remaining = ui.input(|input| input.events.clone());
            },
        )
        .drop_without_applying_deltas();
        (rect, selected, remaining)
    };
    let (rect, _, _) = frame(vec![]);
    let pos = rect.center();
    let mouse = |pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    frame(vec![egui::Event::PointerMoved(pos), mouse(true)]);
    frame(vec![mouse(false)]);
    frame(vec![]);
    assert_eq!(frame(vec![egui::Event::Text("m".into())]).1, 1);
    assert_eq!(frame(vec![egui::Event::Text("m".into())]).1, 2);
    assert_eq!(frame(vec![egui::Event::Text("M".into())]).1, 1);
    let unmatched = egui::Event::Text("z".into());
    let (_, selected, remaining) = frame(vec![egui::Event::Paste("Mor".into()), unmatched.clone()]);
    assert_eq!(selected, 2);
    assert_eq!(remaining, [unmatched]);
}

#[test]
fn searchable_dropdown_commits_the_highlight_only_on_enter() {
    use egui::{Event, Key, Modifiers, PointerButton};

    let ctx = egui::Context::default();
    let mut dropdown = SearchDropdown::default();
    let mut selected = 0;
    let mut frame = |events| {
        let mut trigger = None;
        ctx.run_ui(
            egui::RawInput {
                events,
                ..Default::default()
            },
            |ui| {
                trigger = Some(dropdown.show(
                    ui,
                    egui::Id::unique("searchable-regions"),
                    &mut selected,
                    &["Brazil", "Mexico", "Morocco"],
                    Some("Find region"),
                    |query, option| search_rank(query, option).is_some(),
                ));
            },
        )
        .drop_without_applying_deltas();
        (trigger.unwrap(), selected)
    };
    let (trigger, _) = frame(vec![]);
    let pos = trigger.rect.center();
    let mouse = |pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    let key = |key| Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    frame(vec![Event::PointerMoved(pos), mouse(true)]);
    frame(vec![mouse(false)]);
    frame(vec![]);
    assert_eq!(frame(vec![Event::Text("m".into())]).1, 0);
    assert_eq!(frame(vec![key(Key::ArrowDown)]).1, 0);
    let (trigger, selected) = frame(vec![key(Key::Enter)]);
    assert_eq!(selected, 2);
    assert!(trigger.changed());
    assert!(trigger.has_focus());

    frame(vec![mouse(true)]);
    frame(vec![mouse(false)]);
    frame(vec![]);
    assert_eq!(frame(vec![Event::Text("b".into())]).1, 2);
    let (trigger, selected) = frame(vec![key(Key::Escape)]);
    assert_eq!(selected, 2);
    assert!(!trigger.changed());
    assert!(trigger.has_focus());
}

#[test]
fn table_widths_reserve_action_and_gap_space() {
    let columns = TableColumnWidths::new(300.0, 8.0, 2, Some(60.0));
    assert_eq!(columns.flexible(), 112.0);
    assert_eq!(columns.trailing(), Some(60.0));
    let columns = TableColumnWidths::new(32.0, 8.0, 2, None);
    assert_eq!(columns.flexible(), 12.0);
    assert_eq!(columns.trailing(), None);
    let columns = TableColumnWidths::new(40.0, 8.0, 0, Some(60.0));
    assert_eq!(columns.flexible(), 0.0);
    assert_eq!(columns.trailing(), Some(40.0));
    let columns = TableColumnWidths::new(50.0, -8.0, 2, Some(-10.0));
    assert_eq!(columns.flexible(), 25.0);
    assert_eq!(columns.trailing(), Some(0.0));
}

#[test]
fn table_sort_uses_the_selected_column_and_direction() {
    let mut rows = [("Room", 42), ("Voice", 61), ("Brass", 106)];
    TableSort(Some((0, false))).order(&mut rows, |_, a, b| a.0.cmp(b.0));
    assert_eq!(rows.map(|row| row.0), ["Brass", "Room", "Voice"]);
    TableSort(Some((1, true))).order(&mut rows, |column, a, b| {
        assert_eq!(column, 1);
        a.1.cmp(&b.1)
    });
    assert_eq!(rows.map(|row| row.1), [106, 61, 42]);
}

/// Caller-localized text for a searchable multi-select.
#[derive(Clone, Copy, Debug)]
pub struct MultiSelectLabels<'a> {
    pub trigger: &'a str,
    pub filter: &'a str,
    pub clear_filter: Option<&'a str>,
}

/// Search and selection state. Use stable values when options can be reordered or renamed.
#[derive(Debug)]
pub struct MultiSelect<T = usize> {
    pub query: String,
    pub selected: Vec<T>,
}

impl<T> Default for MultiSelect<T> {
    fn default() -> Self {
        Self {
            query: String::new(),
            selected: Vec::new(),
        }
    }
}

impl MultiSelect {
    /// Convenience for a fixed list whose indices are its selection values.
    pub fn show(&mut self, ui: &mut Ui, label: &str, hint: &str, options: &[&str]) -> Response {
        self.show_choices(
            ui,
            MultiSelectLabels {
                trigger: label,
                filter: hint,
                clear_filter: None,
            },
            &options.iter().copied().enumerate().collect::<Vec<_>>(),
            str::to_owned,
        )
    }
}

impl<T: Copy + Eq + egui::AsIdSalt> MultiSelect<T> {
    /// Shows the full list of choices with unique values. Filtering preserves selections
    /// hidden by the query. Values removed from the full list are dropped from the selection.
    /// The caller formats each remove action for the active locale.
    pub fn show_choices(
        &mut self,
        ui: &mut Ui,
        labels: MultiSelectLabels<'_>,
        choices: &[(T, &str)],
        remove_label: impl Fn(&str) -> String,
    ) -> Response {
        let mut changed = false;
        let mut response = ui
            .vertical(|ui| {
                let id = ui.make_persistent_id("multi-select-filter");
                let state = id.with("was-open");
                let was_open = ui.data(|data| data.get_temp::<bool>(state).unwrap_or(false));
                let mut opened = false;
                crate::dropdown_button(
                    ui,
                    Surface::Card,
                    crate::ButtonSpec::new(crate::ButtonStyle::Tonal, crate::ButtonTone::Menu),
                    labels.trigger,
                    |ui| {
                        opened = !ui.is_sizing_pass();
                        let filter = TextField {
                            placeholder: labels.filter,
                            label: Some(labels.filter),
                            clear_label: labels.clear_filter,
                            ..TextField::default()
                        }
                        .show(ui, id, &mut self.query);
                        if opened && !was_open {
                            filter.request_focus();
                        }
                        let query = self.query.to_lowercase();
                        let matching = choices
                            .iter()
                            .copied()
                            .filter(|(_, label)| label.to_lowercase().contains(&query))
                            .map(|choice| (choice.0, choice));
                        egui::ScrollArea::vertical()
                            .max_height(180.0)
                            .show(ui, |ui| {
                                changed |= crate::multi_select_rows(
                                    ui,
                                    Surface::Dialog,
                                    &mut self.selected,
                                    matching,
                                )
                                .changed();
                            });
                    },
                );
                ui.data_mut(|data| data.insert_temp(state, opened));
                let selected_count = self.selected.len();
                ui.horizontal_wrapped(|ui| {
                    self.selected.retain(|value| {
                        let Some((_, label)) = choices.iter().find(|(key, _)| key == value) else {
                            return false;
                        };
                        let remove = ui
                            .push_id(*value, |ui| {
                                crate::patterns::removable_chip(
                                    ui,
                                    label,
                                    &remove_label(label),
                                    crate::ButtonTone::Secondary,
                                )
                            })
                            .inner;
                        !remove.clicked()
                    });
                });
                changed |= self.selected.len() != selected_count;
            })
            .response;
        if changed {
            response.mark_changed();
        }
        response
    }
}

#[cfg(test)]
#[test]
fn multi_select_keeps_its_popup_open_between_choices() {
    let ctx = egui::Context::default();
    let mut select = MultiSelect::default();
    let mut frame = |events| {
        let mut trigger = egui::Pos2::ZERO;
        let mut rows = [None; 2];
        let mut changed = false;
        let output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(288.0, 220.0),
                )),
                events,
                ..Default::default()
            },
            |ui| {
                let response =
                    select.show(ui, "Choose formats", "Filter formats", &["WAV", "FLAC"]);
                changed = response.changed();
                trigger = egui::pos2(response.rect.left() + 20.0, response.rect.top() + 9.0);
            },
        );
        for clipped in &output.shapes {
            if let egui::Shape::Text(text) = &clipped.shape {
                match text.galley.text() {
                    "WAV" => rows[0] = Some(text.visual_bounding_rect().center()),
                    "FLAC" => rows[1] = Some(text.visual_bounding_rect().center()),
                    _ => {}
                }
            }
        }
        output.drop_without_applying_deltas();
        (trigger, rows, changed)
    };
    let trigger = frame(vec![]).0;
    let pointer = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    let mut click = |pos| {
        frame(vec![egui::Event::PointerMoved(pos), pointer(pos, true)]);
        let (_, _, changed) = frame(vec![pointer(pos, false)]);
        (frame(vec![]).1, changed)
    };
    let (rows, _) = click(trigger);
    let (rows, changed) = click(rows[0].unwrap());
    assert!(changed);
    assert!(click(rows[1].unwrap()).1);
    assert_eq!(select.selected, vec![0, 1]);
}

#[cfg(test)]
#[test]
fn multi_select_keeps_values_across_reordering_and_exposes_localized_removal() {
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    let mut select = MultiSelect {
        query: "FLAC".to_owned(),
        selected: vec![("wav", 1)],
    };
    let mut frame = |choices: &[(_, &str)]| {
        let mut changed = false;
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            changed = select
                .show_choices(
                    ui,
                    MultiSelectLabels {
                        trigger: "Elegir formatos",
                        filter: "Filtrar formatos",
                        clear_filter: Some("Limpiar filtro"),
                    },
                    choices,
                    |label| format!("Quitar {label}"),
                )
                .changed();
        });
        let update = output.platform_output.accesskit_update.take().unwrap();
        output.drop_without_applying_deltas();
        (changed, update)
    };
    frame(&[(("wav", 1), "WAV"), (("flac", 2), "FLAC")]);
    let (changed, update) = frame(&[(("flac", 2), "FLAC"), (("wav", 1), "Audio WAV")]);
    assert!(!changed);
    assert!(update.nodes.iter().any(|(_, node)| {
        node.role() == egui::accesskit::Role::Button && node.label() == Some("Quitar Audio WAV")
    }));
    assert!(frame(&[(("flac", 2), "FLAC")]).0);
    assert!(select.selected.is_empty());
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct CalendarDate {
    year: i32,
    month: u8,
    day: u8,
}

/// Host-supplied labels and optional reference date for a popup calendar.
#[derive(Clone, Copy, Debug)]
pub struct CalendarPickerConfig<'a> {
    pub weekdays: [&'a str; 7],
    pub months: Option<[&'a str; 12]>,
    pub previous: &'a str,
    pub next: &'a str,
    pub today: Option<(CalendarDate, &'a str)>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CalendarPickerEvent {
    Selected(CalendarDate),
}

impl CalendarDate {
    pub fn new(year: i32, month: u8, day: u8) -> Self {
        let year = year.clamp(1, 9999);
        let month = month.clamp(1, 12);
        Self {
            year,
            month,
            day: day.clamp(1, month_days(year, month)),
        }
    }

    pub fn shift_month(self, delta: i32) -> Self {
        let (year, month) = adjacent_month(self.year, self.month, delta);
        Self::new(year, month, self.day)
    }

    pub fn parts(self) -> (i32, u8, u8) {
        (self.year, self.month, self.day)
    }

    pub fn picker(&mut self, ui: &mut Ui, days: [&str; 7], previous: &str, next: &str) -> Response {
        self.picker_with_months(ui, days, None, previous, next)
    }

    /// Calendar picker with host-localized weekday and month labels.
    pub fn picker_with_months(
        &mut self,
        ui: &mut Ui,
        days: [&str; 7],
        months: Option<[&str; 12]>,
        previous: &str,
        next: &str,
    ) -> Response {
        self.picker_with_today(ui, days, months, previous, next, None)
    }

    /// Like the localized calendar picker, with an optional host-local Today action.
    pub fn picker_with_today(
        &mut self,
        ui: &mut Ui,
        days: [&str; 7],
        months: Option<[&str; 12]>,
        previous: &str,
        next: &str,
        today: Option<(Self, &str)>,
    ) -> Response {
        self.show_picker(
            ui,
            CalendarPickerConfig {
                weekdays: days,
                months,
                previous,
                next,
                today,
            },
        )
        .0
    }

    /// Draws the date field and emits a selection only when the user activates a day.
    pub fn show_picker(
        &mut self,
        ui: &mut Ui,
        config: CalendarPickerConfig<'_>,
    ) -> (Response, Option<CalendarPickerEvent>) {
        self.show_picker_styled(
            ui,
            config,
            CalendarMonthStyle {
                island_level: Some(1),
                ..Default::default()
            },
        )
    }

    /// Draws a popup picker with the same day and weekend options as an inline month.
    pub fn show_picker_styled(
        &mut self,
        ui: &mut Ui,
        config: CalendarPickerConfig<'_>,
        style: CalendarMonthStyle<'_>,
    ) -> (Response, Option<CalendarPickerEvent>) {
        let CalendarPickerConfig {
            weekdays,
            months,
            previous,
            next,
            today,
        } = config;
        let tokens = UiTokens::resolve(ui.ctx());
        let theme = tokens.theme;
        let label = self.to_string();
        let id = ui.next_auto_id();
        let mut event = None;
        let mut changed = false;
        let width = ui.available_width().min(252.0);
        let mut response = ui
            .add_sized(
                [width, ui.spacing().interact_size.y],
                Button::new(label.as_str())
                    .truncate()
                    .fill(theme.bg_elevated())
                    .stroke(theme.control_outline())
                    .corner_radius(theme.radii().radius_md),
            )
            .accessible_name(&label)
            .on_hover_text(&label);
        if response.rect.width() >= 128.0 {
            crate::paint_chevron(
                ui,
                response.rect.right_center() - egui::vec2(12.0, 0.0),
                0.0,
                theme.text_muted,
            );
        }
        let popup_id = id.with("calendar-popup");
        let was_open = crate::overlay::is_open(ui.ctx(), popup_id);
        if !was_open && !response.clicked() {
            return (response, None);
        }
        if !was_open {
            ui.data_mut(|data| {
                data.remove::<(i32, u8)>(id);
                data.remove::<u8>(id.with("jump"));
            });
        }
        let font = egui::TextStyle::Button.resolve(ui.style());
        let padding = 2.0 * ui.spacing().button_padding.x;
        let month_label_width = months.map_or(30.0, |labels| {
            labels
                .into_iter()
                .map(|label| {
                    ui.painter()
                        .layout_no_wrap(label.to_owned(), font.clone(), theme.text)
                        .size()
                        .x
                        + padding
                })
                .fold(0.0, f32::max)
        });
        let max_width = (ui.ctx().content_rect().width() - 24.0).max(1.0);
        let popup_width = (3.0 * month_label_width + 16.0).max(272.0).min(max_width);
        crate::overlay::show(ui, &response, popup_id, Some(popup_width), |ui| {
            ui.set_width(popup_width);
            let cell_h = tokens.density.row_height();
            let h = ui.spacing().interact_size.y;
            let desired_height =
                h + 5.0 + 7.0 * cell_h + 2.0 * style.inset() + today.map_or(0.0, |_| h + 4.0);
            let max_height = picker_content_height(ui);
            let contents = |ui: &mut Ui| {
                let (mut year, mut month) = ui
                    .ctx()
                    .data(|data| data.get_temp(id))
                    .unwrap_or((self.year, self.month));
                ui.visuals_mut().override_text_color = None;
                ui.visuals_mut().selection.bg_fill = theme.primary;
                ui.visuals_mut().selection.stroke = egui::Stroke::new(1.0, theme.on_primary);
                ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
                let jump_id = id.with("jump");
                // Days, months and years replace one another inside the same popup.
                let mut page = ui.data(|d| d.get_temp::<u8>(jump_id)).unwrap_or(0);
                let before = (year, month, page);
                ui.set_height(desired_height);
                let heading = ui
                    .horizontal(|ui| {
                        let total = ui.available_width();
                        let gap = ui.spacing().item_spacing.x.min(total * 0.04);
                        ui.spacing_mut().item_spacing.x = gap;
                        ui.spacing_mut().button_padding.x =
                            ui.spacing().button_padding.x.min(total * 0.04);
                        let arrow_width = h.min(total * 0.20);
                        let back = ui
                            .add_sized([arrow_width, h], Button::new("<").frame(false).truncate())
                            .accessible_name(previous)
                            .clicked();
                        let year_width = (padding + 34.0).min(total * 0.26);
                        let available =
                            (total - 2.0 * arrow_width - year_width - 3.0 * gap).max(1.0);
                        let month_label = months.map_or_else(
                            || format!("{month:02}"),
                            |names| names[usize::from(month - 1)].to_owned(),
                        );
                        let month_button = ui
                            .add_sized(
                                [available, h],
                                Button::new(month_label.as_str())
                                    .truncate()
                                    .selected(page == 1),
                            )
                            .on_hover_text(month_label);
                        if month_button.clicked() {
                            page = if page == 1 { 0 } else { 1 };
                        }
                        let year_button = ui.add_sized(
                            [year_width, h],
                            Button::new(year.to_string()).truncate().selected(page == 2),
                        );
                        if year_button.clicked() {
                            page = if page == 2 { 0 } else { 2 };
                        }
                        let forward = ui
                            .add_sized([arrow_width, h], Button::new(">").frame(false).truncate())
                            .accessible_name(next)
                            .clicked();
                        if back || forward {
                            let delta = if forward { 1 } else { -1 };
                            if page == 0 {
                                (year, month) = adjacent_month(year, month, delta);
                            } else {
                                year =
                                    (year + delta * if page == 2 { 12 } else { 1 }).clamp(1, 9999);
                            }
                        }
                        month_button
                    })
                    .inner;
                ui.add_space(1.0);
                if page == 2 {
                    if let Some(chosen) = calendar_year_list(
                        ui,
                        id.with("year-list"),
                        year,
                        before.2 != page,
                        4.0 * cell_h + 12.0,
                    ) {
                        year = chosen;
                        page = 1;
                        heading.request_focus();
                    }
                } else if page == 1 {
                    let width = ((ui.available_width() - 8.0) / 3.0).max(1.0);
                    egui::Grid::new(id.with(("date-jump", page)))
                        .min_col_width(width)
                        .num_columns(3)
                        .max_col_width(width)
                        .show(ui, |ui| {
                            for n in 0..12_u8 {
                                let m = n + 1;
                                let active = m == month;
                                let name = months.map_or_else(
                                    || m.to_string(),
                                    |names| names[usize::from(n)].to_owned(),
                                );
                                let ink = if active { theme.on_primary } else { theme.text };
                                let mut b =
                                    Button::new(egui::RichText::new(name.as_str()).color(ink))
                                        .truncate()
                                        .frame(false);
                                if active {
                                    b = b.frame(true).selected(true).fill(theme.primary);
                                }
                                if ui
                                    .add_sized([width, cell_h], b)
                                    .on_hover_text(name)
                                    .clicked()
                                {
                                    heading.request_focus();
                                    month = m;
                                    page = 0;
                                }
                                if n % 3 == 2 {
                                    ui.end_row();
                                }
                            }
                        });
                } else {
                    let month = Self::new(year, month, 1);
                    let selected = CalendarRange {
                        start: Some(*self),
                        end: None,
                    };
                    let focus_day = (!was_open).then_some(self.day);
                    if let Some(date) = render_calendar_month(
                        ui,
                        id.with("calendar"),
                        month,
                        weekdays,
                        selected,
                        focus_day,
                        style,
                    ) {
                        changed = *self != date;
                        *self = date;
                        event = Some(CalendarPickerEvent::Selected(date));
                        response.request_focus();
                        ui.close();
                    }
                }
                if let Some((date, label)) = today
                    && ui
                        .with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            button(
                                ui,
                                Surface::Dialog,
                                Action::Tertiary,
                                !style.day.is_some_and(|decorate| decorate(date).disabled),
                                Button::new(label).truncate(),
                            )
                        })
                        .inner
                        .clicked()
                {
                    changed = *self != date;
                    *self = date;
                    event = Some(CalendarPickerEvent::Selected(date));
                    response.request_focus();
                    ui.close();
                }
                keep_page(ui, (id, jump_id), before, (year, month, page));
            };
            if desired_height > max_height {
                crate::scroll_view::ScrollView::default().show_with_middle_pan(
                    ui,
                    tokens,
                    egui::ScrollArea::vertical().max_height(max_height),
                    false,
                    contents,
                );
            } else {
                ui.scope(contents);
            }
        });
        if changed {
            response.mark_changed();
        }
        (response, event)
    }
}

impl std::fmt::Display for CalendarDate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

/// Scrollable year chooser shared by date popups and inline calendar headers.
pub fn calendar_year_list(
    ui: &mut Ui,
    id: egui::Id,
    year: i32,
    reveal: bool,
    height: f32,
) -> Option<i32> {
    let year = year.clamp(1, 9999);
    let row = ui.spacing().interact_size.y;
    let mut scroll = egui::ScrollArea::vertical()
        .id_salt(id)
        .max_height(height)
        .auto_shrink([false, false]);
    if reveal {
        scroll = scroll
            .vertical_scroll_offset((year - 2).max(0) as f32 * (row + ui.spacing().item_spacing.y));
    }
    let mut chosen = None;
    scroll.show_rows(ui, row, 9999, |ui, rows| {
        for index in rows {
            let option = index as i32 + 1;
            if button(
                ui,
                Surface::Dialog,
                Action::Toggle(option == year),
                true,
                Button::new(option.to_string())
                    .selected(option == year)
                    .min_size(egui::vec2(ui.available_width(), row)),
            )
            .clicked()
            {
                chosen = Some(option);
            }
        }
    });
    chosen
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct CalendarRange {
    pub start: Option<CalendarDate>,
    pub end: Option<CalendarDate>,
}

/// A boundary to edit independently of the other date.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RangeEndpoint {
    Start,
    End,
}

#[test]
fn existing_range_endpoints_can_be_edited_independently() {
    let date = |day| CalendarDate::new(2026, 11, day);
    let mut range = CalendarRange::between(date(7), date(20));
    assert!(range.set_endpoint(RangeEndpoint::Start, date(10)));
    assert_eq!(range.end, Some(date(20)));
    assert!(!range.set_endpoint(RangeEndpoint::End, date(9)));
    assert_eq!(range, CalendarRange::between(date(10), date(20)));
    assert!(range.set_endpoint(RangeEndpoint::End, date(18)));
    assert_eq!(range, CalendarRange::between(date(10), date(18)));
}

/// Two ordered month pages for a range picker. Linked pages always stay adjacent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CalendarMonthPair {
    months: [CalendarDate; 2],
    linked: bool,
}

impl CalendarMonthPair {
    pub fn consecutive(first: CalendarDate) -> Self {
        let mut pair = Self {
            months: [first; 2],
            linked: true,
        };
        pair.set_left(first);
        pair
    }

    pub fn months(self) -> [CalendarDate; 2] {
        self.months
    }

    pub fn linked(self) -> bool {
        self.linked
    }

    pub fn set_linked(&mut self, linked: bool) {
        self.linked = linked;
        self.set_left(self.months[0]);
    }

    pub fn set_left(&mut self, date: CalendarDate) {
        let first = month_start(date).min(CalendarDate::new(9999, 11, 1));
        let next = first.shift_month(1);
        self.months = [
            first,
            if self.linked {
                next
            } else {
                self.months[1].max(next)
            },
        ];
    }

    pub fn set_right(&mut self, date: CalendarDate) {
        let last = month_start(date).max(CalendarDate::new(1, 2, 1));
        let previous = last.shift_month(-1);
        self.months = [
            if self.linked {
                previous
            } else {
                self.months[0].min(previous)
            },
            last,
        ];
    }
}

fn month_start(date: CalendarDate) -> CalendarDate {
    CalendarDate::new(date.year, date.month, 1)
}

#[test]
fn range_months_can_move_independently_or_as_an_adjacent_pair() {
    let date = |year, month| CalendarDate::new(year, month, 1);
    let mut pages = CalendarMonthPair::consecutive(date(2028, 12));
    assert_eq!(pages.months(), [date(2028, 12), date(2029, 1)]);
    pages.set_linked(false);
    pages.set_right(date(2029, 3));
    assert_eq!(pages.months(), [date(2028, 12), date(2029, 3)]);
    pages.set_left(date(2029, 4));
    assert_eq!(pages.months(), [date(2029, 4), date(2029, 5)]);
    pages.set_linked(true);
    pages.set_right(date(1, 1));
    assert_eq!(pages.months(), [date(1, 1), date(1, 2)]);
    pages.set_left(date(9999, 12));
    assert_eq!(pages.months(), [date(9999, 11), date(9999, 12)]);
    assert_eq!(
        CalendarRange::month(date(2028, 2)).end,
        Some(CalendarDate::new(2028, 2, 29))
    );
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CalendarRangeEvent {
    Started(CalendarDate),
    Completed {
        start: CalendarDate,
        end: CalendarDate,
    },
}

impl CalendarRange {
    /// Changes one endpoint, returning false if it would cross the other one.
    pub fn set_endpoint(&mut self, endpoint: RangeEndpoint, date: CalendarDate) -> bool {
        match endpoint {
            RangeEndpoint::Start if self.end.is_none_or(|end| date <= end) => {
                self.start = Some(date);
            }
            RangeEndpoint::End if self.start.is_none_or(|start| start <= date) => {
                self.end = Some(date);
            }
            _ => return false,
        }
        true
    }

    pub fn between(a: CalendarDate, b: CalendarDate) -> Self {
        Self {
            start: Some(a.min(b)),
            end: Some(a.max(b)),
        }
    }

    pub fn month(date: CalendarDate) -> Self {
        Self::between(
            month_start(date),
            CalendarDate::new(date.year, date.month, month_days(date.year, date.month)),
        )
    }

    pub fn select(&mut self, day: CalendarDate) {
        self.select_with_event(day);
    }

    pub fn select_with_event(&mut self, day: CalendarDate) -> CalendarRangeEvent {
        if let (Some(start), None) = (self.start, self.end) {
            let (start, end) = (start.min(day), start.max(day));
            *self = Self::between(start, end);
            CalendarRangeEvent::Completed { start, end }
        } else {
            self.start = Some(day);
            self.end = None;
            CalendarRangeEvent::Started(day)
        }
    }
}

/// A visible status dot with a host-localized description for hover and accessibility.
#[derive(Clone, Copy, Debug)]
pub struct CalendarDayMarker<'a> {
    pub color: egui::Color32,
    pub label: &'a str,
}

/// Overrides for a day. Selection takes precedence over custom ink and fill.
#[derive(Clone, Copy, Debug, Default)]
pub struct CalendarDayStyle<'a> {
    pub ink: Option<egui::Color32>,
    pub fill: Option<egui::Color32>,
    pub marker: Option<CalendarDayMarker<'a>>,
    pub disabled: bool,
}

/// Width, background and date decorations for a Monday-first grid.
#[derive(Clone, Copy)]
pub struct CalendarMonthStyle<'a> {
    pub max_width: f32,
    /// Paints a nested surface at the specified level and insets its day cells.
    pub island_level: Option<usize>,
    /// Weekend membership in the same Monday-first order as the weekday labels.
    pub weekend_days: [bool; 7],
    pub weekend_ink: Option<egui::Color32>,
    pub weekend_fill: Option<egui::Color32>,
    pub day: Option<&'a dyn Fn(CalendarDate) -> CalendarDayStyle<'a>>,
}

impl std::fmt::Debug for CalendarMonthStyle<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CalendarMonthStyle")
            .field("max_width", &self.max_width)
            .field("island_level", &self.island_level)
            .field("weekend_days", &self.weekend_days)
            .field("weekend_ink", &self.weekend_ink)
            .field("weekend_fill", &self.weekend_fill)
            .finish_non_exhaustive()
    }
}

impl CalendarMonthStyle<'_> {
    fn inset(self) -> f32 {
        if self.island_level.is_some() {
            6.0
        } else {
            0.0
        }
    }
}

impl Default for CalendarMonthStyle<'_> {
    fn default() -> Self {
        Self {
            max_width: 304.0,
            island_level: None,
            weekend_days: [false, false, false, false, false, true, true],
            weekend_ink: None,
            weekend_fill: None,
            day: None,
        }
    }
}

/// Draws a month grid for single-day or range selection. The host owns navigation.
pub fn calendar_month(
    ui: &mut Ui,
    id: egui::Id,
    month: CalendarDate,
    weekdays: [&str; 7],
    selected: CalendarRange,
) -> Option<CalendarDate> {
    calendar_month_styled(
        ui,
        id,
        month,
        weekdays,
        selected,
        CalendarMonthStyle::default(),
    )
}

/// Draws a month grid with optional weekend and per-date treatments.
pub fn calendar_month_styled(
    ui: &mut Ui,
    id: egui::Id,
    month: CalendarDate,
    weekdays: [&str; 7],
    selected: CalendarRange,
    style: CalendarMonthStyle<'_>,
) -> Option<CalendarDate> {
    render_calendar_month(ui, id, month, weekdays, selected, None, style)
}

fn render_calendar_month(
    ui: &mut Ui,
    id: egui::Id,
    month: CalendarDate,
    weekdays: [&str; 7],
    selected: CalendarRange,
    focus_day: Option<u8>,
    style: CalendarMonthStyle<'_>,
) -> Option<CalendarDate> {
    let tokens = UiTokens::resolve(ui.ctx());
    let theme = tokens.theme;
    let height = tokens.density.row_height();
    let max_width = ui.available_width().min(style.max_width).max(1.0);
    let inset = style.inset();
    let (outer, _) = ui.allocate_exact_size(
        egui::vec2(max_width, height * 7.0 + 2.0 * inset),
        egui::Sense::hover(),
    );
    if let Some(level) = style.island_level {
        ui.painter()
            .rect_filled(outer, theme.radii().radius_md, theme.nested_surface(level));
    }
    let grid = outer.shrink2(egui::vec2(inset.min((max_width - 1.0) / 2.0), inset));
    let width = grid.width() / 7.0;
    let offset = monday_offset(month.year, month.month);
    let count = month_days(month.year, month.month);
    let date_for = |day| CalendarDate::new(month.year, month.month, day);
    let day_styles: [_; 31] = std::array::from_fn(|index| {
        let day = index as u8 + 1;
        style
            .day
            .filter(|_| day <= count)
            .map_or_else(CalendarDayStyle::default, |style| style(date_for(day)))
    });
    let treatment = |day: u8| day_styles[usize::from(day - 1)];
    let day_id = |day| id.with((month.year, month.month, day));
    let focus_day = focus_day.and_then(|day| {
        if (1..=count).contains(&day) && !treatment(day).disabled {
            Some(day)
        } else {
            (1..=count).find(|&day| !treatment(day).disabled)
        }
    });
    let focused = ui.memory(|memory| (1..=count).find(|day| memory.has_focus(day_id(*day))));
    let arrow_target = focused.and_then(|day| {
        let keys = crate::consume_plain_keys(
            ui,
            [
                egui::Key::ArrowLeft,
                egui::Key::ArrowRight,
                egui::Key::ArrowUp,
                egui::Key::ArrowDown,
            ],
        );
        let delta = keys
            .into_iter()
            .zip([-1, 1, -7, 7])
            .find_map(|(pressed, delta)| pressed.then_some(delta))?;
        ui.memory_mut(|memory| memory.move_focus(egui::FocusDirection::None));
        let mut target = day.checked_add_signed(delta)?;
        while (1..=count).contains(&target) {
            if !treatment(target).disabled {
                return Some(target);
            }
            target = target.checked_add_signed(delta)?;
        }
        None
    });
    let painter = ui.painter_at(grid);
    let font = egui::TextStyle::Body.resolve(ui.style());
    let day_font = egui::FontId::new(font.size.min(width * 0.78).max(1.0), font.family.clone());
    let cell = |row: u8, column: u8| {
        egui::Rect::from_min_size(
            grid.min + egui::vec2(width * f32::from(column), height * f32::from(row)),
            egui::vec2(width, height),
        )
    };
    if let Some(fill) = style.weekend_fill {
        let mut start = None;
        for (column, weekend) in (0u8..=7).zip(style.weekend_days.into_iter().chain([false])) {
            if weekend {
                start.get_or_insert(column);
            } else if let Some(first) = start.take() {
                let weekend = cell(0, first).union(cell(6, column - 1));
                painter.rect_filled(weekend, theme.radii().radius_md, fill);
            }
        }
    }
    let weekend_ink = |column: u8| {
        style
            .weekend_ink
            .filter(|_| style.weekend_days[usize::from(column)])
    };
    for (column, label) in (0u8..7).zip(weekdays) {
        let rect = cell(0, column);
        let ink = weekend_ink(column).unwrap_or(theme.text_muted);
        let mut job =
            egui::text::LayoutJob::simple_singleline(label.to_owned(), day_font.clone(), ink);
        job.wrap.max_width = (rect.width() - 2.0).max(1.0);
        job.wrap.max_rows = 1;
        let galley = painter.layout_job(job);
        painter
            .with_clip_rect(rect)
            .galley(rect.center() - galley.size() * 0.5, galley, ink);
    }
    let mut clicked = None;
    let tint = theme.bg_surface().lerp_to_gamma(theme.primary, 0.2);
    for row in 0..6u8 {
        let days = (0..7u8).filter_map(|column| {
            let day = (row * 7 + column + 1)
                .checked_sub(offset)
                .filter(|day| (1..=count).contains(day))?;
            Some((column, date_for(day)))
        });
        if let (Some(start), Some(end)) = (selected.start, selected.end)
            && start < end
        {
            let mut covered = days
                .clone()
                .filter(|(_, date)| (start..=end).contains(date));
            if let Some((first, first_date)) = covered.next() {
                let (last, last_date) = covered.next_back().unwrap_or((first, first_date));
                let mut band = cell(row + 1, first)
                    .union(cell(row + 1, last))
                    .shrink2(egui::vec2(0.0, 3.0));
                if first_date == start {
                    band.min.x += width / 2.0;
                }
                if last_date == end {
                    band.max.x -= width / 2.0;
                }
                painter.rect_filled(band, 0, tint);
            }
        }
        for (column, date) in days {
            let rect = cell(row + 1, column);
            let endpoint = selected.start == Some(date) || selected.end == Some(date);
            let custom = treatment(date.day);
            let name = match custom.marker {
                Some(marker) => format!("{date}, {}", marker.label),
                None => date.to_string(),
            };
            let enabled = ui.is_enabled() && !custom.disabled;
            let sense = if custom.disabled {
                egui::Sense::hover()
            } else {
                egui::Sense::click()
            };
            let mut button = ui.interact(rect, day_id(date.day), sense);
            if enabled {
                button = button.on_hover_cursor(egui::CursorIcon::PointingHand);
            }
            if let Some(marker) = custom.marker {
                button = button.on_hover_text(marker.label);
            }
            if !custom.disabled && focus_day.or(arrow_target) == Some(date.day) {
                button.request_focus();
                if arrow_target.is_some() {
                    button.scroll_to_me(None);
                }
            }
            button.widget_info(|| {
                egui::WidgetInfo::selected(egui::Role::RadioButton, enabled, endpoint, &name)
            });
            let ink = if endpoint {
                theme.on_primary
            } else if !enabled {
                theme.text_muted
            } else {
                custom
                    .ink
                    .or_else(|| weekend_ink(column))
                    .unwrap_or(theme.text)
            };
            let marked_fill = if endpoint {
                Some(theme.primary)
            } else {
                custom.fill
            };
            let base = marked_fill.unwrap_or_else(|| {
                if selected
                    .start
                    .zip(selected.end)
                    .is_some_and(|(start, end)| start < date && date < end)
                {
                    tint
                } else if style.weekend_days[usize::from(column)] {
                    style.weekend_fill.unwrap_or_else(|| theme.bg_surface())
                } else {
                    style
                        .island_level
                        .map_or_else(|| theme.bg_surface(), |level| theme.nested_surface(level))
                }
            });
            let (face, edge) = if enabled {
                crate::interaction_face(ui, &button, base, ink)
            } else {
                (base, egui::Stroke::NONE)
            };
            let fill = if face == base {
                marked_fill.unwrap_or(egui::Color32::TRANSPARENT)
            } else {
                face
            };
            painter.rect(
                rect.shrink2(egui::vec2(0.0, 3.0)),
                theme.radii().radius_pill,
                fill,
                edge,
                egui::StrokeKind::Inside,
            );
            painter.with_clip_rect(rect).text(
                rect.center() - egui::vec2(0.0, if custom.marker.is_some() { 3.0 } else { 0.0 }),
                egui::Align2::CENTER_CENTER,
                date.day.to_string(),
                day_font.clone(),
                ink,
            );
            if let Some(marker) = custom.marker {
                painter.circle_filled(
                    egui::pos2(rect.center().x, rect.bottom() - 5.0),
                    (rect.width() * 0.20).min(2.0),
                    if endpoint {
                        theme.on_primary
                    } else {
                        marker.color
                    },
                );
            }
            if crate::visible_focus(ui, &button) {
                theme.focus(ui, &button);
            }
            if button.clicked() {
                button.request_focus();
                clicked = Some(date);
            }
        }
    }
    clicked
}

/// Remembers the shown month and picker page when they changed this frame.
fn keep_page(
    ui: &Ui,
    (month_id, page_id): (egui::Id, egui::Id),
    before: (i32, u8, u8),
    (year, month, page): (i32, u8, u8),
) {
    if before != (year, month, page) {
        ui.data_mut(|data| {
            data.insert_temp(month_id, (year, month));
            data.insert_temp(page_id, page);
        });
    }
}

fn adjacent_month(year: i32, month: u8, delta: i32) -> (i32, u8) {
    let index = ((year - 1) * 12 + i32::from(month) - 1)
        .saturating_add(delta)
        .clamp(0, 9999 * 12 - 1);
    (index / 12 + 1, u8::try_from(index % 12 + 1).unwrap_or(1))
}

fn month_days(year: i32, month: u8) -> u8 {
    match month {
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

fn monday_offset(year: i32, month: u8) -> u8 {
    let preceding = year - 1;
    let days_in_preceding_years =
        preceding * 365 + preceding / 4 - preceding / 100 + preceding / 400;
    let days_in_year: i32 = (1..month)
        .map(|month| i32::from(month_days(year, month)))
        .sum();
    ((days_in_preceding_years + days_in_year) % 7) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calendar_arrow_at_end_of_column_does_not_jump_to_a_different_weekday() {
        let ctx = egui::Context::default();
        let month = CalendarDate::new(2026, 2, 1);
        let id = egui::Id::unique("calendar-week-edge");
        let render = |events, focus_day| {
            ctx.run_ui(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ui| {
                    render_calendar_month(
                        ui,
                        id,
                        month,
                        ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"],
                        CalendarRange::default(),
                        focus_day,
                        CalendarMonthStyle::default(),
                    );
                },
            )
            .drop_without_applying_deltas();
        };
        render(Vec::new(), Some(25));
        render(
            vec![egui::Event::Key {
                key: egui::Key::ArrowDown,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
            None,
        );
        assert!(ctx.memory(|memory| memory.has_focus(id.with((2026_i32, 2_u8, 25_u8)))));
    }

    #[test]
    fn clock_wheel_steps_without_scrolling_its_form() {
        let ctx = egui::Context::default();
        let mut time = [9, 30, 0];
        let mut frame = |events| {
            let mut wheel_bounds = egui::Rect::NOTHING;
            let mut offset = 0.0;
            ctx.run_ui(
                egui::RawInput {
                    events,
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(390.0, 360.0),
                    )),
                    ..Default::default()
                },
                |ui| {
                    let form = egui::ScrollArea::vertical()
                        .max_height(160.0)
                        .show(ui, |ui| {
                            wheel_bounds = clock_wheels(
                                ui,
                                UiTokens::resolve(ui.ctx()),
                                &mut time,
                                ["Hours", "Minutes", "Seconds"],
                            )
                            .rect;
                            ui.add_space(450.0);
                        });
                    offset = form.state.clamped_offset().y;
                },
            )
            .drop_without_applying_deltas();
            (wheel_bounds, offset, time)
        };
        let (bounds, _, _) = frame(vec![]);
        let over_hour = bounds.min + egui::vec2(20.0, 20.0);
        let scroll = || egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, -48.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
            modifiers: egui::Modifiers::NONE,
        };
        frame(vec![egui::Event::PointerMoved(over_hour)]);
        let (_, offset, time) = frame(vec![scroll()]);
        assert_eq!(time, [10, 30, 0]);
        assert_eq!(offset, 0.0);
        frame(vec![egui::Event::PointerMoved(egui::pos2(
            bounds.left() + 20.0,
            140.0,
        ))]);
        let (_, offset, time) = frame(vec![scroll()]);
        assert_eq!(time, [10, 30, 0]);
        assert!(offset > 0.0);
    }

    #[test]
    fn keyboard_clock_in_a_short_viewport_focuses_hour_and_escape_discards_the_draft() {
        let ctx = egui::Context::default();
        let mut time = TimeOfDay::new(9, 30, 0);
        let mut frame = |events| {
            let mut launcher = egui::Id::NULL;
            ctx.run_ui(
                egui::RawInput {
                    events,
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(220.0, 126.0),
                    )),
                    ..Default::default()
                },
                |ui| {
                    launcher = time
                        .show_picker(
                            ui,
                            UiTokens::resolve(ui.ctx()),
                            ClockPickerConfig {
                                units: ["Hours", "Minutes", "Seconds"],
                                period: None,
                                edit: "Edit time",
                                confirm: "Apply time",
                            },
                        )
                        .0
                        .id;
                },
            )
            .drop_without_applying_deltas();
            (launcher, time)
        };
        let key = |key| egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        let (launcher, original) = frame(vec![]);
        ctx.memory_mut(|memory| memory.request_focus(launcher));
        frame(vec![key(egui::Key::Enter)]);
        frame(vec![]);
        assert!(
            ctx.memory(|memory| memory.focused())
                .is_some_and(|id| id != launcher)
        );
        assert_eq!(frame(vec![key(egui::Key::ArrowDown)]).1, original);
        assert_eq!(
            ctx.data(|data| data.get_temp::<TimeOfDay>(launcher.with("clock").with("draft"))),
            Some(TimeOfDay::new(10, 30, 0))
        );
        assert_eq!(frame(vec![key(egui::Key::Escape)]).1, original);
        assert!(ctx.memory(|memory| memory.has_focus(launcher)));
    }

    #[test]
    fn a_calendar_day_tints_its_custom_fill_without_adding_a_pointer_outline() {
        let ctx = egui::Context::default();
        UiTokens::install(&ctx, crate::ThemeMode::Dark, crate::Density::Compact);
        let base = UiTokens::resolve(&ctx).theme.bg_elevated();
        let style_day = |date: CalendarDate| CalendarDayStyle {
            fill: (date.day == 5).then_some(base),
            ..Default::default()
        };
        let frame = |events| {
            ctx.run_ui(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ui| {
                    calendar_month_styled(
                        ui,
                        egui::Id::unique("day-hover"),
                        CalendarDate::new(2026, 11, 1),
                        ["M", "T", "W", "T", "F", "S", "S"],
                        CalendarRange::default(),
                        CalendarMonthStyle {
                            day: Some(&style_day),
                            ..Default::default()
                        },
                    );
                },
            )
        };
        let idle = frame(Vec::new());
        let point = orange_testkit::ui::text_center(&idle.shapes, "5").unwrap();
        idle.drop_without_applying_deltas();
        let hovered = frame(vec![egui::Event::PointerMoved(point)]);
        assert!(hovered.shapes.iter().any(|shape| {
            matches!(&shape.shape, egui::Shape::Rect(rect) if rect.rect.contains(point)
                && rect.rect.height() < 24.0 && rect.fill != base
                && rect.fill.is_opaque() && rect.stroke.is_empty())
        }));
        assert_eq!(
            hovered.platform_output.cursor_icon,
            egui::CursorIcon::PointingHand
        );
        hovered.drop_without_applying_deltas();
    }

    #[test]
    fn calendar_switches_pages_without_resizing_and_commits_only_a_day() {
        use orange_testkit::ui::{click, text_center};
        let ctx = egui::Context::default();
        let mut date = CalendarDate::new(2023, 12, 31);
        let mut frame = |events| {
            let mut launcher = None;
            let mut popup_id = None;
            let output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(800.0, 600.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| {
                    popup_id = Some(ui.next_auto_id().with("calendar-popup"));
                    let response = date.picker_with_months(
                        ui,
                        ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"],
                        Some([
                            "January",
                            "February",
                            "March",
                            "April",
                            "May",
                            "June",
                            "July",
                            "August",
                            "September",
                            "October",
                            "November",
                            "December",
                        ]),
                        "Previous",
                        "Next",
                    );
                    launcher = Some(response.id);
                    let (_, behind) =
                        ui.allocate_exact_size(egui::vec2(440.0, 400.0), egui::Sense::click());
                    assert!(
                        !behind.clicked(),
                        "the calendar must own clicks over the form"
                    );
                },
            );
            let shapes = output.shapes.clone();
            output.drop_without_applying_deltas();
            (
                shapes,
                date,
                ctx.memory(|memory| memory.has_focus(launcher.unwrap())),
                ctx.read_response(popup_id.unwrap())
                    .map(|response| response.rect),
            )
        };
        let press = |key| {
            [true, false]
                .into_iter()
                .map(|pressed| egui::Event::Key {
                    key,
                    physical_key: None,
                    pressed,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                })
                .collect()
        };
        type CalendarFrame = (
            Vec<egui::epaint::ClippedShape>,
            CalendarDate,
            bool,
            Option<egui::Rect>,
        );
        let click_label =
            |label: &str, frame: &mut dyn FnMut(Vec<egui::Event>) -> CalendarFrame| {
                let (shapes, _, _, _) = frame(Vec::new());
                let at = text_center(&shapes, label).expect(label);
                click(at, egui::PointerButton::Primary, |events| {
                    frame(events);
                });
            };
        click_label("2023-12-31", &mut frame);
        let (days, initial, _, bounds) = frame(Vec::new());
        let bounds = bounds.expect("popup bounds");
        assert!(text_center(&days, "December").unwrap().x < text_center(&days, "2023").unwrap().x);
        click_label(">", &mut frame);
        let days = frame(Vec::new()).0;
        assert!(text_center(&days, "January").is_some() && text_center(&days, "2024").is_some());
        click_label("<", &mut frame);
        click_label("December", &mut frame);
        let (month_shapes, uncommitted, _, months) = frame(Vec::new());
        assert_eq!(initial, uncommitted);
        assert!(
            (bounds.size() - months.unwrap().size()).length() < 0.1,
            "days {bounds:?}, months {months:?}"
        );
        let theme = UiTokens::resolve(&ctx).theme;
        assert!(month_shapes.iter().any(|shape| {
            matches!(&shape.shape, egui::Shape::Text(text) if text.galley.text() == "December"
                && text.galley.job.sections.iter().any(|section| section.format.color == theme.on_primary))
        }));
        click_label("2023", &mut frame);
        let (_, uncommitted, _, years) = frame(Vec::new());
        assert_eq!(initial, uncommitted);
        assert!((bounds.size() - years.unwrap().size()).length() < 0.1);
        click_label("2024", &mut frame);
        click_label("February", &mut frame);
        click_label("29", &mut frame);
        let (_, selected, focused, _) = frame(Vec::new());
        assert_eq!(selected.parts(), (2024, 2, 29));
        assert!(focused);
        frame(press(egui::Key::Enter));
        assert!(text_center(&frame(Vec::new()).0, "February").is_some());
        frame(press(egui::Key::Escape));
        let (closed, _, focused, _) = frame(Vec::new());
        assert!(focused);
        assert!(text_center(&closed, "February").is_none());
        frame(press(egui::Key::Enter));
        assert!(text_center(&frame(Vec::new()).0, "February").is_some());
        frame(press(egui::Key::ArrowLeft));
        assert_eq!(frame(Vec::new()).1.parts(), (2024, 2, 29));
        frame(press(egui::Key::Enter));
        let (_, selected, focused, _) = frame(Vec::new());
        assert_eq!(selected.parts(), (2024, 2, 28));
        assert!(focused);
    }

    #[test]
    fn calendar_handles_leap_centuries_and_monday_based_grid() {
        assert_eq!(adjacent_month(2026, 12, 1), (2027, 1));
        assert_eq!(adjacent_month(2027, 1, -1), (2026, 12));
        assert_eq!(adjacent_month(1, 1, -1), (1, 1));
        assert_eq!(adjacent_month(9999, 12, 1), (9999, 12));
        assert_eq!(CalendarDate::new(2000, 2, 30).parts(), (2000, 2, 29));
        assert_eq!(CalendarDate::new(2100, 2, 30).parts(), (2100, 2, 28));
        assert_eq!(monday_offset(2026, 11), 6);
        assert_eq!(monday_offset(2026, 12), 1);
    }

    #[test]
    fn styled_months_share_a_range_and_skip_disabled_dates() {
        use orange_testkit::ui::click;
        let ctx = egui::Context::default();
        let january = CalendarDate::new(2026, 1, 1);
        let february = january.shift_month(1);
        let calendars = [egui::Id::unique("first"), egui::Id::unique("second")];
        let marker_color = egui::Color32::from_rgb(57, 166, 136);
        let decorate = |date: CalendarDate| CalendarDayStyle {
            marker: (date.parts().2 == 2).then_some(CalendarDayMarker {
                color: marker_color,
                label: "Recording",
            }),
            disabled: date.parts().2 == 3,
            ..Default::default()
        };
        let mut range = CalendarRange::default();
        let mut frame = |events| {
            let output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(800.0, 600.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| {
                    let previous = range;
                    for (id, month) in calendars.into_iter().zip([january, february]) {
                        if let Some(date) = calendar_month_styled(
                            ui,
                            id,
                            month,
                            ["M", "T", "W", "T", "F", "S", "S"],
                            previous,
                            CalendarMonthStyle {
                                max_width: 224.0,
                                island_level: Some(1),
                                day: Some(&decorate),
                                ..Default::default()
                            },
                        ) {
                            range.select(date);
                        }
                    }
                },
            );
            let has_marker = output.shapes.iter().any(|shape| {
                matches!(&shape.shape, egui::Shape::Circle(circle) if circle.fill == marker_color)
            });
            output.drop_without_applying_deltas();
            (range, has_marker)
        };
        assert!(frame(Vec::new()).1);
        let center = |id: egui::Id, month: u8, day: u8| {
            ctx.read_response(id.with((2026_i32, month, day)))
                .unwrap()
                .rect
                .center()
        };
        let choose = |at, frame: &mut dyn FnMut(Vec<egui::Event>) -> (CalendarRange, bool)| {
            click(at, egui::PointerButton::Primary, |events| {
                frame(events);
            });
            frame(Vec::new()).0
        };
        assert_eq!(
            choose(center(calendars[0], 1, 3), &mut frame),
            CalendarRange::default()
        );
        assert_eq!(
            choose(center(calendars[1], 2, 2), &mut frame).start,
            Some(CalendarDate::new(2026, 2, 2))
        );
        frame(vec![egui::Event::Key {
            key: egui::Key::ArrowRight,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }]);
        assert!(ctx.memory(|memory| memory.has_focus(calendars[1].with((2026_i32, 2_u8, 4_u8)))));
        assert_eq!(
            choose(center(calendars[0], 1, 29), &mut frame),
            CalendarRange {
                start: Some(CalendarDate::new(2026, 1, 29)),
                end: Some(CalendarDate::new(2026, 2, 2)),
            }
        );
    }
}

/// Selects hours or five-minute positions on a clock face.
/// Use the wheels or a numeric field alongside it for single-minute precision.
/// A normalized 24-hour clock value.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct TimeOfDay([u8; 3]);

impl TimeOfDay {
    pub const fn new(hour: u8, minute: u8, second: u8) -> Self {
        Self([hour % 24, minute % 60, second % 60])
    }

    pub const fn parts(self) -> [u8; 3] {
        self.0
    }

    pub fn format(self, period: Option<DayPeriodLabels<'_>>) -> String {
        let [hour, minute, second] = self.0;
        if let Some(period) = period {
            let display_hour = (hour + 11) % 12 + 1;
            let marker = if hour < 12 { period.am } else { period.pm };
            format!("{display_hour:02}:{minute:02}:{second:02} {marker}")
        } else {
            format!("{hour:02}:{minute:02}:{second:02}")
        }
    }

    /// Edits a draft with the clock wheels and commits it when the confirmation
    /// button is activated. Escape or clicking outside discards the draft.
    pub fn show_picker(
        &mut self,
        ui: &mut Ui,
        tokens: UiTokens,
        config: ClockPickerConfig<'_>,
    ) -> (Response, Option<ClockPickerEvent>) {
        let caption = self.format(config.period);
        let mut response = ui
            .add(Button::new(egui::RichText::new(&caption).monospace()).truncate())
            .accessible_name(config.edit)
            .on_hover_text(&caption);
        let popup_id = response.id.with("clock");
        let draft_id = popup_id.with("draft");
        let focus_id = popup_id.with("enter");
        if !crate::overlay::is_open(ui.ctx(), popup_id) && response.clicked() {
            let keyboard = !response.clicked_by(egui::PointerButton::Primary);
            ui.data_mut(|data| {
                data.insert_temp(draft_id, *self);
                data.insert_temp(focus_id, keyboard);
            });
        }
        let preferred: f32 = if config.period.is_some() {
            248.0
        } else {
            196.0
        };
        let width = preferred.min((ui.ctx().content_rect().width() - 16.0).max(1.0));
        let mut event = None;
        crate::overlay::show(ui, &response, popup_id, Some(width), |ui| {
            ui.set_width(width);
            let max_height = picker_content_height(ui);
            let mut contents = |ui: &mut Ui| {
                let mut draft = ui.data(|data| data.get_temp(draft_id)).unwrap_or(*self);
                let enter = !ui.is_sizing_pass()
                    && ui.data_mut(|data| data.remove_temp::<bool>(focus_id).unwrap_or(false));
                if clock_wheels_impl(ui, tokens, &mut draft.0, config.units, config.period, enter)
                    .changed()
                {
                    ui.data_mut(|data| data.insert_temp(draft_id, draft));
                }
                if crate::button(
                    ui,
                    crate::Surface::Dialog,
                    crate::Action::Primary,
                    true,
                    Button::new(config.confirm)
                        .truncate()
                        .min_size(egui::vec2(ui.available_width(), 0.0)),
                )
                .clicked()
                {
                    event = Some(ClockPickerEvent::Confirmed(draft));
                    response.request_focus();
                    crate::overlay::close(ui, crate::overlay::MenuCloseBehavior::CloseSelf);
                }
            };
            if tokens.density.row_height() * 5.0 > max_height {
                crate::scroll_view::ScrollView::default().show_with_middle_pan(
                    ui,
                    tokens,
                    egui::ScrollArea::vertical().max_height(max_height),
                    false,
                    contents,
                );
            } else {
                contents(ui);
            }
        });
        if let Some(ClockPickerEvent::Confirmed(value)) = event
            && *self != value
        {
            *self = value;
            response.mark_changed();
        }
        (response, event)
    }
}

fn picker_content_height(ui: &Ui) -> f32 {
    (ui.ctx().content_rect().height() - 24.0).max(1.0)
}

#[derive(Clone, Copy, Debug)]
pub struct ClockPickerConfig<'a> {
    pub units: [&'a str; 3],
    pub period: Option<DayPeriodLabels<'a>>,
    pub edit: &'a str,
    pub confirm: &'a str,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ClockPickerEvent {
    Confirmed(TimeOfDay),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum IntervalUnit {
    Seconds,
    Minutes,
    Hours,
}

impl IntervalUnit {
    pub const fn seconds(self) -> u64 {
        match self {
            Self::Seconds => 1,
            Self::Minutes => 60,
            Self::Hours => 3600,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RepeatInterval {
    pub count: std::num::NonZeroU16,
    pub unit: IntervalUnit,
}

impl RepeatInterval {
    pub fn duration(self) -> std::time::Duration {
        std::time::Duration::from_secs(u64::from(self.count.get()) * self.unit.seconds())
    }
}

#[cfg(test)]
#[test]
fn clock_and_interval_keep_distinct_units_and_values() {
    let period = Some(DayPeriodLabels {
        unit: "Period",
        am: "AM",
        pm: "PM",
    });
    assert_eq!(TimeOfDay::new(0, 2, 3).format(period), "12:02:03 AM");
    assert_eq!(TimeOfDay::new(12, 2, 3).format(period), "12:02:03 PM");
    assert_eq!(TimeOfDay::new(23, 2, 3).format(None), "23:02:03");
    let interval = RepeatInterval {
        count: std::num::NonZeroU16::new(2).unwrap(),
        unit: IntervalUnit::Hours,
    };
    assert_eq!(interval.duration().as_secs(), 7200);
}

#[cfg(test)]
#[test]
fn narrow_clock_faces_and_wheels_stay_inside_their_columns() {
    use egui::{Pos2, RawInput, Rect, vec2};
    for width in [58.0, 340.0] {
        let ctx = egui::Context::default();
        let mut face_slot = Rect::NOTHING;
        let mut time = [17, 23, 58];
        let output = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, 480.0))),
                ..Default::default()
            },
            |ui| {
                let bounds = ui.available_rect_before_wrap();
                let tokens = UiTokens::resolve(ui.ctx());
                face_slot = clock_face(ui, tokens, &mut time, false).rect;
                let wheels = clock_wheels_with_period(
                    ui,
                    tokens,
                    &mut time,
                    ["Hour", "Minute", "Second"],
                    Some(DayPeriodLabels {
                        unit: "Period",
                        am: "AM",
                        pm: "PM",
                    }),
                );
                assert!(bounds.contains_rect(face_slot));
                assert!(bounds.expand(0.5).contains_rect(wheels.rect), "{wheels:?}");
            },
        );
        assert!(output.shapes.iter().any(|shape| {
            matches!(&shape.shape, egui::Shape::Circle(circle)
                if circle.center.distance(face_slot.center()) < 0.1
                    && circle.radius == face_slot.height() * 0.5)
        }));
        output.drop_without_applying_deltas();
        assert_eq!(time, [17, 23, 58]);
    }
}

pub fn clock_face(ui: &mut Ui, tokens: UiTokens, time: &mut [u8; 3], minutes: bool) -> Response {
    let available = ui.available_size_before_wrap().x.max(0.0);
    let diameter = available.min(184.0);
    let (slot, mut response) =
        ui.allocate_exact_size(egui::vec2(available, diameter), egui::Sense::hover());
    let rect = egui::Rect::from_center_size(slot.center(), egui::Vec2::splat(diameter));
    if !rect.is_positive() {
        return response;
    }
    let painter = ui.painter_at(rect);
    let theme = tokens.theme;
    painter.circle_filled(rect.center(), diameter * 0.5, theme.bg_elevated());
    let step = if minutes { 5 } else { 1 };
    let value = if minutes { &mut time[1] } else { &mut time[0] };
    let cycle = if minutes { 60 } else { 12 };
    let selected = (*value % cycle) / step;
    let position = |index: u8| {
        let angle = f32::from(index) * std::f32::consts::TAU / 12.0 - std::f32::consts::FRAC_PI_2;
        rect.center() + egui::Vec2::angled(angle) * diameter * 0.37
    };
    painter.line_segment(
        [rect.center(), position(selected)],
        egui::Stroke::new(2.0, theme.primary),
    );
    let size = egui::Vec2::splat((diameter * 0.17).min(30.0));
    for index in 0..12 {
        let number = index * step;
        let label = if minutes {
            format!("{number:02}")
        } else if index == 0 {
            "12".into()
        } else {
            number.to_string()
        };
        let active = index == selected;
        let bounds = egui::Rect::from_center_size(position(index), size);
        let hit = ui.interact(bounds, response.id.with(index), egui::Sense::click());
        hit.widget_info(|| {
            egui::WidgetInfo::selected(egui::Role::RadioButton, hit.enabled(), active, &label)
        });
        let ink = if active { theme.on_primary } else { theme.text };
        let base = if active {
            theme.primary
        } else {
            theme.bg_elevated()
        };
        let (fill, border) = crate::interaction_face(ui, &hit, base, ink);
        let border = if crate::visible_focus(ui, &hit) {
            theme.focus_ring
        } else {
            border
        };
        painter.rect(
            bounds,
            theme.radii().radius_pill,
            fill,
            border,
            egui::StrokeKind::Inside,
        );
        painter.with_clip_rect(bounds).text(
            bounds.center(),
            egui::Align2::CENTER_CENTER,
            label,
            egui::FontId::proportional(size.x * 0.65),
            ink,
        );
        if hit.clicked() {
            let result = if minutes {
                number
            } else {
                (*value / 12).min(1) * 12 + number
            };
            if result != *value {
                *value = result;
                response.mark_changed();
            }
        }
    }
    response
}

/// Three cyclic time columns. Drag a column vertically, scroll over it, or
/// use its arrow keys. Each unit wraps independently.
pub fn clock_wheels(
    ui: &mut Ui,
    tokens: UiTokens,
    time: &mut [u8; 3],
    units: [&str; 3],
) -> Response {
    clock_wheels_with_period(ui, tokens, time, units, None)
}

#[derive(Clone, Copy, Debug)]
pub struct DayPeriodLabels<'a> {
    pub unit: &'a str,
    pub am: &'a str,
    pub pm: &'a str,
}

/// Adds an optional 12-hour period column while keeping the stored time in 24-hour form.
pub fn clock_wheels_with_period(
    ui: &mut Ui,
    tokens: UiTokens,
    time: &mut [u8; 3],
    units: [&str; 3],
    period: Option<DayPeriodLabels<'_>>,
) -> Response {
    clock_wheels_impl(ui, tokens, time, units, period, false)
}

fn clock_wheels_impl(
    ui: &mut Ui,
    tokens: UiTokens,
    time: &mut [u8; 3],
    units: [&str; 3],
    period: Option<DayPeriodLabels<'_>>,
    focus_first: bool,
) -> Response {
    let original = *time;
    let [hour, minute, second] = *time;
    let hour = hour % 24;
    let mut values = [
        if period.is_some() { hour % 12 } else { hour },
        minute,
        second,
        hour / 12,
    ];
    let labels = [
        units[0],
        units[1],
        units[2],
        period.map_or("", |period| period.unit),
    ];
    let count = if period.is_some() { 4.0 } else { 3.0 };
    let available = ui.available_size_before_wrap().x.max(0.0);
    let gap = ui.spacing().item_spacing.x.min(available / (count * 4.0));
    let column_width = ((available - (count - 1.0) * gap) / count).clamp(0.0, 86.0);
    let mut response = ui
        .horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for (index, (value, unit)) in values.iter_mut().zip(labels).enumerate() {
                if index == 3 && period.is_none() {
                    break;
                }
                let cycle = match index {
                    0 if period.is_some() => 12,
                    0 => 24,
                    3 => 2,
                    _ => 60,
                };
                *value %= cycle;
                ui.push_id(index, |ui| {
                    ui.vertical(|ui| {
                        let theme = tokens.theme;
                        let row = tokens.density.row_height();
                        let width = column_width;
                        let (rect, wheel) = ui.allocate_exact_size(
                            egui::vec2(width, row * 2.65),
                            egui::Sense::click_and_drag(),
                        );
                        if wheel.clicked() || wheel.drag_started() || (focus_first && index == 0) {
                            wheel.request_focus();
                        }
                        let drag_id = wheel.id.with("clock-drag");
                        let drag = if wheel.dragged() {
                            let motion = wheel.drag_delta().y;
                            ui.ctx().data_mut(|data| {
                                let prior = if wheel.drag_started() {
                                    0.0
                                } else {
                                    data.get_temp(drag_id).unwrap_or(0.0)
                                };
                                let (steps, remaining) = clock_drag(prior, motion, row * 0.85);
                                data.insert_temp(drag_id, remaining);
                                steps
                            })
                        } else {
                            if wheel.drag_stopped() {
                                ui.ctx().data_mut(|data| data.remove::<f32>(drag_id));
                            }
                            0
                        };
                        let painter = ui.painter_at(rect);
                        painter.rect(
                            rect,
                            theme.radii().radius_md,
                            theme.bg_input(),
                            theme.control_outline(),
                            egui::StrokeKind::Inside,
                        );
                        let hover = wheel.hovered();
                        if wheel.dragged() || hover {
                            ui.ctx().set_cursor_icon(if wheel.dragged() {
                                egui::CursorIcon::Grabbing
                            } else {
                                egui::CursorIcon::Grab
                            });
                        }
                        let scroll = if hover { crate::take_wheel(ui) } else { 0.0 };
                        let [up, down] = if wheel.has_focus() {
                            crate::consume_plain_keys(
                                ui,
                                [egui::Key::ArrowUp, egui::Key::ArrowDown],
                            )
                        } else {
                            [false; 2]
                        };
                        let click = wheel
                            .interact_pointer_pos()
                            .filter(|_| wheel.clicked())
                            .map_or(0, |p| {
                                if p.y < rect.center().y - row * 0.42 {
                                    -1
                                } else if p.y > rect.center().y + row * 0.42 {
                                    1
                                } else {
                                    0
                                }
                            });
                        let delta = drag + click + i16::from(down || scroll < 0.0)
                            - i16::from(up || scroll > 0.0);
                        if delta != 0 {
                            *value = wrap_time(*value, delta, cycle);
                        }
                        let selection = egui::Rect::from_center_size(
                            rect.center(),
                            egui::vec2((width - 8.0).max(0.0), row * 0.84),
                        );
                        painter.rect_filled(
                            selection,
                            theme.radii().radius_sm,
                            theme
                                .bg_elevated()
                                .lerp_to_gamma(theme.accent_primary(), 0.2),
                        );
                        for offset in [-1i16, 0, 1] {
                            let label = {
                                let value = wrap_time(*value, offset, cycle);
                                match period {
                                    Some(period) if index == 3 => {
                                        if value == 0 { period.am } else { period.pm }.to_owned()
                                    }
                                    Some(_) if index == 0 && value == 0 => "12".to_owned(),
                                    _ => format!("{value:02}"),
                                }
                            };
                            let font_size = if offset == 0 { row * 0.57 } else { row * 0.42 };
                            let ink = if offset == 0 {
                                theme.text_primary()
                            } else {
                                theme.text_muted
                            };
                            let mut galley = painter.layout_no_wrap(
                                label,
                                egui::FontId::monospace(font_size),
                                ink,
                            );
                            if galley.size().x > width && width > 0.0 {
                                let size = font_size * width / galley.size().x;
                                galley = painter.layout_no_wrap(
                                    galley.text().to_owned(),
                                    egui::FontId::monospace(size),
                                    ink,
                                );
                            }
                            let center =
                                rect.center() + egui::vec2(0.0, f32::from(offset) * row * 0.85);
                            painter.galley(center - galley.size() * 0.5, galley, ink);
                        }
                        wheel.widget_info(|| {
                            egui::WidgetInfo::slider(wheel.enabled(), f64::from(*value), unit)
                        });
                        if wheel.has_focus() {
                            painter.rect_stroke(
                                rect.shrink(1.0),
                                6,
                                theme.focus_ring,
                                egui::StrokeKind::Inside,
                            );
                        }
                        let (caption, _) =
                            ui.allocate_exact_size(egui::vec2(width, row), egui::Sense::hover());
                        let mut job = egui::text::LayoutJob::simple_singleline(
                            unit.to_owned(),
                            egui::TextStyle::Body.resolve(ui.style()),
                            theme.text_muted,
                        );
                        job.wrap.max_width = width;
                        job.wrap.max_rows = 1;
                        let painter = ui.painter_at(caption);
                        let galley = painter.layout_job(job);
                        painter.galley(
                            caption.center() - galley.size() * 0.5,
                            galley,
                            theme.text_muted,
                        );
                    });
                });
            }
        })
        .response;
    *time = if period.is_some() {
        [values[0] + 12 * values[3], values[1], values[2]]
    } else {
        [values[0], values[1], values[2]]
    };
    if original != *time {
        response.mark_changed();
    }
    response
}

fn clock_drag(prior: f32, delta: f32, pitch: f32) -> (i16, f32) {
    let distance = (prior - delta).clamp(-pitch * 120.0, pitch * 120.0);
    let steps = (distance / pitch).trunc() as i16;
    (steps, distance - f32::from(steps) * pitch)
}

fn wrap_time(value: u8, delta: i16, cycle: u8) -> u8 {
    u8::try_from((i16::from(value) + delta).rem_euclid(i16::from(cycle))).unwrap_or_default()
}

#[cfg(test)]
#[test]
fn time_wheels_wrap_all_endpoints() {
    assert_eq!(wrap_time(0, -1, 24), 23);
    assert_eq!(wrap_time(23, 1, 24), 0);
    assert_eq!(wrap_time(0, -1, 60), 59);
    assert_eq!(wrap_time(59, 1, 60), 0);
}

#[cfg(test)]
#[test]
fn clock_drag_accumulates_motion_and_wraps_in_both_directions() {
    let (steps, remainder) = clock_drag(0.0, -14.0, 20.0);
    assert_eq!((steps, remainder), (0, 14.0));
    let (steps, remainder) = clock_drag(remainder, -10.0, 20.0);
    assert_eq!((steps, remainder), (1, 4.0));
    assert_eq!(wrap_time(59, steps, 60), 0);
    assert_eq!(wrap_time(0, clock_drag(0.0, 24.0, 20.0).0, 24), 23);
}

#[cfg(test)]
#[test]
fn sidebar_rows_share_width_and_keep_icons_in_one_column() {
    let ctx = egui::Context::default();
    ctx.run_ui(Default::default(), |ui| {
        ui.set_width(175.0);
        let mut slots = Vec::new();
        for (label, expanded) in [("Gallery", Some(true)), ("Appearance", None)] {
            let row = sidebar_row(ui, label, expanded.is_none(), expanded, |_, r, _| {
                slots.push(r)
            });
            assert_eq!(row.rect.width(), 175.0);
        }
        assert_eq!(slots.len(), 2);
        assert_eq!(slots[0].left(), slots[1].left());
        assert!(slots[0].bottom() < slots[1].top());
    })
    .drop_without_applying_deltas();
}

/// A narrow scrollbar with the same cross-axis position on hover and drag.
pub fn inset_scrollbar() -> egui::style::ScrollStyle {
    egui::style::ScrollStyle {
        floating: false,
        bar_width: 5.0,
        bar_inner_margin: 2.0,
        bar_outer_margin: 2.0,
        dormant_handle_opacity: 0.42,
        active_handle_opacity: 0.65,
        interact_handle_opacity: 0.9,
        dormant_background_opacity: 0.0,
        active_background_opacity: 0.0,
        interact_background_opacity: 0.0,
        ..egui::style::ScrollStyle::floating()
    }
}

#[test]
fn inset_scrollbar_thumbs_hold_their_cross_axis_on_hover() {
    let ctx = egui::Context::default();
    let frame = |events| {
        let output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(300.0, 220.0),
                )),
                events,
                ..Default::default()
            },
            |ui| {
                ui.spacing_mut().scroll = inset_scrollbar();
                egui::ScrollArea::both()
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
                    .show(ui, |ui| ui.set_min_size(egui::vec2(900.0, 650.0)));
            },
        );
        let mut thumbs = [egui::Rect::NOTHING; 2];
        for shape in &output.shapes {
            if let egui::Shape::Rect(rect) = &shape.shape
                && rect.fill != egui::Color32::TRANSPARENT
            {
                if rect.rect.height() == 5.0 && rect.rect.width() > 10.0 {
                    thumbs[0] = rect.rect;
                }
                if rect.rect.width() == 5.0 && rect.rect.height() > 10.0 {
                    thumbs[1] = rect.rect;
                }
            }
        }
        output.drop_without_applying_deltas();
        thumbs
    };
    let baseline = frame(vec![]);
    assert!(baseline.into_iter().all(|rect| rect.is_positive()));
    for thumb in baseline {
        assert_eq!(
            frame(vec![egui::Event::PointerMoved(thumb.center())]),
            baseline
        );
    }
}

/// Markings for a resize handle. The host chooses the position, ink and hit area.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grip {
    Horizontal,
    Vertical,
    Corner { radius: u8 },
}

impl Grip {
    /// Paints markings within the supplied bounds.
    pub fn paint(self, painter: &egui::Painter, rect: egui::Rect, stroke: egui::Stroke) {
        if !rect.is_positive() {
            return;
        }
        match self {
            Self::Horizontal | Self::Vertical => {
                let size = if self == Self::Horizontal {
                    egui::vec2(rect.width(), stroke.width.min(rect.height()))
                } else {
                    egui::vec2(stroke.width.min(rect.width()), rect.height())
                };
                painter.rect_filled(
                    egui::Rect::from_center_size(rect.center(), size),
                    2,
                    stroke.color,
                );
            }
            Self::Corner { radius } => {
                let radius = f32::from(radius).min(rect.width().min(rect.height()) * 0.5);
                let mut outline = vec![rect.right_top()];
                if radius > 0.0 {
                    let center = rect.right_bottom() - egui::Vec2::splat(radius);
                    outline.extend((0_u8..=6).map(|step| {
                        let angle = f32::from(step) * std::f32::consts::FRAC_PI_2 / 6.0;
                        center + egui::Vec2::angled(angle) * radius
                    }));
                } else {
                    outline.push(rect.right_bottom());
                }
                outline.push(rect.left_bottom());
                painter.add(egui::Shape::convex_polygon(
                    outline,
                    stroke.color,
                    Stroke::NONE,
                ));
            }
        }
    }
}

#[cfg(test)]
#[test]
fn resize_grips_use_one_pill_per_axis_and_a_filled_rounded_corner() {
    let ctx = egui::Context::default();
    let bounds = egui::Rect::from_min_size(egui::pos2(10.0, 10.0), egui::Vec2::splat(16.0));
    let ink = egui::Color32::GREEN;
    let output = ctx.run_ui(egui::RawInput::default(), |ui| {
        for mark in [Grip::Horizontal, Grip::Vertical, Grip::Corner { radius: 4 }] {
            mark.paint(ui.painter(), bounds, Stroke::new(2.0, ink));
        }
    });
    let pills = output
        .shapes
        .iter()
        .filter_map(|shape| match &shape.shape {
            egui::Shape::Rect(rect) if rect.fill == ink => Some(rect.rect.size()),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(pills, [egui::vec2(16.0, 2.0), egui::vec2(2.0, 16.0)]);
    let corner = output
        .shapes
        .iter()
        .find_map(|shape| match &shape.shape {
            egui::Shape::Path(path) if path.fill == ink => Some(path),
            _ => None,
        })
        .unwrap();
    assert!(corner.closed && corner.points.len() > 3);
    assert!(corner.points.iter().all(|&point| bounds.contains(point)));
    assert!(!corner.points.contains(&bounds.right_bottom()));
    output.drop_without_applying_deltas();
}

#[cfg(test)]
#[test]
fn date_ranges_normalize_reversed_picks_across_months() {
    let mut range = CalendarRange::default();
    let january = CalendarDate::new(2027, 1, 2);
    let december = CalendarDate::new(2026, 12, 31);
    assert_eq!(
        range.select_with_event(january),
        CalendarRangeEvent::Started(january)
    );
    assert_eq!(
        range.select_with_event(december),
        CalendarRangeEvent::Completed {
            start: december,
            end: january,
        }
    );
    assert_eq!(range.start, Some(december));
    assert_eq!(range.end, Some(january));
    range.select(january);
    assert_eq!(range.start, Some(january));
    assert_eq!(range.end, None);
    assert_eq!(december.shift_month(i32::MAX).parts().0, 9999);
}

#[cfg(test)]
#[test]
fn range_bands_cover_only_valid_cells_and_meet_at_week_boundaries() {
    let ctx = egui::Context::default();
    UiTokens::install(&ctx, crate::ThemeMode::Dark, crate::Density::Compact);
    let theme = UiTokens::resolve(&ctx).theme;
    let date = |day| CalendarDate::new(2026, 1, day);
    let output = ctx.run_ui(Default::default(), |ui| {
        ui.set_width(168.0);
        calendar_month(
            ui,
            egui::Id::unique("range-test"),
            date(1),
            ["M", "T", "W", "T", "F", "S", "S"],
            CalendarRange {
                start: Some(date(2)),
                end: Some(date(14)),
            },
        );
    });
    let tint = theme.bg_surface().lerp_to_gamma(theme.primary, 0.2);
    let bands: Vec<_> = output
        .shapes
        .iter()
        .filter_map(|shape| match &shape.shape {
            egui::Shape::Rect(rect) if rect.fill == tint => Some(rect.rect),
            _ => None,
        })
        .collect();
    assert_eq!(
        bands.iter().map(|rect| rect.width()).collect::<Vec<_>>(),
        [60.0, 168.0, 60.0]
    );
    assert_eq!(bands[0].right(), bands[1].right());
    assert_eq!(bands[1].left(), bands[2].left());
    output.drop_without_applying_deltas();
}
