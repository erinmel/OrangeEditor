//! Input composition for hosts that provide labels and validation.
use egui::{Atom, Button, Id, Response, Ui};

use crate::{Surface, UiTokens};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Validation<'a> {
    #[default]
    Default,
    Info(&'a str),
    Warning(&'a str),
    Error(&'a str),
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
    /// The field's width; `None` fills the available width.
    pub width: Option<f32>,
    /// Fully rounded ends, as search fields use.
    pub pill: bool,
}

impl TextField<'_> {
    #[allow(clippy::too_many_lines)]
    pub fn show(self, ui: &mut Ui, id: Id, value: &mut String) -> Response {
        let surface = self.surface.unwrap_or(Surface::Panel);
        let tokens = UiTokens::for_surface(ui, surface);
        let palette = tokens.theme;
        let colors = crate::ControlColors::of(ui);
        let height = tokens.density.row_height();
        let gap = tokens.density.spacing().sm;
        let available = (ui.clip_rect().right() - ui.next_widget_position().x - 2.0)
            .min(ui.available_width())
            .max(0.0);
        let width = self.width.map_or(available, |width| width.min(available));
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
        let icon_width = height * 0.72;
        let count = usize::from(self.leading.is_some())
            + usize::from(self.trailing.is_some())
            + usize::from(clear.is_some())
            + usize::from(revealed.is_some());
        #[expect(
            clippy::cast_precision_loss,
            reason = "there are at most four affordances"
        )]
        let slot_width = (count as f32) * (icon_width + gap);
        let invalid = matches!(self.validation, Validation::Error(_));
        let frame =
            crate::input_frame(ui, surface, radius).inner_margin(egui::Margin::symmetric(9, 0));
        let text_width = (width - frame.total_margin().sum().x - slot_width).max(24.0);
        let body = frame.show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = gap;
            ui.horizontal(|ui| {
                let icon = |ui: &mut Ui, atom| {
                    ui.add_sized(
                        [icon_width, height],
                        Button::new(atom).frame(false).sense(egui::Sense::hover()),
                    );
                };
                if let Some(lead) = self.leading {
                    icon(ui, lead);
                }
                let mut field = ui.add(
                    egui::TextEdit::singleline(value)
                        .id(id)
                        .password(masked)
                        .hint_text(egui::RichText::new(self.placeholder).color(colors.muted_text))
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
                    let remove = crate::icon_button(ui, icon_width, None, None, |ui, rect, ink| {
                        for sign in [-1.0, 1.0] {
                            let half = egui::vec2(3.5, sign * 3.5);
                            ui.painter().line_segment(
                                [rect.center() - half, rect.center() + half],
                                egui::Stroke::new(1.4, ink),
                            );
                        }
                    })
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
                    let toggle = crate::icon_button(ui, icon_width, None, None, |ui, rect, ink| {
                        paint_eye(ui, rect, ink, *shown);
                    })
                    .on_hover_text(name);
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
        });
        let field = body.inner;
        let outline = if field.has_focus() {
            Some(palette.focus_ring)
        } else if invalid {
            Some(egui::Stroke::new(1.0, palette.danger))
        } else {
            None
        };
        if let Some(stroke) = outline {
            ui.painter()
                .rect_stroke(body.response.rect, radius, stroke, egui::StrokeKind::Inside);
        }
        let message = match self.validation {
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
            ui.weak(text);
        }
        field
    }
}

/// An eye, struck through while the text is hidden.
fn paint_eye(ui: &Ui, rect: egui::Rect, ink: egui::Color32, open: bool) {
    #[cfg(feature = "icons")]
    crate::icons::draw_centered_icon(
        ui,
        rect,
        crate::icons::UiIcon::Lucide(if open {
            crate::icons::Lucide::Eye
        } else {
            crate::icons::Lucide::EyeOff
        }),
        ink,
    );
    #[cfg(not(feature = "icons"))]
    {
        let painter = ui.painter();
        let center = rect.center();
        let stroke = egui::Stroke::new(1.5, ink);
        painter.add(egui::Shape::closed_line(
            vec![
                center - egui::vec2(7.0, 0.0),
                center - egui::vec2(0.0, 4.0),
                center + egui::vec2(7.0, 0.0),
                center + egui::vec2(0.0, 4.0),
            ],
            stroke,
        ));
        painter.circle_filled(center, 2.0, ink);
        if !open {
            painter.line_segment(
                [center - egui::vec2(6.0, 6.0), center + egui::vec2(6.0, 6.0)],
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
        let mut row = ui
            .horizontal(|ui| {
                ui.label(self.label);
                let height = ui.spacing().interact_size.y;
                let width = (height * 2.0 + 72.0).min(ui.available_width());
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::hover());
                let id = ui.make_persistent_id(("number-field", self.label));
                if let Some(sign) =
                    crate::step_buttons(ui, rect, id, Surface::Panel, 1.0, self.step_labels)
                {
                    *value = (*value + f64::from(sign) * self.step).clamp(lower, upper);
                }
                let side = rect.height().min(rect.width() * 0.5);
                let middle = rect.shrink2(egui::vec2(side + 2.0, 0.0));
                ui.put(
                    middle,
                    egui::DragValue::new(value)
                        .range(self.range.clone())
                        .speed(self.step),
                )
                .accessible_name(self.label);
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
    rect: egui::Rect,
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
