//! Theme-aware scroll areas with fixed gutters or floating thumbs.
use egui::{ScrollArea, Ui};

use crate::{SurfaceLayer, UiTokens};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Layout {
    ReservedGutter,
    #[default]
    Overlay,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ThumbShape {
    #[default]
    RoundedPill,
    Square,
    ThinLine,
    GripPattern,
}

impl ThumbShape {
    fn corner_radius(self, ui: &Ui, tokens: UiTokens) -> u8 {
        match self {
            Self::Square | Self::ThinLine => 0,
            Self::RoundedPill | Self::GripPattern => tokens.scrollbar_thumb_radius(ui.ctx()),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum RailStyle {
    #[default]
    Hidden,
    SubtleTonal,
    BorderedTrack,
    TickMarks,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ScrollView {
    pub layout: Layout,
    pub thumb: ThumbShape,
    pub rail: RailStyle,
}

impl ScrollView {
    /// Configures the native egui scrollbar while retaining wheel, touch and drag behavior.
    pub fn show<R>(
        self,
        ui: &mut Ui,
        tokens: UiTokens,
        area: ScrollArea,
        content: impl FnOnce(&mut Ui) -> R,
    ) -> egui::scroll_area::ScrollAreaOutput<R> {
        ui.scope(|ui| {
            let original = ui.style().clone();
            let theme = tokens.theme;
            let overlay = self.layout == Layout::Overlay;
            let radius = self.thumb.corner_radius(ui, tokens);
            let scroll = &mut ui.spacing_mut().scroll;
            let width = if self.thumb == ThumbShape::ThinLine {
                3.0
            } else {
                tokens.density.spacing().sm + 1.0
            };
            *scroll = if overlay {
                egui::style::ScrollStyle::floating()
            } else {
                egui::style::ScrollStyle::solid()
            };
            scroll.bar_width = width;
            scroll.floating_width = if self.thumb == ThumbShape::ThinLine {
                2.0
            } else {
                width * 0.7
            };
            scroll.bar_inner_margin = tokens.density.spacing().xs;
            scroll.foreground_color = true;
            if theme.border_policy == crate::BorderPolicy::HighContrast {
                scroll.dormant_handle_opacity = 1.0;
                scroll.active_handle_opacity = 1.0;
                scroll.interact_handle_opacity = 1.0;
            }
            let rail = match self.rail {
                RailStyle::Hidden => egui::Color32::TRANSPARENT,
                RailStyle::SubtleTonal => theme.layer(SurfaceLayer::Control),
                RailStyle::BorderedTrack | RailStyle::TickMarks => theme.layer(SurfaceLayer::Panel),
            };
            let rails = self.rail != RailStyle::Hidden;
            scroll.dormant_background_opacity = f32::from(rails) * 0.35;
            scroll.active_background_opacity = f32::from(rails) * 0.75;
            scroll.interact_background_opacity = f32::from(rails);
            ui.visuals_mut().extreme_bg_color = rail;
            let widgets = &mut ui.visuals_mut().widgets;
            for state in [
                &mut widgets.inactive,
                &mut widgets.hovered,
                &mut widgets.active,
            ] {
                state.corner_radius = radius.into();
                state.fg_stroke.color = theme.text_muted;
                state.bg_stroke = if self.rail == RailStyle::BorderedTrack {
                    theme.control_border()
                } else {
                    egui::Stroke::NONE
                };
            }
            let area = if overlay {
                area
            } else {
                area.scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
            };
            area.show(ui, |ui| {
                ui.set_style(original);
                content(ui)
            })
        })
        .inner
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Orientation {
    Horizontal,
    #[default]
    Vertical,
}

#[derive(Clone, Copy, Debug)]
pub struct ScrollButtons<'a> {
    pub previous: &'a str,
    pub next: &'a str,
    /// Fraction of the full movement per step.
    pub fraction: f32,
}

/// A standalone rail for hosts that own a scroll offset, such as virtual views.
/// Both the thumb travel and keyboard actions use a normalized 0..=1 offset.
#[derive(Clone, Copy, Debug, Default)]
pub struct Scrollbar<'a> {
    pub orientation: Orientation,
    pub thumb: ThumbShape,
    pub rail: RailStyle,
    pub buttons: Option<ScrollButtons<'a>>,
}

impl Scrollbar<'_> {
    pub fn show(
        self,
        ui: &mut Ui,
        tokens: UiTokens,
        offset: &mut f32,
        visible_fraction: f32,
        length: f32,
        label: &str,
    ) -> egui::Response {
        let theme = tokens.theme;
        let horizontal = self.orientation == Orientation::Horizontal;
        let axis = usize::from(!horizontal);
        let cross = 1 - axis;
        let mut dimensions = egui::Vec2::splat(tokens.density.spacing().md + 4.0);
        dimensions[axis] = length.max(0.0);
        let (rect, container) = ui.allocate_exact_size(dimensions, egui::Sense::hover());
        let button_size = dimensions[cross];
        let buttons = self.buttons.filter(|_| length >= 4.0 * button_size);
        let mut rail = rect;
        if buttons.is_some() {
            rail.min[axis] += button_size;
            rail.max[axis] -= button_size;
        }
        let before = *offset;
        *offset = zero_if_invalid(*offset);
        let visible = zero_if_invalid(visible_fraction);
        let mut response = ui
            .interact(
                rail,
                container.id.with("rail"),
                egui::Sense::click_and_drag(),
            )
            .accessible_name(label);
        let track_length = rail.size()[axis];
        let handle_len = (track_length * visible).max(12.0).min(track_length);
        let travel = (track_length - handle_len).max(0.0);
        if travel > 0.0 {
            if let Some(position) = response.interact_pointer_pos() {
                let grab = response.id.with("grab");
                let thumb_top = rail.min[axis] + travel * *offset;
                let within = position[axis] - thumb_top;
                let initial = if (0.0..=handle_len).contains(&within) {
                    within
                } else {
                    handle_len * 0.5
                };
                let drag = ui.data_mut(|data| *data.get_temp_mut_or_insert_with(grab, || initial));
                *offset = ((position[axis] - rail.min[axis] - drag) / travel).clamp(0.0, 1.0);
            } else {
                ui.data_mut(|data| data.remove::<f32>(response.id.with("grab")));
            }
            let [previous, next] = if horizontal {
                [egui::Key::ArrowLeft, egui::Key::ArrowRight]
            } else {
                [egui::Key::ArrowUp, egui::Key::ArrowDown]
            };
            if response.has_focus() {
                let [back, forward] = crate::consume_plain_keys(ui, [previous, next]);
                let step = buttons.map_or(0.05, |buttons| zero_if_invalid(buttons.fraction));
                *offset = (*offset + step * (f32::from(forward) - f32::from(back))).clamp(0.0, 1.0);
            }
            if let Some(buttons) = buttons {
                for (index, label) in [buttons.previous, buttons.next].into_iter().enumerate() {
                    let forward = index == 1;
                    let mut button_rect = rect;
                    if forward {
                        button_rect.min[axis] = rail.max[axis];
                    } else {
                        button_rect.max[axis] = rail.min[axis];
                    }
                    let button = ui
                        .interact(
                            button_rect,
                            container.id.with(("step", index)),
                            egui::Sense::click(),
                        )
                        .accessible_name(label)
                        .on_hover_text(label);
                    if button.clicked() {
                        *offset = (*offset
                            + if forward { 1.0 } else { -1.0 } * zero_if_invalid(buttons.fraction))
                        .clamp(0.0, 1.0);
                    }
                    let quarter = std::f32::consts::FRAC_PI_2;
                    let angle = match (horizontal, forward) {
                        (true, true) => -quarter,
                        (true, false) => quarter,
                        (false, true) => 0.0,
                        (false, false) => std::f32::consts::PI,
                    };
                    crate::paint_chevron(ui, button_rect.center(), angle, theme.text);
                    theme.focus(ui, &button);
                }
            }
        } else {
            *offset = 0.0;
        }
        let painter = ui.painter_at(rect);
        if self.rail != RailStyle::Hidden {
            painter.rect(
                rail,
                theme.radii().radius_md,
                theme.bg_input(),
                if self.rail == RailStyle::BorderedTrack {
                    theme.control_border()
                } else {
                    egui::Stroke::NONE
                },
                egui::StrokeKind::Inside,
            );
            if self.rail == RailStyle::TickMarks {
                for index in 1..10u8 {
                    let mut at = rail.center();
                    at[axis] = egui::lerp(rail.min[axis]..=rail.max[axis], f32::from(index) / 10.0);
                    let mut delta = egui::Vec2::ZERO;
                    delta[cross] = rail.size()[cross] * 0.23;
                    painter.line_segment(
                        [at - delta, at + delta],
                        egui::Stroke::new(1.0, theme.border_strong.color),
                    );
                }
            }
        }
        let mut thumb = rail;
        thumb.min[axis] += *offset * travel;
        thumb.max[axis] = thumb.min[axis] + handle_len;
        let width = if self.thumb == ThumbShape::GripPattern {
            (rail.size()[cross] - 4.0).max(0.0)
        } else {
            tokens.density.spacing().sm + 1.0
        };
        let width = if self.thumb == ThumbShape::ThinLine {
            let target =
                f32::from(response.hovered() || response.dragged() || response.has_focus());
            let open = crate::AnimationConfig::from_ui(ui).animate(
                ui,
                response.id,
                target,
                crate::Motion::Micro,
            );
            egui::lerp(2.0..=3.0, open)
        } else {
            width
        };
        let inset = (thumb.size()[cross] - width).max(0.0) * 0.5;
        thumb.min[cross] += inset;
        thumb.max[cross] -= inset;
        let thumb_fill = if response.hovered() || response.dragged() {
            theme.primary
        } else {
            theme.text_muted
        };
        painter.rect_filled(thumb, self.thumb.corner_radius(ui, tokens), thumb_fill);
        if self.thumb == ThumbShape::GripPattern && handle_len >= 12.0 {
            let ink = crate::theme::ensure_contrast(theme.bg_canvas(), thumb_fill, 3.0);
            for shift in [-3.0, 0.0, 3.0] {
                let mut point = thumb.center();
                point[axis] += shift;
                let mut delta = egui::Vec2::ZERO;
                delta[cross] = (thumb.size()[cross] * 0.24).min(3.0);
                painter.line_segment([point - delta, point + delta], egui::Stroke::new(1.3, ink));
            }
        }
        theme.focus(ui, &response);
        if *offset != before {
            response.mark_changed();
        }
        response
    }
}

fn zero_if_invalid(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

#[cfg(test)]
#[test]
fn scrollbar_thumb_radius_can_be_overridden_and_reset() {
    let ctx = egui::Context::default();
    ctx.run_ui(Default::default(), |ui| {
        let tokens = UiTokens::resolve(&ctx);
        let rounded = ThumbShape::RoundedPill;
        assert_eq!(
            rounded.corner_radius(ui, tokens),
            tokens.theme.radii().radius_pill
        );
        UiTokens::set_scrollbar_thumb_radius(&ctx, Some(2));
        assert_eq!(rounded.corner_radius(ui, tokens), 2);
        assert_eq!(ThumbShape::Square.corner_radius(ui, tokens), 0);
        assert_eq!(ThumbShape::ThinLine.corner_radius(ui, tokens), 0);
        UiTokens::set_scrollbar_thumb_radius(&ctx, None);
        assert_eq!(
            rounded.corner_radius(ui, tokens),
            tokens.theme.radii().radius_pill
        );
    })
    .drop_without_applying_deltas();
}

#[cfg(test)]
#[test]
fn scrolling_restores_the_content_style_for_every_rail() {
    let ctx = egui::Context::default();
    ctx.run_ui(Default::default(), |ui| {
        let original = ui.style().clone();
        let tokens = UiTokens::resolve(&ctx);
        for rail in [
            RailStyle::Hidden,
            RailStyle::SubtleTonal,
            RailStyle::BorderedTrack,
            RailStyle::TickMarks,
        ] {
            ScrollView {
                layout: Layout::ReservedGutter,
                thumb: ThumbShape::Square,
                rail,
            }
            .show(ui, tokens, ScrollArea::vertical(), |content| {
                assert_eq!(
                    content.visuals().extreme_bg_color,
                    original.visuals.extreme_bg_color
                );
                assert_eq!(
                    content.visuals().widgets.inactive.corner_radius,
                    original.visuals.widgets.inactive.corner_radius
                );
                assert_eq!(content.spacing().scroll, original.spacing.scroll);
            });
        }
    })
    .drop_without_applying_deltas();
}
