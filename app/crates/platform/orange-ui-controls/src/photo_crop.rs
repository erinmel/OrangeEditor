//! Profile photo cropping. Hosts own image decoding and saving.
use crate::{Action, Surface, UiTokens, button};
use egui::{Color32, ColorImage, Key, Sense, Ui, Vec2, load::SizedTexture, pos2, vec2};

#[derive(Clone, Copy, Debug)]
pub struct Labels<'a> {
    pub preview: &'a str,
    pub rotate: &'a str,
    pub zoom: &'a str,
    pub reset: &'a str,
}

/// A square crop with pan, zoom, and clockwise quarter turns.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PhotoCrop {
    center: Vec2,
    zoom: f32,
    turns: u8,
}

impl Default for PhotoCrop {
    fn default() -> Self {
        Self {
            center: Vec2::splat(0.5),
            zoom: 1.0,
            turns: 0,
        }
    }
}

impl PhotoCrop {
    fn window(&mut self, size: Vec2) -> (Vec2, Vec2) {
        let size = if self.turns.is_multiple_of(2) {
            size
        } else {
            vec2(size.y, size.x)
        };
        let extent = Vec2::splat(size.min_elem() / self.zoom) / size;
        let half = extent * 0.5;
        self.center = self.center.clamp(half, Vec2::splat(1.0) - half);
        (self.center - half, extent)
    }

    fn source_uv(self, at: Vec2) -> Vec2 {
        match self.turns {
            1 => vec2(at.y, 1.0 - at.x),
            2 => Vec2::splat(1.0) - at,
            3 => vec2(1.0 - at.y, at.x),
            _ => at,
        }
    }

    fn rotate(&mut self) {
        self.center = vec2(1.0 - self.center.y, self.center.x);
        self.turns = (self.turns + 1) % 4;
    }

    /// Draws a live crop preview. Drag or use arrow keys to pan.
    pub fn show(&mut self, ui: &mut Ui, tokens: UiTokens, image: SizedTexture, labels: Labels<'_>) {
        if !image.size.is_finite() || image.size.min_elem() <= 0.0 {
            return;
        }
        let side = ui.available_width().clamp(0.0, 220.0);
        let (rect, preview) = ui.allocate_exact_size(Vec2::splat(side), Sense::click_and_drag());
        let preview = preview
            .accessible_name(labels.preview)
            .on_hover_and_drag_cursor(egui::CursorIcon::Move);
        if preview.clicked() || preview.drag_started() {
            preview.request_focus();
        }
        if preview.has_focus() {
            let [left, right, up, down] = crate::consume_plain_keys(
                ui,
                [
                    Key::ArrowLeft,
                    Key::ArrowRight,
                    Key::ArrowUp,
                    Key::ArrowDown,
                ],
            );
            if left || right || up || down {
                ui.memory_mut(|memory| memory.move_focus(egui::FocusDirection::None));
                self.center += vec2(
                    f32::from(right) - f32::from(left),
                    f32::from(down) - f32::from(up),
                ) * 0.025;
            }
        }
        if preview.dragged() && side > 0.0 {
            let (_, extent) = self.window(image.size);
            self.center -= preview.drag_delta() * extent / side;
        }

        ui.horizontal_wrapped(|ui| {
            if button(
                ui,
                Surface::Card,
                Action::Secondary,
                true,
                egui::Button::new(labels.rotate),
            )
            .clicked()
            {
                self.rotate();
            }
            if button(
                ui,
                Surface::Card,
                Action::Tertiary,
                true,
                egui::Button::new(labels.reset),
            )
            .clicked()
            {
                *self = Self::default();
            }
        });
        ui.add(egui::Slider::new(&mut self.zoom, 1.0..=4.0).text(labels.zoom));

        if ui.is_rect_visible(rect) && rect.is_positive() {
            let (min, extent) = self.window(image.size);
            let corners = [
                (rect.left_top(), vec2(0.0, 0.0)),
                (rect.right_top(), vec2(1.0, 0.0)),
                (rect.right_bottom(), vec2(1.0, 1.0)),
                (rect.left_bottom(), vec2(0.0, 1.0)),
            ];
            let mut mesh = egui::Mesh::with_texture(image.id);
            mesh.vertices.extend(corners.map(|(pos, corner)| {
                let uv = self.source_uv(min + corner * extent);
                egui::epaint::Vertex {
                    pos,
                    uv: pos2(uv.x, uv.y),
                    color: Color32::WHITE,
                }
            }));
            mesh.indices.extend([0, 1, 2, 0, 2, 3]);
            ui.painter_at(rect).add(mesh);
            tokens.theme.focus(ui, &preview);
        }
    }

    /// Renders the current crop at its native resolution, limited to max_side.
    #[expect(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "normalized crop coordinates are bounded to the input pixel dimensions"
    )]
    pub fn render(mut self, image: &ColorImage, max_side: usize) -> Option<ColorImage> {
        let [width, height] = image.size;
        if width == 0
            || height == 0
            || max_side == 0
            || width.checked_mul(height)? != image.pixels.len()
        {
            return None;
        }
        let size = vec2(width as f32, height as f32);
        let (min, extent) = self.window(size);
        let side = ((size.min_elem() / self.zoom).round() as usize).clamp(1, max_side);
        let mut pixels = Vec::with_capacity(side.checked_mul(side)?);
        for y in 0..side {
            for x in 0..side {
                let sample = vec2(x as f32 + 0.5, y as f32 + 0.5) / side as f32;
                let uv = self.source_uv(min + extent * sample);
                let x = ((uv.x * size.x) as usize).min(width - 1);
                let y = ((uv.y * size.y) as usize).min(height - 1);
                pixels.push(image.pixels[y * width + x]);
            }
        }
        Some(ColorImage::new([side, side], pixels))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rotates_pixels_clockwise_and_keeps_a_zoomed_crop_inside_the_image() {
        let image = ColorImage::new(
            [2, 2],
            vec![Color32::RED, Color32::GREEN, Color32::BLUE, Color32::WHITE],
        );
        let mut crop = PhotoCrop::default();
        crop.rotate();
        assert_eq!(
            crop.render(&image, 64).unwrap().pixels,
            [Color32::BLUE, Color32::RED, Color32::WHITE, Color32::GREEN]
        );
        crop.zoom = 4.0;
        crop.center = vec2(-1.0, -1.0);
        assert_eq!(crop.render(&image, 64).unwrap().pixels, [Color32::BLUE]);
        assert!(crop.render(&image, 0).is_none());
    }
}
