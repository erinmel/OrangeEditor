//! Theme-aware scroll areas with fixed gutters or floating thumbs.
use egui::{Id, PointerButton, Pos2, Rect, ScrollArea, Ui, Vec2, scroll_area::ScrollAreaOutput};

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
    /// A wide, rounded handle for a larger pointer target.
    WidePill,
}

impl ThumbShape {
    fn corner_radius(self, ui: &Ui, tokens: UiTokens) -> u8 {
        match self {
            Self::Square | Self::ThinLine => 0,
            Self::RoundedPill | Self::GripPattern | Self::WidePill => {
                tokens.scrollbar_thumb_radius(ui.ctx())
            }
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
    RecessedTrack,
    AccentTrack,
}

impl RailStyle {
    fn fill(self, tokens: UiTokens) -> egui::Color32 {
        let theme = tokens.theme;
        match self {
            Self::Hidden => egui::Color32::TRANSPARENT,
            Self::SubtleTonal => theme.layer(SurfaceLayer::Control),
            Self::BorderedTrack => theme.layer(SurfaceLayer::Panel),
            Self::TickMarks | Self::RecessedTrack => theme.bg_input(),
            Self::AccentTrack => theme.bg_input().lerp_to_gamma(theme.primary, 0.23),
        }
    }
}

/// When the scrollbar is painted. Its position is controlled by [`Layout`].
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Visibility {
    /// Permanent for a reserved gutter, revealed on hover for an overlay.
    #[default]
    Default,
    Always,
    /// Reveals while hovering the view or scrolling, then fades.
    OnHover,
    /// Reveals during scrolling or when the pointer approaches a bar.
    OnScroll,
}

#[derive(Clone, Copy, Debug)]
pub struct ScrollViewOptions {
    pub visibility: Visibility,
    pub middle_autoscroll: bool,
}

impl Default for ScrollViewOptions {
    fn default() -> Self {
        Self {
            visibility: Visibility::Default,
            middle_autoscroll: true,
        }
    }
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
        self.show_with_options(ui, tokens, area, ScrollViewOptions::default(), content)
    }

    /// Lets hosts reserve middle click for their own interactions when needed.
    pub fn show_with_middle_pan<R>(
        self,
        ui: &mut Ui,
        tokens: UiTokens,
        area: ScrollArea,
        middle_pan: bool,
        content: impl FnOnce(&mut Ui) -> R,
    ) -> egui::scroll_area::ScrollAreaOutput<R> {
        self.show_with_options(
            ui,
            tokens,
            area,
            ScrollViewOptions {
                middle_autoscroll: middle_pan,
                ..Default::default()
            },
            content,
        )
    }

    pub fn show_with_options<R>(
        self,
        ui: &mut Ui,
        tokens: UiTokens,
        area: ScrollArea,
        options: ScrollViewOptions,
        content: impl FnOnce(&mut Ui) -> R,
    ) -> ScrollAreaOutput<R> {
        ui.scope(|ui| {
            // Sibling scopes share a persistent scope ID. Their per-view reveal
            // metrics and autoscroll ownership must follow separate instances.
            let id = ui.unique_id();
            let metrics_id = id.with("scroll-metrics");
            let previous = ui.data(|data| data.get_temp::<Metrics>(metrics_id));
            let session = update_autoscroll(ui, id, options.middle_autoscroll);
            let delta = session
                .zip(previous)
                .map_or(Vec2::ZERO, |(session, previous)| {
                    session.delta(ui, previous)
                });
            let original = ui.style().clone();
            self.style(
                ui,
                tokens,
                id,
                options.visibility,
                previous,
                session.is_some(),
            );
            let reserved = self.layout == Layout::ReservedGutter;
            let area = if reserved {
                area.scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
            } else {
                area
            };
            let area = if session.is_some() {
                area.animated(false)
            } else {
                area
            };
            let output = area.show(ui, |ui| {
                ui.set_style(original);
                let result = content(ui);
                if delta != Vec2::ZERO {
                    ui.scroll_with_delta_animation(-delta, egui::style::ScrollAnimation::none());
                }
                result
            });
            let metrics = Metrics::update(ui, &output, previous);
            ui.data_mut(|data| data.insert_temp(metrics_id, metrics));
            if options.middle_autoscroll && ui.is_enabled() && !ui.is_sizing_pass() {
                start_autoscroll(ui, id, tokens, metrics);
            }
            if let Some(session) = session {
                session.paint(ui, tokens, metrics.maximum);
            }
            output
        })
        .inner
    }

    fn style(
        self,
        ui: &mut Ui,
        tokens: UiTokens,
        id: Id,
        visibility: Visibility,
        previous: Option<Metrics>,
        autoscrolling: bool,
    ) {
        let overlay = self.layout == Layout::Overlay;
        let visibility = match visibility {
            Visibility::Default if overlay => Visibility::OnHover,
            Visibility::Default => Visibility::Always,
            explicit => explicit,
        };
        let width = match self.thumb {
            ThumbShape::ThinLine => 5.0,
            ThumbShape::WidePill => 14.0,
            _ => (tokens.density.spacing().sm + 2.0).max(9.0),
        };
        let margin = tokens.density.spacing().xs;
        let radius = self.thumb.corner_radius(ui, tokens);
        let theme = tokens.theme;
        let contrast = theme.border_policy == crate::BorderPolicy::HighContrast;
        let motion = crate::AnimationConfig::from_ui(ui);
        let hover = previous.is_some_and(|m| ui.rect_contains_pointer(m.outer));
        let edge = previous.is_some_and(|m| m.bar_target(ui, width + margin, hover));
        let busy = previous.is_some_and(|m| m.recently_scrolled(ui));
        let target = match visibility {
            Visibility::Always => 1.0,
            Visibility::OnHover if hover => 1.0,
            _ if edge || busy || autoscrolling => 1.0,
            _ => 0.0,
        };
        let key = id.with("rail-reveal");
        let opacity = motion.animate(ui, key, target, crate::Motion::Overlay);
        let floating_width = if !overlay && self.thumb == ThumbShape::WidePill {
            width
        } else if crate::AnimationConfig::is_disabled(ui) {
            width + 2.0 * f32::from(edge)
        } else {
            let expand =
                motion.animate(ui, key.with("width"), f32::from(edge), crate::Motion::Micro);
            egui::lerp((width * 0.62)..=(width + 2.0), expand).max(4.0)
        };
        // Floating bars can allocate a fixed gutter independently of their painted width.
        let scroll = &mut ui.spacing_mut().scroll;
        let kinetic = scroll.kinetic;
        *scroll = egui::style::ScrollStyle::floating();
        scroll.kinetic = kinetic;
        scroll.bar_width = width + 2.0;
        scroll.floating_width = floating_width;
        scroll.handle_min_length = if overlay { 40.0 } else { 28.0 };
        scroll.bar_inner_margin = margin;
        scroll.floating_allocated_width = if overlay { 0.0 } else { width + margin + 2.0 };
        scroll.foreground_color = true;
        scroll.dormant_background_opacity = 0.8;
        scroll.active_background_opacity = 0.8;
        scroll.interact_background_opacity = 1.0;
        scroll.dormant_handle_opacity = 1.0;
        scroll.active_handle_opacity = 1.0;
        scroll.interact_handle_opacity = 1.0;
        ui.visuals_mut().extreme_bg_color = self.rail.fill(tokens).gamma_multiply(opacity);
        let widgets = &mut ui.visuals_mut().widgets;
        for (state, color) in [
            (&mut widgets.inactive, theme.text_muted),
            (&mut widgets.hovered, theme.primary),
            (&mut widgets.active, theme.text),
        ] {
            state.corner_radius = radius.into();
            state.fg_stroke.color = color.gamma_multiply(if contrast { 1.0 } else { opacity });
        }
    }
}

const SCROLL_REVEAL_SECONDS: f64 = 0.70;
const DEAD_ZONE: f32 = 10.0;

#[derive(Clone, Copy)]
struct Metrics {
    inner: Rect,
    outer: Rect,
    offset: Vec2,
    maximum: Vec2,
    reveal_until: f64,
}

impl Metrics {
    fn update(ui: &Ui, output: &ScrollAreaOutput<impl Sized>, previous: Option<Self>) -> Self {
        let offset = output.state.clamped_offset();
        let now = ui.input(|input| input.time);
        let previous_until = previous.map_or(0.0, |m| m.reveal_until);
        let reveal_until = if previous.is_some_and(|m| m.offset != offset) {
            ui.request_repaint();
            now + SCROLL_REVEAL_SECONDS
        } else {
            previous_until
        };
        Self {
            inner: output.inner_rect,
            outer: ui.min_rect().intersect(ui.clip_rect()),
            offset,
            maximum: (output.content_size - output.inner_rect.size()).max(Vec2::ZERO),
            reveal_until,
        }
    }

    fn bar_target(self, ui: &Ui, width: f32, hover: bool) -> bool {
        let on_bar = |pos: Pos2| {
            self.outer.contains(pos)
                && ((self.maximum.y > 0.0 && pos.x >= self.outer.right() - width)
                    || (self.maximum.x > 0.0 && pos.y >= self.outer.bottom() - width))
        };
        ui.input(|input| {
            (hover && input.pointer.hover_pos().is_some_and(on_bar))
                || (input.pointer.primary_down()
                    && input.pointer.press_origin().is_some_and(on_bar))
        })
    }

    fn recently_scrolled(self, ui: &Ui) -> bool {
        let remaining = self.reveal_until - ui.input(|input| input.time);
        if remaining > 0.0 {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_secs_f64(remaining));
        }
        remaining > 0.0
            || (ui.rect_contains_pointer(self.outer)
                && ui.input(|input| input.smooth_scroll_delta() != Vec2::ZERO))
    }
}

#[derive(Clone, Copy)]
struct Autoscroll {
    owner: Id,
    anchor: Pos2,
    seen: u64,
    pressed_at: f64,
    held_gesture: bool,
}

#[derive(Clone, Copy, Default)]
struct AutoscrollState {
    session: Option<Autoscroll>,
    middle_press: Option<u64>,
}

fn autoscroll_key(ui: &Ui) -> Id {
    Id::unique(("orange-autoscroll", ui.ctx().viewport_id()))
}

fn update_autoscroll(ui: &Ui, owner: Id, enabled: bool) -> Option<Autoscroll> {
    let key = autoscroll_key(ui);
    let frame = ui.ctx().cumulative_frame_nr();
    let (pointer, pressed, middle, released, time, cancel) = ui.input(|input| {
        (
            input.pointer.latest_pos(),
            input.pointer.any_pressed(),
            input.pointer.button_pressed(PointerButton::Middle),
            input.pointer.button_released(PointerButton::Middle),
            input.time,
            !input.focused
                || input.raw.events.iter().any(|event| {
                    matches!(
                        event,
                        egui::Event::MouseWheel { .. }
                            | egui::Event::Key {
                                key: egui::Key::Escape,
                                pressed: true,
                                ..
                            }
                    )
                }),
        )
    });
    ui.data_mut(|data| {
        let state = data.get_temp_mut_or_default::<AutoscrollState>(key);
        let mut session = state.session?;
        let new_click = pressed && !(middle && state.middle_press == Some(frame));
        if cancel || new_click || session.seen.saturating_add(1) < frame {
            state.session = None;
            if middle {
                state.middle_press = Some(frame);
            }
            return None;
        }
        if session.owner != owner {
            return None;
        }
        if !enabled || !ui.is_enabled() {
            state.session = None;
            return None;
        }
        if state.middle_press == Some(frame) {
            return Some(session);
        }
        let moved = pointer.is_some_and(|pos| (pos - session.anchor).abs().max_elem() > DEAD_ZONE);
        if released && (session.held_gesture || moved || time - session.pressed_at > 0.25) {
            state.session = None;
            return None;
        }
        if !released {
            // After the first release the gesture remains latched until explicitly cancelled.
            session.held_gesture |= moved;
        }
        session.seen = frame;
        state.session = Some(session);
        Some(session)
    })
}

fn start_autoscroll(ui: &Ui, owner: Id, tokens: UiTokens, metrics: Metrics) {
    if metrics.maximum == Vec2::ZERO || !ui.rect_contains_pointer(metrics.inner) {
        return;
    }
    let Some((anchor, time)) = ui.input(|input| {
        input.focused.then_some(())?;
        input.raw.events.iter().find_map(|event| match event {
            egui::Event::PointerButton {
                pos,
                button: PointerButton::Middle,
                pressed: true,
                ..
            } => Some((*pos, input.time)),
            _ => None,
        })
    }) else {
        return;
    };
    if !metrics.inner.intersect(ui.clip_rect()).contains(anchor) {
        return;
    }
    let key = autoscroll_key(ui);
    let frame = ui.ctx().cumulative_frame_nr();
    let session = ui.data_mut(|data| {
        let state = data.get_temp_mut_or_default::<AutoscrollState>(key);
        if state.middle_press == Some(frame) || state.session.is_some() {
            return None;
        }
        let session = Autoscroll {
            owner,
            anchor,
            seen: frame,
            pressed_at: time,
            held_gesture: false,
        };
        state.middle_press = Some(frame);
        state.session = Some(session);
        Some(session)
    });
    if let Some(session) = session {
        session.paint(ui, tokens, metrics.maximum);
        ui.request_repaint();
    }
}

impl Autoscroll {
    fn delta(self, ui: &Ui, metrics: Metrics) -> Vec2 {
        let (displacement, dt) = ui.input(|input| {
            (
                input
                    .pointer
                    .latest_pos()
                    .map_or(Vec2::ZERO, |at| at - self.anchor),
                input.stable_dt.clamp(0.0, 0.05),
            )
        });
        let speed = |distance: f32| {
            let travel = (distance.abs() - DEAD_ZONE).max(0.0);
            distance.signum() * (travel * (3.0 + travel * 0.07)).min(1800.0)
        };
        let step = Vec2::new(speed(displacement.x), speed(displacement.y)) * dt;
        let target = (metrics.offset + step).clamp(Vec2::ZERO, metrics.maximum);
        target - metrics.offset
    }

    fn paint(self, ui: &Ui, tokens: UiTokens, maximum: Vec2) {
        let theme = tokens.theme;
        ui.ctx().set_cursor_icon(egui::CursorIcon::AllScroll);
        let painter = ui.ctx().layer_painter(egui::LayerId::new(
            egui::Order::Tooltip,
            self.owner.with("autoscroll-anchor"),
        ));
        let fill = theme.bg_elevated();
        painter.circle(self.anchor, 13.0, fill, theme.control_border());
        let ink = theme.text;
        painter.circle_filled(self.anchor, 1.6, ink);
        for (direction, enabled) in [
            (Vec2::X, maximum.x > 0.0),
            (-Vec2::X, maximum.x > 0.0),
            (Vec2::Y, maximum.y > 0.0),
            (-Vec2::Y, maximum.y > 0.0),
        ] {
            if enabled {
                let tip = self.anchor + direction * 9.0;
                let side = direction.rot90() * 2.5;
                let base = tip - direction * 3.0;
                painter.add(egui::Shape::line(
                    vec![base + side, tip, base - side],
                    egui::Stroke::new(1.2, ink),
                ));
            }
        }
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
        let available = ui.available_size_before_wrap().max(Vec2::ZERO);
        // A horizontal rail has intrinsic height even below the visible portion
        // of a vertically scrolling parent.
        let thickness = tokens.density.spacing().md + 4.0;
        let mut dimensions = egui::vec2(thickness.min(available.x), thickness);
        dimensions[axis] = length.max(0.0).min(available[axis]);
        let (rect, container) = ui.allocate_exact_size(dimensions, egui::Sense::hover());
        let button_size = dimensions[cross];
        let buttons = self
            .buttons
            .filter(|_| button_size >= 9.0 && dimensions[axis] >= 4.0 * button_size);
        let mut rail = rect;
        if buttons.is_some() {
            rail.min[axis] += button_size;
            rail.max[axis] -= button_size;
        }
        let before = *offset;
        *offset = zero_if_invalid(*offset);
        let visible = zero_if_invalid(visible_fraction);
        let track_length = rail.size()[axis];
        let minimum = (track_length * 0.6).min(28.0);
        let handle_len = (track_length * visible).max(minimum);
        let travel = (track_length - handle_len).max(0.0);
        let sense = if travel > 0.0 {
            egui::Sense::click_and_drag()
        } else {
            egui::Sense::hover()
        };
        let mut response = ui.interact(rail, container.id.with("rail"), sense);
        if travel > 0.0 {
            if response.clicked_by(PointerButton::Primary)
                || response.drag_started_by(PointerButton::Primary)
            {
                response.request_focus();
            }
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
                let [back, forward, first, last] = crate::consume_plain_keys(
                    ui,
                    [previous, next, egui::Key::Home, egui::Key::End],
                );
                let step = buttons.map_or(0.05, |buttons| zero_if_invalid(buttons.fraction));
                if back || forward {
                    ui.memory_mut(|memory| memory.move_focus(egui::FocusDirection::None));
                }
                *offset = if first {
                    0.0
                } else if last {
                    1.0
                } else {
                    (*offset + step * (f32::from(forward) - f32::from(back))).clamp(0.0, 1.0)
                };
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
        response.widget_info(|| {
            egui::WidgetInfo::slider(
                response.enabled() && travel > 0.0,
                f64::from(*offset),
                label,
            )
        });
        ui.ctx().accesskit_node_builder(response.id, |node| {
            node.set_min_numeric_value(0.0);
            node.set_max_numeric_value(1.0);
        });
        let painter = ui.painter_at(rect);
        if self.rail != RailStyle::Hidden {
            painter.rect(
                rail,
                theme.radii().radius_md,
                self.rail.fill(tokens),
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
        let width = if matches!(self.thumb, ThumbShape::GripPattern | ThumbShape::WidePill) {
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
        let (hover, press) = crate::pointer_state(&response);
        let width = width + hover * 1.5 + press * 0.5;
        let inset = (thumb.size()[cross] - width).max(0.0) * 0.5;
        thumb.min[cross] += inset;
        thumb.max[cross] -= inset;
        let (thumb_fill, outline) = crate::thumb_face(theme, theme.text_muted, (hover, press));
        painter.rect(
            thumb,
            self.thumb.corner_radius(ui, tokens),
            thumb_fill,
            outline,
            egui::StrokeKind::Inside,
        );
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
fn short_scrollbar_fits_its_column_and_still_reaches_both_ends() {
    let ctx = egui::Context::default();
    let mut offset = 0.5;
    for (key, expected) in [
        (None, 0.5),
        (Some(egui::Key::End), 1.0),
        (Some(egui::Key::Home), 0.0),
    ] {
        let events = key
            .into_iter()
            .map(|key| egui::Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            })
            .collect();
        ctx.run_ui(
            egui::RawInput {
                events,
                ..Default::default()
            },
            |ui| {
                ui.set_width(22.0);
                let before = ui.available_rect_before_wrap();
                let response = Scrollbar {
                    orientation: Orientation::Horizontal,
                    ..Default::default()
                }
                .show(
                    ui,
                    UiTokens::resolve(ui.ctx()),
                    &mut offset,
                    0.25,
                    200.0,
                    "Position",
                );
                assert!(before.contains_rect(response.rect));
                response.request_focus();
            },
        )
        .drop_without_applying_deltas();
        assert_eq!(offset, expected);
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
fn horizontal_rail_reserves_height_below_the_visible_viewport() {
    let ctx = egui::Context::default();
    ctx.run_ui(Default::default(), |ui| {
        let available = ui.available_rect_before_wrap();
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(egui::Rect::from_min_size(
            available.min,
            Vec2::new(160.0, 0.0),
        )));
        let response = Scrollbar {
            orientation: Orientation::Horizontal,
            thumb: ThumbShape::GripPattern,
            rail: RailStyle::TickMarks,
            buttons: None,
        }
        .show(
            &mut child,
            UiTokens::resolve(&ctx),
            &mut 0.0,
            0.33,
            160.0,
            "Stepped rail",
        );
        assert!(response.rect.height() >= 10.0);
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
            RailStyle::RecessedTrack,
            RailStyle::AccentTrack,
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

#[cfg(test)]
#[test]
fn middle_click_latches_and_scrolls_continuously_in_both_directions() {
    let ctx = egui::Context::default();
    let start = egui::pos2(100.0, 70.0);
    let near = egui::pos2(135.0, 100.0);
    let outside = egui::pos2(255.0, 200.0);
    let mut time = 0.0;
    let mut frame = |events, enabled| {
        time += 0.016;
        let mut offset = Vec2::ZERO;
        let output = ctx.run_ui(
            egui::RawInput {
                time: Some(time),
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(300.0, 250.0),
                )),
                events,
                ..Default::default()
            },
            |ui| {
                offset = ScrollView::default()
                    .show_with_middle_pan(
                        ui,
                        UiTokens::resolve(ui.ctx()),
                        ScrollArea::both()
                            .max_width(220.0)
                            .max_height(160.0)
                            .auto_shrink([false; 2]),
                        enabled,
                        |ui| {
                            ui.set_min_size(egui::vec2(600.0, 500.0));
                        },
                    )
                    .state
                    .clamped_offset();
            },
        );
        let scrolling = output.platform_output.cursor_icon == egui::CursorIcon::AllScroll;
        output.drop_without_applying_deltas();
        (offset, scrolling)
    };
    frame(vec![], true);
    assert_eq!(
        frame(vec![pointer(start, true), pointer(start, false)], true),
        (Vec2::ZERO, true)
    );
    let idle = frame(
        vec![egui::Event::PointerMoved(start + Vec2::splat(4.0))],
        true,
    );
    assert_eq!(idle, (Vec2::ZERO, true));
    let near = frame(vec![egui::Event::PointerMoved(near)], true).0;
    assert!(near.x > 0.0 && near.y > 0.0);
    let far = frame(vec![egui::Event::PointerMoved(outside)], true).0;
    assert!(far.x - near.x > near.x && far.y - near.y > near.y);
    let continued = frame(vec![], true).0;
    assert!(continued.x > far.x && continued.y > far.y);
    let reverse = frame(
        vec![egui::Event::PointerMoved(start - Vec2::splat(55.0))],
        true,
    )
    .0;
    assert!(reverse.x < continued.x && reverse.y < continued.y);
    let escape = egui::Event::Key {
        key: egui::Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    };
    assert_eq!(frame(vec![escape], true), (reverse, false));
    assert_eq!(frame(vec![], true), (reverse, false));

    assert!(frame(vec![pointer(start, true)], true).1);
    let moved = frame(vec![egui::Event::PointerMoved(outside)], true).0;
    assert_eq!(frame(vec![pointer(outside, false)], true), (moved, false));

    assert!(frame(vec![pointer(start, true), pointer(start, false)], true).1);
    assert!(!frame(vec![pointer(start, true), pointer(start, false)], true).1);
    assert!(!frame(vec![pointer(start, true), pointer(start, false)], false).1);
}

#[cfg(test)]
fn pointer(pos: Pos2, pressed: bool) -> egui::Event {
    egui::Event::PointerButton {
        pos,
        button: PointerButton::Middle,
        pressed,
        modifiers: egui::Modifiers::NONE,
    }
}

#[cfg(test)]
#[test]
fn adjacent_views_keep_autoscroll_on_the_clicked_view() {
    let ctx = egui::Context::default();
    let mut time = 0.0;
    let mut frame = |events| {
        time += 0.016;
        let mut views = [(Rect::NOTHING, Vec2::ZERO); 2];
        ctx.run_ui(
            egui::RawInput {
                time: Some(time),
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(400.0, 300.0))),
                events,
                ..Default::default()
            },
            |ui| {
                let tokens = UiTokens::resolve(ui.ctx());
                for (index, view) in views.iter_mut().enumerate() {
                    let output = ScrollView::default().show(
                        ui,
                        tokens,
                        ScrollArea::both()
                            .id_salt(index)
                            .max_width(240.0)
                            .max_height(95.0)
                            .auto_shrink([false; 2]),
                        |ui| ui.set_min_size(egui::vec2(650.0, 500.0)),
                    );
                    *view = (output.inner_rect, output.state.clamped_offset());
                }
            },
        )
        .drop_without_applying_deltas();
        views
    };
    let [_, (second, _)] = frame(vec![]);
    let anchor = second.center();
    frame(vec![pointer(anchor, true), pointer(anchor, false)]);
    let [(.., first), (.., second)] =
        frame(vec![egui::Event::PointerMoved(anchor + Vec2::splat(40.0))]);
    assert_eq!(first, Vec2::ZERO);
    assert!(second.x > 0.0 && second.y > 0.0, "{second:?}");
}

#[cfg(test)]
#[test]
fn animated_gutter_fades_without_changing_content_size() {
    for pixels_per_point in [1.0, 1.5, 2.0] {
        check_animated_gutter(pixels_per_point);
    }
}

#[cfg(test)]
fn check_animated_gutter(pixels_per_point: f32) {
    let ctx = egui::Context::default();
    let frame = |layout, visibility, time, pointer, wheel| {
        let mut viewport = Vec2::ZERO;
        let mut bounds = Rect::NOTHING;
        let mut rail = egui::Color32::TRANSPARENT;
        let mut events = vec![egui::Event::PointerMoved(pointer)];
        if wheel {
            events.push(egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0.0, -70.0),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Unknown,
                modifiers: egui::Modifiers::NONE,
            });
        }
        let mut input = egui::RawInput {
            time: Some(time),
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(340.0, 300.0))),
            events,
            ..Default::default()
        };
        input
            .viewports
            .get_mut(&egui::ViewportId::ROOT)
            .unwrap()
            .native_pixels_per_point = Some(pixels_per_point);
        let output = ctx.run_ui(input, |ui| {
            let tokens = UiTokens::resolve(&ctx);
            rail = RailStyle::AccentTrack.fill(tokens).gamma_multiply(0.8);
            let shown = ScrollView {
                layout,
                rail: RailStyle::AccentTrack,
                ..Default::default()
            }
            .show_with_options(
                ui,
                tokens,
                ScrollArea::both()
                    .max_width(240.0)
                    .max_height(150.0)
                    .auto_shrink([false; 2]),
                ScrollViewOptions {
                    visibility,
                    ..Default::default()
                },
                |ui| ui.set_min_size(egui::vec2(600.0, 500.0)),
            )
            .inner_rect;
            viewport = shown.size();
            bounds = ui.min_rect();
        });
        let mut visible = false;
        for clipped in &output.shapes {
            if let egui::Shape::Rect(rect) = &clipped.shape
                && rect.fill == rail
            {
                assert!(
                    bounds
                        .expand(1.0 / pixels_per_point)
                        .contains_rect(rect.rect)
                );
                visible = true;
            }
        }
        output.drop_without_applying_deltas();
        (viewport, visible)
    };
    let gutter = Layout::ReservedGutter;
    let hover = Visibility::OnHover;
    let inside = egui::pos2(100.0, 80.0);
    let outside = egui::pos2(310.0, 240.0);
    let (fixed, visible) = frame(gutter, hover, 0.0, outside, false);
    assert!(!visible);
    frame(gutter, hover, 0.1, inside, false);
    assert_eq!(frame(gutter, hover, 0.4, inside, false), (fixed, true));
    frame(gutter, hover, 0.5, outside, false);
    assert_eq!(frame(gutter, hover, 0.8, outside, false), (fixed, false));
    let (overlay, _) = frame(Layout::Overlay, hover, 1.0, outside, false);
    assert!(overlay.x > fixed.x && overlay.y > fixed.y);

    let on_scroll = Visibility::OnScroll;
    crate::AnimationConfig::set_enabled(&ctx, false);
    assert_eq!(frame(gutter, on_scroll, 2.0, inside, false), (fixed, false));
    assert_eq!(frame(gutter, on_scroll, 2.1, inside, true), (fixed, true));
    assert_eq!(frame(gutter, on_scroll, 2.2, outside, false), (fixed, true));
    assert_eq!(
        frame(gutter, on_scroll, 3.2, outside, false),
        (fixed, false)
    );
}
