//! Host-owned media sources and reusable preview controls.
use std::sync::Arc;

use egui::{ColorImage, Context, Rect, Response, TextureHandle, Ui, Vec2};

/// Returns a new frame without blocking the UI. Device management and capture
/// run in the platform adapter. The latest frame can be reused between calls.
pub trait CameraFrameSource {
    fn latest_frame(&mut self) -> Option<ColorImage>;
}

#[derive(Default)]
pub struct CameraPreview {
    frame: Option<Arc<ColorImage>>,
    texture: Option<TextureHandle>,
    pub mirrored: bool,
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
