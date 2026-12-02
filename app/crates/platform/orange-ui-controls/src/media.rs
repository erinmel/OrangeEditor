//! Host-owned media sources and reusable preview controls.
use std::sync::Arc;

use egui::{ColorImage, Context, Rect, Response, TextureHandle, Ui, Vec2};

/// Returns a new frame without blocking the UI. Device management and capture
/// run in the platform adapter. The latest frame can be reused between calls.
pub trait CameraFrameSource {
    fn latest_frame(&mut self) -> Option<ColorImage>;
}

pub struct CameraPreview {
    frame: Option<Arc<ColorImage>>,
    texture: Option<TextureHandle>,
    /// Flips the preview and snapshots left to right, so the camera moves like a
    /// mirror. On by default.
    pub mirrored: bool,
}

impl Default for CameraPreview {
    fn default() -> Self {
        Self {
            frame: None,
            texture: None,
            mirrored: true,
        }
    }
}

impl std::fmt::Debug for CameraPreview {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CameraPreview")
            .field("has_frame", &self.frame.is_some())
            .field("mirrored", &self.mirrored)
            .finish()
    }
}

impl CameraPreview {
    /// Whether a frame has arrived since the preview was cleared.
    pub fn has_frame(&self) -> bool {
        self.frame.is_some()
    }

    pub fn frame_size(&self) -> Option<[usize; 2]> {
        self.frame.as_ref().map(|frame| frame.size)
    }

    pub fn clear(&mut self) {
        self.frame = None;
        self.texture = None;
    }

    pub fn update(&mut self, ctx: &Context, source: &mut impl CameraFrameSource) -> bool {
        let Some(frame) = source.latest_frame() else {
            return false;
        };
        if frame.size.contains(&0)
            || frame.size[0].checked_mul(frame.size[1]) != Some(frame.pixels.len())
        {
            return false;
        }
        let frame = Arc::new(frame);
        if let Some(texture) = self.texture.as_mut() {
            texture.set(frame.clone(), egui::TextureOptions::LINEAR);
        } else {
            self.texture = Some(ctx.load_texture(
                "camera-preview",
                frame.clone(),
                egui::TextureOptions::LINEAR,
            ));
        }
        self.frame = Some(frame);
        true
    }

    pub fn show(&self, ui: &mut Ui, size: Vec2, label: &str) -> Option<Response> {
        let texture = self.texture.as_ref()?;
        let uv = if self.mirrored {
            Rect {
                min: egui::pos2(1.0, 0.0),
                max: egui::pos2(0.0, 1.0),
            }
        } else {
            Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0))
        };
        let source_size = texture.size_vec2();
        let scale = (size.x / source_size.x)
            .min(size.y / source_size.y)
            .max(0.0);
        Some(
            ui.add(
                egui::Image::new(texture)
                    .fit_to_exact_size(source_size * scale)
                    .uv(uv)
                    .alt_text(label),
            ),
        )
    }

    pub fn snapshot(&self) -> Option<ColorImage> {
        let mut frame = self.frame.as_deref()?.clone();
        if self.mirrored {
            for row in frame.pixels.chunks_exact_mut(frame.size[0]) {
                row.reverse();
            }
        }
        Some(frame)
    }
}

/// Vector glyphs shared by the media controls, drawn in any ink so they read on video
/// frames as well as on themed surfaces.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MediaGlyph {
    Play,
    Pause,
    Stop,
    Record,
    Volume { muted: bool },
    Expand { expanded: bool },
    Microphone,
    Trash,
    Send,
    Lock,
    Camera,
    Retake,
}

type MediaGlyphPainter = fn(&egui::Painter, egui::Pos2, f32, egui::Color32);

impl MediaGlyph {
    fn painter_id(self) -> egui::Id {
        egui::Id::unique(("orange-media-glyph-painter", self))
    }

    /// Sets a host painter for a transport, capture or recording icon.
    pub fn set_painter(self, ctx: &Context, painter: Option<MediaGlyphPainter>) {
        let key = self.painter_id();
        ctx.data_mut(|data| match painter {
            Some(painter) => {
                data.insert_temp(key, painter);
            }
            None => data.remove::<MediaGlyphPainter>(key),
        });
        ctx.request_repaint();
    }

    /// Paints the glyph centred on `center`, scaled to `size` points.
    pub fn paint(self, painter: &egui::Painter, center: egui::Pos2, size: f32, ink: egui::Color32) {
        use egui::{Shape, Stroke, vec2};
        if let Some(draw) = painter
            .ctx()
            .data(|data| data.get_temp::<MediaGlyphPainter>(self.painter_id()))
        {
            draw(painter, center, size, ink);
            return;
        }
        let unit = size / 16.0;
        let at = |x: f32, y: f32| center + vec2(x * unit, y * unit);
        let stroke = Stroke::new(1.5 * unit.max(0.75), ink);
        let line = |a: (f32, f32), b: (f32, f32)| {
            painter.line_segment([at(a.0, a.1), at(b.0, b.1)], stroke);
        };
        let polygon = |points: &[(f32, f32)]| {
            painter.add(Shape::convex_polygon(
                points.iter().map(|&(x, y)| at(x, y)).collect(),
                ink,
                Stroke::NONE,
            ));
        };
        match self {
            Self::Play => polygon(&[(-4.0, -6.0), (6.0, 0.0), (-4.0, 6.0)]),
            Self::Pause => {
                painter.rect_filled(Rect::from_min_max(at(-5.0, -6.0), at(-1.5, 6.0)), 1, ink);
                painter.rect_filled(Rect::from_min_max(at(1.5, -6.0), at(5.0, 6.0)), 1, ink);
            }
            Self::Stop => {
                painter.rect_filled(Rect::from_min_max(at(-5.0, -5.0), at(5.0, 5.0)), 2, ink);
            }
            Self::Record => {
                painter.circle_filled(center, 5.5 * unit, ink);
            }
            Self::Volume { muted } => {
                polygon(&[
                    (-7.0, -2.0),
                    (-4.0, -2.0),
                    (0.0, -5.5),
                    (0.0, 5.5),
                    (-4.0, 2.0),
                    (-7.0, 2.0),
                ]);
                if muted {
                    line((3.0, -2.5), (7.5, 2.5));
                    line((7.5, -2.5), (3.0, 2.5));
                } else {
                    line((3.0, -3.0), (5.0, 0.0));
                    line((5.0, 0.0), (3.0, 3.0));
                    line((5.5, -5.5), (8.0, 0.0));
                    line((8.0, 0.0), (5.5, 5.5));
                }
            }
            Self::Expand { expanded } => {
                let (edge, tail) = if expanded { (2.5, 6.5) } else { (6.5, 2.5) };
                for x in [-1.0, 1.0] {
                    for y in [-1.0, 1.0] {
                        line((x * edge, y * edge), (x * tail, y * edge));
                        line((x * edge, y * edge), (x * edge, y * tail));
                    }
                }
            }
            Self::Microphone => {
                painter.rect_filled(
                    Rect::from_min_max(at(-2.7, -7.0), at(2.7, 2.0)),
                    (2.7 * unit).round() as u8,
                    ink,
                );
                painter.add(Shape::line(
                    [
                        (-5.0, -1.0),
                        (-5.0, 0.5),
                        (-4.0, 3.0),
                        (-2.0, 4.6),
                        (0.0, 5.0),
                        (2.0, 4.6),
                        (4.0, 3.0),
                        (5.0, 0.5),
                        (5.0, -1.0),
                    ]
                    .map(|(x, y)| at(x, y))
                    .to_vec(),
                    stroke,
                ));
                line((0.0, 5.0), (0.0, 7.5));
            }
            Self::Trash => {
                line((-6.0, -4.0), (6.0, -4.0));
                line((-2.0, -6.0), (2.0, -6.0));
                line((-4.5, -4.0), (-3.5, 6.0));
                line((4.5, -4.0), (3.5, 6.0));
                line((-3.5, 6.0), (3.5, 6.0));
            }
            Self::Send => polygon(&[(-6.0, -6.0), (7.0, 0.0), (-6.0, 6.0), (-3.5, 0.0)]),
            Self::Lock => {
                painter.rect_filled(Rect::from_min_max(at(-5.0, -1.0), at(5.0, 6.0)), 2, ink);
                line((-3.0, -1.0), (-3.0, -4.0));
                line((3.0, -1.0), (3.0, -4.0));
                line((-3.0, -4.0), (0.0, -6.5));
                line((3.0, -4.0), (0.0, -6.5));
            }
            Self::Camera => {
                painter.rect_stroke(
                    Rect::from_min_max(at(-7.0, -4.0), at(7.0, 6.0)),
                    2,
                    stroke,
                    egui::StrokeKind::Middle,
                );
                line((-3.0, -4.0), (-1.5, -6.0));
                line((-1.5, -6.0), (1.5, -6.0));
                line((1.5, -6.0), (3.0, -4.0));
                painter.circle_stroke(at(0.0, 1.0), 3.0 * unit, stroke);
            }
            Self::Retake => {
                let points: Vec<_> = (0..=20)
                    .map(|step| {
                        let angle = -0.6 + f32::from(step as u8) * 0.25;
                        at(6.0 * angle.cos(), 6.0 * angle.sin())
                    })
                    .collect();
                painter.add(Shape::line(points, stroke));
                polygon(&[(4.0, -6.5), (8.5, -4.0), (4.0, -1.5)]);
            }
        }
    }
}

/// A focusable glyph button with a host-supplied accessible name and tooltip.
/// `ink` overrides the theme foreground, for example on a video frame.
pub fn glyph_button(
    ui: &mut Ui,
    glyph: MediaGlyph,
    label: &str,
    ink: Option<egui::Color32>,
    enabled: bool,
) -> Response {
    let side = ui.spacing().interact_size.y.max(24.0);
    ui.add_enabled_ui(enabled, |ui| {
        crate::icon_button(ui, side, ink, None, |ui, rect, color| {
            glyph.paint(ui.painter(), rect.center(), rect.width(), color);
        })
    })
    .inner
    .on_hover_text(label)
    .on_disabled_hover_text(label)
    .accessible_name(label)
}

/// How long the shutter waits after it is pressed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Countdown {
    #[default]
    Off,
    Three,
    Ten,
}

impl Countdown {
    const fn seconds(self) -> f64 {
        match self {
            Self::Off => 0.0,
            Self::Three => 3.0,
            Self::Ten => 10.0,
        }
    }
}

/// Host-localized labels for [`CameraCapture`].
#[derive(Clone, Copy, Debug)]
pub struct CameraLabels<'a> {
    pub source: &'a str,
    pub mirror: &'a str,
    pub timer: &'a str,
    pub timer_off: &'a str,
    pub capture: &'a str,
    pub retake: &'a str,
    pub use_photo: &'a str,
    /// Shown in the viewport while no frame has arrived.
    pub no_camera: &'a str,
}

/// What a person asked of the camera this frame.
#[derive(Debug)]
pub enum CameraEvent {
    /// A different source was chosen, by index into the host's list.
    Source(usize),
    /// A captured photo was accepted.
    Photo(ColorImage),
}

/// Capture controls around a [`CameraPreview`]: source and mirror choices, a shutter
/// with an optional 3 or 10 second timer and a flash, and a review step where the
/// photo is retaken or used. The host owns devices and frames.
#[derive(Default)]
pub struct CameraCapture {
    pub countdown: Countdown,
    deadline: Option<f64>,
    flash_from: Option<f64>,
    review: Option<(ColorImage, TextureHandle)>,
}

impl std::fmt::Debug for CameraCapture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CameraCapture")
            .field("countdown", &self.countdown)
            .field("counting", &self.deadline.is_some())
            .field("reviewing", &self.review.is_some())
            .finish()
    }
}

impl CameraCapture {
    /// Cancels a pending shutter when the host stops or replaces the source.
    pub fn cancel_countdown(&mut self) {
        self.deadline = None;
    }

    /// Whether a captured photo is waiting to be retaken or used.
    pub fn reviewing(&self) -> bool {
        self.review.is_some()
    }

    #[allow(clippy::too_many_lines)]
    pub fn show(
        &mut self,
        ui: &mut Ui,
        tokens: crate::UiTokens,
        preview: &mut CameraPreview,
        sources: &[&str],
        mut selected: usize,
        labels: CameraLabels<'_>,
    ) -> Option<CameraEvent> {
        let mut event = None;
        let now = ui.input(|input| input.time);
        ui.horizontal_wrapped(|ui| {
            let options: Vec<_> = sources.iter().copied().enumerate().collect();
            if !options.is_empty() {
                let current = sources.get(selected).copied().unwrap_or_default();
                let before = selected;
                crate::select_sized(
                    ui,
                    crate::Surface::Card,
                    ui.scope_id().with("camera-source"),
                    &mut selected,
                    current,
                    &options,
                    Some(ui.available_width().min(240.0)),
                )
                .accessible_name(labels.source);
                if selected != before {
                    preview.clear();
                    self.cancel_countdown();
                    event = Some(CameraEvent::Source(selected));
                }
            }
            crate::components::switch(ui, tokens, &mut preview.mirrored, labels.mirror);
        });
        ui.horizontal_wrapped(|ui| {
            let timer = ui.label(labels.timer);
            crate::pill_segmented(
                ui,
                tokens,
                &timer,
                &mut self.countdown,
                &[
                    (Countdown::Off, labels.timer_off),
                    (Countdown::Three, "3 s"),
                    (Countdown::Ten, "10 s"),
                ],
            );
        });
        if !ui.is_sizing_pass() {
            self.update_countdown(ui.ctx(), preview, now);
        }

        let width = crate::layout::fill_width(ui, None);
        let size = Vec2::new(
            width,
            (width * 9.0 / 16.0).min(ui.ctx().content_rect().height() * 0.6),
        );
        let (viewport, _) = ui.allocate_exact_size(size, egui::Sense::hover());
        let painter = ui.painter_at(viewport);
        painter.rect_filled(
            viewport,
            tokens.theme.radii().radius_md,
            egui::Color32::BLACK,
        );
        let mut frame_ui = ui.new_child(egui::UiBuilder::new().max_rect(viewport).layout(
            egui::Layout::centered_and_justified(egui::Direction::TopDown),
        ));
        if let Some((_, texture)) = &self.review {
            let source = texture.size_vec2();
            let scale = (size.x / source.x).min(size.y / source.y);
            frame_ui.put(
                Rect::from_center_size(viewport.center(), source * scale),
                egui::Image::new(texture)
                    .fit_to_exact_size(source * scale)
                    .alt_text(labels.capture),
            );
        } else if preview.show(&mut frame_ui, size, labels.source).is_none() {
            let ink = egui::Color32::from_gray(200);
            let mut text = egui::text::LayoutJob::simple_singleline(
                labels.no_camera.to_owned(),
                egui::TextStyle::Body.resolve(ui.style()),
                ink,
            );
            text.wrap.max_width = (viewport.width() - 8.0).max(1.0);
            text.wrap.max_rows = 1;
            let text = painter.layout_job(text);
            painter.galley(viewport.center() - text.size() * 0.5, text, ink);
        }
        if let Some(deadline) = self.deadline {
            let remaining = deadline - now;
            let left = remaining.ceil().max(1.0);
            let visible = ui.is_rect_visible(viewport);
            if visible {
                painter.text(
                    viewport.center(),
                    egui::Align2::CENTER_CENTER,
                    format!("{left:.0}"),
                    egui::FontId::proportional((viewport.height() * 0.65).clamp(1.0, 56.0)),
                    egui::Color32::WHITE,
                );
            }
            if !ui.is_sizing_pass() {
                let delay = if visible {
                    remaining - (left - 1.0)
                } else {
                    remaining
                };
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_secs_f64(delay.max(0.0)));
            }
        }
        if let Some(from) = self.flash_from {
            let fade = 1.0 - ((now - from) / 0.25) as f32;
            if fade <= 0.0 || crate::AnimationConfig::is_disabled(ui) {
                self.flash_from = None;
            } else if ui.is_rect_visible(viewport) {
                painter.rect_filled(
                    viewport,
                    0,
                    egui::Color32::WHITE.gamma_multiply(fade * 0.85),
                );
                ui.ctx().request_repaint();
            }
        }

        ui.horizontal_wrapped(|ui| {
            if self.review.is_some() {
                if crate::button(
                    ui,
                    crate::Surface::Card,
                    crate::Action::Secondary,
                    true,
                    egui::Button::new(labels.retake).truncate(),
                )
                .clicked()
                {
                    self.review = None;
                }
                if crate::button(
                    ui,
                    crate::Surface::Card,
                    crate::Action::Primary,
                    true,
                    egui::Button::new(labels.use_photo).truncate(),
                )
                .clicked()
                    && let Some((image, _)) = self.review.take()
                {
                    event = Some(CameraEvent::Photo(image));
                }
            } else {
                let counting = self.deadline.is_some();
                let shutter = crate::button(
                    ui,
                    crate::Surface::Card,
                    crate::Action::Primary,
                    preview.has_frame() && !counting,
                    egui::Button::new(labels.capture).truncate(),
                );
                if shutter.clicked() {
                    match self.countdown {
                        Countdown::Off => self.capture(ui.ctx(), preview, now),
                        countdown => {
                            self.deadline = Some(now + countdown.seconds());
                            ui.request_repaint();
                        }
                    }
                }
            }
        });
        event
    }

    fn update_countdown(&mut self, ctx: &Context, preview: &CameraPreview, now: f64) {
        if !preview.has_frame() {
            self.cancel_countdown();
        } else if self.deadline.is_some_and(|deadline| now >= deadline) {
            self.cancel_countdown();
            self.capture(ctx, preview, now);
        }
    }

    fn capture(&mut self, ctx: &Context, preview: &CameraPreview, now: f64) {
        let Some(image) = preview.snapshot() else {
            return;
        };
        let texture =
            ctx.load_texture("camera-review", image.clone(), egui::TextureOptions::LINEAR);
        self.review = Some((image, texture));
        self.flash_from = Some(now);
    }
}

#[cfg(test)]
#[test]
fn snapshots_follow_the_display_mirror() {
    let black = egui::Color32::BLACK;
    let white = egui::Color32::WHITE;
    let preview = CameraPreview {
        frame: Some(Arc::new(ColorImage::new([2, 1], vec![black, white]))),
        mirrored: true,
        ..Default::default()
    };
    assert_eq!(preview.snapshot().unwrap().pixels, [white, black]);
}

#[cfg(test)]
#[test]
fn camera_previews_start_mirrored() {
    assert!(CameraPreview::default().mirrored);
}

#[cfg(test)]
#[test]
fn capture_reviews_a_mirrored_snapshot_and_counts_down() {
    struct Frame;
    impl CameraFrameSource for Frame {
        fn latest_frame(&mut self) -> Option<ColorImage> {
            Some(ColorImage::new(
                [2, 1],
                vec![egui::Color32::BLACK, egui::Color32::WHITE],
            ))
        }
    }
    let ctx = Context::default();
    let mut preview = CameraPreview {
        mirrored: true,
        ..Default::default()
    };
    assert!(preview.update(&ctx, &mut Frame));
    let mut capture = CameraCapture::default();
    capture.capture(&ctx, &preview, 0.0);
    assert!(capture.reviewing());
    let (image, _) = capture.review.as_ref().expect("review photo");
    assert_eq!(image.pixels[0], egui::Color32::WHITE);
    assert_eq!(Countdown::Three.seconds(), 3.0);
    assert_eq!(Countdown::Off.seconds(), 0.0);
}

#[test]
fn cancelling_a_camera_timer_preserves_the_selected_delay() {
    let mut capture = CameraCapture {
        countdown: Countdown::Ten,
        deadline: Some(10.0),
        ..CameraCapture::default()
    };
    capture.cancel_countdown();
    assert_eq!(capture.deadline, None);
    assert_eq!(capture.countdown, Countdown::Ten);
}

#[test]
fn losing_the_camera_frame_cancels_a_pending_shutter() {
    let mut capture = CameraCapture {
        countdown: Countdown::Three,
        deadline: Some(3.0),
        ..CameraCapture::default()
    };
    capture.update_countdown(&Context::default(), &CameraPreview::default(), 1.0);
    assert!(capture.deadline.is_none());
    assert!(!capture.reviewing());
}

#[cfg(test)]
#[test]
fn a_clipped_camera_timer_wakes_for_capture_without_polling() {
    use egui::{Color32, RawInput, ViewportId, pos2, vec2};

    let ctx = Context::default();
    let mut preview = CameraPreview {
        frame: Some(Arc::new(ColorImage::new([1, 1], vec![Color32::BLACK]))),
        ..Default::default()
    };
    let mut capture = CameraCapture {
        deadline: Some(3.0),
        ..Default::default()
    };
    let labels = CameraLabels {
        source: "Source",
        mirror: "Mirror",
        timer: "Timer",
        timer_off: "Off",
        capture: "Capture",
        retake: "Retake",
        use_photo: "Use photo",
        no_camera: "No camera",
    };
    let mut frame = |time, visible: bool| {
        let output = ctx.run_ui(
            RawInput {
                time: Some(time),
                ..Default::default()
            },
            |ui| {
                ui.set_width(240.0);
                if !visible {
                    ui.set_clip_rect(Rect::from_min_size(pos2(0.0, 700.0), vec2(240.0, 100.0)));
                }
                capture.show(
                    ui,
                    crate::UiTokens::resolve(&ctx),
                    &mut preview,
                    &[],
                    0,
                    labels,
                );
            },
        );
        let delay = output.viewport_output[&ViewportId::ROOT].repaint_delay;
        output.drop_without_applying_deltas();
        delay.as_secs_f64()
    };
    for _ in 0..3 {
        frame(0.25, true);
    }
    assert!((0.6..0.8).contains(&frame(0.25, true)));
    assert!((2.6..2.8).contains(&frame(0.25, false)));
    frame(3.0, false);
    assert!(capture.reviewing());
}
