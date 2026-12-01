use egui::{Button, Label, RichText, Stroke, Ui};

use crate::UiTokens;
#[cfg(test)]
use crate::theme::Theme;

#[derive(Clone, Copy, Debug)]
pub enum NoteTone {
    Info,
    Tip,
    Warning,
    Danger,
}

impl NoteTone {
    /// The semantic tone used to draw the note.
    // The note palette is an explicit mapping from annotation intent.
    //noinspection DuplicatedCode
    pub const fn tone(self) -> crate::Tone {
        match self {
            Self::Info => crate::Tone::Info,
            Self::Tip => crate::Tone::Success,
            Self::Warning => crate::Tone::Warning,
            Self::Danger => crate::Tone::Danger,
        }
    }

    fn paint(self, ui: &Ui, rect: egui::Rect, ink: egui::Color32) {
        let center = rect.center();
        let painter = ui.painter_at(rect);
        let stroke = Stroke::new(1.5, ink);
        let offset = |x, y| center + egui::vec2(x, y);
        match self {
            Self::Warning => {
                painter.add(egui::Shape::closed_line(
                    vec![offset(0.0, -7.0), offset(7.0, 6.0), offset(-7.0, 6.0)],
                    stroke,
                ));
            }
            _ => {
                painter.circle_stroke(center, 7.0, stroke);
            }
        }
        match self {
            Self::Info => {
                painter.circle_filled(offset(0.0, -3.0), 1.0, ink);
                painter.line_segment([offset(0.0, 0.0), offset(0.0, 4.0)], stroke);
            }
            Self::Tip => {
                painter.add(egui::Shape::line(
                    vec![offset(-3.0, 0.0), offset(-1.0, 2.0), offset(3.0, -2.0)],
                    stroke,
                ));
            }
            Self::Warning => {
                painter.line_segment([offset(0.0, -2.0), offset(0.0, 1.0)], stroke);
                painter.circle_filled(offset(0.0, 3.0), 0.8, ink);
            }
            Self::Danger => {
                for sign in [-1.0, 1.0] {
                    painter
                        .line_segment([offset(-2.5, -2.5 * sign), offset(2.5, 2.5 * sign)], stroke);
                }
            }
        }
    }
}
#[derive(Debug, Default)]
pub struct NoteState {
    pub collapsed: bool,
    pub dismissed: bool,
}

#[derive(Debug)]
pub struct Note<'a> {
    pub tone: NoteTone,
    pub title: &'a str,
    pub body: &'a str,
    pub collapse_labels: Option<[&'a str; 2]>,
    pub dismiss_label: Option<&'a str>,
}

#[derive(Clone, Copy)]
enum NoteAction {
    Expand,
    Collapse,
    Dismiss,
}

impl NoteAction {
    fn show(
        self,
        ui: &mut Ui,
        tokens: UiTokens,
        label: &str,
        fill: egui::Color32,
        semantic: egui::Color32,
        show_label: bool,
    ) -> egui::Response {
        let hover = fill.lerp_to_gamma(semantic, 0.15);
        let active = fill.lerp_to_gamma(semantic, 0.20);
        let ink = crate::theme::ensure_contrast(semantic, active, crate::theme::TEXT_CONTRAST);
        let glyph = egui::Atom::paint(egui::vec2(12.0, 12.0), move |ui, args| {
            let center = args.rect.center();
            let point = |x, y| center + egui::vec2(x, y);
            let stroke = Stroke::new(1.4, ink);
            match self {
                Self::Expand | Self::Collapse => {
                    let dir = if matches!(self, Self::Expand) {
                        1.0
                    } else {
                        -1.0
                    };
                    ui.painter().add(egui::Shape::line(
                        vec![
                            point(-3.5, -2.0 * dir),
                            point(0.0, 1.5 * dir),
                            point(3.5, -2.0 * dir),
                        ],
                        stroke,
                    ));
                }
                Self::Dismiss => {
                    for sign in [-1.0, 1.0] {
                        ui.painter().line_segment(
                            [point(-3.0, -3.0 * sign), point(3.0, 3.0 * sign)],
                            stroke,
                        );
                    }
                }
            }
        });
        let response = ui
            .scope(|ui| {
                let widgets = &mut ui.visuals_mut().widgets;
                let idle = if matches!(self, Self::Dismiss) {
                    fill
                } else {
                    fill.lerp_to_gamma(semantic, 0.09)
                };
                for (style, background) in [
                    (&mut widgets.inactive, idle),
                    (&mut widgets.hovered, hover),
                    (&mut widgets.active, active),
                ] {
                    style.weak_bg_fill = background;
                    style.bg_stroke = Stroke::NONE;
                }
                let height = tokens.density.row_height();
                let button = if show_label {
                    Button::new((glyph, RichText::new(label).color(ink)))
                        .min_size(egui::vec2(0.0, height))
                        .truncate()
                } else {
                    Button::new(glyph).min_size(egui::Vec2::splat(height))
                };
                ui.add(button.corner_radius(tokens.theme.radii().radius_lg))
                    .accessible_name(label)
            })
            .inner;
        tokens.theme.focus(ui, &response);
        if show_label {
            crate::components::truncated_tooltip(
                ui,
                response,
                label,
                12.0 + ui.spacing().icon_spacing + 2.0 * ui.spacing().button_padding.x,
            )
        } else {
            response.on_hover_text(label)
        }
    }
}

impl Note<'_> {
    pub fn show(
        &self,
        ui: &mut Ui,
        tokens: UiTokens,
        state: &mut NoteState,
    ) -> Option<egui::Response> {
        if state.dismissed {
            return None;
        }
        let theme = tokens.theme;
        let tone = self.tone.tone();
        let fill = theme.bg_surface().lerp_to_gamma(theme.tone(tone), 0.09);
        let accent = tone.on(theme, fill, false);
        let text = crate::theme::ensure_contrast(theme.text, fill, crate::theme::TEXT_CONTRAST);
        let body = ui.next_auto_id().with("note-body");
        let border = theme.container_border();
        let frame = crate::components::surface_frame(tokens)
            .fill(fill)
            .stroke(if border.is_empty() {
                Stroke::new(1.0, fill.lerp_to_gamma(accent, 0.28))
            } else {
                border
            })
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width().max(0.0));
                ui.horizontal_top(|ui| {
                    let (rect, _) =
                        ui.allocate_exact_size(egui::Vec2::splat(18.0), egui::Sense::hover());
                    self.tone.paint(ui, rect, accent);
                    ui.add(Label::new(RichText::new(self.title).heading().color(text)).wrap());
                });

                let mut collapse = egui::collapsing_header::CollapsingState::load_with_default_open(
                    ui.ctx(),
                    body,
                    !state.collapsed,
                );
                collapse.set_open(!state.collapsed);
                crate::AnimationConfig::with_native_selection(ui, |ui| {
                    collapse.show_body_unindented(ui, |ui| {
                        ui.add(Label::new(RichText::new(self.body).color(text)).wrap());
                    });
                });

                if self.collapse_labels.is_some() || self.dismiss_label.is_some() {
                    let show_labels = ui.available_width() >= 170.0;
                    ui.horizontal_wrapped(|ui| {
                        if let Some([collapse, expand]) = self.collapse_labels {
                            let (action, label) = if state.collapsed {
                                (NoteAction::Expand, expand)
                            } else {
                                (NoteAction::Collapse, collapse)
                            };
                            let response =
                                action.show(ui, tokens, label, fill, theme.tone(tone), show_labels);
                            if response.clicked() {
                                state.collapsed = !state.collapsed;
                            }
                            ui.ctx().accesskit_node_builder(response.id, |node| {
                                node.set_expanded(!state.collapsed)
                            });
                        }
                        if let Some(label) = self.dismiss_label
                            && NoteAction::Dismiss
                                .show(ui, tokens, label, fill, theme.tone(tone), show_labels)
                                .clicked()
                        {
                            state.dismissed = true;
                        }
                    });
                }
            });
        Some(frame.response)
    }
}

#[cfg(test)]
#[test]
fn tone_tints_the_frame_in_both_densities() {
    let ctx = egui::Context::default();
    for density in [crate::Density::Compact, crate::Density::Comfy] {
        UiTokens::install(&ctx, crate::ThemeMode::Custom(Theme::BUBBLEGUM), density);
        let mut bounds = egui::Rect::NOTHING;
        let output = ctx.run_ui(Default::default(), |ui| {
            bounds = Note {
                tone: NoteTone::Warning,
                title: "Warning",
                body: "Check input gain.",
                collapse_labels: None,
                dismiss_label: None,
            }
            .show(ui, UiTokens::resolve(&ctx), &mut NoteState::default())
            .unwrap()
            .rect;
        });
        let fill = Theme::BUBBLEGUM
            .bg_surface()
            .lerp_to_gamma(Theme::BUBBLEGUM.warning, 0.09);
        let matches = output.shapes.iter().any(|s| {
            matches!(&s.shape,
            egui::Shape::Rect(r) if r.rect.width() > bounds.width() - 3.0 &&
            bounds.contains_rect(r.rect) && r.fill == fill &&
            r.stroke.color != Theme::BUBBLEGUM.container_border().color)
        });
        output.drop_without_applying_deltas();
        assert!(matches);
    }
}
