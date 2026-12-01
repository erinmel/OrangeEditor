use super::{CONTROL_RADIUS, ControlColors, ControlSize, SPACE_SMALL, Surface};
use egui::{Button, Key, Rect, Response, Slider, Stroke, StrokeKind, Ui, pos2, vec2};
use std::num::NonZeroU16;
use std::ops::RangeInclusive;

/// Corner radius of a highlighted option row, before zoom.
const OPTION_RADIUS: f32 = 4.0;

/// Draws a single-choice group. Narrow panels stack the segments inside the
/// same container. Arrows move selection within the focused group.
pub fn segmented<T: Copy + PartialEq>(
    ui: &mut Ui,
    surface: Surface,
    label: &Response,
    value: &mut T,
    options: &[(T, &str)],
) -> Response {
    let tokens = crate::UiTokens::for_surface(ui, surface);
    tokens.scope(ui, None, |ui, tokens| {
        pill_segmented(ui, tokens, label, value, options)
    })
}

/// Two fixed-width choices that work in zoomed cards and ordinary forms.
#[derive(Debug, Clone, Copy)]
pub struct BinaryChoice<'a> {
    pub labels: [&'a str; 2],
    pub selected: Option<bool>,
    pub defaulted: bool,
    pub surface: Surface,
    pub zoom: f32,
}

impl BinaryChoice<'_> {
    pub fn show(self, ui: &Ui, rect: Rect, id: egui::Id) -> Option<bool> {
        self.show_named(ui, rect, id, self.labels)
    }

    /// Draws the same choices with names that identify their field to assistive tools.
    pub fn show_named(self, ui: &Ui, rect: Rect, id: egui::Id, names: [&str; 2]) -> Option<bool> {
        let (no, yes) = rect.split_left_right_at_fraction(0.5);
        let mut picked = None;
        let responses = [(0, no), (1, yes)].map(|(index, half)| {
            let value = index == 1;
            let response = ui.interact(half, id.with(index), egui::Sense::click());
            response.widget_info(|| {
                egui::WidgetInfo::selected(
                    egui::Role::RadioButton,
                    response.enabled(),
                    self.selected == Some(value),
                    names[index],
                )
            });
            if response.clicked() && (self.defaulted || self.selected != Some(value)) {
                picked = Some(value);
            }
            response
        });
        self.paint(ui, rect, Some([&responses[0], &responses[1]]));
        picked
    }

    pub fn paint_preview(self, ui: &Ui, rect: Rect) {
        self.paint(ui, rect, None);
    }

    fn paint(self, ui: &Ui, rect: Rect, responses: Option<[&Response; 2]>) {
        if !ui.is_rect_visible(rect) {
            return;
        }
        let tokens = crate::UiTokens::for_surface(ui, self.surface);
        let theme = tokens.theme;
        let painter = ui.painter();
        let zoom = self.zoom;
        let fill = theme.bg_input();
        painter.rect(
            rect,
            5.0 * zoom,
            fill,
            theme.control_outline(),
            StrokeKind::Inside,
        );
        let (no, yes) = rect.split_left_right_at_fraction(0.5);
        for (index, half) in [no, yes].into_iter().enumerate() {
            let chosen = self.selected == Some(index == 1);
            let bounds = half.shrink(2.0 * zoom);
            let response = responses.map(|items| items[index]);
            let mut ink = theme.text;
            let mut face = fill;
            if chosen {
                let highlight = if self.defaulted {
                    fill.lerp_to_gamma(theme.primary, 0.55)
                } else {
                    theme.primary
                };
                ink = crate::theme::ensure_contrast(
                    theme.on_primary,
                    highlight,
                    crate::theme::TEXT_CONTRAST,
                );
                painter.rect_filled(bounds, OPTION_RADIUS * zoom, highlight);
                face = highlight;
            }
            paint_inline_choice_feedback(
                ui,
                response,
                bounds,
                OPTION_RADIUS * zoom,
                face,
                ink,
                theme.focus_ring,
            );
            painter.text(
                bounds.center(),
                egui::Align2::CENTER_CENTER,
                self.labels[index],
                egui::FontId::proportional(12.5 * zoom),
                ink,
            );
        }
    }
}

/// Two to five fixed-width choices drawn into a given rectangle, such as a card's
/// field: the many-option form of [`BinaryChoice`]. Long names shrink to fit.
#[derive(Debug, Clone, Copy)]
pub struct ChoiceRow<'a> {
    pub labels: &'a [&'a str],
    pub selected: Option<usize>,
    /// The value is the default, not chosen: its choice is shown paler.
    pub defaulted: bool,
    pub surface: Surface,
    pub zoom: f32,
}

impl ChoiceRow<'_> {
    fn parts(&self, rect: Rect) -> Vec<Rect> {
        let count = self.labels.len().max(1);
        #[expect(clippy::cast_precision_loss, reason = "a handful of choices")]
        let width = rect.width() / count as f32;
        (0..count)
            .map(|index| {
                #[expect(clippy::cast_precision_loss, reason = "a handful of choices")]
                let left = rect.left() + width * index as f32;
                Rect::from_min_size(pos2(left, rect.top()), vec2(width, rect.height()))
            })
            .collect()
    }

    /// Draws the choices and returns the one clicked, if it changes the value.
    pub fn show(self, ui: &Ui, rect: Rect, id: egui::Id) -> Option<usize> {
        self.show_named(ui, rect, id, "")
    }

    /// Draws the choices as a group named `name` for assistive tools, such as the field
    /// they set.
    pub fn show_named(self, ui: &Ui, rect: Rect, id: egui::Id, name: &str) -> Option<usize> {
        if !name.is_empty() {
            let group = ui.interact(rect, id.with("group"), egui::Sense::hover());
            group.widget_info(|| egui::WidgetInfo::labeled(egui::Role::RadioGroup, true, name));
        }
        let mut picked = None;
        let responses: Vec<Response> = self
            .parts(rect)
            .into_iter()
            .enumerate()
            .map(|(index, part)| {
                let response = ui.interact(part, id.with(index), egui::Sense::click());
                response.widget_info(|| {
                    egui::WidgetInfo::selected(
                        egui::Role::RadioButton,
                        response.enabled(),
                        self.selected == Some(index),
                        self.labels[index],
                    )
                });
                if response.clicked() && (self.defaulted || self.selected != Some(index)) {
                    picked = Some(index);
                }
                response
            })
            .collect();
        self.paint(ui, rect, Some(&responses));
        picked
    }

    pub fn paint_preview(self, ui: &Ui, rect: Rect) {
        self.paint(ui, rect, None);
    }

    fn paint(self, ui: &Ui, rect: Rect, responses: Option<&[Response]>) {
        if !ui.is_rect_visible(rect) {
            return;
        }
        let theme = crate::UiTokens::for_surface(ui, self.surface).theme;
        let painter = ui.painter();
        let zoom = self.zoom;
        let fill = theme.bg_input();
        painter.rect(
            rect,
            5.0 * zoom,
            fill,
            theme.control_outline(),
            StrokeKind::Inside,
        );
        for (index, part) in self.parts(rect).into_iter().enumerate() {
            let bounds = part.shrink(2.0 * zoom);
            let response = responses.and_then(|items| items.get(index));
            let mut ink = theme.text;
            let mut face = fill;
            if self.selected == Some(index) {
                let highlight = if self.defaulted {
                    fill.lerp_to_gamma(theme.primary, 0.55)
                } else {
                    theme.primary
                };
                ink = crate::theme::ensure_contrast(
                    theme.on_primary,
                    highlight,
                    crate::theme::TEXT_CONTRAST,
                );
                painter.rect_filled(bounds, OPTION_RADIUS * zoom, highlight);
                face = highlight;
            }
            paint_inline_choice_feedback(
                ui,
                response,
                bounds,
                OPTION_RADIUS * zoom,
                face,
                ink,
                theme.focus_ring,
            );
            let size = 12.5 * zoom;
            let galley = painter.layout_no_wrap(
                self.labels[index].to_owned(),
                egui::FontId::proportional(size),
                ink,
            );
            let room = bounds.width() - 4.0 * zoom;
            let galley = if galley.size().x > room && room > 0.0 {
                let shrunk = (size * room / galley.size().x).max(6.0);
                painter.layout_no_wrap(
                    self.labels[index].to_owned(),
                    egui::FontId::proportional(shrunk),
                    ink,
                )
            } else {
                galley
            };
            painter.galley(bounds.center() - galley.size() * 0.5, galley, ink);
        }
    }
}

fn paint_inline_choice_feedback(
    ui: &Ui,
    response: Option<&Response>,
    bounds: Rect,
    radius: f32,
    fill: egui::Color32,
    ink: egui::Color32,
    focus: Stroke,
) {
    let Some(response) = response else { return };
    let (tint, outline) = crate::interaction_face(ui, response, fill, ink);
    let painter = ui.painter();
    if tint != fill {
        painter.rect_filled(bounds, radius, tint);
    }
    response
        .clone()
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let focused = crate::visible_focus(ui, response);
    if focused {
        painter.rect_stroke(bounds, radius, focus, StrokeKind::Inside);
    }
    if !outline.is_empty() {
        let inset = if focused { focus.width } else { 0.0 };
        painter.rect_stroke(bounds.shrink(inset), radius, outline, StrokeKind::Inside);
    }
}

/// Minus and plus buttons at the two ends of `rect`, around a number the caller draws
/// in between. Returns -1 or +1 for the button clicked. `rect`'s height sets their size.
/// The `[decrease, increase]` accessible names come from the host.
pub fn step_buttons(
    ui: &Ui,
    rect: Rect,
    id: egui::Id,
    surface: Surface,
    zoom: f32,
    labels: [&str; 2],
) -> Option<i8> {
    if !rect.is_finite() || !rect.is_positive() || !zoom.is_finite() || zoom <= 0.0 {
        return None;
    }
    let side = rect.height().min(rect.width() * 0.5);
    let minus = Rect::from_min_size(rect.min, vec2(side, side));
    let plus = Rect::from_min_size(pos2(rect.right() - side, rect.top()), vec2(side, side));
    let theme = crate::UiTokens::for_surface(ui, surface).theme;
    let mut step = None;
    for (button, sign, glyph) in [(minus, -1, "\u{2212}"), (plus, 1, "+")] {
        let response = ui.interact(button, id.with(sign), egui::Sense::click());
        response.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::Role::Button,
                response.enabled(),
                if sign < 0 { labels[0] } else { labels[1] },
            )
        });
        if ui.is_rect_visible(button) {
            let fill = if response.hovered() {
                theme.bg_elevated()
            } else {
                theme.bg_input()
            };
            let (fill, feedback) = crate::interaction_face(ui, &response, fill, theme.text);
            ui.painter().rect(
                button,
                5.0 * zoom,
                fill,
                if feedback.is_empty() {
                    theme.control_outline()
                } else {
                    feedback
                },
                StrokeKind::Inside,
            );
            ui.painter().text(
                button.center(),
                egui::Align2::CENTER_CENTER,
                glyph,
                egui::FontId::proportional(15.0 * zoom),
                theme.text,
            );
        }
        if response.clicked() {
            step = Some(sign);
        }
    }
    step
}

/// Intrinsic pill group with a sliding selection and a stacked narrow layout.
pub fn pill_segmented<T: Copy + PartialEq>(
    ui: &mut Ui,
    tokens: crate::UiTokens,
    label: &Response,
    value: &mut T,
    options: &[(T, &str)],
) -> Response {
    let theme = tokens.theme;
    let spacing = tokens.density.spacing();
    let width = ui.available_width();
    let height = tokens.density.row_height() + 2.0 * spacing.xs;
    let font = egui::TextStyle::Button.resolve(ui.style());
    let natural = options.iter().fold(0.0_f32, |width, (_, text)| {
        width.max(
            ui.painter()
                .layout_no_wrap((*text).to_owned(), font.clone(), theme.text)
                .size()
                .x
                + 2.0 * spacing.lg,
        )
    });
    let columns = options.len().max(1);
    #[expect(
        clippy::cast_precision_loss,
        reason = "the group contains a small number of options"
    )]
    let columns = columns as f32;
    let outline = theme.control_outline();
    let body_width = (width - 2.0 * (spacing.sm + outline.width)).max(0.0);
    let single_row = (natural + spacing.xs) * columns - spacing.xs <= body_width;
    let segment_width = natural.min(body_width);
    let mut next = None;
    let mut responses = Vec::with_capacity(options.len());
    let mut highlight = None;
    let mut group = ui
        .push_id(label.id, |ui| {
            egui::Frame::new()
                .fill(theme.bg_input())
                .stroke(outline)
                .corner_radius(if single_row {
                    theme.radii().radius_pill
                } else {
                    theme.radii().radius_md
                })
                .inner_margin(egui::Margin::same(spacing.sm as i8))
                .show(ui, |ui| {
                    highlight = Some(ui.painter().add(egui::Shape::Noop));
                    let mut show = |ui: &mut Ui| {
                        ui.spacing_mut().item_spacing = vec2(spacing.xs, spacing.xs);
                        ui.spacing_mut().button_padding.x = spacing.lg;
                        ui.visuals_mut().widgets.inactive.fg_stroke.color = theme.text_muted;
                        ui.visuals_mut().widgets.hovered.fg_stroke.color = theme.text;
                        ui.visuals_mut().widgets.active.fg_stroke.color = theme.text;
                        for (index, (option, text)) in options.iter().enumerate() {
                            let caption = egui::RichText::new(*text);
                            let caption = if *value == *option {
                                caption.color(theme.text)
                            } else {
                                caption
                            };
                            let response = ui
                                .add(
                                    Button::new(caption)
                                        .fill(egui::Color32::TRANSPARENT)
                                        .stroke(Stroke::NONE)
                                        .truncate()
                                        .min_size(vec2(segment_width, height)),
                                )
                                .labelled_by(label.id)
                                .on_hover_cursor(egui::CursorIcon::PointingHand);
                            if response.clicked() {
                                next = Some(index);
                            }
                            if response.has_focus() && options.len() > 1 {
                                let previous = ui.input_mut(|input| {
                                    input.consume_key(egui::Modifiers::NONE, Key::ArrowLeft)
                                        || input.consume_key(egui::Modifiers::NONE, Key::ArrowUp)
                                });
                                let forward = ui.input_mut(|input| {
                                    input.consume_key(egui::Modifiers::NONE, Key::ArrowRight)
                                        || input.consume_key(egui::Modifiers::NONE, Key::ArrowDown)
                                });
                                if previous || forward {
                                    let offset = if previous { options.len() - 1 } else { 1 };
                                    next = Some((index + offset) % options.len());
                                }
                            }
                            responses.push(if !single_row && body_width < natural {
                                response.on_hover_text(*text).on_disabled_hover_text(*text)
                            } else {
                                response
                            });
                        }
                    };
                    if single_row {
                        ui.horizontal(&mut show);
                    } else {
                        ui.vertical(show);
                    }
                })
                .response
        })
        .inner;
    if let Some(index) = next {
        if *value != options[index].0 {
            *value = options[index].0;
            group.mark_changed();
        }
        responses[index].request_focus();
    }
    if let Some(shape) = highlight
        && let Some(index) = options.iter().position(|(option, _)| *value == *option)
    {
        let radius = if single_row {
            theme.radii().radius_pill
        } else {
            theme.radii().radius_sm
        };
        paint_selection(ui, theme, label, shape, &responses, index, radius);
    }
    for ((option, text), response) in options.iter().zip(responses) {
        response.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::Role::RadioButton,
                response.enabled(),
                *value == *option,
                *text,
            )
        });
        if crate::visible_focus(ui, &response) {
            let center = response.rect.center_bottom() - vec2(0.0, 2.0);
            ui.painter()
                .hline(center.x - 8.0..=center.x + 8.0, center.y, theme.focus_ring);
        } else if response.hovered() && *value != *option {
            let center = response.rect.center_bottom() - vec2(0.0, 3.0);
            ui.painter().hline(
                center.x - 6.0..=center.x + 6.0,
                center.y,
                Stroke::new(1.0, theme.text_muted),
            );
        }
    }
    group
}

/// Draws a notebook tab strip. It is the shared tab primitive used by docks and
/// settings sections; narrow widths stack choices inside the same frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotebookOrientation {
    Horizontal,
    Vertical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotebookPadding {
    Compact,
    Comfortable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotebookWidth {
    Fixed,
    Flex,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SliderMarks {
    Hidden,
    Notches,
    Values,
    NotchesAndValues,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SliderBehavior {
    Free,
    Step(f32),
}

#[derive(Debug, Clone, Copy)]
pub struct SliderGuide {
    pub fraction: f32,
    pub label: &'static str,
}

pub fn notebook<T: Copy + PartialEq>(
    ui: &mut Ui,
    surface: Surface,
    orientation: NotebookOrientation,
    value: &mut T,
    options: &[(T, &str)],
) -> Response {
    notebook_styled(
        ui,
        surface,
        orientation,
        NotebookPadding::Compact,
        value,
        options,
    )
}

pub fn notebook_styled<T: Copy + PartialEq>(
    ui: &mut Ui,
    surface: Surface,
    orientation: NotebookOrientation,
    padding: NotebookPadding,
    value: &mut T,
    options: &[(T, &str)],
) -> Response {
    notebook_sized(
        ui,
        surface,
        orientation,
        padding,
        NotebookWidth::Fixed,
        value,
        options,
    )
}

pub fn notebook_flex<T: Copy + PartialEq>(
    ui: &mut Ui,
    surface: Surface,
    orientation: NotebookOrientation,
    padding: NotebookPadding,
    value: &mut T,
    options: &[(T, &str)],
) -> Response {
    notebook_sized(
        ui,
        surface,
        orientation,
        padding,
        NotebookWidth::Flex,
        value,
        options,
    )
}

fn notebook_tab(
    ui: &Ui,
    painter: &egui::Painter,
    response: &Response,
    label: &str,
    font: &egui::FontId,
    theme: ControlColors,
    selected: bool,
) -> bool {
    let rect = response.rect;
    let (fill, ink) = if selected {
        (theme.primary, theme.on_primary)
    } else {
        (theme.inset, theme.text)
    };
    let (tint, feedback) = crate::interaction_face(ui, response, fill, ink);
    let focused = crate::visible_focus(ui, response);
    if selected || tint != fill || focused {
        let stroke = if !feedback.is_empty() {
            feedback
        } else if focused {
            Stroke::new(1.0, theme.focus)
        } else {
            Stroke::NONE
        };
        painter.rect(rect, 4, tint, stroke, StrokeKind::Inside);
        if focused && !feedback.is_empty() {
            painter.rect_stroke(
                rect.shrink(1.0),
                3,
                Stroke::new(1.0, theme.focus),
                StrokeKind::Inside,
            );
        }
    }
    let job = egui::text::LayoutJob::simple_singleline(label.to_owned(), font.clone(), ink);
    let mut job = job;
    job.wrap.max_width = (rect.width() - 4.0).max(0.0);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    let galley = painter.layout_job(job);
    painter
        .with_clip_rect(rect)
        .galley(rect.center() - galley.size() * 0.5, galley, ink);
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response.clicked()
}

pub fn notebook_sized<T: Copy + PartialEq>(
    ui: &mut Ui,
    surface: Surface,
    orientation: NotebookOrientation,
    padding: NotebookPadding,
    width_mode: NotebookWidth,
    value: &mut T,
    options: &[(T, &str)],
) -> Response {
    ui.scope(|ui| match orientation {
        NotebookOrientation::Horizontal => {
            let compact = padding == NotebookPadding::Compact;
            let height = if compact {
                23.0
            } else {
                ControlSize::Standard.height()
            };
            let inset = if compact { 3.0 } else { 5.0 };
            let width = crate::layout::fill_width(ui, None);
            let (outer, mut group) =
                ui.allocate_exact_size(vec2(width, height + 2.0 * inset), egui::Sense::hover());
            if options.is_empty() || !ui.is_rect_visible(outer) {
                return group;
            }
            let inner = outer.shrink(inset);
            if inner.width() <= 0.0 {
                return group;
            }
            let theme = ControlColors::of(ui);
            let font = egui::TextStyle::Button.resolve(ui.style());
            let widths: Vec<_> = options
                .iter()
                .map(|(_, text)| {
                    ui.painter()
                        .layout_no_wrap((*text).to_owned(), font.clone(), theme.text)
                        .size()
                        .x
                        + if compact { 8.0 } else { 16.0 }
                })
                .collect();
            let gap = 2.0;
            #[expect(clippy::cast_precision_loss, reason = "small number of tabs")]
            let gaps = gap * options.len().saturating_sub(1) as f32;
            let natural = widths.iter().sum::<f32>();
            let compress = ((inner.width() - gaps) / natural).clamp(0.0, 1.0);
            let needs_menu = compress < if compact { 0.89 } else { 1.0 };
            let menu_width = if needs_menu {
                inner.width().min(27.0)
            } else {
                0.0
            };
            let selected = options.iter().position(|(option, _)| *value == *option);
            let mut visible = vec![!needs_menu; options.len()];
            let mut used = 0.0;
            if needs_menu {
                for index in selected.into_iter().chain(0..options.len()) {
                    if !visible[index] && used + widths[index] + gap + menu_width <= inner.width() {
                        visible[index] = true;
                        used += widths[index] + gap;
                    }
                }
            }
            let extra = if width_mode == NotebookWidth::Flex {
                #[expect(clippy::cast_precision_loss, reason = "small number of tabs")]
                let count = visible.iter().filter(|&&shown| shown).count().max(1) as f32;
                let spare = if needs_menu {
                    inner.width() - menu_width - used
                } else {
                    inner.width() - gaps - natural * compress
                };
                spare.max(0.0) / count
            } else {
                0.0
            };
            let painter = ui.painter_at(outer);
            painter.rect(
                outer,
                crate::control_radius(ui.ctx()),
                theme.background(surface).lerp_to_gamma(theme.inset, 0.35),
                crate::UiTokens::for_surface(ui, surface)
                    .theme
                    .control_outline(),
                StrokeKind::Inside,
            );
            let mut left = inner.left();
            for (index, (option, text)) in options
                .iter()
                .enumerate()
                .filter(|(index, _)| visible[*index])
            {
                let tab_width = widths[index] * if needs_menu { 1.0 } else { compress } + extra;
                let tab = Rect::from_min_size(pos2(left, inner.top()), vec2(tab_width, height))
                    .intersect(inner);
                let response = ui.interact(tab, group.id.with(index), egui::Sense::click());
                response.widget_info(|| {
                    egui::WidgetInfo::selected(
                        egui::Role::Tab,
                        response.enabled(),
                        *value == *option,
                        *text,
                    )
                });
                if notebook_tab(
                    ui,
                    &painter,
                    &response,
                    text,
                    &font,
                    theme,
                    *value == *option,
                ) && *value != *option
                {
                    *value = *option;
                    group.mark_changed();
                }
                left += tab_width + gap;
            }
            if needs_menu {
                let rect = Rect::from_min_max(
                    pos2(
                        (inner.right() - menu_width).max(left.min(inner.right())),
                        inner.top(),
                    ),
                    inner.max,
                );
                let overflow = ui.interact(rect, group.id.with("overflow"), egui::Sense::click());
                let label = selected
                    .filter(|&index| !visible[index])
                    .map_or("…", |index| options[index].1);
                notebook_tab(ui, &painter, &overflow, "…", &font, theme, false);
                overflow.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::Button, overflow.enabled(), label)
                });
                egui::Popup::menu(&overflow).show(|ui| {
                    for (index, (option, text)) in options
                        .iter()
                        .enumerate()
                        .filter(|(index, _)| !visible[*index])
                    {
                        if ui
                            .selectable_label(selected == Some(index), *text)
                            .clicked()
                        {
                            if *value != *option {
                                *value = *option;
                                group.mark_changed();
                            }
                            ui.close();
                        }
                    }
                });
            }
            group
        }
        NotebookOrientation::Vertical => {
            ui.set_width(crate::layout::fill_width(ui, None));
            let theme = ControlColors::of(ui);
            let width = ui.available_width();
            let mut response = None;
            let mut next = None;
            ui.spacing_mut().item_spacing = vec2(2.0, 2.0);
            egui::Frame::new()
                .fill(theme.background(surface).lerp_to_gamma(theme.inset, 0.35))
                .stroke(
                    crate::UiTokens::for_surface(ui, surface)
                        .theme
                        .control_outline(),
                )
                .corner_radius(crate::control_radius(ui.ctx()))
                .inner_margin(2)
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width().max(0.0));
                    for (index, (option, text)) in options.iter().enumerate() {
                        let selected = *value == *option;
                        let item = super::button(
                            ui,
                            surface,
                            if selected {
                                super::Action::Toggle(true)
                            } else {
                                super::Action::Toggle(false)
                            },
                            true,
                            Button::new(*text).truncate().min_size(vec2(
                                ui.available_width(),
                                ControlSize::Standard.height(),
                            )),
                        );
                        if item.clicked() {
                            next = Some(index);
                        }
                        response = Some(item);
                    }
                });
            if let Some(index) = next
                && *value != options[index].0
            {
                *value = options[index].0;
                if let Some(response) = response {
                    let mut response = response;
                    response.mark_changed();
                    return response;
                }
            }
            response.unwrap_or_else(|| ui.allocate_response(vec2(width, 0.0), egui::Sense::hover()))
        }
    })
    .inner
}

fn paint_selection(
    ui: &Ui,
    theme: crate::theme::Theme,
    label: &Response,
    shape: egui::layers::ShapeIdx,
    segments: &[Response],
    index: usize,
    radius: u8,
) {
    #[expect(
        clippy::cast_precision_loss,
        reason = "the group contains a small number of options"
    )]
    let target = index as f32;
    let position = crate::AnimationConfig::from_ui(ui).animate(
        ui,
        label.id.with("segment-selection"),
        target,
        crate::Motion::Selection,
    );
    #[expect(
        clippy::cast_possible_truncation,
        reason = "positions interpolate between option indices"
    )]
    let from = (position.floor() as usize).min(segments.len() - 1);
    let to = (from + 1).min(segments.len() - 1);
    let rect = Rect::from_min_max(
        segments[from]
            .rect
            .min
            .lerp(segments[to].rect.min, position.fract()),
        segments[from]
            .rect
            .max
            .lerp(segments[to].rect.max, position.fract()),
    );
    let fill = theme.surface_elevated.lerp_to_gamma(theme.primary, 0.21);
    let (fill, feedback) = if (position - target).abs() < f32::EPSILON {
        crate::interaction_face(ui, &segments[index], fill, theme.text)
    } else {
        (fill, Stroke::NONE)
    };
    let outline = if feedback.is_empty() {
        theme.control_outline()
    } else {
        feedback
    };
    let fade = if ui.is_enabled() { 1.0 } else { 0.45 };
    ui.painter().set(
        shape,
        egui::epaint::RectShape::new(
            rect,
            radius,
            fill.gamma_multiply(fade),
            Stroke::new(outline.width, outline.color.gamma_multiply(fade)),
            StrokeKind::Inside,
        ),
    );
}

/// Draws a continuously adjustable slider with the shared rail and handle.
pub fn continuous_slider(
    ui: &mut Ui,
    surface: Surface,
    value: &mut f32,
    range: RangeInclusive<f32>,
) -> Response {
    let start = f64::from(*range.start());
    let end = f64::from(*range.end());
    let mut response = slider_input(ui, Slider::new(value, range.clone()), 22.0);
    slider_endpoints(ui, &mut response, value, range);
    let fraction = track_fraction(*value, start, end);
    SliderTrack::new(ui, response.rect, fraction).paint(ui, surface, Some(&response), |_, _, _| {});
    response
}

/// Position mapping for an adjustable slider. Power greater than one gives
/// smaller changes near the minimum. Logarithmic ranges must be positive.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum SliderScale {
    #[default]
    Linear,
    Logarithmic,
    Power(f32),
    /// Exponential interpolation over any finite range. The signed factor
    /// controls which end gets finer adjustment. Use a factor in -12..=12.
    /// Zero is linear.
    Exponential(f32),
}

impl SliderScale {
    /// A finite ascending range and a valid scale are required for editing.
    pub fn supports(self, range: &RangeInclusive<f32>) -> bool {
        let (&start, &end) = (range.start(), range.end());
        start.is_finite()
            && end.is_finite()
            && end > start
            && match self {
                Self::Linear => true,
                Self::Logarithmic => start > 0.0,
                Self::Power(exponent) => exponent.is_finite() && exponent > 0.0,
                Self::Exponential(factor) => (-12.0..=12.0).contains(&factor),
            }
    }

    fn value_fraction(self, position: f64) -> f64 {
        match self {
            Self::Power(exponent) => position.powf(f64::from(exponent)),
            Self::Exponential(factor) if factor != 0.0 => {
                let factor = f64::from(factor);
                (position * factor).exp_m1() / factor.exp_m1()
            }
            _ => position,
        }
    }

    fn position(self, fraction: f64) -> f64 {
        if fraction == 0.0 || fraction == 1.0 {
            return fraction;
        }
        match self {
            Self::Power(exponent) => fraction.powf(f64::from(exponent).recip()),
            Self::Exponential(factor) if factor != 0.0 => {
                let factor = f64::from(factor);
                (fraction * factor.exp_m1()).ln_1p() / factor
            }
            _ => fraction,
        }
    }

    pub fn show(
        self,
        ui: &mut Ui,
        surface: Surface,
        value: &mut f32,
        range: RangeInclusive<f32>,
    ) -> Response {
        if !self.supports(&range) {
            return ui
                .allocate_exact_size(vec2(ui.available_width(), 22.0), egui::Sense::hover())
                .1;
        }
        match self {
            Self::Linear => continuous_slider(ui, surface, value, range),
            Self::Logarithmic => logarithmic_slider(ui, surface, value, range),
            Self::Power(_) | Self::Exponential(_) => {
                let (&start, &end) = (range.start(), range.end());
                let (low, high) = (f64::from(start), f64::from(end));
                let at = |position| egui::lerp(low..=high, self.value_fraction(position));
                let position = |value: f32| self.position(track_fraction(value, low, high).into());
                let before = *value;
                let slider = Slider::from_get_set(0.0..=1.0, |input| {
                    if let Some(position) = input {
                        *value = at(position) as f32;
                    }
                    position(*value)
                })
                .smart_aim(false);
                let mut response = slider_input(ui, slider, 22.0);
                let accessible_value = ui.input(|input| {
                    use egui::accesskit::{Action, ActionData};
                    input
                        .accesskit_action_requests(response.id, Action::SetValue)
                        .filter_map(|request| match request.data {
                            Some(ActionData::NumericValue(value)) if value.is_finite() => {
                                Some(value)
                            }
                            _ => None,
                        })
                        .last()
                });
                if let Some(requested) = accessible_value {
                    *value = requested.clamp(low, high) as f32;
                    if *value != before {
                        response.mark_changed();
                    }
                }
                slider_endpoints(ui, &mut response, value, range);
                let fraction = position(*value) as f32;
                SliderTrack::new(ui, response.rect, fraction).paint(
                    ui,
                    surface,
                    Some(&response),
                    |_, _, _| {},
                );
                response.widget_info(|| {
                    egui::WidgetInfo::slider(response.enabled(), f64::from(*value), "")
                });
                ui.ctx().accesskit_node_builder(response.id, |node| {
                    node.set_min_numeric_value(f64::from(start));
                    node.set_max_numeric_value(f64::from(end));
                });
                response
            }
        }
    }
}

/// Draws the shared slider on a logarithmic scale for a positive, finite range.
pub fn logarithmic_slider(
    ui: &mut Ui,
    surface: Surface,
    value: &mut f32,
    range: RangeInclusive<f32>,
) -> Response {
    let start = f64::from(*range.start());
    let end = f64::from(*range.end());
    if start <= 0.0 || !start.is_finite() || !end.is_finite() || end <= start {
        return continuous_slider(ui, surface, value, range);
    }
    let mut response = slider_input(
        ui,
        Slider::new(value, range.clone())
            .logarithmic(true)
            .smart_aim(false),
        22.0,
    );
    slider_endpoints(ui, &mut response, value, range);
    #[expect(
        clippy::cast_possible_truncation,
        reason = "normalized screen coordinate"
    )]
    let fraction = ((f64::from(*value).clamp(start, end) / start).ln() / (end / start).ln()) as f32;
    let track = SliderTrack::new(ui, response.rect, fraction);
    track.paint(ui, surface, Some(&response), |painter, active, idle| {
        // 1, 2 and 5 of every decade, the powers of ten taller.
        let mut decade = 10f64.powf(start.log10().floor());
        while decade <= end {
            for (factor, major) in [(1.0, true), (2.0, false), (5.0, false)] {
                let at = decade * factor;
                if at < start || at > end {
                    continue;
                }
                #[expect(
                    clippy::cast_possible_truncation,
                    reason = "normalized screen coordinate"
                )]
                let x = egui::lerp(
                    track.travel,
                    ((at / start).ln() / (end / start).ln()) as f32,
                );
                track.notch(
                    painter,
                    x,
                    major,
                    if x <= track.thumb.x { active } else { idle },
                );
            }
            decade *= 10.0;
        }
    });
    response
}

/// Continuously adjusts a value with optional visual guide marks.
///
/// Marks are normalized positions on the rail and never snap or constrain the
/// value. This is for controls whose values remain continuous while reference
/// positions are useful to the person using the control.
pub fn continuous_marked_slider(
    ui: &mut Ui,
    surface: Surface,
    value: &mut f32,
    range: RangeInclusive<f32>,
    marks: &[f32],
) -> Response {
    let start = f64::from(*range.start());
    let end = f64::from(*range.end());
    let mut response = slider_input(ui, Slider::new(value, range.clone()), 22.0);
    slider_endpoints(ui, &mut response, value, range);
    let fraction = track_fraction(*value, start, end);
    let track = SliderTrack::new(ui, response.rect, fraction);
    track.paint(ui, surface, Some(&response), |painter, active, idle| {
        for (index, mark) in marks.iter().enumerate() {
            let x = egui::lerp(track.travel, mark.clamp(0.0, 1.0));
            let major = index == 0 || index + 1 == marks.len();
            track.notch(
                painter,
                x,
                major,
                if x <= track.thumb.x { active } else { idle },
            );
        }
    });
    response
}

/// Where `value` sits between `start` and `end`, from 0 to 1; 0 for an empty range.
#[expect(clippy::cast_possible_truncation, reason = "a fraction from 0 to 1")]
fn track_fraction(value: f32, start: f64, end: f64) -> f32 {
    if start == end || value.is_nan() {
        0.0
    } else {
        ((f64::from(value) - start) / (end - start)).clamp(0.0, 1.0) as f32
    }
}

/// A single slider presentation for continuous or strict values.
///
/// Guide labels are visual references: only `SliderBehavior::Step` changes
/// pointer and keyboard behavior to snap to a step.
pub fn guided_slider(
    ui: &mut Ui,
    surface: Surface,
    value: &mut f32,
    range: RangeInclusive<f32>,
    behavior: SliderBehavior,
    marks: SliderMarks,
    guides: &[SliderGuide],
) -> Response {
    let slider = match behavior {
        SliderBehavior::Free => Slider::new(value, range.clone()),
        SliderBehavior::Step(step) if step > 0.0 => Slider::new(value, range.clone())
            .step_by(f64::from(step))
            .smart_aim(false),
        SliderBehavior::Step(_) => Slider::new(value, range.clone()).smart_aim(false),
    };
    let mut response = slider_input(ui, slider, 22.0);
    slider_endpoints(ui, &mut response, value, range.clone());
    let start = f64::from(*range.start());
    let end = f64::from(*range.end());
    let fraction = track_fraction(*value, start, end);
    let track = SliderTrack::new(ui, response.rect, fraction);
    track.paint(ui, surface, Some(&response), |painter, active, idle| {
        if matches!(marks, SliderMarks::Notches | SliderMarks::NotchesAndValues) {
            for guide in guides {
                let x = egui::lerp(track.travel, guide.fraction.clamp(0.0, 1.0));
                track.notch(
                    painter,
                    x,
                    true,
                    if x <= track.thumb.x { active } else { idle },
                );
            }
        }
    });
    if matches!(marks, SliderMarks::Values | SliderMarks::NotchesAndValues) && !guides.is_empty() {
        let mut font = egui::TextStyle::Monospace.resolve(ui.style());
        font.size *= 0.85;
        let theme = ControlColors::of(ui);
        let (_, row) = ui.allocate_space(vec2(response.rect.width(), font.size));
        let mut right = row.left() - SPACE_SMALL;
        for guide in guides {
            let galley =
                ui.painter()
                    .layout_no_wrap(guide.label.to_owned(), font.clone(), theme.muted_text);
            let width = galley.size().x;
            let x = (egui::lerp(track.travel, guide.fraction.clamp(0.0, 1.0)) - width * 0.5)
                .clamp(row.left(), (row.right() - width).max(row.left()));
            if x >= right + SPACE_SMALL && x + width <= row.right() {
                ui.painter().galley(
                    pos2(x, track.thumb.y + track.label_drop()),
                    galley,
                    theme.muted_text,
                );
                right = x + width;
            }
        }
    }
    response
}

/// Adjusts a normalized value continuously, with visual marks that do not snap it.
pub fn marked_slider(ui: &mut Ui, surface: Surface, fraction: &mut f32, marks: &[f32]) -> Response {
    let height = ui.spacing().interact_size.y;
    let mut response = slider_input(
        ui,
        Slider::new(fraction, 0.0..=1.0).smart_aim(false),
        height,
    );
    slider_endpoints(ui, &mut response, fraction, 0.0..=1.0);
    SliderTrack::new(ui, response.rect, *fraction).marked(ui, surface, Some(&response), marks);
    response
}

/// Paints a marked track in a read-only preview, with no input registration.
pub fn marked_slider_preview(ui: &Ui, rect: Rect, surface: Surface, fraction: f32, marks: &[f32]) {
    if rect.is_positive() && rect.is_finite() && rect.size().is_finite() {
        SliderTrack::new(ui, rect, fraction).marked(ui, surface, None, marks);
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum KnobStyle {
    #[default]
    Arc,
    Bipolar,
    Notched,
    /// Shows a dot at the value instead of a needle.
    Dot,
    /// A full-turn dial whose upper bound wraps to its lower bound.
    Loop,
}
/// Draws a rotary value control with optional snapping and visual marks.
/// Drag up or right to increase it: Shift is ten times finer, Ctrl (Command on macOS) a
/// hundred times. Arrows move one step, Page Up and Page Down ten.
///
/// The marks are normalized positions from 0.0 to 1.0 and do not themselves
/// constrain the value. This is suitable for continuous, stepped and logarithmic
/// controls; mapping the displayed value to and from the normalized position
/// remains with the application.
pub fn knob(
    ui: &mut Ui,
    surface: Surface,
    value: &mut f32,
    range: RangeInclusive<f32>,
    step: Option<f32>,
    marks: &[f32],
) -> Response {
    rotary(ui, surface, value, range, step, marks, KnobStyle::Arc)
}

/// What a dial shows inside its ring: its name, and the unit after its value.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct DialFace<'a> {
    pub caption: &'a str,
    pub unit: &'a str,
    /// The dial's diameter. Without one it takes a knob's size, narrowed to fit.
    pub diameter: Option<f32>,
}

/// Optional presentation for a dial face.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DialStyle {
    pub knob: KnobStyle,
    pub precision: Option<u8>,
}

/// A self-contained rotary control: a ring of fine ticks lit up to the value, with the
/// name, value and unit inside, so it needs no label beside it. It fills the space it
/// is given, up to the size of a knob, and edits like [`knob`].
pub fn dial(
    ui: &mut Ui,
    surface: Surface,
    value: &mut f32,
    range: RangeInclusive<f32>,
    step: Option<f32>,
    face: DialFace<'_>,
) -> Response {
    styled_dial(ui, surface, value, range, step, face, DialStyle::default())
}

/// Draws a dial with the selected knob style and display precision.
pub fn styled_dial(
    ui: &mut Ui,
    surface: Surface,
    value: &mut f32,
    range: RangeInclusive<f32>,
    step: Option<f32>,
    face: DialFace<'_>,
    style: DialStyle,
) -> Response {
    rotary_with(
        ui,
        surface,
        value,
        range,
        step,
        &[],
        style.knob,
        Some((face, style)),
    )
}

/// Paints the same dial face in a read-only card preview.
pub fn dial_preview(
    ui: &Ui,
    rect: Rect,
    surface: Surface,
    value: f32,
    range: RangeInclusive<f32>,
    step: Option<f32>,
    face: DialFace<'_>,
) {
    styled_dial_preview(
        ui,
        rect,
        surface,
        value,
        range,
        step,
        face,
        DialStyle::default(),
    );
}

/// Paints a styled dial without registering input.
#[allow(
    clippy::too_many_arguments,
    reason = "one dial preview's display state"
)]
pub fn styled_dial_preview(
    ui: &Ui,
    rect: Rect,
    surface: Surface,
    value: f32,
    range: RangeInclusive<f32>,
    step: Option<f32>,
    face: DialFace<'_>,
    style: DialStyle,
) {
    paint_dial(ui, rect, surface, value, &range, step, (face, style), None);
}

/// Relative rotary control with an optional center detent or outer tick marks.
pub fn rotary(
    ui: &mut Ui,
    surface: Surface,
    value: &mut f32,
    range: RangeInclusive<f32>,
    step: Option<f32>,
    marks: &[f32],
    style: KnobStyle,
) -> Response {
    rotary_with(ui, surface, value, range, step, marks, style, None)
}

/// Drag distance for a full sweep of the rotary value range, in egui points.
/// Keyboard and wheel steps are configured independently on the control.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RotaryDrag {
    pub sweep_points: f32,
}

impl Default for RotaryDrag {
    fn default() -> Self {
        Self {
            sweep_points: 200.0,
        }
    }
}

impl RotaryDrag {
    pub fn scope<R>(self, ui: &mut Ui, contents: impl FnOnce(&mut Ui) -> R) -> R {
        let stack = egui::UiStackInfo::default().with_tag_value(Self::TAG, self);
        ui.scope_builder(egui::UiBuilder::new().ui_stack_info(stack), contents)
            .inner
    }

    const TAG: &str = "orange-rotary-drag";

    fn sweep_points(ui: &Ui) -> f32 {
        ui.stack()
            .iter()
            .find_map(|stack| stack.tags().get_downcast::<Self>(Self::TAG))
            .map(|config| config.sweep_points)
            .filter(|points| points.is_finite() && *points > 0.0)
            .unwrap_or_else(|| Self::default().sweep_points)
    }
}

#[allow(
    clippy::too_many_arguments,
    reason = "one rotary control's state and face"
)]
fn rotary_with(
    ui: &mut Ui,
    surface: Surface,
    value: &mut f32,
    range: RangeInclusive<f32>,
    step: Option<f32>,
    marks: &[f32],
    style: KnobStyle,
    face: Option<(DialFace<'_>, DialStyle)>,
) -> Response {
    let start = *range.start();
    let end = *range.end();
    let span = end - start;
    let step = step.filter(|step| step.is_finite() && *step > 0.0);
    let looping = style == KnobStyle::Loop;
    let normalize = |raw| rotary_value(raw, &range, None, looping);
    let commit = |raw| rotary_value(raw, &range, step, looping);
    let diameter = face
        .and_then(|(face, _)| face.diameter)
        .filter(|diameter| diameter.is_finite() && *diameter > 0.0)
        .unwrap_or(ui.spacing().interact_size.y.max(24.0) + 45.0)
        .min(ui.available_width().max(1.0));
    let size = vec2(diameter, diameter);
    if !span.is_finite() || span <= 0.0 || diameter < 4.0 {
        return ui.allocate_exact_size(size, egui::Sense::hover()).1;
    }
    let (rect, mut response) = ui.allocate_exact_size(size, egui::Sense::click_and_drag());
    if response.clicked() || response.drag_started() {
        response.request_focus();
    }
    let edit_id = response.id.with("knob-edit");
    if response.double_clicked() {
        ui.ctx()
            .data_mut(|data| data.insert_temp(edit_id, value.to_string()));
    }
    let edit = ui.ctx().data(|data| data.get_temp::<String>(edit_id));
    if let Some(mut buffer) = edit {
        let edit_rect = Rect::from_center_size(
            rect.center(),
            vec2(rect.width() - 2.0, ui.spacing().interact_size.y),
        );
        let field = ui.put(
            edit_rect,
            egui::TextEdit::singleline(&mut buffer).id(edit_id.with("value")),
        );
        if response.double_clicked() {
            field.request_focus();
        }
        let [enter, escape] = super::consume_plain_keys(ui, [Key::Enter, Key::Escape]);
        if enter || field.lost_focus() || escape {
            if !escape
                && let Ok(parsed) = buffer.parse::<f32>()
                && parsed.is_finite()
                && end > start
            {
                let parsed = commit(parsed);
                if parsed != *value {
                    *value = parsed;
                    response.mark_changed();
                }
            }
            ui.ctx().data_mut(|data| data.remove::<String>(edit_id));
        } else {
            ui.ctx().data_mut(|data| data.insert_temp(edit_id, buffer));
        }
        return response;
    }
    let drag_id = response.id.with("raw-knob-value");
    let mut next = *value;
    if span > 0.0 && response.dragged() {
        let delta = response.drag_delta();
        // Shift is ten times finer, Ctrl (Command on
        // macOS) a hundred times, so a wide range can still be set to its last step.
        let sensitivity = ui.input(|input| {
            if input.modifiers.command {
                0.01
            } else if input.modifiers.shift {
                0.1
            } else {
                1.0
            }
        });
        next = ui.ctx().data_mut(|data| {
            let previous = if response.drag_started() {
                *value
            } else {
                data.get_temp(drag_id).unwrap_or(*value)
            };
            let raw = normalize(
                previous + span * (delta.x - delta.y) * sensitivity / RotaryDrag::sweep_points(ui),
            );
            data.insert_temp(drag_id, raw);
            raw
        });
    } else if response.drag_stopped() {
        ui.ctx().data_mut(|data| data.remove::<f32>(drag_id));
    }
    if span > 0.0 && response.has_focus() {
        // Arrows move one step, Page Up and Page Down ten.
        let keyboard_step = step.unwrap_or(span / 200.0);
        let [left, down, right, up, page_down, page_up] = super::consume_plain_keys(
            ui,
            [
                Key::ArrowLeft,
                Key::ArrowDown,
                Key::ArrowRight,
                Key::ArrowUp,
                Key::PageDown,
                Key::PageUp,
            ],
        );
        if left || down {
            next -= keyboard_step;
        }
        if right || up {
            next += keyboard_step;
        }
        if page_down {
            next -= keyboard_step * 10.0;
        }
        if page_up {
            next += keyboard_step * 10.0;
        }
    }
    if span > 0.0 && response.hovered() && response.has_focus() {
        let wheel = crate::take_wheel(ui);
        if wheel != 0.0 {
            next += wheel.signum() * step.unwrap_or(span / 200.0);
        }
    }
    if style == KnobStyle::Bipolar && response.dragged() && next.abs() < span * 0.018 {
        next = 0.0;
    }
    if span > 0.0 && next != *value {
        next = commit(next);
        if next != *value {
            *value = next;
            response.mark_changed();
        }
    }
    response.widget_info(|| egui::WidgetInfo::slider(response.enabled(), f64::from(*value), ""));

    if let Some(face) = face {
        paint_dial(
            ui,
            rect,
            surface,
            *value,
            &range,
            step,
            face,
            Some(&response),
        );
    } else {
        paint_rotary(
            ui,
            rect,
            surface,
            *value,
            &range,
            step,
            marks,
            style,
            Some(&response),
        );
    }
    let cursor = if response.dragged() {
        egui::CursorIcon::Grabbing
    } else {
        egui::CursorIcon::Grab
    };
    response.on_hover_and_drag_cursor(cursor)
}

/// The dial face: ticks over three quarters of a turn, those up to the value in the
/// primary color, a longer one at the value, and the caption, value and unit inside.
#[allow(clippy::too_many_arguments, reason = "one dial face's display state")]
fn paint_dial(
    ui: &Ui,
    rect: Rect,
    surface: Surface,
    value: f32,
    range: &RangeInclusive<f32>,
    step: Option<f32>,
    (face, style): (DialFace<'_>, DialStyle),
    response: Option<&Response>,
) {
    if !ui.is_rect_visible(rect) {
        return;
    }
    let theme = ControlColors::of(ui);
    let (start, end) = (*range.start(), *range.end());
    let span = end - start;
    if !rect.is_finite() || !rect.size().is_finite() || !span.is_finite() || span <= 0.0 {
        return;
    }
    let value = if value.is_nan() {
        start
    } else {
        value.clamp(start, end)
    };
    let fraction = (value - start) / span;
    let enabled = response.is_none_or(Response::enabled);
    let painter = ui.painter();
    let diameter = rect.width().min(rect.height());
    // Too small for its ticks and text: nothing legible fits.
    if diameter < 24.0 {
        return;
    }
    let center = rect.center();
    let outer = diameter * 0.5 - 1.0;
    let length = (diameter * 0.085).max(3.0);
    let inner = outer - length;
    let point = |normalized: f32, ring: f32| {
        let (start, sweep) = if style.knob == KnobStyle::Loop {
            (90.0, 360.0)
        } else {
            (135.0, 270.0)
        };
        let angle = (start + sweep * normalized).to_radians();
        center + vec2(angle.cos() * ring, angle.sin() * ring)
    };
    let ink = if enabled {
        theme.primary
    } else {
        theme.muted_text
    };
    let well = theme.background(surface).lerp_to_gamma(theme.text, 0.05);
    let (well, feedback) = response.map_or((well, Stroke::NONE), |response| {
        crate::interaction_face(ui, response, well, theme.text)
    });
    painter.circle(center, inner - 2.0, well, feedback);
    if response.is_some_and(Response::has_focus) {
        painter.circle_stroke(center, inner - 2.0, Stroke::new(1.0, theme.focus));
    }
    let width = (diameter / 50.0).clamp(0.8, 1.6);
    let zero = if style.knob == KnobStyle::Bipolar && start < 0.0 && end > 0.0 {
        -start / span
    } else {
        0.0
    };
    let count = if style.knob == KnobStyle::Notched {
        step.map_or(12, |step| (span / step).round() as u16)
            .clamp(2, 48)
    } else {
        ((diameter * 0.6) as u16).clamp(24, 48)
    };
    let last = count - u16::from(style.knob == KnobStyle::Loop);
    for index in 0..=last {
        let at = f32::from(index) / f32::from(count);
        // Lit and unlit ticks differ in color only, like the knob's arc and track.
        let lit = fraction != zero
            && at + 0.5 / f32::from(count) >= zero.min(fraction)
            && at <= zero.max(fraction) + 0.5 / f32::from(count);
        let color = if lit { ink } else { theme.border };
        painter.line_segment(
            [point(at, inner), point(at, outer)],
            Stroke::new(width, color),
        );
    }
    let needle = if enabled {
        theme.text
    } else {
        theme.muted_text
    };
    if style.knob == KnobStyle::Dot {
        painter.circle_filled(point(fraction, (inner + outer) * 0.5), width * 1.8, needle);
    } else {
        painter.line_segment(
            [
                point(fraction, inner - length * 0.7),
                point(fraction, outer + 0.5),
            ],
            Stroke::new(width * 1.8, needle),
        );
    }
    let precision = style.precision.unwrap_or_else(|| {
        if step.is_some_and(|step| step.fract() == 0.0) {
            0
        } else {
            1
        }
    });
    let number = format!("{value:.*}", usize::from(precision));
    // Shrinks text that would be wider than `room`.
    let fit = |text: String, size: f32, color, room: f32| {
        let galley = painter.layout_no_wrap(text.clone(), egui::FontId::proportional(size), color);
        if galley.size().x > room {
            // Never below a size egui can lay out, however narrow the room.
            let shrunk = (size * room.max(1.0) / galley.size().x).max(4.0);
            painter.layout_no_wrap(text, egui::FontId::proportional(shrunk), color)
        } else {
            galley
        }
    };
    let well = inner - 3.0;
    let value_text = fit(
        number,
        (diameter * 0.26).clamp(7.0, 22.0),
        theme.text,
        well * 1.8,
    );
    let value_at = pos2(
        center.x - value_text.size().x * 0.5,
        center.y - diameter * 0.04 - value_text.size().y * 0.5,
    );
    painter.galley(value_at, value_text, theme.text);
    let small = (diameter * 0.14).clamp(6.5, 11.0);
    if !face.unit.is_empty() {
        let unit = fit(face.unit.to_owned(), small, theme.muted_text, well * 1.2);
        let at = pos2(
            center.x - unit.size().x * 0.5,
            center.y + diameter * 0.17 - unit.size().y * 0.5,
        );
        painter.galley(at, unit, theme.muted_text);
    }
    // The name sits in the open quarter at the bottom of the ring.
    if !face.caption.is_empty() {
        let caption = fit(
            face.caption.to_owned(),
            small,
            theme.muted_text,
            diameter * 0.95,
        );
        let at = pos2(
            center.x - caption.size().x * 0.5,
            center.y + outer * 0.9 - caption.size().y * 0.5,
        );
        painter.galley(at, caption, theme.muted_text);
    }
}

/// Paints the same rotary face in a read-only card preview.
#[allow(clippy::too_many_arguments, reason = "one rotary face's display state")]
pub fn rotary_preview(
    ui: &Ui,
    rect: Rect,
    surface: Surface,
    value: f32,
    range: RangeInclusive<f32>,
    step: Option<f32>,
    marks: &[f32],
    style: KnobStyle,
) {
    paint_rotary(ui, rect, surface, value, &range, step, marks, style, None);
}

#[allow(clippy::too_many_arguments, reason = "one rotary face's display state")]
fn paint_rotary(
    ui: &Ui,
    rect: Rect,
    surface: Surface,
    value: f32,
    range: &RangeInclusive<f32>,
    step: Option<f32>,
    marks: &[f32],
    style: KnobStyle,
    response: Option<&Response>,
) {
    if ui.is_rect_visible(rect) {
        let theme = ControlColors::of(ui);
        let start = *range.start();
        let end = *range.end();
        let span = end - start;
        let looping = style == KnobStyle::Loop;
        let diameter = rect.width();
        let scale = (diameter / 60.0).clamp(0.35, 1.2);
        let enabled = response.is_none_or(Response::enabled);
        let painter = ui.painter();
        if !rect.is_finite() || !rect.size().is_finite() || !span.is_finite() || span <= 0.0 {
            return;
        }
        let value = if value.is_nan() {
            start
        } else {
            value.clamp(start, end)
        };
        let fraction = (value - start) / span;
        let center = rect.center();
        let radius = rect.width() * 0.35;
        let point = |normalized: f32, ring: f32| {
            let angle = if looping {
                -90.0 + 360.0 * normalized
            } else {
                135.0 + 270.0 * normalized
            }
            .to_radians();
            center + vec2(angle.cos() * ring, angle.sin() * ring)
        };
        let arc = |from: f32, through: f32, stroke| {
            let count = (radius * (through - from).abs()).ceil().clamp(8.0, 48.0) as u8;
            painter.add(egui::Shape::line(
                (0..=count)
                    .map(|i| {
                        point(
                            egui::lerp(from..=through, f32::from(i) / f32::from(count)),
                            radius,
                        )
                    })
                    .collect(),
                stroke,
            ));
        };
        let focus = if response.is_some_and(|response| crate::visible_focus(ui, response)) {
            theme.focus
        } else {
            theme.border
        };
        let ink = if enabled {
            theme.primary
        } else {
            theme.muted_text
        };
        let well = theme.background(surface).lerp_to_gamma(theme.text, 0.08);
        let (well, feedback) = response.map_or((well, Stroke::NONE), |response| {
            crate::interaction_face(ui, response, well, theme.text)
        });
        painter.circle_filled(center, radius * 0.76, well);
        painter.circle_stroke(center, radius * 0.76, Stroke::new(1.0, focus));
        if !feedback.is_empty() {
            painter.circle_stroke(center, radius * 0.76 - 2.0, feedback);
        }
        arc(0.0, 1.0, Stroke::new(2.5, theme.border));
        let zero = if style == KnobStyle::Bipolar && start < 0.0 && end > 0.0 {
            -start / span
        } else {
            0.0
        };
        if fraction != zero && !looping {
            arc(zero, fraction, Stroke::new(2.5, ink));
        }
        let marks = if style == KnobStyle::Notched && marks.is_empty() {
            &[0.0, 0.125, 0.25, 0.375, 0.5, 0.625, 0.75, 0.875, 1.0]
        } else {
            marks
        };
        for (index, mark) in marks.iter().enumerate() {
            if !mark.is_finite() {
                continue;
            }
            let mark = mark.clamp(0.0, 1.0);
            let major = index == 0
                || index + 1 == marks.len()
                || (mark - 0.5).abs() < 0.001
                || index % 5 == 0;
            let active = !looping && (zero.min(fraction)..=zero.max(fraction)).contains(&mark);
            painter.line_segment(
                [
                    point(mark, radius + 3.0 * scale),
                    point(mark, radius + if major { 7.0 * scale } else { 5.0 * scale }),
                ],
                Stroke::new(
                    if major { 1.6 } else { 1.0 },
                    if active { ink } else { theme.muted_text },
                ),
            );
        }
        let indicator = if enabled {
            theme.text
        } else {
            theme.muted_text
        };
        if style == KnobStyle::Dot {
            painter.circle_filled(point(fraction, radius), 3.0 * scale, indicator);
        } else {
            painter.line_segment(
                [
                    point(fraction, radius * 0.82),
                    point(fraction, radius * 1.02),
                ],
                Stroke::new(2.0, indicator),
            );
        }
        let label = if style == KnobStyle::Bipolar {
            if value.abs() < 0.5 {
                "C".to_owned()
            } else if value < 0.0 {
                format!("L{:.0}", value.abs())
            } else {
                format!("R{value:.0}")
            }
        } else if step.is_some() {
            format!("{value:.0}")
        } else {
            format!("{value:.1}")
        };
        let font = |size| egui::FontId::monospace(size);
        let size = (diameter * 0.2).clamp(6.5, 15.0);
        let galley = painter.layout_no_wrap(label.clone(), font(size), theme.text);
        let max_width = radius * 1.4;
        let galley = if galley.size().x > max_width {
            painter.layout_no_wrap(label, font(size * max_width / galley.size().x), theme.text)
        } else {
            galley
        };
        painter.galley(center - galley.size() * 0.5, galley, theme.text);
    }
}

fn rotary_value(raw: f32, range: &RangeInclusive<f32>, step: Option<f32>, looping: bool) -> f32 {
    let start = *range.start();
    let end = *range.end();
    let span = end - start;
    if !raw.is_finite() || !span.is_finite() || span <= 0.0 {
        return start;
    }
    // Quantize and wrap in f64 so a very small step or a distant typed value
    // cannot overflow the quotient and turn a cyclic dial into NaN.
    let (start, end, raw) = (f64::from(start), f64::from(end), f64::from(raw));
    let offset = raw - start;
    let offset = step
        .filter(|step| step.is_finite() && *step > 0.0)
        .map_or(offset, |step| {
            let step = f64::from(step);
            (offset / step).round() * step
        });
    let value = if looping {
        start + offset.rem_euclid(end - start)
    } else {
        (start + offset).clamp(start, end)
    };
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the public control edits f32"
    )]
    let value = value as f32;
    value
}

/// Controls whether numeric values appear beneath a stepped slider.
#[derive(Debug, Clone, Copy)]
pub enum StepLabels {
    Hidden,
    Values,
}

/// Draws evenly spaced stops starting at the lower bound. The last stop is the
/// highest aligned value within the range. Dense tracks omit overlapping labels.
pub fn stepped_slider(
    ui: &mut Ui,
    surface: Surface,
    value: &mut u16,
    range: RangeInclusive<u16>,
    step: NonZeroU16,
    labels: StepLabels,
) -> Response {
    let start = *range.start();
    let step = step.get();
    let stops = range.end().saturating_sub(start) / step;
    let end = start + stops * step;
    let mut response = slider_input(
        ui,
        Slider::new(value, start..=end)
            .step_by(f64::from(step))
            .smart_aim(false),
        22.0,
    );
    slider_endpoints(ui, &mut response, value, start..=end);
    let mut track = SliderTrack::new(
        ui,
        response.rect,
        f32::from(value.saturating_sub(start)) / f32::from((end - start).max(1)),
    );
    // Pills closer than their own width would run together, so dense stops are ticks.
    if track.style.notch == NotchStyle::Pill
        && track.travel.span() / f32::from(stops.max(1)) < PILL.x * 1.6
    {
        track.style.notch = NotchStyle::Tick;
    }
    let theme = ControlColors::of(ui);
    let gap = if track.style.notch == NotchStyle::Tick {
        6.0
    } else {
        12.0
    };
    let stride = tick_stride(stops, track.travel.span(), gap);
    let x_at = |tick| egui::lerp(track.travel, f32::from(tick) / f32::from(stops.max(1)));
    let mut font = egui::TextStyle::Monospace.resolve(ui.style());
    font.size *= 0.85;
    let size = ui
        .painter()
        .layout_no_wrap(end.to_string(), font.clone(), theme.muted_text)
        .size();
    // A labeled stop is a major one; without labels, every fifth.
    let label_stride = tick_stride(stops, track.travel.span(), size.x + 10.0);
    let major_stride = if matches!(labels, StepLabels::Values) {
        label_stride
    } else {
        stride * 5
    };
    track.paint(ui, surface, Some(&response), |painter, active, idle| {
        for tick in mark_indices(stops, stride) {
            let x = x_at(tick);
            let color = if response.enabled() && x <= track.thumb.x {
                active
            } else {
                idle
            };
            let major = tick == stops || usize::from(tick) % major_stride == 0;
            track.notch(painter, x, major, color);
        }
    });
    if matches!(labels, StepLabels::Values) {
        let stride = label_stride;
        let (_, row) = ui.allocate_space(vec2(response.rect.width(), size.y));
        let mut right = row.left() - SPACE_SMALL;
        for tick in mark_indices(stops, stride) {
            let number = start + tick * step;
            let color = if number == *value && response.enabled() {
                theme.text
            } else {
                theme.muted_text
            };
            let galley = ui
                .painter()
                .layout_no_wrap(number.to_string(), font.clone(), color);
            let width = galley.size().x;
            let x =
                (x_at(tick) - width * 0.5).clamp(row.left(), (row.right() - width).max(row.left()));
            if x >= right + SPACE_SMALL && x + width <= row.right() {
                ui.painter()
                    .galley(pos2(x, track.thumb.y + track.label_drop()), galley, color);
                right = x + width;
            }
        }
    }
    response
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "the stride is derived from a u16 count"
)]
fn tick_stride(stops: u16, span: f32, gap: f32) -> usize {
    (gap * f32::from(stops) / span.max(1.0)).ceil().max(1.0) as usize
}

fn mark_indices(stops: u16, stride: usize) -> impl Iterator<Item = u16> {
    (0..stops).step_by(stride).chain(std::iter::once(stops))
}

const HANDLE_ASPECT: f32 = 0.72;
/// From the rail's middle to the top of tick notches.
const NOTCH_GAP: f32 = 4.5;
const NOTCH_MAJOR: f32 = 5.0;
const NOTCH_MINOR: f32 = 3.0;
/// The pill a stop draws on the rail in the default style.
const PILL: egui::Vec2 = vec2(10.5, 7.0);

/// How a slider marks its stops and guides.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NotchStyle {
    /// A pill on the rail, lit with it: the house style.
    #[default]
    Pill,
    /// A thin tick under the rail, taller where labeled, for dense rulers.
    Tick,
    /// A small circular mark.
    Dot,
    Square,
    Diamond,
    Triangle,
}

/// Places slider marks relative to the rail. The default places ticks below the
/// rail and centers other marks on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotchPlacement {
    Above,
    On,
    Below,
}

impl NotchPlacement {
    fn id() -> egui::Id {
        egui::Id::unique("orange-ui-slider-notch-placement")
    }

    /// Overrides the position of marks for sliders drawn by the closure.
    pub fn scope<R>(self, ui: &mut Ui, show: impl FnOnce(&mut Ui) -> R) -> R {
        let previous = ui.data(|data| data.get_temp::<Self>(Self::id()));
        ui.data_mut(|data| data.insert_temp(Self::id(), self));
        let result = show(ui);
        ui.data_mut(|data| {
            if let Some(previous) = previous {
                data.insert_temp(Self::id(), previous);
            } else {
                data.remove::<Self>(Self::id());
            }
        });
        result
    }
}

/// The shape of a slider's handle.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ThumbStyle {
    /// A wide rounded capsule: the house style.
    #[default]
    Capsule,
    /// A circle.
    Round,
    /// A narrow upright bar, for precise reading of the position.
    Bar,
    Diamond,
    Tick,
}

/// The look of every slider drawn in a scope. Set it for the whole application with
/// [`SliderStyle::install`], or for some sliders with [`SliderStyle::scope`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SliderStyle {
    pub notch: NotchStyle,
    pub thumb: ThumbStyle,
}

impl SliderStyle {
    fn id() -> egui::Id {
        egui::Id::unique("orange-ui-controls-slider-style")
    }

    /// The style sliders use now.
    pub fn of(ui: &Ui) -> Self {
        ui.data(|data| data.get_temp(Self::id()))
            .unwrap_or_default()
    }

    /// Makes `style` the style of every slider from now on.
    pub fn install(ctx: &egui::Context, style: Self) {
        ctx.data_mut(|data| data.insert_temp(Self::id(), style));
    }

    /// Runs `paint` with sliders in `style`, then restores the previous style: for
    /// painting where only a shared `Ui` is at hand, such as a read-only preview.
    pub fn apply<R>(ctx: &egui::Context, style: Self, paint: impl FnOnce() -> R) -> R {
        let previous: Self = ctx
            .data(|data| data.get_temp(Self::id()))
            .unwrap_or_default();
        ctx.data_mut(|data| data.insert_temp(Self::id(), style));
        let result = paint();
        ctx.data_mut(|data| data.insert_temp(Self::id(), previous));
        result
    }

    /// Draws `add` with sliders in `style`, then restores the previous style.
    pub fn scope<R>(ui: &mut Ui, style: Self, add: impl FnOnce(&mut Ui) -> R) -> R {
        let previous = Self::of(ui);
        ui.data_mut(|data| data.insert_temp(Self::id(), style));
        let result = add(ui);
        ui.data_mut(|data| data.insert_temp(Self::id(), previous));
        result
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TrackStyle {
    #[default]
    Standard,
    Stepped,
    Logarithmic,
    BipolarCenter,
    AudioGradient,
    Percentage,
}

impl TrackStyle {
    fn id() -> egui::Id {
        egui::Id::unique("orange-ui-slider-track")
    }

    pub fn scope<R>(self, ui: &mut Ui, show: impl FnOnce(&mut Ui) -> R) -> R {
        let before = ui.data(|data| data.get_temp::<Self>(Self::id()));
        ui.data_mut(|data| data.insert_temp(Self::id(), self));
        let result = show(ui);
        ui.data_mut(|data| match before {
            Some(style) => {
                data.insert_temp(Self::id(), style);
            }
            None => data.remove::<Self>(Self::id()),
        });
        result
    }
}

struct SliderTrack {
    rect: Rect,
    travel: egui::Rangef,
    thumb: egui::Pos2,
    style: SliderStyle,
    placement: Option<NotchPlacement>,
}

impl SliderTrack {
    fn new(ui: &Ui, rect: Rect, fraction: f32) -> Self {
        // egui 0.37 uses this inset for the rectangular handle's input travel.
        let inset = (rect.height() / 2.5 * HANDLE_ASPECT).min(rect.width() * 0.5);
        let travel = rect.x_range().shrink(inset);
        let fraction = if fraction.is_nan() {
            0.0
        } else {
            fraction.clamp(0.0, 1.0)
        };
        let thumb = pos2(egui::lerp(travel, fraction), rect.center().y);
        Self {
            rect,
            travel,
            thumb,
            style: SliderStyle::of(ui),
            placement: ui.data(|data| data.get_temp(NotchPlacement::id())),
        }
    }

    fn placement(&self) -> NotchPlacement {
        self.placement.unwrap_or(match self.style.notch {
            NotchStyle::Tick => NotchPlacement::Below,
            _ => NotchPlacement::On,
        })
    }

    fn notch_gap(&self) -> f32 {
        if self.placement.is_some() {
            3.0
        } else {
            NOTCH_GAP
        }
    }

    /// From the rail's middle to the top of the value labels.
    fn label_drop(&self) -> f32 {
        match self.placement() {
            NotchPlacement::Below => {
                let extent = match self.style.notch {
                    NotchStyle::Tick => NOTCH_MAJOR,
                    NotchStyle::Pill => PILL.y,
                    _ => 8.0,
                };
                self.notch_gap() + extent + 2.0
            }
            _ => 7.0,
        }
    }

    fn marked(&self, ui: &Ui, surface: Surface, response: Option<&Response>, marks: &[f32]) {
        self.paint(ui, surface, response, |painter, active, idle| {
            for (index, mark) in marks.iter().enumerate() {
                if !mark.is_finite() {
                    continue;
                }
                let x = egui::lerp(self.travel, mark.clamp(0.0, 1.0));
                let major = index == 0 || index + 1 == marks.len();
                let lit = x <= self.thumb.x && response.is_none_or(Response::enabled);
                self.notch(painter, x, major, if lit { active } else { idle });
            }
        });
    }

    /// One stop in the slider's notch style, lit once the value has passed it. A major
    /// stop, such as a labeled one, is taller as a tick.
    fn notch(&self, painter: &egui::Painter, x: f32, major: bool, color: egui::Color32) {
        let length = if major { NOTCH_MAJOR } else { NOTCH_MINOR };
        let direction = match self.placement() {
            NotchPlacement::Above => -1.0,
            NotchPlacement::On => 0.0,
            NotchPlacement::Below => 1.0,
        };
        let radius = if major { 4.0 } else { 3.4 };
        let half_height = match self.style.notch {
            NotchStyle::Tick => length * 0.5,
            NotchStyle::Pill => PILL.y * 0.5,
            NotchStyle::Square => radius * 0.75,
            _ => radius,
        };
        let y = self.thumb.y + direction * (self.notch_gap() + half_height);
        let center = pos2(x, y);
        match self.style.notch {
            NotchStyle::Pill => {
                painter.rect_filled(
                    Rect::from_center_size(center, PILL),
                    CONTROL_RADIUS - 2,
                    color,
                );
            }
            NotchStyle::Tick => {
                painter.line_segment(
                    [pos2(x, y - half_height), pos2(x, y + half_height)],
                    Stroke::new(1.5, color),
                );
            }
            NotchStyle::Dot => {
                painter.circle_filled(center, radius, color);
            }
            NotchStyle::Square => {
                let size = egui::Vec2::splat(radius * 1.5);
                painter.rect_filled(Rect::from_center_size(center, size), 0, color);
            }
            NotchStyle::Diamond | NotchStyle::Triangle => {
                let diamond = [
                    vec2(0.0, -radius),
                    vec2(radius, 0.0),
                    vec2(0.0, radius),
                    vec2(-radius, 0.0),
                ];
                let triangle = if direction > 0.0 {
                    [
                        vec2(0.0, -radius),
                        vec2(radius, radius),
                        vec2(-radius, radius),
                    ]
                } else {
                    [
                        vec2(-radius, -radius),
                        vec2(radius, -radius),
                        vec2(0.0, radius),
                    ]
                };
                let points = if self.style.notch == NotchStyle::Diamond {
                    &diamond[..]
                } else {
                    &triangle[..]
                };
                painter.add(egui::Shape::convex_polygon(
                    points.iter().map(|&offset| center + offset).collect(),
                    color,
                    Stroke::NONE,
                ));
            }
        }
    }

    fn paint(
        &self,
        ui: &Ui,
        surface: Surface,
        response: Option<&Response>,
        paint_stops: impl FnOnce(&egui::Painter, egui::Color32, egui::Color32),
    ) {
        if !ui.is_rect_visible(self.rect) {
            return;
        }
        let enabled = response.is_none_or(Response::enabled);
        let theme = ControlColors::of(ui);
        let painter = ui.painter();
        let y = self.thumb.y;
        let rail = Rect::from_min_max(
            pos2(self.travel.min - 2.5, y - 2.5),
            pos2(self.travel.max + 2.5, y + 2.5),
        )
        .intersect(self.rect);
        let idle = theme.slider_idle(surface);
        painter.rect_filled(rail, 2, idle);
        let track = ui
            .data(|data| data.get_temp::<TrackStyle>(TrackStyle::id()))
            .unwrap_or_default();
        let palette = crate::UiTokens::for_surface(ui, surface).theme;
        let origin = if track == TrackStyle::BipolarCenter {
            rail.center().x
        } else {
            rail.left()
        };
        if enabled {
            let active = Rect::from_min_max(
                pos2(origin.min(self.thumb.x), rail.top()),
                pos2(origin.max(self.thumb.x), rail.bottom()),
            );
            if track == TrackStyle::AudioGradient {
                let [safe, caution, peak] = palette.meter_zone_inks();
                let stops = [(0.0, safe), (0.60, safe), (0.86, caution), (1.0, peak)];
                let mut mesh = egui::Mesh::default();
                for &[(from, start), (to, end)] in stops.array_windows() {
                    let left = egui::lerp(rail.x_range(), from);
                    let right = egui::lerp(rail.x_range(), to);
                    let clipped = right.min(active.right());
                    if clipped > left {
                        let color = start.lerp_to_gamma(end, (clipped - left) / (right - left));
                        let i = mesh.vertices.len() as u32;
                        mesh.colored_vertex(pos2(left, rail.top()), start);
                        mesh.colored_vertex(pos2(clipped, rail.top()), color);
                        mesh.colored_vertex(pos2(clipped, rail.bottom()), color);
                        mesh.colored_vertex(pos2(left, rail.bottom()), start);
                        mesh.add_triangle(i, i + 1, i + 2);
                        mesh.add_triangle(i, i + 2, i + 3);
                    }
                }
                if !mesh.is_empty() {
                    painter.add(egui::Shape::mesh(mesh));
                }
            } else if active.is_positive() {
                painter.rect_filled(
                    active,
                    if track == TrackStyle::Percentage {
                        5
                    } else {
                        2
                    },
                    theme.primary,
                );
            }
        }
        if track == TrackStyle::BipolarCenter {
            painter.vline(
                origin,
                rail.expand(2.0).y_range(),
                Stroke::new(1.0, theme.text),
            );
        }
        paint_stops(painter, theme.primary, idle);
        let focused = response.is_some_and(|response| crate::visible_focus(ui, response));
        let fill = if !enabled {
            theme.muted_text
        } else if focused {
            theme.focus
        } else {
            theme.text
        };
        let size = (self.rect.height() * 0.38)
            .clamp(9.0, 14.0)
            .min(self.rect.width());
        let (shape, radius) = match self.style.thumb {
            ThumbStyle::Capsule => (vec2((size * 1.5).min(self.rect.width()), size), 255),
            ThumbStyle::Round => (vec2(size * 1.15, size * 1.15), 255),
            ThumbStyle::Bar => (vec2((size * 0.45).max(4.0), size * 1.6), 2),
            ThumbStyle::Diamond => (egui::Vec2::splat(size * 1.35), 0),
            ThumbStyle::Tick => (vec2(2.5, size * 1.45), 1),
        };
        let (hover, press) = response.map_or((0.0, 0.0), crate::pointer_state);
        let scale = 1.0 + hover * 0.14 + press * 0.08;
        let thumb = Rect::from_center_size(self.thumb, (shape * scale).min(self.rect.size()));
        let (fill, feedback) = crate::thumb_face(palette, fill, (hover, press));
        if focused {
            painter.rect_stroke(
                thumb.expand(2.0),
                6,
                Stroke::new(1.0, theme.focus),
                StrokeKind::Outside,
            );
        }
        if self.style.thumb == ThumbStyle::Diamond {
            painter.add(egui::Shape::convex_polygon(
                vec![
                    thumb.center_top(),
                    thumb.right_center(),
                    thumb.center_bottom(),
                    thumb.left_center(),
                ],
                fill,
                feedback,
            ));
        } else {
            painter.rect(thumb, radius, fill, feedback, StrokeKind::Inside);
        }
    }
}

fn slider_endpoints<T: Copy + PartialEq>(
    ui: &Ui,
    response: &mut Response,
    value: &mut T,
    range: RangeInclusive<T>,
) {
    if response.enabled() && response.has_focus() {
        let [home, end] = crate::consume_plain_keys(ui, [Key::Home, Key::End]);
        let next = if end {
            *range.end()
        } else if home {
            *range.start()
        } else {
            return;
        };
        if next != *value {
            *value = next;
            response.mark_changed();
            ui.ctx().request_repaint();
        }
    }
}

fn slider_input(ui: &mut Ui, slider: Slider<'_>, height: f32) -> Response {
    let themed = crate::UiTokens::configured(ui.ctx());
    let width = if themed {
        ui.available_width()
    } else {
        ui.available_width().min(320.0)
    };
    let height = if themed {
        ui.spacing().interact_size.y.max(height)
    } else {
        height
    };
    ui.scope(|ui| {
        ui.spacing_mut().slider_width = width;
        ui.spacing_mut().interact_size.y = height;
        let widgets = &mut ui.visuals_mut().widgets;
        widgets.noninteractive.bg_fill = egui::Color32::TRANSPARENT;
        widgets.noninteractive.fg_stroke = Stroke::NONE;
        for state in super::widget_states(widgets) {
            state.bg_fill = egui::Color32::TRANSPARENT;
            state.fg_stroke = Stroke::NONE;
        }
        ui.add(slider.show_value(false).trailing_fill(false).handle_shape(
            egui::style::HandleShape::Rect {
                aspect_ratio: HANDLE_ASPECT,
            },
        ))
    })
    .inner
    .on_hover_and_drag_cursor(egui::CursorIcon::ResizeHorizontal)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slider_curves_round_trip_and_validate_the_range() {
        let range = -10.0..=10.0;
        assert!(!SliderScale::Logarithmic.supports(&range));
        assert!(!SliderScale::Power(0.0).supports(&range));
        assert!(!SliderScale::Exponential(f32::NAN).supports(&range));
        assert!(!SliderScale::Linear.supports(&RangeInclusive::new(10.0, -10.0)));
        assert_eq!(SliderScale::Power(2.0).value_fraction(0.5), 0.25);
        assert!(SliderScale::Exponential(3.0).value_fraction(0.5) < 0.5);
        for scale in [
            SliderScale::Power(2.0),
            SliderScale::Exponential(3.0),
            SliderScale::Exponential(-3.0),
        ] {
            assert!(scale.supports(&range));
            for position in [0.0, 0.25, 0.5, 0.75, 1.0] {
                assert!((scale.position(scale.value_fraction(position)) - position).abs() < 1e-6);
            }
        }
    }

    #[test]
    fn slider_notch_placement_paints_on_either_side_and_restores_scope() {
        let context = egui::Context::default();
        for placement in [
            NotchPlacement::Above,
            NotchPlacement::On,
            NotchPlacement::Below,
        ] {
            let mut rail_y = 0.0;
            let output = context.run_ui(egui::RawInput::default(), |ui| {
                let (_, rect) = ui.allocate_space(vec2(180.0, 22.0));
                rail_y = rect.center().y;
                SliderStyle::scope(
                    ui,
                    SliderStyle {
                        notch: NotchStyle::Dot,
                        ..SliderStyle::default()
                    },
                    |ui| {
                        placement.scope(ui, |ui| {
                            let track = SliderTrack::new(ui, rect, 0.5);
                            track.notch(ui.painter(), rect.center().x, true, egui::Color32::RED);
                        });
                        assert_eq!(
                            SliderTrack::new(ui, rect, 0.5).placement(),
                            NotchPlacement::On
                        );
                    },
                );
            });
            let center = output
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    egui::Shape::Circle(circle) if circle.fill == egui::Color32::RED => {
                        Some(circle.center)
                    }
                    _ => None,
                })
                .expect("the notch is painted as a dot");
            match placement {
                NotchPlacement::Above => assert!(center.y < rail_y),
                NotchPlacement::On => assert_eq!(center.y, rail_y),
                NotchPlacement::Below => assert!(center.y > rail_y),
            }
            output.drop_without_applying_deltas();
        }
    }

    /// The slider thumb among painted shapes: the one rectangle of its size.
    fn slider_thumb(shapes: &[egui::epaint::ClippedShape]) -> &egui::epaint::RectShape {
        shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Rect(thumb) if thumb.rect.size() == vec2(13.5, 9.0) => Some(thumb),
                _ => None,
            })
            .expect("a slider thumb is painted")
    }

    #[test]
    fn stepped_encoder_wraps_in_both_directions_and_pan_clamps() {
        assert_eq!(rotary_value(360.0, &(0.0..=360.0), Some(5.0), true), 0.0);
        assert_eq!(rotary_value(-5.0, &(0.0..=360.0), Some(5.0), true), 355.0);
        assert_eq!(
            rotary_value(-53.0, &(-50.0..=50.0), Some(1.0), false),
            -50.0
        );
    }

    fn input(width: f32, events: Vec<egui::Event>) -> egui::RawInput {
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(width, 240.0))),
            events,
            ..Default::default()
        }
    }

    #[test]
    fn tonal_slider_thumb_uses_the_accent_and_one_point_outline_on_hover() {
        let ctx = egui::Context::default();
        crate::UiTokens::install(&ctx, crate::ThemeMode::Dark, crate::Density::Compact);
        let tokens = crate::UiTokens::resolve(&ctx);
        let frame = |events| {
            ctx.run_ui(input(250.0, events), |ui| {
                tokens.scope(ui, None, |ui, _| {
                    continuous_slider(ui, Surface::Panel, &mut 0.5, 0.0..=1.0);
                });
            })
        };
        let idle = frame(vec![]);
        let point = idle.shapes.iter().find_map(|shape| match &shape.shape {
            egui::Shape::Rect(rect)
                if rect.fill == tokens.theme.text && (8.0..15.0).contains(&rect.rect.height()) =>
            {
                Some(rect.rect.center())
            }
            _ => None,
        });
        idle.drop_without_applying_deltas();
        let point = point.expect("idle slider thumb");
        let hovered = frame(vec![egui::Event::PointerMoved(point)]);
        let outlined_thumb = hovered.shapes.iter().any(|shape| {
            matches!(&shape.shape, egui::Shape::Rect(rect) if rect.rect.center().distance(point) < 0.5
                && rect.fill == tokens.theme.primary && (rect.stroke.width - 1.0).abs() < 0.01)
        });
        hovered.drop_without_applying_deltas();
        assert!(outlined_thumb);
    }

    #[test]
    fn groups_slide_one_highlight_and_respect_zero_motion() {
        for options in [
            &[(0, "Names only"), (1, "Node cards")][..],
            &[(0, "Dots"), (1, "Lines"), (2, "Hidden")][..],
            &[(0, "A"), (1, "B"), (2, "C"), (3, "D")][..],
            &[(0, "1"), (1, "2"), (2, "3"), (3, "4"), (4, "5")][..],
        ] {
            let ctx = egui::Context::default();
            let last = options.last().unwrap().0;
            let frame = |time, mut selected, duration| {
                let mut highlight_fill = egui::Color32::TRANSPARENT;
                let output = ctx.run_ui(
                    egui::RawInput {
                        time: Some(time),
                        ..input(280.0, vec![])
                    },
                    |ui| {
                        ui.style_mut().animation_time = duration;
                        let theme = ControlColors::of(ui);
                        highlight_fill = theme.inset.lerp_to_gamma(theme.primary, 0.21);
                        let label = ui.label("Options");
                        let _ = segmented(ui, Surface::Panel, &label, &mut selected, options);
                    },
                );
                let centers = output
                    .shapes
                    .iter()
                    .filter_map(|shape| match &shape.shape {
                        egui::Shape::Rect(rect) if rect.fill == highlight_fill => {
                            Some(rect.rect.center().x)
                        }
                        _ => None,
                    })
                    .collect::<Vec<_>>();
                output.drop_without_applying_deltas();
                assert_eq!(centers.len(), 1);
                centers[0]
            };
            let left = frame(0.0, 0, 0.2);
            frame(0.02, last, 0.2);
            let middle = frame(0.10, last, 0.2);
            let right = frame(0.30, last, 0.2);
            assert!(left < middle && middle < right);
            assert_eq!(frame(0.33, 0, 0.0), left);
        }
    }

    #[test]
    fn hovering_the_destination_does_not_paint_a_second_segment_pill() {
        let ctx = egui::Context::default();
        crate::UiTokens::install(&ctx, crate::ThemeMode::Dark, crate::Density::Compact);
        let frame = |time, mut selected, events| {
            ctx.run_ui(
                egui::RawInput {
                    time: Some(time),
                    ..input(400.0, events)
                },
                |ui| {
                    let label = ui.label("Bands");
                    segmented(
                        ui,
                        Surface::Panel,
                        &label,
                        &mut selected,
                        &[(0, "Low"), (1, "Low mid"), (2, "High mid"), (3, "High")],
                    );
                },
            )
        };
        let initial = frame(0.0, 0, vec![]);
        let destination = orange_testkit::ui::text_center(&initial.shapes, "High").unwrap();
        let theme = crate::UiTokens::resolve(&ctx).theme;
        let highlight = theme.surface_elevated.lerp_to_gamma(theme.primary, 0.21);
        let pill_height = initial
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Rect(rect) if rect.fill == highlight => Some(rect.rect.height()),
                _ => None,
            })
            .unwrap();
        initial.drop_without_applying_deltas();
        frame(0.02, 3, vec![egui::Event::PointerMoved(destination)]).drop_without_applying_deltas();
        let moving = frame(0.10, 3, vec![]);
        let pills = moving
            .shapes
            .iter()
            .filter(|shape| {
                matches!(&shape.shape, egui::Shape::Rect(rect)
                if rect.fill.is_opaque() && (rect.rect.height() - pill_height).abs() < 0.5)
            })
            .count();
        moving.drop_without_applying_deltas();
        assert_eq!(pills, 1);
    }

    #[test]
    fn segmented_wraps_and_arrow_keys_move_the_single_selection() {
        let ctx = egui::Context::default();
        let mut selected = 0;
        let mut frame = |width, events| {
            let mut rect = Rect::NOTHING;
            let mut fill = egui::Color32::TRANSPARENT;
            let output = ctx.run_ui(input(width, events), |ui| {
                let theme = crate::UiTokens::for_surface(ui, Surface::Panel).theme;
                fill = theme.surface_elevated.lerp_to_gamma(theme.primary, 0.21);
                let label = ui.label("Grid type");
                rect = segmented(
                    ui,
                    Surface::Panel,
                    &label,
                    &mut selected,
                    &[(0, "Dots"), (1, "Lines"), (2, "Hidden")],
                )
                .rect;
            });
            let indicators = output.shapes.iter().filter(|shape| {
                matches!(&shape.shape, egui::Shape::Rect(rect) if rect.fill == fill && rect.stroke.is_empty())
            }).count();
            assert_eq!(indicators, 1);
            output.drop_without_applying_deltas();
            (rect, selected)
        };
        let (narrow, _) = frame(90.0, vec![]);
        let (wide, _) = frame(240.0, vec![]);
        assert!(narrow.height() > wide.height() * 2.0);
        assert!(narrow.width() <= 90.5);
        let pos = wide.center();
        frame(240.0, vec![egui::Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            frame(
                240.0,
                vec![egui::Event::PointerButton {
                    pos,
                    pressed,
                    button: egui::PointerButton::Primary,
                    modifiers: egui::Modifiers::NONE,
                }],
            );
        }
        assert_eq!(frame(240.0, vec![]).1, 1);
        assert_eq!(
            frame(
                240.0,
                vec![egui::Event::Key {
                    key: Key::ArrowRight,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                }]
            )
            .1,
            2
        );
    }

    #[test]
    fn continuous_marked_slider_keeps_free_values_between_guides() {
        let ctx = egui::Context::default();
        let mut zoom = 1.37;
        let mut rect = Rect::NOTHING;
        ctx.run_ui(input(240.0, vec![]), |ui| {
            rect = continuous_marked_slider(
                ui,
                Surface::Dialog,
                &mut zoom,
                0.20..=1.75,
                &[0.193548, 0.516129, 1.0],
            )
            .rect;
        })
        .drop_without_applying_deltas();
        assert_eq!(zoom, 1.37);
        assert!(rect.width() > 0.0);
    }

    #[test]
    fn guided_slider_supports_free_strict_notches_and_values() {
        let ctx = egui::Context::default();
        let guides = [
            SliderGuide {
                fraction: 0.0,
                label: "0",
            },
            SliderGuide {
                fraction: 0.5,
                label: "50",
            },
            SliderGuide {
                fraction: 1.0,
                label: "100",
            },
        ];
        let mut free = 37.0;
        let mut strict = 50.0;
        ctx.run_ui(input(240.0, vec![]), |ui| {
            let _ = guided_slider(
                ui,
                Surface::Panel,
                &mut free,
                0.0..=100.0,
                SliderBehavior::Free,
                SliderMarks::NotchesAndValues,
                &guides,
            );
            let _ = guided_slider(
                ui,
                Surface::Panel,
                &mut strict,
                0.0..=100.0,
                SliderBehavior::Step(25.0),
                SliderMarks::Notches,
                &guides,
            );
        })
        .drop_without_applying_deltas();
        assert_eq!(free, 37.0);
        assert_eq!(strict, 50.0);
    }

    #[test]
    fn logarithmic_slider_paints_a_full_rail_and_uses_a_geometric_midpoint() {
        let ctx = egui::Context::default();
        let mut value = 20_000.0;
        let mut frame = |events| {
            let mut rect = Rect::NOTHING;
            let out = ctx.run_ui(input(240.0, events), |ui| {
                rect = logarithmic_slider(ui, Surface::Card, &mut value, 20.0..=20_000.0).rect;
            });
            let has_rail = out.shapes.iter().any(|shape| {
                matches!(&shape.shape, egui::Shape::Rect(rail)
                    if rail.rect.width() > rect.width() * 0.9
                        && rail.rect.height() == 5.0
                        && rail.fill != egui::Color32::TRANSPARENT)
            });
            out.drop_without_applying_deltas();
            (rect, value, has_rail)
        };
        let (rect, start, visible) = frame(vec![]);
        assert!(visible && start == 20_000.0);
        let pos = rect.center();
        frame(vec![egui::Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            frame(vec![egui::Event::PointerButton {
                pos,
                pressed,
                button: egui::PointerButton::Primary,
                modifiers: egui::Modifiers::NONE,
            }]);
        }
        let (_, value, visible) = frame(vec![]);
        assert!(visible && (value - 632.46).abs() < 1.0, "{value}");
    }

    #[test]
    fn continuous_drag_uses_values_between_the_stepped_stops() {
        let ctx = egui::Context::default();
        let mut continuous = 4.0;
        let mut stepped = 4;
        let mut frame = |events| {
            let mut rect = Rect::NOTHING;
            ctx.run_ui(input(240.0, events), |ui| {
                rect = continuous_slider(ui, Surface::Panel, &mut continuous, 4.0..=16.0).rect;
                let _ = stepped_slider(
                    ui,
                    Surface::Panel,
                    &mut stepped,
                    4..=17,
                    NonZeroU16::new(4).unwrap(),
                    StepLabels::Hidden,
                );
            })
            .drop_without_applying_deltas();
            (rect, continuous, stepped)
        };
        let rect = frame(vec![]).0;
        let pos = pos2(rect.left() + rect.width() * 0.44, rect.center().y);
        frame(vec![egui::Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            frame(vec![egui::Event::PointerButton {
                pos,
                pressed,
                button: egui::PointerButton::Primary,
                modifiers: egui::Modifiers::NONE,
            }]);
        }
        let (_, value, tick) = frame(vec![]);
        assert!(value > 8.2 && value < 10.0, "{value}");
        assert_eq!(tick, 4);
    }

    #[test]
    fn stepped_slider_centers_pill_stops_on_the_rail_and_keeps_labels_optional() {
        for labels in [StepLabels::Hidden, StepLabels::Values] {
            let ctx = egui::Context::default();
            let mut value = 24;
            let mut rect = Rect::NOTHING;
            let mut colors = None;
            let output = ctx.run_ui(input(200.0, vec![]), |ui| {
                let theme = ControlColors::of(ui);
                colors = Some((
                    theme.primary,
                    crate::theme::ensure_contrast(
                        theme.panel.lerp_to_gamma(theme.text, 0.23),
                        theme.panel,
                        crate::theme::UI_CONTRAST,
                    ),
                ));
                rect = stepped_slider(
                    ui,
                    Surface::Panel,
                    &mut value,
                    12..=48,
                    NonZeroU16::new(12).unwrap(),
                    labels,
                )
                .rect;
            });
            let track = output
                .shapes
                .iter()
                .filter_map(|shape| match &shape.shape {
                    egui::Shape::Rect(stop) if stop.rect.size() == vec2(10.5, 7.0) => {
                        assert_eq!(stop.stroke, Stroke::NONE);
                        Some((stop.rect.center(), stop.fill))
                    }
                    _ => None,
                })
                .collect::<Vec<_>>();
            assert_eq!(track.len(), 4);
            assert!(
                track
                    .iter()
                    .all(|(p, _)| (p.y - rect.center().y).abs() < 0.01)
            );
            let (active, idle) = colors.unwrap();
            assert_eq!(
                track.iter().map(|(_, fill)| *fill).collect::<Vec<_>>(),
                [active, active, idle, idle]
            );
            let thumb = slider_thumb(&output.shapes);
            assert_eq!(thumb.rect.center().y, rect.center().y);
            assert!((thumb.rect.center().x - track[1].0.x).abs() < 0.01);
            let values = output
                .shapes
                .iter()
                .filter_map(|shape| match &shape.shape {
                    egui::Shape::Text(text) => {
                        assert!((text.pos.y - rect.center().y - 7.0).abs() < 0.01);
                        Some(text.galley.text())
                    }
                    _ => None,
                })
                .collect::<Vec<_>>();
            match labels {
                StepLabels::Hidden => assert!(values.is_empty()),
                StepLabels::Values => assert_eq!(values, ["12", "24", "36", "48"]),
            }
            output.drop_without_applying_deltas();
        }
    }

    #[test]
    fn tick_notches_sit_under_the_rail_with_labels_below_them() {
        for labels in [StepLabels::Hidden, StepLabels::Values] {
            let ctx = egui::Context::default();
            let mut value = 24;
            let mut rect = Rect::NOTHING;
            let mut colors = None;
            let output = ctx.run_ui(input(200.0, vec![]), |ui| {
                let theme = ControlColors::of(ui);
                colors = Some((
                    theme.primary,
                    crate::theme::ensure_contrast(
                        theme.panel.lerp_to_gamma(theme.text, 0.23),
                        theme.panel,
                        crate::theme::UI_CONTRAST,
                    ),
                ));
                let tick = SliderStyle {
                    notch: NotchStyle::Tick,
                    ..SliderStyle::default()
                };
                rect = SliderStyle::scope(ui, tick, |ui| {
                    stepped_slider(
                        ui,
                        Surface::Panel,
                        &mut value,
                        12..=48,
                        NonZeroU16::new(12).unwrap(),
                        labels,
                    )
                })
                .rect;
            });
            let track = output
                .shapes
                .iter()
                .filter_map(|shape| match &shape.shape {
                    egui::Shape::LineSegment { points, stroke }
                        if (points[0].y - rect.center().y - NOTCH_GAP).abs() < 0.01 =>
                    {
                        assert_eq!(points[0].x, points[1].x, "a notch is vertical");
                        Some((points[0], stroke.color))
                    }
                    _ => None,
                })
                .collect::<Vec<_>>();
            assert_eq!(track.len(), 4);
            let (active, idle) = colors.unwrap();
            assert_eq!(
                track.iter().map(|(_, fill)| *fill).collect::<Vec<_>>(),
                [active, active, idle, idle]
            );
            let thumb = slider_thumb(&output.shapes);
            assert_eq!(thumb.rect.center().y, rect.center().y);
            assert!((thumb.rect.center().x - track[1].0.x).abs() < 0.01);
            let values = output
                .shapes
                .iter()
                .filter_map(|shape| match &shape.shape {
                    egui::Shape::Text(text) => {
                        assert!(
                            (text.pos.y - rect.center().y - (NOTCH_GAP + NOTCH_MAJOR + 2.0)).abs()
                                < 0.01
                        );
                        Some(text.galley.text())
                    }
                    _ => None,
                })
                .collect::<Vec<_>>();
            match labels {
                StepLabels::Hidden => assert!(values.is_empty()),
                StepLabels::Values => assert_eq!(values, ["12", "24", "36", "48"]),
            }
            output.drop_without_applying_deltas();
        }
    }

    #[test]
    fn horizontal_notebook_overflows_to_a_fixed_height_menu() {
        let ctx = egui::Context::default();
        let mut selected = 0;
        let mut rects = Vec::new();
        let mut has_overflow = false;
        let mut ellipsis_width = None;
        let mut frame = |width| {
            let output = ctx.run_ui(input(width, vec![]), |ui| {
                let response = notebook_styled(
                    ui,
                    Surface::Panel,
                    NotebookOrientation::Horizontal,
                    NotebookPadding::Comfortable,
                    &mut selected,
                    &[
                        (0, "Nodes"),
                        (1, "Variables"),
                        (2, "Connections"),
                        (3, "Types"),
                    ],
                );
                rects.push(response.rect);
            });
            has_overflow |= output.shapes.iter().any(|shape| {
                matches!(&shape.shape, egui::Shape::Text(text) if text.galley.text() == "…")
            });
            ellipsis_width =
                ellipsis_width.or(output.shapes.iter().find_map(|shape| match &shape.shape {
                    egui::Shape::Text(text) if text.galley.text() == "…" => {
                        Some(text.galley.size().x)
                    }
                    _ => None,
                }));
            output.drop_without_applying_deltas();
        };
        frame(180.0);
        frame(420.0);
        assert!(has_overflow);
        assert!(ellipsis_width.is_some_and(|width| width > 0.0 && width < 30.0));
        assert!(rects.iter().all(|rect| rect.height() <= 38.0));

        selected = 3;
        let output = ctx.run_ui(input(180.0, vec![]), |ui| {
            let _ = notebook_styled(
                ui,
                Surface::Panel,
                NotebookOrientation::Horizontal,
                NotebookPadding::Comfortable,
                &mut selected,
                &[
                    (0, "Nodes"),
                    (1, "Variables"),
                    (2, "Connections"),
                    (3, "Types"),
                ],
            );
        });
        let types_drawn = output.shapes.iter().any(|shape| {
            matches!(&shape.shape, egui::Shape::Text(text) if text.galley.text() == "Types")
        });
        output.drop_without_applying_deltas();
        assert!(types_drawn || has_overflow);
    }

    #[test]
    fn notebook_and_search_fit_the_visible_dock_during_resize() {
        let ctx = egui::Context::default();
        let mut selected = 2;
        let mut query = "frequency".to_owned();
        for visible_width in [243.0, 180.0, 110.0, 265.0] {
            let mut bounds = None;
            let output = ctx.run_ui(input(280.0, vec![]), |ui| {
                let mut pane = ui.available_rect_before_wrap();
                pane.max.x = pane.left() + visible_width;
                let mut dock = crate::layout::clipped_child(
                    ui,
                    egui::UiBuilder::new().id_salt("dock"),
                    pane,
                    pane,
                );
                let ui = &mut dock;
                let notebook = notebook_flex(
                    ui,
                    Surface::Panel,
                    NotebookOrientation::Horizontal,
                    NotebookPadding::Compact,
                    &mut selected,
                    &[
                        (0, "Nodos"),
                        (1, "Variables"),
                        (2, "Conexiones"),
                        (3, "Tipos"),
                    ],
                );
                let search = crate::search(
                    ui,
                    "resize-test",
                    &mut query,
                    "Search",
                    egui::Atom::from("+"),
                    "Clear",
                    None,
                );
                bounds = Some((notebook.rect, search.rect));
            });
            output.drop_without_applying_deltas();
            let (notebook, search) = bounds.unwrap();
            for rect in [notebook, search] {
                assert!(
                    rect.right() <= visible_width,
                    "{rect:?} exceeds {visible_width}"
                );
            }
            assert!(search.top() >= notebook.bottom());
            assert!((notebook.width() - visible_width).abs() < 0.5);
            assert_eq!(selected, 2);
        }
    }

    #[test]
    fn knob_visits_steps_with_arrow_keys_and_paints_marks() {
        let ctx = egui::Context::default();
        let mut value = 0.0;
        let mut frame = |events| {
            let mut rect = Rect::NOTHING;
            ctx.run_ui(input(120.0, events), |ui| {
                rect = knob(
                    ui,
                    Surface::Panel,
                    &mut value,
                    -12.0..=12.0,
                    Some(1.0),
                    &[-12.0_f32 / 24.0 + 0.5, 0.5, 12.0_f32 / 24.0 + 0.5],
                )
                .rect;
            })
            .drop_without_applying_deltas();
            rect
        };
        let rect = frame(vec![]);
        let pos = rect.center();
        frame(vec![egui::Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            frame(vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            }]);
        }
        frame(vec![egui::Event::Key {
            key: Key::ArrowRight,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }]);
        assert!(rect.width() >= 44.0);
        assert_eq!(value, 1.0);
    }

    /// A dial with almost no room, as on a first layout pass, draws nothing rather than
    /// laying out text at a negative size.
    #[test]
    fn a_dial_with_no_room_paints_nothing_and_never_panics() {
        let ctx = egui::Context::default();
        for (width, diameter) in [(4.0, None), (300.0, Some(6.0)), (30.0, Some(30.0))] {
            let mut value = 150.0;
            ctx.run_ui(input(width, vec![]), |ui| {
                let _ = dial(
                    ui,
                    Surface::Card,
                    &mut value,
                    0.0..=10_000.0,
                    Some(1.0),
                    DialFace {
                        caption: "Reset margin",
                        unit: "ms",
                        diameter,
                    },
                );
            })
            .drop_without_applying_deltas();
        }
    }

    #[test]
    fn cyclic_rotary_remains_finite_when_the_step_is_subnormal() {
        let next = rotary_value(f32::MAX, &(-10.0..=10.0), Some(f32::from_bits(1)), true);
        assert!((-10.0..=10.0).contains(&next));
    }

    /// Ctrl (Command on macOS) drags a hundred times finer, so a wide range reaches
    /// every step.
    #[test]
    fn a_precise_drag_moves_a_wide_dial_by_single_steps() {
        let ctx = egui::Context::default();
        let mut value = 0.0;
        let mut frame = |events| {
            let mut rect = Rect::NOTHING;
            ctx.run_ui(input(240.0, events), |ui| {
                rect = dial(
                    ui,
                    Surface::Panel,
                    &mut value,
                    0.0..=10_000.0,
                    Some(1.0),
                    DialFace::default(),
                )
                .rect;
            })
            .drop_without_applying_deltas();
            (rect, value)
        };
        let pos = frame(vec![]).0.center();
        frame(vec![
            egui::Event::ModifiersChanged(egui::Modifiers::COMMAND),
            egui::Event::PointerMoved(pos),
        ]);
        frame(vec![egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::COMMAND,
        }]);
        for delta in 1u8..=4 {
            frame(vec![egui::Event::PointerMoved(
                pos + vec2(f32::from(delta) * 10.0, 0.0),
            )]);
        }
        // Forty points at a hundredth of 10,000 per 200 points: twenty units, where a
        // plain drag would have moved 2,000.
        assert_eq!(frame(vec![]).1, 20.0);
    }

    #[test]
    fn stepped_knob_accumulates_small_relative_drags_without_jumping() {
        let ctx = egui::Context::default();
        let mut value = 0.0;
        let mut frame = |events| {
            let mut rect = Rect::NOTHING;
            ctx.run_ui(input(240.0, events), |ui| {
                rect = knob(ui, Surface::Panel, &mut value, -12.0..=12.0, Some(1.0), &[]).rect;
            })
            .drop_without_applying_deltas();
            (rect, value)
        };
        let pos = frame(vec![]).0.center();
        frame(vec![egui::Event::PointerMoved(pos)]);
        let (_, value) = frame(vec![egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        }]);
        assert_eq!(value, 0.0);
        for delta in 1u8..=30 {
            frame(vec![egui::Event::PointerMoved(
                pos + vec2(f32::from(delta), 0.0),
            )]);
        }
        assert!((3.0..=5.0).contains(&frame(vec![]).1));
    }

    #[test]
    fn stepped_slider_keyboard_visits_each_stop_and_keeps_the_range_aligned() {
        let ctx = egui::Context::default();
        let mut selected = 4;
        let mut frame = |events, focus| {
            ctx.run_ui(input(240.0, events), |ui| {
                let slider = stepped_slider(
                    ui,
                    Surface::Panel,
                    &mut selected,
                    4..=17,
                    NonZeroU16::new(4).unwrap(),
                    StepLabels::Hidden,
                );
                if focus {
                    slider.request_focus();
                }
            })
            .drop_without_applying_deltas();
            selected
        };
        assert_eq!(frame(vec![], true), 4);
        let endpoint = |key| egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        assert_eq!(frame(vec![endpoint(Key::End)], false), 16);
        assert_eq!(frame(vec![endpoint(Key::Home)], false), 4);
        for expected in [8, 12, 16, 16] {
            assert_eq!(
                frame(
                    vec![egui::Event::Key {
                        key: Key::ArrowRight,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers: egui::Modifiers::NONE,
                    }],
                    false
                ),
                expected
            );
            frame(
                vec![egui::Event::Key {
                    key: Key::ArrowRight,
                    physical_key: None,
                    pressed: false,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                }],
                false,
            );
        }
    }
}
