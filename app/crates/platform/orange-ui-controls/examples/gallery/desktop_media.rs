//! The gallery's cameras and video files, through the system's own media frameworks
//! (`orange-media`). Nothing beyond the operating system is required.
use std::{path::Path, sync::Arc};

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

/// "1920×1080 · 30 fps", or "· 7.5 fps" for a fractional rate.
pub(super) fn mode_label(mode: &CameraMode) -> String {
    let fps = mode.fps();
    let rate = if (fps - fps.round()).abs() < 0.01 {
        format!("{fps:.0}")
    } else {
        format!("{fps:.2}")
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_owned()
    };
    format!("{}×{} · {rate} fps", mode.width, mode.height)
}

pub(super) struct CameraStream {
    camera: orange_media::Camera,
    /// The modes the device offers, listed before it was opened.
    pub modes: Vec<CameraMode>,
}

impl CameraStream {
    /// Opens `device` at `mode`, or at its largest smooth mode when `mode` is `None`.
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
        .map(|camera| Self { camera, modes })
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
}

impl CameraFrameSource for CameraStream {
    fn latest_frame(&mut self) -> Option<ColorImage> {
        self.camera.take_frame().as_ref().map(image)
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
}
