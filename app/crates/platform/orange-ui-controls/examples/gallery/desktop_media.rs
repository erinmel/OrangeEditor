//! The gallery's cameras and video files, through the system's own media frameworks
//! (`orange-media`). Nothing beyond the operating system is required.
use std::{
    collections::VecDeque,
    path::Path,
    sync::Arc,
    time::{Duration, Instant},
};

use egui::{ColorImage, Context};
use orange_ui_controls::media::CameraFrameSource;

const GIF_FPS: f32 = 24.0;
pub(super) const AUDIO_RATE: u32 = 48_000;
const PREVIEW_SECONDS: f32 = 30.0;

pub(super) type CameraDevice = orange_media::CameraInfo;
pub(super) type CameraMode = orange_media::CameraMode;

fn image(frame: &orange_media::Frame) -> ColorImage {
    ColorImage::from_rgba_unmultiplied([frame.width, frame.height], &frame.rgba)
}

pub(super) fn devices() -> Result<Vec<CameraDevice>, String> {
    orange_media::cameras().map_err(|error| format!("Cameras: {error}."))
}

/// "1920×1080".
pub(super) fn resolution_label((width, height): (u32, u32)) -> String {
    format!("{width}×{height}")
}

/// "30 fps", or "7.5 fps" and "29.97 fps" for fractional rates.
pub(super) fn rate_label(fps: f32) -> String {
    let rate = if (fps - fps.round()).abs() < 0.01 {
        format!("{fps:.0}")
    } else {
        format!("{fps:.2}")
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_owned()
    };
    format!("{rate} fps")
}

/// "1920×1080 · 30 fps".
pub(super) fn mode_label(mode: &CameraMode) -> String {
    format!(
        "{} · {}",
        resolution_label(mode.resolution()),
        rate_label(mode.fps())
    )
}

/// How long the preview frame rate is averaged over.
const FPS_WINDOW: Duration = Duration::from_secs(2);

pub(super) struct CameraStream {
    camera: orange_media::Camera,
    /// The modes the device offers, listed before it was opened.
    pub modes: Vec<CameraMode>,
    /// When the preview took each frame within the last [`FPS_WINDOW`].
    shown: VecDeque<Instant>,
}

impl CameraStream {
    /// Opens `device` at `mode`, or at [`orange_media::default_camera_mode`] when
    /// `mode` is `None`.
    pub(super) fn start(
        device: &CameraDevice,
        ctx: &Context,
        mode: Option<CameraMode>,
    ) -> Result<Self, String> {
        let ctx = ctx.clone();
        // A camera that cannot list its modes still opens automatically.
        let modes = orange_media::camera_modes(device).unwrap_or_default();
        let options = orange_media::CameraOptions::NATIVE.with_mode(mode);
        orange_media::Camera::open(device, options, move || {
            ctx.request_repaint();
        })
        .map(|camera| Self {
            camera,
            modes,
            shown: VecDeque::new(),
        })
        .map_err(|error| {
            let detail = match &error {
                orange_media::MediaError::System { .. } => {
                    " Check camera access for desktop apps in Windows Privacy & security, then retry."
                }
                _ => "",
            };
            format!("{}: {error}.{detail}", device.name)
        })
    }

    pub(super) fn failure(&self) -> Option<String> {
        self.camera
            .failure()
            .map(|error| format!("Camera: {error}."))
    }

    pub(super) fn waiting_for_frame(&self) -> bool {
        self.camera.waiting()
    }

    /// The mode the camera opened in.
    pub(super) fn mode(&self) -> Option<CameraMode> {
        self.camera.mode()
    }

    /// Frames per second the preview actually showed over the last two seconds, once
    /// a second of frames has arrived.
    pub(super) fn measured_fps(&mut self) -> Option<f32> {
        let now = Instant::now();
        self.shown
            .retain(|shown| now.duration_since(*shown) <= FPS_WINDOW);
        let first = *self.shown.front()?;
        let span = now.duration_since(first).as_secs_f32();
        (span >= 1.0).then(|| (self.shown.len() - 1) as f32 / span)
    }
}

impl CameraFrameSource for CameraStream {
    fn latest_frame(&mut self) -> Option<ColorImage> {
        let frame = self.camera.take_frame()?;
        self.shown.push_back(Instant::now());
        Some(image(&frame))
    }
}

pub(super) struct VideoClip {
    pub label: String,
    clip: Clip,
    pub audio: Arc<[f32]>,
}

enum Clip {
    Video(orange_media::VideoPreview),
    Gif(orange_media::VideoClip),
}

impl VideoClip {
    pub(super) fn load(path: &Path, ctx: Context) -> Result<Self, String> {
        let failure = |error: orange_media::MediaError| format!("Video: {error}.");
        let (clip, audio) = if path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("gif"))
        {
            let clip = orange_media::decode(
                path,
                orange_media::DecodeOptions {
                    max_seconds: PREVIEW_SECONDS,
                    fps: GIF_FPS,
                    width: 256,
                    height: 144,
                    audio_rate: AUDIO_RATE,
                },
            )
            .map_err(failure)?;
            (Clip::Gif(clip), Arc::default())
        } else {
            let mut clip =
                orange_media::VideoPreview::open(path, PREVIEW_SECONDS, AUDIO_RATE, move || {
                    ctx.request_repaint();
                })
                .map_err(failure)?;
            let audio = std::mem::take(&mut clip.audio).into();
            (Clip::Video(clip), audio)
        };
        Ok(Self {
            label: path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            audio,
            clip,
        })
    }

    pub(super) fn seconds(&self) -> f32 {
        match &self.clip {
            Clip::Video(clip) => clip.duration(),
            Clip::Gif(clip) => clip.seconds(),
        }
    }

    pub(super) fn audio_seconds(&self) -> f32 {
        self.audio.len() as f32 / AUDIO_RATE as f32
    }

    pub(super) fn frame(
        &self,
        seconds: f32,
        last_gif_frame: &mut Option<u32>,
    ) -> Result<Option<ColorImage>, String> {
        match &self.clip {
            Clip::Video(clip) => {
                clip.request(seconds);
                clip.take_frame()
                    .transpose()
                    .map(|frame| frame.as_ref().map(image))
                    .map_err(|error| format!("Video: {error}."))
            }
            Clip::Gif(clip) => {
                let index = (seconds * GIF_FPS) as u32;
                if *last_gif_frame == Some(index) {
                    return Ok(None);
                }
                *last_gif_frame = Some(index);
                let size = [clip.options.width, clip.options.height];
                Ok(clip
                    .frame_rgba(index as usize)
                    .map(|rgba| ColorImage::from_rgba_unmultiplied(size, rgba)))
            }
        }
    }
}

#[test]
fn camera_mode_labels_show_size_and_a_short_rate() {
    let mode = |fps_numerator, fps_denominator| CameraMode {
        width: 1920,
        height: 1080,
        fps_numerator,
        fps_denominator,
    };
    assert_eq!(mode_label(&mode(30, 1)), "1920×1080 · 30 fps");
    assert_eq!(
        mode_label(&mode(10_000_000, 1_333_333)),
        "1920×1080 · 7.5 fps"
    );
    assert_eq!(mode_label(&mode(30_000, 1001)), "1920×1080 · 29.97 fps");
    assert_eq!(resolution_label((640, 480)), "640×480");
    assert_eq!(rate_label(2.0), "2 fps");
}
