//! Voice messages, as in chat apps: a recorder that records while the microphone is
//! held, cancels when the pointer slides left and locks for hands-free recording when
//! it slides up, and a message bubble that plays a recording back.
//!
//! The host owns the microphone and the audio stream. It answers [`RecorderEvent`]s,
//! feeds the input level with [`VoiceRecorder::push_level`] and reports failures with
//! [`VoiceRecorder::fail`]. Recording never blocks the UI thread.
use std::collections::VecDeque;
use std::time::Duration;

use egui::{Key, Pos2, Rect, Response, Sense, Ui, Vec2, pos2, vec2};

use crate::UiTokens;
use crate::media::{MediaGlyph, glyph_button};
use crate::video::{timeline_bounds, timeline_input, timestamp};

/// Pointer travel that cancels (left) or locks (up) a held recording.
const CANCEL_DISTANCE: f32 = 80.0;
const LOCK_DISTANCE: f32 = 56.0;
const MIC_SIZE: f32 = 32.0;
const MIC_GLYPH_SIZE: f32 = 16.0;
const SPEED_WIDTH: f32 = 44.0;
const MESSAGE_WAVE_HEIGHT: f32 = 20.0;
const RECORDER_BODY_HEIGHT: f32 = 56.0;
/// Input levels kept for the live waveform.
pub const LIVE_LEVEL_HISTORY: usize = 48;
/// Each bar covers this much captured audio.
pub const LIVE_LEVEL_INTERVAL: Duration = Duration::from_millis(50);

/// Where a recording is in its life.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RecorderPhase {
    #[default]
    Idle,
    /// Recording. `locked` is hands-free; otherwise the pointer is still held.
    Recording {
        locked: bool,
    },
    Paused,
    /// Stopped with a take to play back, send or discard.
    Review,
    Failed,
}

/// What the host should do with its capture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecorderEvent {
    Start,
    Pause,
    Resume,
    /// Stop and keep the take for review.
    Stop,
    /// Stop and discard the take.
    Cancel,
    /// Send the reviewed take.
    Send,
}

/// Host-localized labels for [`VoiceRecorder`].
#[derive(Clone, Copy, Debug)]
pub struct RecorderLabels<'a> {
    pub record: &'a str,
    /// Shown beside the idle microphone, such as "Hold to record · Slide up to lock".
    pub hint: &'a str,
    pub slide_to_cancel: &'a str,
    pub slide_to_lock: &'a str,
    pub pause: &'a str,
    pub resume: &'a str,
    pub stop: &'a str,
    pub discard: &'a str,
    pub send: &'a str,
    pub retry: &'a str,
    /// Shown when a held take ends before the minimum length.
    pub too_short: &'a str,
}

/// The recorder's state machine and live waveform. Keep one per composer.
#[derive(Clone, Debug)]
pub struct VoiceRecorder {
    phase: RecorderPhase,
    levels: VecDeque<f32>,
    elapsed: Duration,
    origin: Option<Pos2>,
    message: Option<String>,
    /// Takes shorter than this are discarded when a held recording is released.
    pub min_length: Duration,
    /// Recording stops for review at this length.
    pub limit: Option<Duration>,
}

impl Default for VoiceRecorder {
    fn default() -> Self {
        Self {
            phase: RecorderPhase::Idle,
            levels: VecDeque::with_capacity(LIVE_LEVEL_HISTORY),
            elapsed: Duration::ZERO,
            origin: None,
            message: None,
            min_length: Duration::from_secs(1),
            limit: None,
        }
    }
}

impl VoiceRecorder {
    /// Stops recording for review once a take reaches `limit`.
    #[must_use]
    pub fn with_limit(mut self, limit: Duration) -> Self {
        self.limit = Some(limit);
        self
    }

    pub fn phase(&self) -> RecorderPhase {
        self.phase
    }

    pub fn elapsed(&self) -> Duration {
        self.elapsed
    }

    /// Adds the latest input peak in dBFS and the captured length.
    pub fn push_level(&mut self, dbfs: f32, elapsed: Duration) {
        if elapsed <= self.elapsed {
            return;
        }
        let level = if dbfs.is_finite() {
            ((dbfs + 60.0) / 60.0).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let window =
            |time: Duration| time.as_nanos().saturating_sub(1) / LIVE_LEVEL_INTERVAL.as_nanos();
        let advanced = window(elapsed) - window(self.elapsed);
        if advanced == 0
            && let Some(peak) = self.levels.back_mut()
        {
            *peak = peak.max(level);
        } else {
            let added = advanced.clamp(1, LIVE_LEVEL_HISTORY as u128) as usize;
            let discard = (self.levels.len() + added).saturating_sub(LIVE_LEVEL_HISTORY);
            self.levels.drain(..discard);
            self.levels.extend(std::iter::repeat_n(0.0, added - 1));
            self.levels.push_back(level);
        }
        self.elapsed = elapsed;
    }

    /// Reports that capture could not start or was lost.
    pub fn fail(&mut self, message: impl Into<String>) {
        self.phase = RecorderPhase::Failed;
        self.origin = None;
        self.message = Some(message.into());
    }

    /// Keeps usable audio for review when the host has stopped an interrupted capture.
    /// The host owns the take and calls this only after saving the samples it received.
    pub fn review_interrupted(&mut self, message: impl Into<String>) {
        let _ = self.stop();
        self.message = Some(message.into());
    }

    /// Moves an active recording to review, for a host's persistent Stop button.
    pub fn stop_for_review(&mut self) {
        if matches!(
            self.phase,
            RecorderPhase::Recording { .. } | RecorderPhase::Paused
        ) {
            let _ = self.stop();
        }
    }

    /// Returns to idle after a take was sent or discarded elsewhere.
    pub fn reset(&mut self) {
        *self = Self {
            min_length: self.min_length,
            limit: self.limit,
            ..Self::default()
        };
    }

    fn start(&mut self, locked: bool, origin: Option<Pos2>) -> Option<RecorderEvent> {
        let (min_length, limit) = (self.min_length, self.limit);
        *self = Self {
            phase: RecorderPhase::Recording { locked },
            origin,
            min_length,
            limit,
            ..Self::default()
        };
        Some(RecorderEvent::Start)
    }

    fn cancel(&mut self, message: Option<&str>) -> Option<RecorderEvent> {
        self.reset();
        self.message = message.map(str::to_owned);
        Some(RecorderEvent::Cancel)
    }

    fn stop(&mut self) -> Option<RecorderEvent> {
        self.phase = RecorderPhase::Review;
        self.origin = None;
        Some(RecorderEvent::Stop)
    }

    /// Commits the gesture at the release position.
    fn follow_hold(&mut self, ui: &Ui, too_short: &str) -> Option<RecorderEvent> {
        let origin = self.origin?;
        if !ui.input(|input| input.raw.focused) {
            return self.cancel(None);
        }
        let (down, release) = ui.input(|input| {
            if input.pointer.primary_down() {
                return (true, None);
            }
            let release = input.events.iter().rev().find_map(|event| match event {
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    ..
                } => Some(*pos),
                _ => None,
            });
            (false, release)
        });
        if down {
            return None;
        }
        let Some(pointer) = release else {
            return self.cancel(None);
        };
        let (cancel, lock) = hold_progress(origin, pointer, ui.ctx().content_rect().top());
        if cancel >= 1.0 && cancel >= lock {
            return self.cancel(None);
        }
        if lock >= 1.0 {
            self.phase = RecorderPhase::Recording { locked: true };
            self.origin = None;
            return None;
        }
        if self.elapsed < self.min_length {
            self.cancel(Some(too_short))
        } else {
            self.stop()
        }
    }

    /// Draws the recorder bar and returns what the host should do this frame.
    #[allow(clippy::too_many_lines)]
    pub fn show(
        &mut self,
        ui: &mut Ui,
        tokens: UiTokens,
        labels: RecorderLabels<'_>,
    ) -> Option<RecorderEvent> {
        self.show_with_hands_free(ui, tokens, labels, None)
    }

    /// Optionally exposes a click-to-start path for hands-free recording.
    #[allow(clippy::too_many_lines)]
    pub fn show_with_hands_free(
        &mut self,
        ui: &mut Ui,
        tokens: UiTokens,
        labels: RecorderLabels<'_>,
        hands_free: Option<&str>,
    ) -> Option<RecorderEvent> {
        let mut event = None;
        let recording = matches!(
            self.phase,
            RecorderPhase::Recording { .. } | RecorderPhase::Paused
        );
        if recording && ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, Key::Escape))
        {
            return self.cancel(None);
        }
        if matches!(self.phase, RecorderPhase::Recording { .. })
            && self.limit.is_some_and(|limit| self.elapsed >= limit)
        {
            return self.stop();
        }
        if self.phase == (RecorderPhase::Recording { locked: false }) {
            event = self.follow_hold(ui, labels.too_short);
        }
        crate::layout::island(tokens, tokens.theme.radii().radius_lg).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.set_min_height(RECORDER_BODY_HEIGHT);
            match self.phase {
                RecorderPhase::Idle | RecorderPhase::Failed => {
                    let failed = self.phase == RecorderPhase::Failed;
                    ui.allocate_ui_with_layout(
                        vec2(ui.available_width(), MIC_SIZE),
                        egui::Layout::right_to_left(egui::Align::Center),
                        |ui| {
                            let mic = ui
                                .scope(|ui| {
                                    ui.spacing_mut().button_padding = Vec2::ZERO;
                                    crate::button_with(
                                        ui,
                                        crate::Surface::Card,
                                        crate::ButtonSpec::new(
                                            crate::ButtonStyle::Solid,
                                            crate::ButtonTone::Primary,
                                        )
                                        .geometry(
                                            crate::ButtonGeometry {
                                                radius: (MIC_SIZE / 2.0) as u8,
                                                ..crate::ButtonGeometry::ROUNDED
                                            },
                                        ),
                                        egui::Button::new(egui::Atom::paint(
                                            Vec2::splat(MIC_GLYPH_SIZE),
                                            |ui, args| {
                                                MediaGlyph::Microphone.paint(
                                                    ui.painter(),
                                                    args.rect.center(),
                                                    MIC_GLYPH_SIZE,
                                                    args.fallback_text_color,
                                                );
                                            },
                                        ))
                                        .min_size(Vec2::splat(MIC_SIZE))
                                        .sense(Sense::click_and_drag()),
                                    )
                                })
                                .inner
                                .accessible_name(if failed { labels.retry } else { labels.record })
                                .on_hover_text(labels.hint);
                            if mic.is_pointer_button_down_on()
                                && event.is_none()
                                && ui.input(|input| input.pointer.primary_down())
                            {
                                event = self
                                    .start(false, ui.input(|input| input.pointer.press_origin()));
                            } else if mic.clicked() && event.is_none() {
                                event = self.start(true, None);
                            }
                            if let Some(label) = hands_free
                                && crate::button(
                                    ui,
                                    crate::Surface::Card,
                                    crate::Action::Secondary,
                                    event.is_none(),
                                    egui::Button::new(label).truncate(),
                                )
                                .clicked()
                            {
                                event = self.start(true, None);
                            }
                            ui.add(
                                egui::Label::new(egui::RichText::new(labels.hint).weak()).wrap(),
                            );
                        },
                    );
                }
                RecorderPhase::Recording { .. } | RecorderPhase::Paused => {
                    let paused = self.phase == RecorderPhase::Paused;
                    let held = self.phase == (RecorderPhase::Recording { locked: false });
                    ui.allocate_ui_with_layout(
                        vec2(ui.available_width(), MIC_SIZE),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            let (dot, _) =
                                ui.allocate_exact_size(Vec2::splat(12.0), Sense::hover());
                            let color = if paused {
                                tokens.theme.text_muted
                            } else {
                                tokens.theme.danger
                            };
                            ui.painter().circle_filled(dot.center(), 4.0, color);
                            ui.monospace(timestamp(self.elapsed.as_secs_f32()));
                            let width = ui.available_width().max(0.0);
                            live_waveform(
                                ui,
                                tokens,
                                &self.levels,
                                self.elapsed,
                                vec2(width, 24.0),
                            );
                        },
                    );
                    if held {
                        ui.weak(labels.slide_to_cancel);
                    } else {
                        ui.horizontal_wrapped(|ui| {
                            if glyph_button(ui, MediaGlyph::Trash, labels.discard, None, true)
                                .clicked()
                            {
                                event = self.cancel(None);
                            }
                            let (glyph, label) = if paused {
                                (MediaGlyph::Record, labels.resume)
                            } else {
                                (MediaGlyph::Pause, labels.pause)
                            };
                            if glyph_button(ui, glyph, label, None, true).clicked() {
                                self.phase = if paused {
                                    RecorderPhase::Recording { locked: true }
                                } else {
                                    RecorderPhase::Paused
                                };
                                event = Some(if paused {
                                    RecorderEvent::Resume
                                } else {
                                    RecorderEvent::Pause
                                });
                            }
                            if glyph_button(ui, MediaGlyph::Stop, labels.stop, None, true).clicked()
                            {
                                event = self.stop();
                            }
                        });
                    }
                }
                RecorderPhase::Review => {
                    ui.horizontal_wrapped(|ui| {
                        if glyph_button(ui, MediaGlyph::Trash, labels.discard, None, true).clicked()
                        {
                            event = self.cancel(None);
                        }
                        ui.monospace(timestamp(self.elapsed.as_secs_f32()));
                        if self.send_button(ui, labels.send) {
                            event = Some(RecorderEvent::Send);
                        }
                    });
                }
            }
        });
        if let Some(origin) = self.origin
            && let Some(pointer) = ui.input(|input| input.pointer.latest_pos())
        {
            paint_held_mic(ui, tokens, origin, pointer, labels.slide_to_lock);
        }
        // Failures and hints wrap under the controls instead of widening the row.
        if matches!(
            self.phase,
            RecorderPhase::Idle | RecorderPhase::Failed | RecorderPhase::Review
        ) && let Some(message) = &self.message
        {
            ui.add(egui::Label::new(message.as_str()).wrap());
        }
        event
    }

    fn send_button(&mut self, ui: &mut Ui, label: &str) -> bool {
        let clicked = crate::button(
            ui,
            crate::Surface::Card,
            crate::Action::Primary,
            true,
            egui::Button::new(label),
        )
        .clicked();
        if clicked {
            self.reset();
        }
        clicked
    }
}

fn lock_target(origin: Pos2, top: f32) -> Pos2 {
    pos2(origin.x, (origin.y - LOCK_DISTANCE).max(top + 14.0))
}

fn hold_progress(origin: Pos2, pointer: Pos2, top: f32) -> (f32, f32) {
    let travel = pointer - origin;
    let distance = (origin.y - lock_target(origin, top).y - 7.0).max(7.0);
    let lock = if travel.x.abs() <= 32.0 {
        -travel.y / distance
    } else {
        0.0
    };
    (-travel.x / CANCEL_DISTANCE, lock)
}

fn paint_held_mic(ui: &Ui, tokens: UiTokens, origin: Pos2, pointer: Pos2, lock_label: &str) {
    ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
    let painter = ui.ctx().layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        ui.scope_id().with("held-microphone"),
    ));
    let viewport = ui.ctx().content_rect();
    let (cancel, lock) = hold_progress(origin, pointer, viewport.top());
    let lock_ready = lock >= 1.0 && lock > cancel;
    let lock_progress = lock.clamp(0.0, 1.0);
    let lock_target = lock_target(origin, viewport.top());
    let target_fill = tokens.theme.bg_elevated();
    let lock_color = tokens.theme.text;
    painter.circle_filled(lock_target, 14.0, target_fill);
    painter.circle_stroke(
        lock_target,
        14.0,
        egui::Stroke::new(1.0 + lock_progress, tokens.theme.primary),
    );
    MediaGlyph::Lock.paint(&painter, lock_target, 13.0, lock_color);
    let font = egui::TextStyle::Small.resolve(ui.style());
    let label = painter.layout_no_wrap(lock_label.to_owned(), font, lock_color);
    let position = pos2(
        (lock_target.x - 21.0 - label.size().x).max(viewport.left() + 5.0),
        lock_target.y - label.size().y * 0.5,
    );
    painter.rect_filled(
        Rect::from_min_size(position, label.size()).expand2(vec2(5.0, 3.0)),
        4,
        target_fill,
    );
    painter.galley(position, label, lock_color);
    let cancel_feedback = (cancel - lock.max(0.0)).clamp(0.0, 1.0);
    let fill = tokens
        .theme
        .primary
        .lerp_to_gamma(tokens.theme.danger, cancel_feedback);
    if lock_ready {
        painter.circle_stroke(
            pointer,
            MIC_SIZE * 0.5 + 3.0,
            egui::Stroke::new(2.0, tokens.theme.primary),
        );
    }
    painter.circle_filled(pointer, MIC_SIZE * 0.5, fill);
    MediaGlyph::Microphone.paint(
        &painter,
        pointer,
        MIC_GLYPH_SIZE,
        crate::solid_accent_ink(fill),
    );
}

/// Scrolling level bars, newest on the right.
fn live_waveform(
    ui: &mut Ui,
    tokens: UiTokens,
    levels: &VecDeque<f32>,
    elapsed: Duration,
    size: Vec2,
) {
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let bar = 3.0;
    let pitch = 5.0;
    let interval = LIVE_LEVEL_INTERVAL.as_nanos();
    let phase = if elapsed.is_zero() {
        0.0
    } else {
        ((elapsed.as_nanos() - 1) % interval + 1) as f32 / interval as f32
    };
    let slots = (rect.width() / pitch).ceil() as usize + 1;
    let painter = ui.painter_at(rect);
    for (slot, level) in levels.iter().rev().take(slots).enumerate() {
        let x = rect.right() + (1.0 - phase - slot as f32) * pitch - bar;
        let height = (level * rect.height()).max(2.0);
        painter.rect_filled(
            Rect::from_center_size(pos2(x + bar / 2.0, rect.center().y), vec2(bar, height)),
            1,
            tokens.theme.text_muted,
        );
    }
}

/// Host-localized labels for [`VoiceMessage`].
#[derive(Clone, Copy, Debug)]
pub struct VoiceMessageLabels<'a> {
    pub play: &'a str,
    pub pause: &'a str,
    pub seek: &'a str,
    pub speed: &'a str,
}

/// What a person asked of a voice message.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum VoiceMessageEvent {
    Play,
    Pause,
    /// Seek to this many seconds.
    Seek(f32),
    Rate(f32),
}

/// Playback speeds a voice message cycles through.
pub const VOICE_RATES: [f32; 3] = [1.0, 1.5, 2.0];

/// A recorded message: play and pause, a waveform that seeks and fills as it plays,
/// the time left, a speed chip and a dot while it has not been heard.
#[derive(Clone, Copy, Debug)]
pub struct VoiceMessage<'a> {
    /// Peak per bar, from 0 to 1.
    pub peaks: &'a [f32],
    pub position: f32,
    pub duration: f32,
    pub playing: bool,
    pub rate: f32,
    pub unheard: bool,
}

impl VoiceMessage<'_> {
    pub fn show(
        self,
        ui: &mut Ui,
        tokens: UiTokens,
        labels: VoiceMessageLabels<'_>,
    ) -> Option<VoiceMessageEvent> {
        let mut event = None;
        let (position, duration) = timeline_bounds(self.position, self.duration);
        let rate_index = VOICE_RATES
            .iter()
            .position(|rate| (rate - self.rate).abs() < f32::EPSILON);
        egui::Frame::new()
            .fill(tokens.theme.nested_surface(2))
            .corner_radius(tokens.theme.radii().radius_lg)
            .inner_margin(tokens.density.spacing().sm)
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().interact_size.y = MIC_SIZE;
                    let (glyph, label) = if self.playing {
                        (MediaGlyph::Pause, labels.pause)
                    } else {
                        (MediaGlyph::Play, labels.play)
                    };
                    if glyph_button(ui, glyph, label, Some(tokens.theme.primary), true).clicked() {
                        event = Some(if self.playing {
                            VoiceMessageEvent::Pause
                        } else {
                            VoiceMessageEvent::Play
                        });
                    }
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        let width =
                            (ui.available_width() - SPEED_WIDTH - ui.spacing().item_spacing.x)
                                .clamp(1.0, 320.0);
                        ui.set_width(width);
                        if let Some(seconds) = seek_waveform(
                            ui,
                            tokens,
                            self.peaks,
                            position,
                            duration,
                            width,
                            labels.seek,
                        ) {
                            event = Some(VoiceMessageEvent::Seek(seconds));
                        }
                        ui.horizontal(|ui| {
                            if self.unheard && !self.playing {
                                let (dot, _) =
                                    ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
                                ui.painter()
                                    .circle_filled(dot.center(), 3.0, tokens.theme.primary);
                            }
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(timestamp(duration - position)).weak(),
                                )
                                .truncate(),
                            );
                        });
                    });
                    let chip = crate::button(
                        ui,
                        crate::Surface::Card,
                        crate::Action::Tertiary,
                        true,
                        egui::Button::new(format!("{}×", VOICE_RATES[rate_index.unwrap_or(0)]))
                            .min_size(vec2(SPEED_WIDTH, MIC_SIZE))
                            .truncate(),
                    )
                    .on_hover_text(labels.speed)
                    .accessible_name(labels.speed);
                    if chip.clicked() {
                        let next = rate_index.map_or(0, |index| (index + 1) % VOICE_RATES.len());
                        event = Some(VoiceMessageEvent::Rate(VOICE_RATES[next]));
                    }
                });
            });
        event
    }
}

fn seek_waveform(
    ui: &mut Ui,
    tokens: UiTokens,
    peaks: &[f32],
    position: f32,
    duration: f32,
    width: f32,
    label: &str,
) -> Option<f32> {
    let (rect, response): (Rect, Response) =
        ui.allocate_exact_size(vec2(width, MESSAGE_WAVE_HEIGHT), Sense::click_and_drag());
    let seek = timeline_input(ui, &response, position, duration, label);
    if response.has_focus() {
        ui.painter()
            .rect_stroke(rect, 3, tokens.theme.focus_ring, egui::StrokeKind::Outside);
    }
    let played = if duration > 0.0 {
        seek.unwrap_or(position) / duration
    } else {
        0.0
    };
    let count = peaks.len().max(1);
    let step = rect.width() / count as f32;
    let painter = ui.painter_at(rect);
    for (index, peak) in peaks.iter().enumerate() {
        let x = rect.left() + (index as f32 + 0.5) * step;
        let height = (peak.clamp(0.0, 1.0) * rect.height()).max(2.0);
        let ink = if (index as f32 + 0.5) / count as f32 <= played {
            tokens.theme.primary
        } else {
            tokens.theme.text_muted.gamma_multiply(0.7)
        };
        painter.rect_filled(
            Rect::from_center_size(
                pos2(x, rect.center().y),
                vec2((step * 0.7).min(3.0), height),
            ),
            1,
            ink,
        );
    }
    seek
}

#[cfg(test)]
mod tests {
    use super::*;

    fn labels() -> RecorderLabels<'static> {
        RecorderLabels {
            record: "Record",
            hint: "Hold to record",
            slide_to_cancel: "Slide to cancel",
            slide_to_lock: "Slide up to lock",
            pause: "Pause",
            resume: "Resume",
            stop: "Stop",
            discard: "Discard",
            send: "Send",
            retry: "Retry",
            too_short: "Hold longer to record",
        }
    }

    #[test]
    fn waveform_advances_with_capture_time_instead_of_repaints() {
        let mut recorder = VoiceRecorder::default();
        let mut push = |millis, dbfs| recorder.push_level(dbfs, Duration::from_millis(millis));
        push(0, 0.0);
        push(10, -30.0);
        push(25, -15.0);
        push(25, 0.0);
        push(49, -25.0);
        push(50, -45.0);
        push(55, -30.0);
        push(155, 0.0);
        assert_eq!(recorder.levels, [0.75, 0.5, 0.0, 1.0]);
        recorder.push_level(-30.0, Duration::from_secs(30));
        assert_eq!(recorder.levels.len(), LIVE_LEVEL_HISTORY);
        assert_eq!(recorder.levels[LIVE_LEVEL_HISTORY - 1], 0.5);
    }

    #[test]
    fn narrow_voice_message_keeps_speed_visible_with_invalid_timing() {
        let ctx = egui::Context::default();
        let mut bounds = Rect::NOTHING;
        let mut right = 0.0;
        let output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(136.0, 160.0))),
                ..Default::default()
            },
            |ui| {
                bounds = ui.available_rect_before_wrap();
                VoiceMessage {
                    peaks: &[0.0, f32::NAN, 1.0],
                    position: f32::NAN,
                    duration: f32::INFINITY,
                    playing: false,
                    rate: f32::NAN,
                    unheard: true,
                }
                .show(
                    ui,
                    UiTokens::resolve(ui.ctx()),
                    VoiceMessageLabels {
                        play: "Play",
                        pause: "Pause",
                        seek: "Position",
                        speed: "Speed",
                    },
                );
                right = ui.min_rect().right();
            },
        );
        let speed = orange_testkit::ui::text_center(&output.shapes, "1×").expect("speed control");
        assert!(bounds.contains(speed));
        assert!(right <= bounds.right(), "{right} outside {bounds:?}");
        output.drop_without_applying_deltas();
    }

    #[test]
    fn losing_window_focus_discards_a_held_take_without_committing_a_gesture() {
        let ctx = egui::Context::default();
        let mut recorder = VoiceRecorder::default();
        recorder.start(false, Some(MIC));
        recorder.push_level(-15.0, Duration::from_secs(2));
        ctx.run_ui(
            egui::RawInput {
                focused: false,
                ..Default::default()
            },
            |ui| {
                assert_eq!(
                    recorder.show(ui, UiTokens::resolve(ui.ctx()), labels()),
                    Some(RecorderEvent::Cancel)
                );
            },
        )
        .drop_without_applying_deltas();
        assert_eq!(recorder.phase(), RecorderPhase::Idle);
    }

    fn pointer(pos: Pos2, pressed: Option<bool>) -> Vec<egui::Event> {
        let mut events = vec![egui::Event::PointerMoved(pos)];
        if let Some(pressed) = pressed {
            events.push(egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            });
        }
        events
    }

    /// Runs frames of the recorder with pointer events and returns the events it emitted.
    fn drive(recorder: &mut VoiceRecorder, frames: Vec<Vec<egui::Event>>) -> Vec<RecorderEvent> {
        let ctx = egui::Context::default();
        let mut emitted = Vec::new();
        for events in frames {
            ctx.run_ui(
                egui::RawInput {
                    events,
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(320.0, 240.0))),
                    ..Default::default()
                },
                |ui| {
                    let tokens = UiTokens::resolve(ui.ctx());
                    emitted.extend(recorder.show(ui, tokens, labels()));
                },
            )
            .drop_without_applying_deltas();
        }
        emitted
    }

    const MIC: Pos2 = pos2(286.0, 32.0);

    #[test]
    fn held_mic_follows_each_pointer_position_without_moving_the_next_row() {
        let ctx = egui::Context::default();
        let mut recorder = VoiceRecorder::default();
        let mut row_y = 0.0;
        let mic = MIC + vec2(0.0, 80.0);
        let lock = mic - vec2(0.0, 62.0);
        let mut frame = |events| {
            let mut next_y = 0.0;
            let output = ctx.run_ui(
                egui::RawInput {
                    events,
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(320.0, 240.0))),
                    ..Default::default()
                },
                |ui| {
                    ui.add_space(80.0);
                    recorder.show(ui, UiTokens::resolve(ui.ctx()), labels());
                    next_y = ui.label("Next row").rect.top();
                },
            );
            (output, next_y)
        };
        for (events, position, ready) in [
            (vec![], None, false),
            (pointer(mic, Some(true)), Some(mic), false),
            (pointer(lock, None), Some(lock), true),
            (pointer(mic, None), Some(mic), false),
            (
                pointer(mic - vec2(32.0, 10.0), None),
                Some(mic - vec2(32.0, 10.0)),
                false,
            ),
            (
                pointer(mic - vec2(64.0, 16.0), None),
                Some(mic - vec2(64.0, 16.0)),
                false,
            ),
            (
                pointer(mic - vec2(82.0, 16.0), None),
                Some(mic - vec2(82.0, 16.0)),
                false,
            ),
            (
                pointer(mic - vec2(120.0, 16.0), None),
                Some(mic - vec2(120.0, 16.0)),
                false,
            ),
            (pointer(mic - vec2(120.0, 16.0), Some(false)), None, false),
        ] {
            let (output, next_y) = frame(events);
            if row_y == 0.0 {
                row_y = next_y;
            }
            assert_eq!(next_y, row_y, "the recorder moved adjacent controls");
            if let Some(position) = position {
                assert!(
                    output.shapes.iter().any(|clipped| {
                        matches!(&clipped.shape, egui::Shape::Circle(circle)
                        if circle.center == position && circle.radius == MIC_SIZE / 2.0)
                    }),
                    "mic should be centered at {position:?}"
                );
            }
            assert_eq!(
                output.shapes.iter().any(|clipped| {
                    matches!(&clipped.shape, egui::Shape::Circle(circle)
                    if circle.radius == MIC_SIZE / 2.0 + 3.0)
                }),
                ready
            );
            output.drop_without_applying_deltas();
        }
        assert_eq!(recorder.phase(), RecorderPhase::Idle);
    }

    #[test]
    fn holding_records_and_releasing_keeps_the_take_for_review() {
        let mut recorder = VoiceRecorder::default();
        let events = drive(&mut recorder, vec![vec![], pointer(MIC, Some(true))]);
        assert_eq!(events, [RecorderEvent::Start]);
        recorder.push_level(-12.0, Duration::from_secs(2));
        let events = drive(&mut recorder, vec![pointer(MIC, Some(false))]);
        assert_eq!(events, [RecorderEvent::Stop]);
        assert_eq!(recorder.phase(), RecorderPhase::Review);
    }

    #[test]
    fn a_short_hold_is_discarded_with_a_hint() {
        let mut recorder = VoiceRecorder::default();
        drive(&mut recorder, vec![vec![], pointer(MIC, Some(true))]);
        let events = drive(&mut recorder, vec![pointer(MIC, Some(false))]);
        assert_eq!(events, [RecorderEvent::Cancel]);
        assert_eq!(recorder.phase(), RecorderPhase::Idle);
        assert_eq!(recorder.message.as_deref(), Some("Hold longer to record"));
    }

    #[test]
    fn interrupted_capture_keeps_elapsed_audio_in_review() {
        let mut recorder = VoiceRecorder::default();
        assert_eq!(recorder.start(true, None), Some(RecorderEvent::Start));
        let elapsed = Duration::from_millis(1850);
        recorder.push_level(-12.0, elapsed);
        recorder.review_interrupted("Input disconnected");
        assert_eq!(recorder.phase(), RecorderPhase::Review);
        assert_eq!(recorder.elapsed, elapsed);
        assert_eq!(recorder.message.as_deref(), Some("Input disconnected"));
    }

    #[test]
    fn releasing_at_the_visible_lock_target_near_the_top_keeps_recording() {
        let mut recorder = VoiceRecorder::default();
        let target = lock_target(MIC, 0.0) + vec2(0.0, 3.0);
        let events = drive(
            &mut recorder,
            vec![
                vec![],
                pointer(MIC, Some(true)),
                pointer(target, None),
                pointer(target, Some(false)),
            ],
        );
        assert_eq!(events, [RecorderEvent::Start]);
        assert_eq!(recorder.phase(), RecorderPhase::Recording { locked: true });
    }

    #[test]
    fn releasing_left_cancels_and_releasing_up_locks() {
        let mut recorder = VoiceRecorder::default();
        let left = MIC - vec2(100.0, 0.0);
        let events = drive(
            &mut recorder,
            vec![
                vec![],
                pointer(MIC, Some(true)),
                pointer(left, None),
                pointer(left, Some(false)),
            ],
        );
        assert_eq!(events, [RecorderEvent::Start, RecorderEvent::Cancel]);

        let mut recorder = VoiceRecorder::default();
        let target = MIC - vec2(0.0, 70.0);
        let events = drive(
            &mut recorder,
            vec![
                vec![],
                pointer(MIC, Some(true)),
                pointer(target, None),
                pointer(target, Some(false)),
            ],
        );
        assert_eq!(events, [RecorderEvent::Start]);
        assert_eq!(recorder.phase(), RecorderPhase::Recording { locked: true });
    }

    #[test]
    fn returning_from_a_gesture_target_before_release_reviews_the_take() {
        let mut recorder = VoiceRecorder {
            min_length: Duration::ZERO,
            ..VoiceRecorder::default()
        };
        let events = drive(
            &mut recorder,
            vec![
                vec![],
                pointer(MIC, Some(true)),
                pointer(MIC - vec2(110.0, 0.0), None),
                pointer(MIC - vec2(0.0, 70.0), None),
                pointer(MIC, None),
                pointer(MIC, Some(false)),
            ],
        );
        assert_eq!(events, [RecorderEvent::Start, RecorderEvent::Stop]);
        assert_eq!(recorder.phase(), RecorderPhase::Review);
    }

    #[test]
    fn escape_cancels_and_the_limit_stops_for_review() {
        let mut recorder = VoiceRecorder {
            limit: Some(Duration::from_secs(30)),
            ..VoiceRecorder::default()
        };
        recorder.start(true, None);
        let escape = vec![egui::Event::Key {
            key: Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }];
        assert_eq!(drive(&mut recorder, vec![escape]), [RecorderEvent::Cancel]);
        recorder.start(true, None);
        recorder.push_level(-6.0, Duration::from_secs(30));
        assert_eq!(drive(&mut recorder, vec![vec![]]), [RecorderEvent::Stop]);
        assert_eq!(recorder.phase(), RecorderPhase::Review);
    }

    #[test]
    fn levels_map_dbfs_to_a_bounded_history() {
        let mut recorder = VoiceRecorder::default();
        for index in 1..=(LIVE_LEVEL_HISTORY + 5) {
            recorder.push_level(-30.0, LIVE_LEVEL_INTERVAL * index as u32);
        }
        recorder.push_level(
            f32::NEG_INFINITY,
            LIVE_LEVEL_INTERVAL * (LIVE_LEVEL_HISTORY as u32 + 6),
        );
        assert_eq!(recorder.levels.len(), LIVE_LEVEL_HISTORY);
        assert_eq!(recorder.levels.back(), Some(&0.0));
        assert!((recorder.levels[0] - 0.5).abs() < 1e-6);
    }
}
