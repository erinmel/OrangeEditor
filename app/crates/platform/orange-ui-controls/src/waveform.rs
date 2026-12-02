//! Pixel-bounded audio waveform drawing. File previews can cache an envelope
//! once and reuse it at different plot widths.
use egui::{
    Align2, Color32, FontId, Key, Mesh, Modifiers, Painter, Rect, Sense, Shape, Stroke, StrokeKind,
    Ui, pos2, vec2,
};

use crate::UiTokens;

/// User commands for a host-owned audio player. Seek positions are in seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AudioTransportEvent {
    Play,
    Pause,
    Stop,
    Seek(f32),
}

/// Host-localized labels for the controls and keyboard shortcut hint.
#[derive(Clone, Copy, Debug)]
pub struct AudioTransportLabels<'a> {
    pub play: &'a str,
    pub pause: &'a str,
    pub stop: &'a str,
    pub seek: &'a str,
    pub seek_hint: &'a str,
}

/// Presents the host's playback state and returns user commands. The host
/// supplies duration and elapsed time in seconds and owns the audio stream.
#[derive(Clone, Copy, Debug)]
pub struct AudioTransport<'a> {
    pub waveform: Waveform<'a>,
    pub position: f32,
    pub duration: f32,
    pub playing: bool,
}

impl AudioTransport<'_> {
    pub fn show(
        self,
        ui: &mut Ui,
        tokens: UiTokens,
        labels: AudioTransportLabels<'_>,
    ) -> Option<AudioTransportEvent> {
        let duration = finite_time(self.duration);
        let position = finite_time(self.position).min(duration);
        let mut event = None;
        ui.horizontal_wrapped(|ui| {
            let width = [labels.play, labels.pause]
                .into_iter()
                .map(|label| {
                    ui.painter()
                        .layout_no_wrap(
                            label.to_owned(),
                            egui::TextStyle::Button.resolve(ui.style()),
                            ui.visuals().text_color(),
                        )
                        .size()
                        .x
                })
                .fold(0.0, f32::max)
                + 2.0 * ui.spacing().button_padding.x;
            let play = egui::Button::new(if self.playing {
                labels.pause
            } else {
                labels.play
            })
            .min_size(vec2(width, tokens.density.row_height()));
            if ui.add_enabled(duration > 0.0, play).clicked() {
                event = Some(if self.playing {
                    AudioTransportEvent::Pause
                } else {
                    AudioTransportEvent::Play
                });
            }
            if ui
                .add_enabled(
                    self.playing || position > 0.0,
                    egui::Button::new(labels.stop),
                )
                .clicked()
            {
                event = Some(AudioTransportEvent::Stop);
            }
            ui.monospace(format!("{} / {}", clock(position), clock(duration)));
        });
        let (outer, response) = ui.allocate_exact_size(
            vec2(
                ui.available_width(),
                tokens.density.row_height() * 3.0 + 20.0,
            ),
            if duration > 0.0 {
                Sense::click_and_drag()
            } else {
                Sense::hover()
            },
        );
        let plot = Rect::from_min_max(outer.min + vec2(7.0, 4.0), outer.max - vec2(7.0, 20.0));
        let mut target = None;
        if duration > 0.0 && plot.is_positive() {
            if (response.clicked() || response.dragged() || response.drag_started())
                && let Some(pointer) = response.interact_pointer_pos()
            {
                response.request_focus();
                target =
                    Some(((pointer.x - plot.left()) / plot.width()).clamp(0.0, 1.0) * duration);
            }
            if response.has_focus() {
                ui.memory_mut(|memory| {
                    memory.set_focus_lock_filter(
                        response.id,
                        egui::EventFilter {
                            horizontal_arrows: true,
                            ..Default::default()
                        },
                    );
                });
                if let Some(key) = ui.input_mut(|input| {
                    [Key::ArrowLeft, Key::ArrowRight, Key::Home, Key::End]
                        .into_iter()
                        .find(|&key| input.consume_key(Modifiers::NONE, key))
                }) {
                    if matches!(key, Key::ArrowLeft | Key::ArrowRight) {
                        ui.memory_mut(|memory| memory.move_focus(egui::FocusDirection::None));
                    }
                    target = seek_key(key, position, duration);
                }
            }
        }
        let preview = target.unwrap_or(position);
        response.widget_info(|| {
            egui::WidgetInfo::slider(
                response.enabled() && duration > 0.0,
                f64::from(preview),
                labels.seek,
            )
        });
        if plot.is_positive() && ui.is_rect_visible(outer) {
            let painter = ui.painter_at(outer);
            let theme = tokens.theme;
            let fraction = if duration > 0.0 {
                preview / duration
            } else {
                0.0
            };
            painter.rect_filled(outer, 4.0, theme.bg_elevated());
            painter.hline(plot.x_range(), plot.center().y, theme.border_strong);
            paint_progress(
                &painter,
                plot,
                self.waveform,
                fraction,
                theme.accent_primary(),
                theme.info,
            );
            if duration > 0.0 {
                paint_time_ruler(
                    &painter,
                    plot,
                    duration,
                    theme.text_primary(),
                    theme.border_strong,
                );
                let x = egui::lerp(plot.x_range(), fraction);
                painter.vline(x, plot.y_range(), Stroke::new(2.0, theme.text_primary()));
                painter.add(Shape::convex_polygon(
                    vec![
                        pos2(x - 4.0, plot.top()),
                        pos2(x + 4.0, plot.top()),
                        pos2(x, plot.top() + 5.0),
                    ],
                    theme.text_primary(),
                    Stroke::NONE,
                ));
            }
            painter.rect_stroke(outer, 4.0, theme.border_strong, StrokeKind::Inside);
            theme.focus(ui, &response);
        }
        if duration > 0.0 {
            response
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text(labels.seek_hint);
        }
        event.or_else(|| target.map(AudioTransportEvent::Seek))
    }
}

fn finite_time(seconds: f32) -> f32 {
    if seconds.is_finite() {
        seconds.max(0.0)
    } else {
        0.0
    }
}

fn seek_key(key: Key, position: f32, duration: f32) -> Option<f32> {
    let step = (duration / 20.0).clamp(0.001, 5.0);
    match key {
        Key::ArrowLeft => Some((position - step).max(0.0)),
        Key::ArrowRight => Some((position + step).min(duration)),
        Key::Home => Some(0.0),
        Key::End => Some(duration),
        _ => None,
    }
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "finite seconds become displayed tenths"
)]
fn clock(seconds: f32) -> String {
    let tenths = (f64::from(seconds) * 10.0).round() as u64;
    format!(
        "{:02}:{:02}.{}",
        tenths / 600,
        tenths / 10 % 60,
        tenths % 10
    )
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "tick count is clamped to 1–8"
)]
fn paint_time_ruler(painter: &Painter, plot: Rect, duration: f32, text: Color32, line: Stroke) {
    let divisions = (plot.width() / 76.0).floor().clamp(1.0, 8.0) as u8;
    for index in 0..=divisions {
        let fraction = f32::from(index) / f32::from(divisions);
        let x = egui::lerp(plot.x_range(), fraction);
        painter.vline(x, plot.bottom()..=plot.bottom() + 4.0, line);
        if plot.width() >= 115.0 {
            let align = match index {
                0 => Align2::LEFT_TOP,
                end if end == divisions => Align2::RIGHT_TOP,
                _ => Align2::CENTER_TOP,
            };
            painter.text(
                pos2(x, plot.bottom() + 6.0),
                align,
                clock(duration * fraction),
                FontId::monospace(10.0),
                text,
            );
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WaveformPeak {
    pub min: f32,
    pub max: f32,
}

impl WaveformPeak {
    fn sample(sample: f32) -> Self {
        let sample = if sample.is_finite() {
            sample.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        Self {
            min: sample,
            max: sample,
        }
    }

    fn union(self, other: Self) -> Self {
        Self {
            min: self.min.min(other.min),
            max: self.max.max(other.max),
        }
    }
}

/// Signed peaks and accumulated sample energy for a time bucket.
#[derive(Clone, Copy, Debug, Default)]
pub struct WaveformBand {
    peak: Option<WaveformPeak>,
    energy: f64,
    samples: u64,
}

impl WaveformBand {
    pub fn push(&mut self, sample: f32) {
        let value = WaveformPeak::sample(sample);
        self.peak = Some(self.peak.map_or(value, |peak| peak.union(value)));
        self.energy += f64::from(value.min).powi(2);
        self.samples += 1;
    }

    pub fn peak(self) -> WaveformPeak {
        self.peak.unwrap_or_else(|| WaveformPeak::sample(0.0))
    }

    pub fn rms(self) -> f32 {
        (self.energy / self.samples.max(1) as f64).sqrt() as f32
    }

    fn merge(mut self, other: Self) -> Self {
        if let Some(other_peak) = other.peak {
            self.peak = Some(self.peak.map_or(other_peak, |peak| peak.union(other_peak)));
        }
        self.energy += other.energy;
        self.samples += other.samples;
        self
    }
}

pub fn waveform_bands(samples: &[f32], max_columns: usize) -> Vec<WaveformBand> {
    buckets(samples.len(), max_columns.min(samples.len()))
        .map(|bucket| {
            let mut band = WaveformBand::default();
            for &sample in &samples[bucket] {
                band.push(sample);
            }
            band
        })
        .collect()
}

#[derive(Clone, Copy, Debug)]
pub enum Waveform<'a> {
    Samples(&'a [f32]),
    Envelope(&'a [WaveformPeak]),
    Bands(&'a [WaveformBand]),
}

impl Waveform<'_> {
    fn len(self) -> usize {
        match self {
            Self::Samples(samples) => samples.len(),
            Self::Envelope(peaks) => peaks.len(),
            Self::Bands(bands) => bands.len(),
        }
    }

    fn peak(self, range: std::ops::Range<usize>) -> WaveformPeak {
        match self {
            Self::Samples(samples) => samples[range]
                .iter()
                .copied()
                .map(WaveformPeak::sample)
                .reduce(WaveformPeak::union),
            Self::Bands(bands) => bands[range]
                .iter()
                .copied()
                .map(WaveformBand::peak)
                .reduce(WaveformPeak::union),
            Self::Envelope(peaks) => peaks[range]
                .iter()
                .map(|peak| WaveformPeak::sample(peak.min).union(WaveformPeak::sample(peak.max)))
                .reduce(WaveformPeak::union),
        }
        .unwrap_or_else(|| WaveformPeak::sample(0.0))
    }
}

fn buckets(length: usize, count: usize) -> impl Iterator<Item = std::ops::Range<usize>> {
    let base = length / count.max(1);
    let remainder = length % count.max(1);
    let mut start = 0;
    let mut extra = 0;
    (0..count).map(move |_| {
        extra += remainder;
        let wider = extra >= count;
        extra -= usize::from(wider) * count;
        let end = start + base + usize::from(wider);
        let range = start..end;
        start = end;
        range
    })
}

pub fn waveform_envelope(samples: &[f32], max_columns: usize) -> Vec<WaveformPeak> {
    let columns = max_columns.min(samples.len());
    buckets(samples.len(), columns)
        .map(|bucket| Waveform::Samples(samples).peak(bucket))
        .collect()
}

/// Draws a signed min/max envelope or the raw trace at sample-scale zoom.
pub fn paint_waveform(painter: &Painter, plot: Rect, data: Waveform<'_>, ink: Color32) {
    paint(painter, plot, data, ink, None);
}

/// Uses the same pixel buckets on either side of the playhead.
pub fn paint_progress(
    painter: &Painter,
    plot: Rect,
    data: Waveform<'_>,
    split: f32,
    played: Color32,
    pending: Color32,
) {
    let split = if split.is_finite() {
        split.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let x = egui::lerp(plot.x_range(), split);
    paint(painter, plot, data, pending, Some((x, played)));
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    reason = "sample indices and physical widths become screen coordinates"
)]
fn paint(
    painter: &Painter,
    plot: Rect,
    data: Waveform<'_>,
    ink: Color32,
    played: Option<(f32, Color32)>,
) {
    if !plot.is_positive() || !plot.is_finite() || !plot.size().is_finite() || data.len() == 0 {
        return;
    }
    let pixel = painter.ctx().pixels_per_point().recip();
    // Keep mesh size bounded even when a host gives us a huge offscreen plot.
    let max_columns = (plot.width() / pixel).ceil().clamp(1.0, 16_384.0) as usize;
    if let Waveform::Bands(bands) = data {
        paint_bands(painter, plot, bands, max_columns, ink, played);
        return;
    }
    let y = |sample| plot.center().y - sample * plot.height() * 0.47;
    if let Waveform::Samples(samples) = data
        && (2..=max_columns).contains(&samples.len())
    {
        let points = samples
            .iter()
            .enumerate()
            .map(|(index, &sample)| {
                let x = egui::lerp(plot.x_range(), index as f32 / (samples.len() - 1) as f32);
                pos2(x, y(WaveformPeak::sample(sample).min))
            })
            .collect();
        paint_trace(painter, plot, points, 1.1, ink, played);
        return;
    }

    let columns = data.len().min(max_columns);
    let width = plot.width() / columns as f32;
    let mut mesh = Mesh::default();
    mesh.reserve_vertices(columns * 4);
    mesh.reserve_triangles(columns * 2);
    let mut trace = Vec::new();
    if columns < max_columns && columns > 1 {
        trace.reserve(columns);
    }
    for (index, bucket) in buckets(data.len(), columns).enumerate() {
        let peak = data.peak(bucket);
        let top = y(peak.max);
        let bottom = y(peak.min);
        let center = pos2(
            plot.left() + (index as f32 + 0.5) * width,
            f32::midpoint(top, bottom),
        );
        if trace.capacity() > 0 {
            trace.push(center);
        }
        let mut bucket = Rect::from_center_size(center, vec2(width, (bottom - top).max(pixel)));
        if let Some((playhead, color)) = played
            && playhead > bucket.left()
        {
            let mut past = bucket;
            past.max.x = playhead.min(bucket.right());
            mesh.add_colored_rect(past, color);
            bucket.min.x = past.max.x;
        }
        if bucket.is_positive() {
            mesh.add_colored_rect(bucket, ink);
        }
    }
    painter.add(Shape::mesh(mesh));
    if !trace.is_empty() {
        paint_trace(painter, plot, trace, pixel, ink, played);
    }
}

fn paint_bands(
    painter: &Painter,
    plot: Rect,
    bands: &[WaveformBand],
    limit: usize,
    pending: Color32,
    played: Option<(f32, Color32)>,
) {
    let count = bands.len().min(limit);
    let width = plot.width() / count as f32;
    let mut mesh = Mesh::default();
    mesh.reserve_vertices(count * 8);
    mesh.reserve_triangles(count * 4);
    let points = buckets(bands.len(), count)
        .enumerate()
        .map(|(index, range)| {
            let band = bands[range]
                .iter()
                .copied()
                .fold(WaveformBand::default(), WaveformBand::merge);
            let peak = band.peak();
            let rms = band.rms();
            let map = |amplitude: f32| plot.center().y - amplitude * plot.height() * 0.47;
            (
                plot.left() + (index as f32 + 0.5) * width,
                [
                    map(peak.max),
                    map(peak.min),
                    map(rms.min(peak.max)),
                    map((-rms).max(peak.min)),
                ],
            )
        });
    let mut prev = None;
    for (x, next) in points {
        let (left, previous) = prev.unwrap_or((plot.left(), next));
        append_band(&mut mesh, left, previous, x, next, pending, played);
        prev = Some((x, next));
    }
    if let Some((left, previous)) = prev {
        append_band(
            &mut mesh,
            left,
            previous,
            plot.right(),
            previous,
            pending,
            played,
        );
    }
    painter.add(Shape::mesh(mesh));
}

fn append_band(
    mesh: &mut Mesh,
    left: f32,
    a: [f32; 4],
    right: f32,
    b: [f32; 4],
    pending: Color32,
    played: Option<(f32, Color32)>,
) {
    let mut quad = |left, a: [f32; 4], right, b: [f32; 4], ink: Color32| {
        // Clamp the inner RMS layer to the signed extrema at both endpoints.
        for (index, opacity) in [(0, 0.55), (2, 1.0)] {
            #[expect(
                clippy::expect_used,
                reason = "a waveform draws a bounded number of columns, far below u32::MAX vertices"
            )]
            let base = u32::try_from(mesh.vertices.len()).expect("bounded waveform");
            for pos in [
                pos2(left, a[index]),
                pos2(right, b[index]),
                pos2(right, b[index + 1].max(b[index])),
                pos2(left, a[index + 1].max(a[index])),
            ] {
                mesh.colored_vertex(pos, ink.gamma_multiply(opacity));
            }
            mesh.add_triangle(base, base + 1, base + 2);
            mesh.add_triangle(base, base + 2, base + 3);
        }
    };
    match played {
        Some((x, color)) if x >= right => quad(left, a, right, b, color),
        Some((x, color)) if x > left => {
            let at = (x - left) / (right - left);
            let mid = std::array::from_fn(|index| egui::lerp(a[index]..=b[index], at));
            quad(left, a, x, mid, color);
            quad(x, mid, right, b, pending);
        }
        _ => quad(left, a, right, b, pending),
    }
}

fn paint_trace(
    painter: &Painter,
    plot: Rect,
    points: Vec<egui::Pos2>,
    width: f32,
    pending: Color32,
    played: Option<(f32, Color32)>,
) {
    if let Some((x, color)) = played {
        let mut left = plot;
        left.max.x = x;
        let mut right = plot;
        right.min.x = x;
        if left.is_positive() {
            painter
                .with_clip_rect(left)
                .add(Shape::line(points.clone(), Stroke::new(width, color)));
        }
        if right.is_positive() {
            painter
                .with_clip_rect(right)
                .add(Shape::line(points, Stroke::new(width, pending)));
        }
    } else {
        painter.add(Shape::line(points, Stroke::new(width, pending)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transport_routes_keyboard_seeks_only_to_its_focused_timeline() {
        let context = egui::Context::default();
        let mut event = None;
        let mut frame = |events| {
            let output = context.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(480.0, 300.0))),
                    events,
                    ..Default::default()
                },
                |ui| {
                    event = AudioTransport {
                        waveform: Waveform::Samples(&[]),
                        position: 1.0,
                        duration: 4.0,
                        playing: false,
                    }
                    .show(
                        ui,
                        UiTokens::resolve(&context),
                        AudioTransportLabels {
                            play: "Play",
                            pause: "Pause",
                            stop: "Stop",
                            seek: "Position",
                            seek_hint: "Seek",
                        },
                    );
                },
            );
            output.drop_without_applying_deltas();
            event
        };
        let key = |key| egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        assert_eq!(frame(vec![key(Key::End)]), None);
        let pos = pos2(160.0, 75.0);
        let button = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        frame(vec![egui::Event::PointerMoved(pos), button(true)]);
        assert!(
            matches!(frame(vec![button(false)]), Some(AudioTransportEvent::Seek(at)) if (0.0..4.0).contains(&at))
        );
        assert_eq!(
            frame(vec![key(Key::ArrowRight)]),
            Some(AudioTransportEvent::Seek(1.2))
        );
        assert_eq!(
            frame(vec![key(Key::Home)]),
            Some(AudioTransportEvent::Seek(0.0))
        );
        assert_eq!(
            frame(vec![key(Key::End)]),
            Some(AudioTransportEvent::Seek(4.0))
        );
    }

    #[test]
    fn playhead_splits_a_bucket_without_losing_its_peaks() {
        let ctx = egui::Context::default();
        let played = Color32::LIGHT_BLUE;
        let pending = Color32::LIGHT_GREEN;
        let output = ctx.run_ui(Default::default(), |ui| {
            let plot = Rect::from_min_size(pos2(10.0, 10.0), vec2(100.0, 40.0));
            let peaks = [WaveformPeak {
                min: -0.25,
                max: 0.75,
            }];
            paint_progress(
                ui.painter(),
                plot,
                Waveform::Envelope(&peaks),
                0.3,
                played,
                pending,
            );
        });
        let mesh = output
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                Shape::Mesh(mesh) => Some(mesh),
                _ => None,
            })
            .expect("colored waveform mesh");
        assert_eq!(mesh.vertices.len(), 8);
        for color in [played, pending] {
            let corners: Vec<_> = mesh.vertices.iter().filter(|v| v.color == color).collect();
            assert_eq!(corners.len(), 4);
            assert!(corners.iter().any(|v| v.pos.x == 40.0));
            assert!(corners.iter().any(|v| v.pos.y < 20.0));
            assert!(corners.iter().any(|v| v.pos.y > 30.0));
        }
        output.drop_without_applying_deltas();
    }

    #[test]
    fn sparse_envelope_draws_a_connected_trace() {
        let context = egui::Context::default();
        let peaks = [
            WaveformPeak {
                min: -0.5,
                max: -0.5,
            },
            WaveformPeak { min: 0.5, max: 0.5 },
        ];
        let output = context.run_ui(egui::RawInput::default(), |ui| {
            let rect = Rect::from_min_size(ui.cursor().min, vec2(120.0, 40.0));
            paint_waveform(
                ui.painter(),
                rect,
                Waveform::Envelope(&peaks),
                Color32::WHITE,
            );
        });
        assert!(output.shapes.iter().any(|shape| matches!(
            &shape.shape, Shape::Path(path) if path.points.len() == 2 && path.points[0].y > path.points[1].y
        )));
        output.drop_without_applying_deltas();
    }

    #[test]
    fn large_uneven_buckets_cover_the_input_and_empty_limits_are_safe() {
        let length = 200_003;
        let mut last = 0;
        for range in buckets(length, 110_001) {
            assert_eq!(range.start, last);
            assert!((1..=2).contains(&range.len()));
            last = range.end;
        }
        assert_eq!(last, length);
        assert!(waveform_envelope(&[0.5], 0).is_empty());
    }

    #[test]
    fn malformed_envelopes_are_normalized_before_rendering() {
        let data = Waveform::Envelope(&[
            WaveformPeak {
                min: 3.0,
                max: -4.0,
            },
            WaveformPeak {
                min: f32::NAN,
                max: f32::INFINITY,
            },
        ]);
        assert_eq!(
            data.peak(0..1),
            WaveformPeak {
                min: -1.0,
                max: 1.0
            }
        );
        assert_eq!(data.peak(1..2), WaveformPeak { min: 0.0, max: 0.0 });
    }

    #[test]
    fn envelope_preserves_asymmetric_impulses_and_tail() {
        let samples = [0.0, -0.75, 0.3, 0.1, 0.2, f32::NAN, 1.0];
        assert_eq!(
            waveform_envelope(&samples, 2),
            [
                WaveformPeak {
                    min: -0.75,
                    max: 0.3
                },
                WaveformPeak { min: 0.0, max: 1.0 },
            ]
        );
        assert!(waveform_envelope(&[], 32).is_empty());
    }
}

#[test]
fn rms_is_weighted_when_buckets_are_combined() {
    let bands = waveform_bands(&[1.0, 0.0, 0.0, 0.0], 3);
    assert_eq!(
        bands
            .into_iter()
            .fold(WaveformBand::default(), WaveformBand::merge)
            .rms(),
        0.5
    );
}
