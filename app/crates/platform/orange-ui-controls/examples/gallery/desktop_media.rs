//! The gallery's cameras and video files, through the system's own media frameworks
//! (`orange-media`). Nothing beyond the operating system is required.
use std::{path::Path, sync::Arc};

use egui::{ColorImage, Context};
use orange_ui_controls::media::CameraFrameSource;

pub(super) const FPS: f32 = 12.0;
pub(super) const AUDIO_RATE: u32 = 16_000;
const PREVIEW_SECONDS: f32 = 30.0;

pub(super) type CameraDevice = orange_media::CameraInfo;

fn image(frame: &orange_media::Frame) -> ColorImage {
    ColorImage::from_rgba_unmultiplied([frame.width, frame.height], &frame.rgba)
}

pub(super) fn devices() -> Result<Vec<CameraDevice>, String> {
    orange_media::cameras().map_err(|error| format!("Cameras: {error}."))
}

pub(super) struct CameraStream(orange_media::Camera);

impl CameraStream {
    pub(super) fn start(device: &CameraDevice, ctx: &Context) -> Result<Self, String> {
        let ctx = ctx.clone();
        orange_media::Camera::open(device, orange_media::CameraOptions::default(), move || {
            ctx.request_repaint();
        })
        .map(Self)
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
        self.0.failure().map(|error| format!("Camera: {error}."))
    }

    pub(super) fn waiting_for_frame(&self) -> bool {
        self.0.waiting()
    }
}

impl CameraFrameSource for CameraStream {
    fn latest_frame(&mut self) -> Option<ColorImage> {
        self.0.take_frame().as_ref().map(image)
    }
}

pub(super) struct VideoClip {
    pub label: String,
    clip: orange_media::VideoClip,
    pub audio: Arc<[f32]>,
}

impl VideoClip {
    pub(super) fn load(path: &Path) -> Result<Self, String> {
        let mut clip = orange_media::decode(
            path,
            orange_media::DecodeOptions {
                max_seconds: PREVIEW_SECONDS,
                fps: FPS,
                width: 256,
                height: 144,
                audio_rate: AUDIO_RATE,
            },
        )
        .map_err(|error| format!("Video: {error}."))?;
        Ok(Self {
            label: path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            audio: std::mem::take(&mut clip.audio).into(),
            clip,
        })
    }

    pub(super) fn seconds(&self) -> f32 {
        self.clip.seconds()
    }

    pub(super) fn audio_seconds(&self) -> f32 {
        self.audio.len() as f32 / AUDIO_RATE as f32
    }

    pub(super) fn frame(&self, index: usize) -> ColorImage {
        let size = [self.clip.options.width, self.clip.options.height];
        self.clip.frame_rgba(index).map_or_else(
            || ColorImage::filled(size, egui::Color32::BLACK),
            |rgba| ColorImage::from_rgba_unmultiplied(size, rgba),
        )
    }
}
