//! Input composition for hosts that provide labels and validation.
use egui::{Atom, Button, Id, Response, Ui};

use crate::{Action, Surface, UiTokens, button, input_frame};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Validation<'a> {
    #[default]
    Default,
    Info(&'a str),
    Warning(&'a str),
    Error(&'a str),
}

#[derive(Debug, Default)]
pub struct TextField<'a> {
    pub placeholder: &'a str,
    pub leading: Option<Atom<'a>>,
    pub trailing: Option<Atom<'a>>,
    pub clear_label: Option<&'a str>,
    pub char_limit: Option<usize>,
    pub counter_label: Option<&'a str>,
    pub validation: Validation<'a>,
}

impl TextField<'_> {
    pub fn show(self, ui: &mut Ui, id: Id, value: &mut String) -> Response {
        let tokens = UiTokens::for_surface(ui, Surface::Panel);
        let palette = tokens.theme;
        let height = tokens.density.row_height();
        let gap = tokens.density.spacing().sm;
        let width = ui.available_width();
        let clear = self.clear_label.filter(|_| !value.is_empty());
        let icon_width = height * 0.72;
        let count = usize::from(self.leading.is_some())
            + usize::from(self.trailing.is_some())
            + usize::from(clear.is_some());
        #[expect(
            clippy::cast_precision_loss,
            reason = "there are at most three affordances"
        )]
        let slot_width = (count as f32) * (icon_width + gap);
        let frame = input_frame(ui, Surface::Panel, palette.radii().radius_md)
            .inner_margin(egui::Margin::symmetric(9, 0));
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
                        .hint_text(self.placeholder)
                        .char_limit(self.char_limit.unwrap_or(usize::MAX))
                        .frame(egui::Frame::NONE)
                        .margin(egui::Margin::ZERO)
                        .min_size(egui::vec2(0.0, height))
                        .desired_width(text_width)
                        .align(egui::Align2::LEFT_CENTER),
                );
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
                field
            })
            .inner
        });
        if body.inner.has_focus() {
            ui.painter().rect_stroke(
                body.response.rect,
                palette.radii().radius_md,
                palette.focus_ring,
                egui::StrokeKind::Inside,
            );
        }
        let message = match self.validation {
            Validation::Default => None,
            Validation::Info(message) => Some((crate::ButtonTone::Info, message)),
            Validation::Warning(message) => Some((crate::ButtonTone::Warning, message)),
            Validation::Error(message) => Some((crate::ButtonTone::Danger, message)),
        };
        if let Some((tone, message)) = message {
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
        body.inner
    }
}

#[derive(Debug)]
pub enum PasswordVisibility<'a> {
    Toggleable(&'a mut bool),
    AlwaysMasked,
}

impl PasswordVisibility<'_> {
    pub fn show(
        self,
        ui: &mut Ui,
        tokens: UiTokens,
        text: &mut String,
        labels: crate::components::PasswordLabels<'_>,
        error: Option<&str>,
    ) -> Response {
        let reveal = match self {
            Self::Toggleable(reveal) => Some(reveal),
            Self::AlwaysMasked => None,
        };
        crate::components::password_with_reveal(ui, tokens, text, reveal, labels, error)
    }
}

pub fn numeric_stepper(
    ui: &mut Ui,
    value: &mut f64,
    range: std::ops::RangeInclusive<f64>,
    step: f64,
    label: &str,
    direction_labels: [&str; 2],
) -> Response {
    let before = *value;
    let mut row = ui
        .horizontal_wrapped(|ui| {
            let lower = *range.start();
            let upper = *range.end();
            ui.label(label);
            if button(
                ui,
                Surface::Panel,
                Action::Secondary,
                *value > lower,
                Button::new("−"),
            )
            .accessible_name(direction_labels[0])
            .clicked()
            {
                *value = (*value - step).max(lower);
            }
            ui.add(egui::DragValue::new(value).range(range).speed(step))
                .accessible_name(label);
            if button(
                ui,
                Surface::Panel,
                Action::Secondary,
                *value < upper,
                Button::new("+"),
            )
            .accessible_name(direction_labels[1])
            .clicked()
            {
                *value = (*value + step).min(upper);
            }
        })
        .response;
    if *value != before {
        row.mark_changed();
    }
    row
}

#[derive(Debug, Default)]
pub struct KeybindRecorder {
    recording: bool,
    draft: Option<egui::KeyboardShortcut>,
}

impl KeybindRecorder {
    pub fn show(
        &mut self,
        ui: &mut Ui,
        value: &mut Option<egui::KeyboardShortcut>,
        idle: &str,
        listening: &str,
    ) -> Response {
        use crate::shortcut_capture::{Capture, capture};
        let before = *value;
        if self.recording {
            match capture(ui) {
                Capture::Waiting => {}
                Capture::Chord(chord) => self.draft = Some(chord),
                Capture::Accept => {
                    *value = self.draft;
                    self.recording = false;
                }
                Capture::Cancel => self.recording = false,
            }
        }
        let active = if self.recording { self.draft } else { *value };
        let text = active.map_or_else(
            || (if self.recording { listening } else { idle }).to_owned(),
            |chord| ui.ctx().format_shortcut(&chord),
        );
        let mut response = button(
            ui,
            Surface::Panel,
            Action::Toggle(self.recording),
            true,
            Button::new(text),
        )
        .accessible_name(if self.recording { listening } else { idle });
        if response.clicked() {
            self.recording = !self.recording;
            self.draft = *value;
        }
        if *value != before {
            response.mark_changed();
        }
        response
    }
}
