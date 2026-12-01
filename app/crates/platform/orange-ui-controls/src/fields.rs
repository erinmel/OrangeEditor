//! Input composition for hosts that provide labels and validation.
use egui::{Atom, AtomExt as _, Id, Rect, Response, Ui, WidgetAtom};

use crate::{Surface, UiTokens};

/// Focuses a text edit and selects its entire value. Call after drawing the edit.
pub fn focus_and_select_all(response: &Response, value: &str) {
    use egui::text::{CCursor, CCursorRange};
    response.request_focus();
    if let Some(mut state) = egui::text_edit::TextEditState::load(&response.ctx, response.id) {
        state.cursor.set_char_range(Some(CCursorRange::two(
            CCursor::new(0),
            CCursor::new(value.chars().count()),
        )));
        state.store(&response.ctx, response.id);
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Validation<'a> {
    #[default]
    Default,
    Info(&'a str),
    Warning(&'a str),
    Error(&'a str),
}

/// A caller-owned validation rule. Messages are localized by the host.
#[derive(Clone, Copy, Debug)]
pub struct TextRule<'a> {
    pub accepts: fn(&str) -> bool,
    pub failure: Validation<'a>,
}

/// Returns the first failing error, then warning, then informational rule.
pub fn validate_text<'a>(value: &str, rules: &[TextRule<'a>]) -> Validation<'a> {
    let mut result = Validation::Default;
    for rule in rules {
        let priority = |validation| match validation {
            Validation::Default => 0,
            Validation::Info(_) => 1,
            Validation::Warning(_) => 2,
            Validation::Error(_) => 3,
        };
        if priority(rule.failure) > priority(result) && !(rule.accepts)(value) {
            result = rule.failure;
            if matches!(result, Validation::Error(_)) {
                break;
            }
        }
    }
    result
}

/// Masks a field's text, with a reveal toggle when `revealed` is given.
#[derive(Debug)]
pub struct Secret<'a> {
    /// The host's reveal state; `None` keeps the text masked with no toggle.
    pub revealed: Option<&'a mut bool>,
    pub reveal_label: &'a str,
    pub hide_label: &'a str,
}

/// The single-line field every text, search and password input is built on.
///
/// [`crate::text_field`] and [`crate::search`] are shorthands for common setups; this
/// struct adds icons, a clear action, masking, limits, a counter and validation.
#[derive(Debug, Default)]
pub struct TextField<'a> {
    pub placeholder: &'a str,
    /// The accessible name, for a field without a visible label that names it.
    pub label: Option<&'a str>,
    pub leading: Option<Atom<'a>>,
    pub trailing: Option<Atom<'a>>,
    /// Shows a clear action, with this name, while the field has text.
    pub clear_label: Option<&'a str>,
    pub char_limit: Option<usize>,
    pub counter_label: Option<&'a str>,
    pub validation: Validation<'a>,
    pub secret: Option<Secret<'a>>,
    /// The surface the field sits on; `None` is a panel.
    pub surface: Option<Surface>,
    /// Preferred width, capped by the parent. `None` fills a bounded row and
    /// uses the host's text-edit width in an unbounded layout.
    pub width: Option<f32>,
    /// Fully rounded ends, as search fields use.
    pub pill: bool,
}

impl TextField<'_> {
    pub fn show(self, ui: &mut Ui, id: Id, value: &mut String) -> Response {
        let validation = self.validation;
        self.show_with_validation(ui, id, value, |_, _| validation)
    }

    /// Validates the edited value in the same frame, including clear actions.
    pub fn show_with_validation<'a>(
        self,
        ui: &mut Ui,
        id: Id,
        value: &mut String,
        validate: impl FnOnce(&str, &Response) -> Validation<'a>,
    ) -> Response {
        let width = crate::layout::fill_width(ui, self.width);
        crate::layout::bounded_width(ui, width, |ui| {
            self.show_column(ui, id, value, validate, width)
        })
        .inner
    }

    #[allow(clippy::too_many_lines)]
    fn show_column<'a>(
        self,
        ui: &mut Ui,
        id: Id,
        value: &mut String,
        validate: impl FnOnce(&str, &Response) -> Validation<'a>,
        width: f32,
    ) -> Response {
        let surface = self.surface.unwrap_or(Surface::Panel);
        let tokens = UiTokens::for_surface(ui, surface);
        let palette = tokens.theme;
        let colors = crate::ControlColors::of(ui);
        let height = crate::single_line_height(ui);
        let gap = tokens.density.spacing().sm;
        let radius = if self.pill {
            palette.radii().radius_pill
        } else {
            palette.radii().radius_md
        };
        let clear = self.clear_label.filter(|_| !value.is_empty());
        let (revealed, secret_labels) = match self.secret {
            Some(Secret {
                revealed,
                reveal_label,
                hide_label,
            }) => (revealed, Some((reveal_label, hide_label))),
            None => (None, None),
        };
        let masked = secret_labels.is_some() && !revealed.as_deref().copied().unwrap_or(false);
        let count = u8::from(self.leading.is_some())
            + u8::from(self.trailing.is_some())
            + u8::from(clear.is_some())
            + u8::from(revealed.is_some());
        let margin = (width * 0.1).clamp(0.0, 9.0) as i8;
        let inner_width = (width - f32::from(margin) * 2.0).max(0.0);
        let min_text_width = 24.0_f32.min(inner_width * 0.6);
        let per_icon = (inner_width - min_text_width) / f32::from(count.max(1));
        let gap = gap.min((per_icon - 12.0).max(0.0));
        let icon_width = (height * 0.72).min(per_icon - gap);
        let text_width = inner_width - f32::from(count) * (icon_width + gap);
        let frame = crate::input_frame(ui, surface, radius)
            .inner_margin(egui::Margin::symmetric(margin, 0));
        let idle_stroke = frame.stroke;
        let frame = frame.stroke(egui::Stroke::NONE);
        let mut body = frame.begin(ui);
        let field = {
            let ui = &mut body.content_ui;
            ui.spacing_mut().item_spacing.x = gap;
            ui.spacing_mut().interact_size.y = height;
            let row_size = egui::vec2(inner_width, height);
            let layout = egui::Layout::left_to_right(egui::Align::Center);
            ui.allocate_ui_with_layout(row_size, layout, |ui| {
                let icon = |ui: &mut Ui, atom: Atom<'_>| {
                    let slot = egui::vec2(icon_width, height);
                    let max_size = atom.max_size.min(slot);
                    WidgetAtom::new(atom.atom_max_size(max_size).atom_shrink(true))
                        .min_size(slot)
                        .max_size(slot)
                        .align2(egui::Align2::CENTER_CENTER)
                        .wrap_mode(egui::TextWrapMode::Truncate)
                        .fallback_text_color(colors.muted_text)
                        .show(ui);
                };
                if let Some(lead) = self.leading {
                    icon(ui, lead);
                }
                let mut field = ui.add(
                    egui::TextEdit::singleline(value)
                        .id(id)
                        .password(masked)
                        .hint_text(egui::RichText::new(self.placeholder).color(
                            // Muted, but still readable on the field in every theme.
                            crate::theme::ensure_contrast(
                                colors.muted_text,
                                colors.inset,
                                crate::theme::TEXT_CONTRAST,
                            ),
                        ))
                        .text_color(colors.text)
                        .char_limit(self.char_limit.unwrap_or(usize::MAX))
                        .frame(egui::Frame::NONE)
                        .margin(egui::Margin::ZERO)
                        .min_size(egui::vec2(0.0, height))
                        .desired_width(text_width)
                        .align(egui::Align2::LEFT_CENTER),
                );
                if let Some(name) = self
                    .label
                    .or((!self.placeholder.is_empty()).then_some(self.placeholder))
                {
                    field = field.accessible_name(name);
                }
                if let Some(trail) = self.trailing {
                    icon(ui, trail);
                }
                if let Some(name) = clear {
                    let remove =
                        crate::icon_button(ui, icon_width, None, None, crate::paint_clear_icon)
                            .accessible_name(name)
                            .on_hover_text(name);
                    if remove.clicked() {
                        value.clear();
                        field.mark_changed();
                        field.request_focus();
                    }
                }
                if let (Some(shown), Some((reveal, hide))) = (revealed, secret_labels) {
                    let name = if *shown { hide } else { reveal };
                    let toggle = ui
                        .scope(|ui| {
                            let inset = (height * 0.15).min(icon_width * 0.25);
                            ui.spacing_mut().interact_size.y = height - 2.0 * inset;
                            crate::icon_button(ui, icon_width, None, None, |ui, rect, ink| {
                                paint_eye(ui, rect.shrink(inset * 0.4), ink, *shown);
                            })
                            .on_hover_text(name)
                        })
                        .inner;
                    toggle.widget_info(|| {
                        egui::WidgetInfo::selected(egui::Role::CheckBox, true, *shown, name)
                    });
                    if toggle.clicked() {
                        *shown = !*shown;
                    }
                }
                field
            })
            .inner
        };
        let validation = validate(value, &field);
        let invalid = matches!(validation, Validation::Error(_));
        let (fill, _) = crate::interaction_face(ui, &field, frame.fill, colors.muted_text);
        body.frame.fill = fill;
        let rect = body.end(ui).rect;
        let focused = field.has_focus();
        if focused {
            ui.painter()
                .rect_stroke(rect, radius, palette.focus_ring, egui::StrokeKind::Inside);
        }
        let outline = if invalid {
            egui::Stroke::new(1.0, palette.danger)
        } else {
            idle_stroke
        };
        if !outline.is_empty() && (!focused || invalid) {
            let inset = if focused {
                palette.focus_ring.width
            } else {
                0.0
            };
            ui.painter().rect_stroke(
                rect.shrink(inset),
                radius,
                outline,
                egui::StrokeKind::Inside,
            );
        }
        let message = match validation {
            Validation::Default => None,
            Validation::Info(message) => Some((crate::ButtonTone::Info, message)),
            Validation::Warning(message) => Some((crate::ButtonTone::Warning, message)),
            Validation::Error(message) => Some((crate::ButtonTone::Danger, message)),
        };
        if let Some((tone, message)) = message {
            if invalid {
                ui.ctx().accesskit_node_builder(field.id, |node| {
                    node.set_invalid(egui::accesskit::Invalid::True);
                    node.set_description(message);
                });
            }
            crate::notice(ui, tone, message);
        }
        if let Some(unit) = self.counter_label {
            let characters = value.chars().count();
            let text = self.char_limit.map_or_else(
                || format!("{characters} {unit}"),
                |limit| format!("{characters}/{limit} {unit}"),
            );
            ui.add(egui::Label::new(egui::RichText::new(text).weak()).wrap());
        }
        field
    }
}

/// A failed numeric commit. Hosts supply the text for each error.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NumericError {
    Required,
    InvalidNumber,
    BelowMinimum,
    AboveMaximum,
    NotAllowed,
    VerificationFailed,
}

/// A typed text input with a draft that survives empty and invalid edits.
/// Enter and focus loss commit a valid value. Escape discards the draft.
#[derive(Clone, Debug)]
pub struct NumericField<'a, T> {
    pub label: &'a str,
    pub placeholder: &'a str,
    pub required: bool,
    pub range: std::ops::RangeInclusive<T>,
    /// When supplied, only these values are accepted.
    pub allowed: Option<&'a [T]>,
}

#[derive(Debug)]
pub struct NumericEdit {
    pub response: Response,
    pub committed: bool,
    pub error: Option<NumericError>,
}

#[derive(Clone, Debug, Default)]
struct NumericDraft {
    text: String,
    error: Option<NumericError>,
}

impl<T> NumericField<'_, T>
where
    T: std::str::FromStr + std::fmt::Display + PartialOrd,
{
    /// Parse and check a candidate without modifying the committed value.
    pub fn validate(
        &self,
        text: &str,
        verify: impl FnOnce(&T) -> bool,
    ) -> Result<Option<T>, NumericError> {
        let text = text.trim();
        if text.is_empty() {
            return if self.required {
                Err(NumericError::Required)
            } else {
                Ok(None)
            };
        }
        let value = text.parse::<T>().map_err(|_| NumericError::InvalidNumber)?;
        match (
            value.partial_cmp(self.range.start()),
            value.partial_cmp(self.range.end()),
        ) {
            (None, _) | (_, None) => return Err(NumericError::InvalidNumber),
            (Some(std::cmp::Ordering::Less), _) => return Err(NumericError::BelowMinimum),
            (_, Some(std::cmp::Ordering::Greater)) => return Err(NumericError::AboveMaximum),
            _ => {}
        }
        if self
            .allowed
            .is_some_and(|allowed| !allowed.contains(&value))
        {
            return Err(NumericError::NotAllowed);
        }
        if !verify(&value) {
            return Err(NumericError::VerificationFailed);
        }
        Ok(Some(value))
    }

    pub fn show<'a>(
        &self,
        ui: &mut Ui,
        id: Id,
        value: &mut Option<T>,
        verify: impl FnOnce(&T) -> bool,
        error_text: impl Fn(NumericError) -> &'a str,
    ) -> NumericEdit {
        let key = id.with("numeric-draft");
        let saved = ui.data_mut(|data| data.remove_temp::<NumericDraft>(key));
        let has_draft = saved.is_some();
        let mut draft = saved.unwrap_or_else(|| NumericDraft {
            text: value.as_ref().map_or_else(String::new, ToString::to_string),
            error: None,
        });
        let focused = ui.memory(|memory| memory.has_focus(id));
        let (enter, escape) = if focused {
            ui.input_mut(|input| {
                (
                    input.key_pressed(egui::Key::Enter),
                    input.consume_key(egui::Modifiers::NONE, egui::Key::Escape),
                )
            })
        } else {
            (false, false)
        };
        let mut committed = false;
        let mut keep = has_draft;
        let response = TextField {
            label: Some(self.label),
            placeholder: self.placeholder,
            ..Default::default()
        }
        .show_with_validation(ui, id, &mut draft.text, |text, response| {
            if response.changed() {
                keep = true;
                draft.error = None;
            }
            if escape {
                response.surrender_focus();
                keep = false;
                draft.error = None;
            } else if enter || (response.lost_focus() && keep) {
                match self.validate(text, verify) {
                    Ok(candidate) => {
                        committed = *value != candidate;
                        *value = candidate;
                        keep = false;
                        draft.error = None;
                    }
                    Err(error) => {
                        draft.error = Some(error);
                        keep = true;
                    }
                }
            }
            draft.error.map_or(Validation::Default, |error| {
                Validation::Error(error_text(error))
            })
        });
        let error = draft.error;
        if keep {
            ui.data_mut(|data| data.insert_temp(key, draft));
        }
        NumericEdit {
            response,
            committed,
            error,
        }
    }
}

/// An eye, struck through while the text is hidden.
fn paint_eye(ui: &Ui, rect: Rect, ink: egui::Color32, open: bool) {
    #[cfg(feature = "icons")]
    {
        use crate::icons::ControlIcon;
        let icon = if open {
            ControlIcon::Reveal
        } else {
            ControlIcon::Conceal
        };
        icon.draw(ui, rect, ink);
    }
    #[cfg(not(feature = "icons"))]
    {
        let painter = ui.painter();
        let center = rect.center();
        let scale = rect.size().min_elem() / 16.0;
        let stroke = egui::Stroke::new(1.5 * scale, ink);
        painter.add(egui::Shape::closed_line(
            vec![
                center - egui::vec2(7.0, 0.0) * scale,
                center - egui::vec2(0.0, 4.0) * scale,
                center + egui::vec2(7.0, 0.0) * scale,
                center + egui::vec2(0.0, 4.0) * scale,
            ],
            stroke,
        ));
        painter.circle_filled(center, 2.0 * scale, ink);
        if !open {
            painter.line_segment(
                [
                    center - egui::vec2(6.0, 6.0) * scale,
                    center + egui::vec2(6.0, 6.0) * scale,
                ],
                stroke,
            );
        }
    }
}

/// A labelled number with minus and plus at its ends ([`crate::step_buttons`]) and a
/// value that drags to change and clicks to type. Steps and typing stay in `range`.
#[derive(Clone, Debug)]
pub struct NumberField<'a> {
    pub label: &'a str,
    pub range: std::ops::RangeInclusive<f64>,
    pub step: f64,
    /// Accessible names of the `[decrease, increase]` buttons.
    pub step_labels: [&'a str; 2],
}

impl NumberField<'_> {
    pub fn show(self, ui: &mut Ui, value: &mut f64) -> Response {
        let before = *value;
        let (lower, upper) = (*self.range.start(), *self.range.end());
        let height = crate::single_line_height(ui);
        let width = crate::layout::fill_width(ui, Some(height * 2.0 + 72.0));
        let mut row = ui
            .horizontal_wrapped(|ui| {
                let label = ui.add(egui::Label::new(self.label).wrap());
                if width <= 0.0 {
                    return;
                }
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::hover());
                let id = ui.make_persistent_id(("number-field", self.label));
                let side = height.min(((width - 28.0) * 0.5).max(0.0));
                let buttons = Rect::from_center_size(rect.center(), egui::vec2(width, side));
                let has_buttons = side >= 12.0;
                if has_buttons
                    && let Some(sign) =
                        crate::step_buttons(ui, buttons, id, Surface::Panel, 1.0, self.step_labels)
                {
                    *value = (*value + f64::from(sign) * self.step).clamp(lower, upper);
                }
                let inset = if has_buttons { side + 2.0 } else { 0.0 };
                let middle = rect.shrink2(egui::vec2(inset, 0.0));
                let builder = egui::UiBuilder::new().id_salt("number-editor").layout(
                    egui::Layout::centered_and_justified(egui::Direction::TopDown),
                );
                let mut editor = crate::layout::clipped_child(ui, builder, middle, middle);
                editor.spacing_mut().interact_size.x = middle.width();
                editor
                    .add(
                        egui::DragValue::new(value)
                            .range(self.range.clone())
                            .speed(self.step)
                            .update_while_editing(false),
                    )
                    .labelled_by(label.id);
            })
            .response;
        if *value != before {
            row.mark_changed();
        }
        row
    }
}

/// Interaction from a drag-to-adjust field. The host owns parsing and step size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DragNumberEvent {
    Type,
    Commit(f32),
}

/// Pending horizontal drag distance, for painting a preview before commit.
pub fn drag_number_preview(ui: &Ui, id: Id) -> Option<f32> {
    ui.data(|data| data.get_temp(id.with("drag-number")))
}

/// A number field interaction on a host-selected rectangle. Click to type or drag
/// to adjust. A completed drag reports its cumulative horizontal distance once.
pub fn drag_number(
    ui: &mut Ui,
    rect: Rect,
    id: Id,
    label: &str,
    hint: &str,
) -> (Response, Option<DragNumberEvent>) {
    let response = ui
        .interact(rect, id, egui::Sense::click_and_drag())
        .on_hover_text(hint)
        .on_hover_and_drag_cursor(egui::CursorIcon::ResizeHorizontal)
        .accessible_name(label);
    let drag = id.with("drag-number");
    let clicked = response.clicked();
    let started = response.drag_started();
    let stopped = response.drag_stopped();
    let delta = response.dragged().then(|| response.drag_delta().x);
    let pressed = response.is_pointer_button_down_on();
    let event = ui.data_mut(|data| {
        if clicked {
            data.remove::<f32>(drag);
            return Some(DragNumberEvent::Type);
        }
        if started {
            data.insert_temp(drag, 0.0_f32);
        }
        if stopped {
            return data.remove_temp(drag).map(DragNumberEvent::Commit);
        }
        if let Some(delta) = delta {
            *data.get_temp_mut_or_default::<f32>(drag) += delta;
        } else if !pressed {
            data.remove::<f32>(drag);
        }
        None
    });
    (response, event)
}

/// A dropdown for a fixed-width, zoomed field. The caller applies its field style
/// and supplies the choices. The popup uses readable, unscaled text.
pub fn positioned_dropdown(
    ui: &mut Ui,
    width: f32,
    zoom: f32,
    caption: impl Into<egui::WidgetText>,
    name: &str,
    contents: impl FnOnce(&mut Ui),
) -> Response {
    use crate::Dropdown as _;
    ui.spacing_mut().icon_width = 12.0 * zoom;
    ui.spacing_mut().icon_spacing = 4.0 * zoom;
    egui::ComboBox::from_id_salt("dropdown")
        .width(width)
        .height(320.0)
        .wrap_mode(egui::TextWrapMode::Truncate)
        .selected_text(caption)
        .show_select(ui, Surface::Card, |ui| {
            ui.style_mut().override_font_id = None;
            ui.set_min_width(width / zoom.max(0.5));
            contents(ui);
        })
        .response
        .accessible_name(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_error_takes_priority_over_earlier_warnings() {
        let rules = [
            TextRule {
                accepts: |text| text.len() < 10,
                failure: Validation::Warning("Long name"),
            },
            TextRule {
                accepts: |text| !text.contains(' '),
                failure: Validation::Error("Contains space"),
            },
            TextRule {
                accepts: |text| !text.is_empty(),
                failure: Validation::Error("Required"),
            },
        ];
        assert_eq!(
            validate_text("My long name", &rules),
            Validation::Error("Contains space")
        );
        assert_eq!(
            validate_text("toolongname", &rules),
            Validation::Warning("Long name")
        );
        assert_eq!(validate_text("name", &rules), Validation::Default);
        assert_eq!(validate_text("", &rules), Validation::Error("Required"));
    }

    #[test]
    fn decorated_fields_keep_their_icons_on_the_text_centerline() {
        use std::cell::Cell;

        let ctx = egui::Context::default();
        let mut value = String::from("a long password");
        let mut revealed = false;
        for (width, scale, size) in [
            (68.0, 2.0, crate::ControlSize::Compact),
            (94.0, 1.5, crate::ControlSize::Standard),
            (320.0, 1.0, crate::ControlSize::Comfortable),
        ] {
            let leading = Cell::new(None);
            let trailing = Cell::new(None);
            let mut raw = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(width + 16.0, 120.0),
                )),
                ..Default::default()
            };
            raw.viewports
                .get_mut(&egui::ViewportId::ROOT)
                .unwrap()
                .native_pixels_per_point = Some(scale);
            ctx.run_ui(raw, |ui| {
                size.apply(ui.spacing_mut());
                ui.spacing_mut().button_padding.x = 18.0;
                let start = ui.next_widget_position();
                let field = TextField {
                    width: Some(width),
                    leading: Some(Atom::paint(egui::Vec2::splat(16.0), |_, args| {
                        leading.set(Some(args.rect));
                    })),
                    trailing: Some(Atom::paint(egui::Vec2::splat(16.0), |_, args| {
                        trailing.set(Some(args.rect));
                    })),
                    clear_label: Some("Clear password"),
                    secret: Some(Secret {
                        revealed: Some(&mut revealed),
                        reveal_label: "Show password",
                        hide_label: "Hide password",
                    }),
                    ..Default::default()
                }
                .show(ui, Id::unique("aligned-password"), &mut value);
                let leading = leading.get().unwrap();
                let trailing = trailing.get().unwrap();
                assert!((field.rect.top() - start.y).abs() <= 0.5);
                assert!((leading.center().y - field.rect.center().y).abs() <= 0.5);
                assert!((trailing.center().y - field.rect.center().y).abs() <= 0.5);
                assert!(leading.right() <= field.rect.left() + 0.5);
                assert!(trailing.left() >= field.rect.right() - 0.5);
                assert!(
                    ui.next_widget_position().y - start.y
                        <= size.height() + ui.spacing().item_spacing.y + 0.5
                );
                assert!(ui.min_rect().right() <= start.x + width + 0.5);
            })
            .drop_without_applying_deltas();
        }
    }

    #[test]
    fn clipping_a_field_keeps_its_full_layout_and_inline_feedback() {
        let ctx = egui::Context::default();
        ctx.run_ui(Default::default(), |ui| {
            ui.horizontal_top(|ui| {
                let origin = ui.next_widget_position();
                let clip = ui.clip_rect();
                ui.set_clip_rect(Rect::from_min_max(
                    origin + egui::vec2(30.0, 0.0),
                    egui::pos2(origin.x + 58.0, clip.bottom()),
                ));
                let field = TextField {
                    width: Some(120.0),
                    validation: Validation::Error("El nombre introducido ya está en uso."),
                    counter_label: Some("caracteres"),
                    ..Default::default()
                }
                .show(ui, Id::unique("partly-visible"), &mut String::new());
                assert!(field.rect.width() >= 100.0);
                assert!(field.interact_rect.width() < field.rect.width());
                assert!(ui.min_rect().height() > 2.0 * field.rect.height());
                ui.set_clip_rect(clip);
                let next = ui.button("Next");
                assert!(
                    (next.rect.left() - origin.x - 120.0 - ui.spacing().item_spacing.x).abs() < 0.5
                );
                assert!(next.rect.top() < field.rect.bottom());
            });
        })
        .drop_without_applying_deltas();
    }

    #[test]
    fn number_field_adapts_to_a_narrow_column_with_a_long_label() {
        let ctx = egui::Context::default();
        ctx.run_ui(Default::default(), |ui| {
            for width in [28.0, 70.0, 300.0] {
                ui.scope(|ui| {
                    ui.set_width(width);
                    let bounds = ui.available_rect_before_wrap();
                    let field = NumberField {
                        label: "Resolución de la vista previa",
                        range: 0.0..=100.0,
                        step: 1.0,
                        step_labels: ["Reducir", "Aumentar"],
                    }
                    .show(ui, &mut 30.0);
                    assert!(bounds.expand(0.5).contains_rect(field.rect));
                });
            }
        })
        .drop_without_applying_deltas();
    }

    #[test]
    fn a_focused_invalid_field_keeps_both_outlines_and_its_height() {
        let ctx = egui::Context::default();
        UiTokens::install(
            &ctx,
            crate::ThemeMode::HighContrastDark,
            crate::Density::Comfy,
        );
        let tokens = UiTokens::resolve(&ctx);
        let id = Id::unique("focused-invalid-field");
        ctx.memory_mut(|memory| memory.request_focus(id));
        let output = ctx.run_ui(egui::RawInput::default(), |ui| {
            tokens.scope(ui, None, |ui, _| {
                let size = crate::ControlSize::Compact;
                size.apply(ui.spacing_mut());
                let field = TextField {
                    validation: Validation::Error("Enter a name"),
                    ..Default::default()
                }
                .show(ui, id, &mut String::new());
                assert!(field.has_focus());
                assert!((field.rect.height() - size.height()).abs() < 1.0);
            });
        });
        let mut outlines = output.shapes.iter().filter_map(|shape| match &shape.shape {
            egui::Shape::Rect(rect) => Some(rect.stroke),
            _ => None,
        });
        assert!(
            outlines
                .clone()
                .any(|stroke| stroke == tokens.theme.focus_ring)
        );
        assert!(outlines.any(|stroke| stroke.color == tokens.theme.danger));
        output.drop_without_applying_deltas();
    }

    #[test]
    fn numeric_validation_reports_each_constraint() {
        let mut field = NumericField {
            label: "Gain",
            placeholder: "",
            required: true,
            range: -24.0..=12.0,
            allowed: Some(&[-6.0, 0.0, 6.0]),
        };
        for (text, error) in [
            ("", NumericError::Required),
            ("-", NumericError::InvalidNumber),
            ("NaN", NumericError::InvalidNumber),
            ("-25", NumericError::BelowMinimum),
            ("13", NumericError::AboveMaximum),
            ("1", NumericError::NotAllowed),
            ("6", NumericError::VerificationFailed),
        ] {
            assert_eq!(field.validate(text, |value| *value <= 0.0), Err(error));
        }
        assert_eq!(field.validate("-6", |_| true), Ok(Some(-6.0)));
        field.required = false;
        assert_eq!(field.validate("  ", |_| true), Ok(None));
    }

    #[test]
    fn required_number_stays_empty_until_replaced_and_committed() {
        let ctx = egui::Context::default();
        let id = Id::unique("numeric-edit-test");
        let field = NumericField {
            label: "Count",
            placeholder: "",
            required: true,
            range: 1..=100,
            allowed: None,
        };
        let key = |key, modifiers| egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        };
        let mut value = Some(42);
        let mut frame = |events| {
            let mut outcome = None;
            let mut danger = egui::Color32::TRANSPARENT;
            let output = ctx.run_ui(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ui| {
                    danger = UiTokens::for_surface(ui, Surface::Panel).theme.danger;
                    let edit = field.show(ui, id, &mut value, |_| true, |_| "Invalid number");
                    let draft =
                        ui.data(|data| data.get_temp::<NumericDraft>(id.with("numeric-draft")));
                    outcome = Some((value, draft.map(|draft| draft.text), edit.error));
                },
            );
            let outcome = outcome.unwrap();
            let has_error_outline = output.shapes.iter().any(|shape| {
                matches!(&shape.shape, egui::Shape::Rect(rect) if rect.stroke.color == danger)
            });
            assert_eq!(has_error_outline, outcome.2.is_some());
            output.drop_without_applying_deltas();
            outcome
        };
        ctx.memory_mut(|memory| memory.request_focus(id));
        frame(vec![]);
        let select_all = key(egui::Key::A, egui::Modifiers::COMMAND);
        let backspace = key(egui::Key::Backspace, egui::Modifiers::NONE);
        assert_eq!(
            frame(vec![select_all, backspace]),
            (Some(42), Some(String::new()), None)
        );
        assert_eq!(frame(vec![]), (Some(42), Some(String::new()), None));
        assert_eq!(
            frame(vec![key(egui::Key::Enter, egui::Modifiers::NONE)]),
            (Some(42), Some(String::new()), Some(NumericError::Required))
        );
        ctx.memory_mut(|memory| memory.request_focus(id));
        let text = egui::Event::Text("17".into());
        assert_eq!(frame(vec![text]), (Some(42), Some("17".into()), None));
        assert_eq!(
            frame(vec![key(egui::Key::Enter, egui::Modifiers::NONE)]),
            (Some(17), None, None)
        );
    }
}
