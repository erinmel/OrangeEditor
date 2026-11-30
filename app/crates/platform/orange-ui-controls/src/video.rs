//! A video player: the frame letterboxed in a 16:9 viewport, with an overlay bar for
//! play, a scrubber with a time tooltip, volume and mute, playback speed and an
//! expanded view. The bar fades out after three seconds without pointer movement
//! while playing, and stays while paused or while one of its controls has focus.
//!
//! With the player focused, Space or K plays and pauses, J and L move 10 seconds,
//! Left and Right move 5 seconds, Home and End go to the ends, Up and Down change the
//! volume, M mutes and F expands. The host owns decoding, audio and the clock.
use egui::{
    Color32, Id, Key, Modifiers, PointerButton, Rect, Response, Sense, Ui, Vec2, pos2, vec2,
};

use crate::UiTokens;
use crate::media::{MediaGlyph, glyph_button};

/// Playback speeds offered by the speed menu.
pub const RATES: [f32; 6] = [0.5, 0.75, 1.0, 1.25, 1.5, 2.0];
const SEEK_STEP: f32 = 5.0;
const TRACK_HEIGHT: f32 = 14.0;

/// Seconds without pointer movement before the controls fade while playing.
const IDLE_SECONDS: f64 = 3.0;

/// Host-localized labels for [`VideoPlayer`].
#[derive(Clone, Copy, Debug)]
pub struct VideoLabels<'a> {
    pub player: &'a str,
    pub play: &'a str,
    pub pause: &'a str,
    pub mute: &'a str,
    pub unmute: &'a str,
    pub no_audio: &'a str,
    pub volume: &'a str,
    pub position: &'a str,
    pub speed: &'a str,
    pub expand: &'a str,
    pub collapse: &'a str,
}

/// A change a person asked for. The host applies it to its playback.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum VideoEvent {
    Play,
    Pause,
    /// Seek to this many seconds.
    Seek(f32),
    Volume(f32),
    Mute(bool),
    Rate(f32),
    Expand(bool),
}

/// The host's playback state for one frame.
#[derive(Clone, Copy, Debug)]
pub struct VideoPlayer {
    /// The current decoded frame, if any.
    pub frame: Option<egui::load::SizedTexture>,
    pub position: f32,
    pub duration: f32,
    pub playing: bool,
    pub volume: f32,
    pub muted: bool,
    pub rate: f32,
    pub has_audio: bool,
    pub expanded: bool,
}

/// A time as `m:ss`, or `h:mm:ss` from an hour.
pub fn timestamp(seconds: f32) -> String {
    let total = if seconds.is_finite() {
        seconds.max(0.0) as u64
    } else {
        0
    };
    let (hours, minutes, seconds) = (total / 3600, total / 60 % 60, total % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

impl VideoPlayer {
    /// Draws the player into the available width, at most `max_height` tall.
    /// Returns the viewport response and the change asked for this frame.
    #[allow(clippy::too_many_lines)]
    pub fn show(
        mut self,
        ui: &mut Ui,
        tokens: UiTokens,
        max_height: f32,
        labels: VideoLabels<'_>,
    ) -> (Response, Option<VideoEvent>) {
        let (position, duration) = timeline_bounds(self.position, self.duration);
        self.volume = if self.volume.is_finite() {
            self.volume.clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.rate = if self.rate.is_finite() && self.rate > 0.0 {
            self.rate
        } else {
            1.0
        };
        let width = crate::layout::fill_width(ui, None);
        let size = vec2(width, (width * 9.0 / 16.0).min(max_height.max(1.0)));
        let (viewport, response) = ui.allocate_exact_size(size, Sense::click());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Video, true, labels.player));
        if !viewport.is_positive() || !ui.is_rect_visible(viewport) {
            return (response, None);
        }
        let scope_id = response.id.with("keyboard-scope");
        let (bar_focus, menu_open) = ui
            .data(|data| data.get_temp::<(Option<Id>, bool)>(scope_id))
            .unwrap_or_default();
        let bar_focused = bar_focus.is_some_and(|id| ui.memory(|m| m.has_focus(id)));
        let pointer_click = response.clicked_by(PointerButton::Primary);
        if pointer_click {
            response.request_focus();
        }
        let mut event = None;
        if response.enabled()
            && !ui.is_sizing_pass()
            && !menu_open
            && (response.has_focus() || bar_focused)
        {
            event = keyboard(ui, &self, position, duration);
        }
        let painter = ui.painter_at(viewport);
        painter.rect_filled(viewport, tokens.theme.radii().radius_md, Color32::BLACK);
        if let Some(frame) = self.frame
            && frame.size.x > 0.0
            && frame.size.y > 0.0
            && frame.size.is_finite()
        {
            let scale = (size.x / frame.size.x).min(size.y / frame.size.y);
            let rect = Rect::from_center_size(viewport.center(), frame.size * scale);
            egui::Image::from_texture(frame)
                .alt_text(labels.player)
                .paint_at(ui, rect);
        }

        let now = ui.input(|input| input.time);
        let activity_id = response.id.with("activity");
        let moved = ui.input(|input| input.pointer.delta() != Vec2::ZERO)
            && ui.rect_contains_pointer(viewport);
        if moved || pointer_click || event.is_some() {
            ui.data_mut(|data| data.insert_temp(activity_id, now));
        }
        let last = ui.data_mut(|data| *data.get_temp_mut_or_insert_with(activity_id, || now));
        let idle = now - last;
        let keep_controls = bar_focused || menu_open;
        let visible = !self.playing || idle < IDLE_SECONDS || keep_controls;
        if self.playing && idle < IDLE_SECONDS && !keep_controls {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_secs_f64(
                    IDLE_SECONDS - idle + 0.05,
                ));
        }
        let opacity = crate::AnimationConfig::from_ui(ui).animate(
            ui,
            response.id.with("controls"),
            if visible { 1.0 } else { 0.0 },
            crate::Motion::Overlay,
        );

        if response.double_clicked() {
            event = Some(VideoEvent::Expand(!self.expanded));
        } else if event.is_none()
            && (pointer_click
                || !menu_open
                    && response.clicked()
                    && ui.input(|input| input.modifiers == Modifiers::NONE))
        {
            event = Some(if self.playing {
                VideoEvent::Pause
            } else {
                VideoEvent::Play
            });
        }

        let strip = control_strip(ui, viewport);
        let mut focused_control = None;
        let mut menu_open = false;
        let mut track_focus = |control: &Response| {
            if control.clicked_by(PointerButton::Primary) || control.drag_started() {
                control.request_focus();
            }
            if control.has_focus() {
                focused_control = Some(control.id);
            }
        };
        let full_controls = strip.top() >= viewport.top()
            && strip.width() >= (ui.spacing().interact_size.y.max(24.0) * 3.0 + 44.0).max(120.0);
        let strip = if full_controls {
            strip
        } else {
            Rect::from_min_max(pos2(strip.left(), strip.bottom() - TRACK_HEIGHT), strip.max)
        };
        if opacity > 0.01 && strip.width() >= 16.0 && strip.top() >= viewport.top() {
            let mut bar = ui.new_child(
                egui::UiBuilder::new()
                    .id_salt(response.id.with("bar"))
                    .max_rect(strip)
                    .layout(egui::Layout::top_down(egui::Align::Min)),
            );
            bar.set_clip_rect(ui.clip_rect().intersect(strip));
            bar.set_opacity(opacity);
            if !visible {
                bar.disable();
            }
            bar.painter()
                .rect_filled(strip, 8, Color32::from_black_alpha(170));
            let ink = Color32::WHITE;
            let scrub = scrubber(&mut bar, position, duration, tokens, labels.position);
            track_focus(&scrub.0);
            if let Some(seconds) = scrub.1 {
                event = Some(VideoEvent::Seek(seconds));
            }
            if full_controls {
                bar.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    let (glyph, label) = if self.playing {
                        (MediaGlyph::Pause, labels.pause)
                    } else {
                        (MediaGlyph::Play, labels.play)
                    };
                    let play = glyph_button(ui, glyph, label, Some(ink), true);
                    track_focus(&play);
                    if play.clicked() {
                        event = Some(if self.playing {
                            VideoEvent::Pause
                        } else {
                            VideoEvent::Play
                        });
                    }
                    let muted = self.muted || self.volume <= 0.0 || !self.has_audio;
                    let label = match (self.has_audio, muted) {
                        (false, _) => labels.no_audio,
                        (true, true) => labels.unmute,
                        (true, false) => labels.mute,
                    };
                    let mute = glyph_button(
                        ui,
                        MediaGlyph::Volume { muted },
                        label,
                        Some(ink),
                        self.has_audio,
                    );
                    track_focus(&mute);
                    if mute.clicked() {
                        event = Some(if muted && self.volume <= 0.0 {
                            VideoEvent::Volume(0.75)
                        } else {
                            VideoEvent::Mute(!muted)
                        });
                    }
                    if self.has_audio && strip.width() >= 300.0 {
                        let mut volume = if self.muted { 0.0 } else { self.volume };
                        let slider = ui
                            .allocate_ui(vec2(72.0, ui.spacing().interact_size.y), |ui| {
                                crate::continuous_slider(
                                    ui,
                                    crate::Surface::Dialog,
                                    &mut volume,
                                    0.0..=1.0,
                                )
                            })
                            .inner
                            .accessible_name(labels.volume);
                        track_focus(&slider);
                        if slider.changed() {
                            event = Some(VideoEvent::Volume(volume));
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let (glyph, label) = if self.expanded {
                            (MediaGlyph::Expand { expanded: true }, labels.collapse)
                        } else {
                            (MediaGlyph::Expand { expanded: false }, labels.expand)
                        };
                        let expand = glyph_button(ui, glyph, label, Some(ink), true);
                        track_focus(&expand);
                        if expand.clicked() {
                            event = Some(VideoEvent::Expand(!self.expanded));
                        }
                        let speed = ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new(format!("{}×", self.rate)).color(ink),
                                )
                                .frame(false),
                            )
                            .on_hover_text(labels.speed)
                            .accessible_name(labels.speed);
                        let rates = speed.id.with("rates");
                        track_focus(&speed);
                        crate::overlay::show(ui, &speed, rates, Some(96.0), |ui| {
                            for rate in RATES {
                                let current = (rate - self.rate).abs() < f32::EPSILON;
                                if crate::button(
                                    ui,
                                    crate::Surface::Dialog,
                                    crate::Action::Toggle(current),
                                    true,
                                    egui::Button::new(format!("{rate}×"))
                                        .min_size(vec2(ui.available_width(), 0.0)),
                                )
                                .clicked()
                                {
                                    event = Some(VideoEvent::Rate(rate));
                                    crate::overlay::close(
                                        ui,
                                        crate::overlay::MenuCloseBehavior::CloseSelf,
                                    );
                                }
                            }
                        });
                        menu_open = crate::overlay::is_open(ui.ctx(), rates);
                        if strip.width() >= 230.0 {
                            ui.with_layout(
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| {
                                    ui.add(
                                        egui::Label::new(
                                            egui::RichText::new(format!(
                                                "{} / {}",
                                                timestamp(position),
                                                timestamp(duration)
                                            ))
                                            .monospace()
                                            .color(ink),
                                        )
                                        .truncate(),
                                    );
                                },
                            );
                        }
                    });
                });
            }
        }
        if !menu_open && crate::visible_focus(ui, &response) {
            painter.rect_stroke(
                viewport,
                tokens.theme.radii().radius_md,
                tokens.theme.focus_ring,
                egui::StrokeKind::Inside,
            );
        }
        if !ui.is_sizing_pass() {
            let focused = focused_control.or_else(|| response.has_focus().then_some(response.id));
            if let Some(id) = focused
                && !menu_open
            {
                ui.memory_mut(|memory| {
                    memory.set_focus_lock_filter(
                        id,
                        egui::EventFilter {
                            horizontal_arrows: true,
                            vertical_arrows: true,
                            ..Default::default()
                        },
                    );
                });
            }
            ui.data_mut(|data| data.insert_temp(scope_id, (focused_control, menu_open)));
        }
        (response, event)
    }
}

fn keyboard(ui: &Ui, player: &VideoPlayer, position: f32, duration: f32) -> Option<VideoEvent> {
    if ui.input(|input| input.modifiers != Modifiers::NONE) {
        return None;
    }
    let pressed = |key| ui.input_mut(|input| input.consume_key(Modifiers::NONE, key));
    let seek = |delta: f32| Some(VideoEvent::Seek((position + delta).clamp(0.0, duration)));
    if pressed(Key::Space) || pressed(Key::K) {
        Some(if player.playing {
            VideoEvent::Pause
        } else {
            VideoEvent::Play
        })
    } else if pressed(Key::J) {
        seek(-10.0)
    } else if pressed(Key::L) {
        seek(10.0)
    } else if let Some(seconds) = seek_keys(ui, position, duration) {
        Some(VideoEvent::Seek(seconds))
    } else if player.has_audio && pressed(Key::ArrowUp) {
        Some(VideoEvent::Volume((player.volume + 0.1).min(1.0)))
    } else if player.has_audio && pressed(Key::ArrowDown) {
        Some(VideoEvent::Volume((player.volume - 0.1).max(0.0)))
    } else if player.has_audio && pressed(Key::M) {
        Some(VideoEvent::Mute(!player.muted))
    } else if pressed(Key::F) {
        Some(VideoEvent::Expand(!player.expanded))
    } else {
        None
    }
}

fn control_strip(ui: &Ui, viewport: Rect) -> Rect {
    let row = ui.spacing().interact_size.y.max(24.0);
    let height = TRACK_HEIGHT + ui.spacing().item_spacing.y + row;
    let bottom = viewport.bottom() - 4.0;
    Rect::from_min_max(
        pos2(viewport.left() + 6.0, bottom - height),
        pos2(viewport.right() - 6.0, bottom),
    )
}

pub(crate) fn timeline_bounds(position: f32, duration: f32) -> (f32, f32) {
    let duration = if duration.is_finite() {
        duration.max(0.0)
    } else {
        0.0
    };
    let position = if position.is_finite() {
        position.clamp(0.0, duration)
    } else {
        0.0
    };
    (position, duration)
}

fn seek_keys(ui: &Ui, position: f32, duration: f32) -> Option<f32> {
    if ui.input(|input| input.modifiers != Modifiers::NONE) {
        return None;
    }
    let [left, right, home, end] =
        crate::consume_plain_keys(ui, [Key::ArrowLeft, Key::ArrowRight, Key::Home, Key::End]);
    match (left, right, home, end) {
        (_, _, true, _) => Some(0.0),
        (_, _, _, true) => Some(duration),
        (true, _, _, _) => Some((position - SEEK_STEP).max(0.0)),
        (_, true, _, _) => Some((position + SEEK_STEP).min(duration)),
        _ => None,
    }
}

fn pointer_fraction(rect: Rect, x: f32) -> f32 {
    ((x - rect.left()) / rect.width().max(f32::EPSILON)).clamp(0.0, 1.0)
}

pub(crate) fn timeline_input(
    ui: &Ui,
    response: &Response,
    position: f32,
    duration: f32,
    label: &str,
) -> Option<f32> {
    response
        .widget_info(|| egui::WidgetInfo::slider(response.enabled(), f64::from(position), label));
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_min_numeric_value(0.0);
        node.set_max_numeric_value(f64::from(duration));
        node.set_numeric_value_step(f64::from(SEEK_STEP));
        node.set_value(format!("{} / {}", timestamp(position), timestamp(duration)));
    });
    if (response.clicked_by(PointerButton::Primary) || response.dragged())
        && let Some(pointer) = response.interact_pointer_pos()
    {
        response.request_focus();
        return Some(pointer_fraction(response.rect, pointer.x) * duration);
    }
    response
        .has_focus()
        .then(|| seek_keys(ui, position, duration))
        .flatten()
}

/// A seek bar with a played fill, a hover time and keyboard steps. Returns the bar
/// and the seconds to seek to.
pub(crate) fn scrubber(
    ui: &mut Ui,
    position: f32,
    duration: f32,
    tokens: UiTokens,
    label: &str,
) -> (Response, Option<f32>) {
    let (rect, response) = ui.allocate_exact_size(
        vec2(ui.available_width(), TRACK_HEIGHT),
        Sense::click_and_drag(),
    );
    let seek = timeline_input(ui, &response, position, duration, label);
    let shown = seek.unwrap_or(position);
    let played = if duration > 0.0 {
        shown / duration
    } else {
        0.0
    };
    let track = Rect::from_center_size(
        rect.center(),
        vec2(rect.width(), if response.hovered() { 5.0 } else { 3.0 }),
    );
    let painter = ui.painter();
    painter.rect_filled(track, 2, Color32::from_white_alpha(70));
    let mut fill = track;
    fill.set_right(track.left() + track.width() * played);
    painter.rect_filled(fill, 2, tokens.theme.primary);
    if response.hovered() || response.dragged() || response.has_focus() {
        painter.circle_filled(
            pos2(fill.right(), track.center().y),
            6.0,
            tokens.theme.primary,
        );
    }
    if response.has_focus() {
        painter.rect_stroke(rect, 3, tokens.theme.focus_ring, egui::StrokeKind::Outside);
    }
    if let Some(pointer) = response.hover_pos() {
        let at = pointer_fraction(rect, pointer.x) * duration;
        response.clone().on_hover_text_at_pointer(timestamp(at));
    }
    (response, seek)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn labels() -> VideoLabels<'static> {
        VideoLabels {
            player: "Video",
            play: "Play",
            pause: "Pause",
            mute: "Mute",
            unmute: "Unmute",
            no_audio: "No audio",
            volume: "Volume",
            position: "Position",
            speed: "Speed",
            expand: "Expand",
            collapse: "Collapse",
        }
    }

    fn player(playing: bool) -> VideoPlayer {
        VideoPlayer {
            frame: None,
            position: 12.0,
            duration: 60.0,
            playing,
            volume: 0.5,
            muted: false,
            rate: 1.0,
            has_audio: true,
            expanded: false,
        }
    }

    #[test]
    fn timestamps_show_minutes_and_hours() {
        assert_eq!(timestamp(5.4), "0:05");
        assert_eq!(timestamp(125.0), "2:05");
        assert_eq!(timestamp(3725.0), "1:02:05");
        assert_eq!(timestamp(f32::NAN), "0:00");
    }

    #[test]
    fn a_clipped_video_reserves_its_size_without_scheduling_idle_controls() {
        let ctx = egui::Context::default();
        for _ in 0..4 {
            ctx.run_ui(Default::default(), |ui| {
                ui.set_width(240.0);
                ui.set_clip_rect(Rect::from_min_size(pos2(0.0, 200.0), vec2(240.0, 80.0)));
                let (response, event) =
                    player(true).show(ui, UiTokens::resolve(&ctx), 120.0, labels());
                assert_eq!(response.rect.size(), vec2(240.0, 120.0));
                assert!(event.is_none());
                assert!(response.interact_rect.is_negative());
            })
            .drop_without_applying_deltas();
        }
        assert!(!ctx.has_requested_repaint());
    }

    #[test]
    fn controls_fit_tall_density_and_skip_a_viewport_too_short_for_the_bar() {
        let ctx = egui::Context::default();
        for (height, controls_visible) in [(40.0, false), (120.0, true)] {
            let output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(320.0, 240.0))),
                    ..Default::default()
                },
                |ui| {
                    ui.spacing_mut().interact_size.y = 40.0;
                    player(false).show(ui, UiTokens::resolve(ui.ctx()), height, labels());
                },
            );
            assert_eq!(
                orange_testkit::ui::text_center(&output.shapes, "1×").is_some(),
                controls_visible
            );
            output.drop_without_applying_deltas();
        }
    }

    #[test]
    fn focused_seek_bar_steps_and_jumps_to_endpoints() {
        let ctx = egui::Context::default();
        let render = |events| {
            let mut seek = None;
            ctx.run_ui(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ui| {
                    let (response, target) =
                        scrubber(ui, 12.0, 60.0, UiTokens::resolve(ui.ctx()), "Position");
                    response.request_focus();
                    seek = target;
                },
            )
            .drop_without_applying_deltas();
            seek
        };
        assert_eq!(render(Vec::new()), None);
        for (key, expected) in [
            (Key::ArrowRight, 17.0),
            (Key::ArrowLeft, 7.0),
            (Key::Home, 0.0),
            (Key::End, 60.0),
        ] {
            assert_eq!(
                render(vec![egui::Event::Key {
                    key,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: Modifiers::NONE,
                }]),
                Some(expected)
            );
        }
    }

    #[test]
    fn focused_player_keys_play_seek_and_expand() {
        let ctx = egui::Context::default();
        for (key, playing, expected) in [
            (Key::Space, false, VideoEvent::Play),
            (Key::K, true, VideoEvent::Pause),
            (Key::L, true, VideoEvent::Seek(22.0)),
            (Key::J, true, VideoEvent::Seek(2.0)),
            (Key::ArrowLeft, true, VideoEvent::Seek(7.0)),
            (Key::End, true, VideoEvent::Seek(60.0)),
            (Key::F, true, VideoEvent::Expand(true)),
            (Key::M, true, VideoEvent::Mute(true)),
        ] {
            let mut event = None;
            for press in [false, true] {
                let events = if press {
                    vec![egui::Event::Key {
                        key,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers: Modifiers::NONE,
                    }]
                } else {
                    Vec::new()
                };
                ctx.run_ui(
                    egui::RawInput {
                        events,
                        ..Default::default()
                    },
                    |ui| {
                        ui.set_width(480.0);
                        let tokens = UiTokens::resolve(ui.ctx());
                        let (response, shown) = player(playing).show(ui, tokens, 300.0, labels());
                        response.request_focus();
                        if press {
                            event = shown;
                        }
                    },
                )
                .drop_without_applying_deltas();
            }
            assert_eq!(event, Some(expected), "{key:?}");
        }
    }

    #[test]
    fn shortcuts_follow_pointer_focus_across_the_player_and_leave_outside_inputs_alone() {
        let ctx = egui::Context::default();
        let render = |events| {
            let mut result = None;
            let output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(500.0, 400.0))),
                    events,
                    ..Default::default()
                },
                |ui| {
                    let (viewport, event) =
                        player(true).show(ui, UiTokens::resolve(ui.ctx()), 260.0, labels());
                    let outside = ui.button("Outside");
                    let (_, menu_open) = ui
                        .data(|data| {
                            data.get_temp::<(Option<Id>, bool)>(viewport.id.with("keyboard-scope"))
                        })
                        .unwrap_or_default();
                    result = Some((viewport.rect, outside.rect, event, menu_open));
                },
            );
            let speed = orange_testkit::ui::text_center(&output.shapes, "1×");
            output.drop_without_applying_deltas();
            let (viewport, outside, event, menu_open) = result.unwrap();
            (viewport, outside, event, menu_open, speed)
        };
        let click = |pos| {
            render(vec![egui::Event::PointerMoved(pos)]);
            let button = |pressed| egui::Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            render(vec![button(true)]);
            render(vec![button(false)]).2
        };
        let press = |key, modifiers| {
            let event = |pressed| egui::Event::Key {
                key,
                physical_key: Some(key),
                pressed,
                repeat: false,
                modifiers,
            };
            let result = render(vec![event(true)]).2;
            render(vec![event(false)]);
            result
        };

        let (viewport, outside, _, _, speed) = render(Vec::new());
        click(viewport.center());
        assert_eq!(press(Key::Enter, Modifiers::NONE), Some(VideoEvent::Pause));
        assert_eq!(press(Key::J, Modifiers::NONE), Some(VideoEvent::Seek(2.0)));
        let scrub = pos2(viewport.center().x, viewport.bottom() - 45.0);
        assert!(matches!(click(scrub), Some(VideoEvent::Seek(_))));
        for (key, expected) in [
            (Key::Space, VideoEvent::Pause),
            (Key::L, VideoEvent::Seek(22.0)),
            (Key::ArrowRight, VideoEvent::Seek(17.0)),
            (Key::ArrowUp, VideoEvent::Volume(0.6)),
            (Key::M, VideoEvent::Mute(true)),
            (Key::F, VideoEvent::Expand(true)),
        ] {
            assert_eq!(press(key, Modifiers::NONE), Some(expected), "{key:?}");
        }
        click(speed.expect("speed control"));
        assert!(render(Vec::new()).3, "speed menu opens");
        assert_eq!(press(Key::F, Modifiers::NONE), None);
        press(Key::Escape, Modifiers::NONE);
        assert!(!render(Vec::new()).3, "Escape closes the speed menu");
        click(outside.center());
        assert_eq!(press(Key::F, Modifiers::NONE), None);
    }

    #[test]
    fn controls_fade_after_idle_playback_and_stay_while_paused() {
        let ctx = egui::Context::default();
        let frame = |time: f64, playing: bool| {
            let output = ctx.run_ui(
                egui::RawInput {
                    time: Some(time),
                    ..Default::default()
                },
                |ui| {
                    ui.set_width(480.0);
                    let tokens = UiTokens::resolve(ui.ctx());
                    crate::AnimationConfig::set_enabled(ui.ctx(), false);
                    let _ = player(playing).show(ui, tokens, 300.0, labels());
                },
            );
            let shows_time = output.shapes.iter().any(|shape| {
                matches!(&shape.shape, egui::Shape::Text(text) if text.galley.text().contains(" / "))
            });
            output.drop_without_applying_deltas();
            shows_time
        };
        assert!(frame(0.0, true));
        assert!(!frame(4.0, true));
        assert!(frame(4.1, false));
    }
}
