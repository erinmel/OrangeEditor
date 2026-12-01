//! Photo cropping. Hosts own image decoding and saving.
use crate::{Action, Surface, UiTokens, button};
use egui::{Color32, ColorImage, Key, Sense, Ui, Vec2, load::SizedTexture, pos2, vec2};

#[derive(Clone, Copy, Debug)]
pub struct Labels<'a> {
    pub preview: &'a str,
    pub rotate: &'a str,
    pub zoom: &'a str,
    pub reset: &'a str,
}

/// Input limits for hosts that accept encoded profile photos.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PhotoLimits {
    pub max_file_bytes: Option<u64>,
    pub min_dimensions: Option<[u32; 2]>,
    pub max_dimensions: Option<[u32; 2]>,
}

/// A limit violation that the host can present in its own language.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PhotoLimitError {
    FileTooLarge,
    TooSmall,
    TooLarge,
}

impl PhotoLimits {
    pub fn validate_file_size(self, bytes: u64) -> Result<(), PhotoLimitError> {
        if self.max_file_bytes.is_some_and(|limit| bytes > limit) {
            return Err(PhotoLimitError::FileTooLarge);
        }
        Ok(())
    }

    /// Validates the source width and height, in pixels, before cropping.
    pub fn validate_dimensions(self, [width, height]: [u32; 2]) -> Result<(), PhotoLimitError> {
        if width == 0
            || height == 0
            || self
                .min_dimensions
                .is_some_and(|[x, y]| width < x || height < y)
        {
            return Err(PhotoLimitError::TooSmall);
        }
        if self
            .max_dimensions
            .is_some_and(|[x, y]| width > x || height > y)
        {
            return Err(PhotoLimitError::TooLarge);
        }
        Ok(())
    }
}

const ZOOM_RANGE: std::ops::RangeInclusive<f32> = 1.0..=4.0;
const GRIPS: [(f32, f32, egui::CursorIcon); 8] = [
    (-1.0, -1.0, egui::CursorIcon::ResizeNwSe),
    (0.0, -1.0, egui::CursorIcon::ResizeVertical),
    (1.0, -1.0, egui::CursorIcon::ResizeNeSw),
    (1.0, 0.0, egui::CursorIcon::ResizeHorizontal),
    (1.0, 1.0, egui::CursorIcon::ResizeNwSe),
    (0.0, 1.0, egui::CursorIcon::ResizeVertical),
    (-1.0, 1.0, egui::CursorIcon::ResizeNeSw),
    (-1.0, 0.0, egui::CursorIcon::ResizeHorizontal),
];

/// The shape of the exported photo.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Aspect {
    #[default]
    Square,
    Fixed {
        width: std::num::NonZeroU16,
        height: std::num::NonZeroU16,
    },
    /// Starts at the source ratio. The crop handle can change both dimensions.
    Free,
}

impl Aspect {
    pub fn fixed(width: u16, height: u16) -> Option<Self> {
        Some(Self::Fixed {
            width: width.try_into().ok()?,
            height: height.try_into().ok()?,
        })
    }
}

/// A rectangular crop with pan, zoom and quarter turns.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PhotoCrop {
    center: Vec2,
    zoom: f32,
    turns: u8,
    aspect: Aspect,
    free_ratio: Option<f32>,
}

impl Default for PhotoCrop {
    fn default() -> Self {
        Self {
            center: Vec2::splat(0.5),
            zoom: 1.0,
            turns: 0,
            aspect: Aspect::Square,
            free_ratio: None,
        }
    }
}

impl PhotoCrop {
    pub fn aspect(self) -> Aspect {
        self.aspect
    }

    pub fn set_aspect(&mut self, aspect: Aspect) {
        if self.aspect != aspect {
            self.aspect = aspect;
            self.free_ratio = None;
        }
    }

    fn oriented_size(self, size: Vec2) -> Vec2 {
        if self.turns.is_multiple_of(2) {
            size
        } else {
            vec2(size.y, size.x)
        }
    }

    fn fit(self, size: Vec2) -> Vec2 {
        let ratio = match self.aspect {
            Aspect::Square => 1.0,
            Aspect::Fixed { width, height } => f32::from(width.get()) / f32::from(height.get()),
            Aspect::Free => self.free_ratio.unwrap_or(size.x / size.y),
        };
        let height = size.y.min(size.x / ratio);
        vec2(height * ratio, height)
    }

    fn window(&mut self, size: Vec2) -> (Vec2, Vec2) {
        let size = self.oriented_size(size);
        let extent = (self.fit(size) / size / self.zoom).min(Vec2::splat(1.0));
        let half = extent * 0.5;
        self.center = self.center.clamp(half, Vec2::splat(1.0) - half);
        (self.center - half, extent)
    }

    fn resize(&mut self, oriented: Vec2, min: Vec2, old: Vec2, edge: Vec2, delta: Vec2) {
        let opposite = (Vec2::splat(1.0) - edge) * 0.5;
        let anchor = min + old * opposite;
        let limit = |a: f32, side: f32| match side {
            -1.0 => a,
            1.0 => 1.0 - a,
            _ => 2.0 * a.min(1.0 - a),
        };
        let max = vec2(limit(anchor.x, edge.x), limit(anchor.y, edge.y)).max(old);
        let proposed = old + edge * delta;
        let extent = if self.aspect == Aspect::Free {
            let minimum = (Vec2::splat(12.0) / oriented).max(old * 0.25).min(old);
            proposed.clamp(minimum, max)
        } else {
            let change = (proposed - old) / old;
            let dominant = if change.x.abs() >= change.y.abs() {
                change.x
            } else {
                change.y
            };
            old * (1.0 + dominant).clamp(0.25, (max / old).min_elem())
        };
        let pixels = extent * oriented;
        if self.aspect == Aspect::Free {
            self.free_ratio = Some(pixels.x / pixels.y);
        }
        let fitted = self.fit(oriented);
        self.zoom = (fitted.y / pixels.y).clamp(1.0, *ZOOM_RANGE.end());
        let actual = fitted / oriented / self.zoom;
        self.center = anchor + (Vec2::splat(0.5) - opposite) * actual;
    }

    fn source_uv(self, at: Vec2) -> Vec2 {
        match self.turns {
            1 => vec2(at.y, 1.0 - at.x),
            2 => Vec2::splat(1.0) - at,
            3 => vec2(1.0 - at.y, at.x),
            _ => at,
        }
    }

    pub fn rotate(&mut self) {
        self.rotate_quarter_turn(true);
    }

    pub fn rotate_quarter_turn(&mut self, clockwise: bool) {
        self.center = if clockwise {
            vec2(1.0 - self.center.y, self.center.x)
        } else {
            vec2(self.center.y, 1.0 - self.center.x)
        };
        self.turns = (self.turns + if clockwise { 1 } else { 3 }) % 4;
        self.free_ratio = self.free_ratio.map(f32::recip);
    }

    pub fn reset(&mut self) {
        let aspect = self.aspect;
        *self = Self {
            aspect,
            ..Self::default()
        };
    }

    fn zoom_at(&mut self, size: Vec2, zoom: f32, anchor: Vec2) {
        let (min, before) = self.window(size);
        self.zoom = zoom.clamp(*ZOOM_RANGE.start(), *ZOOM_RANGE.end());
        let (_, after) = self.window(size);
        self.center = min + anchor * before + (Vec2::splat(0.5) - anchor) * after;
        self.window(size);
    }

    /// Draws a centered crop preview. Drag or use arrow keys to pan and scroll to zoom.
    pub fn show(&mut self, ui: &mut Ui, tokens: UiTokens, image: SizedTexture, labels: Labels<'_>) {
        self.show_with_tools(ui, tokens, image, labels, None, None);
    }

    /// Adds a counter-clockwise action and accessible edge and corner crop handles.
    pub fn show_with_tools(
        &mut self,
        ui: &mut Ui,
        tokens: UiTokens,
        image: SizedTexture,
        labels: Labels<'_>,
        rotate_back: Option<&str>,
        resize_label: Option<&str>,
    ) {
        if !image.size.is_finite() || image.size.min_elem() <= 0.0 {
            return;
        }
        crate::layout::centered(ui, 300.0, |ui| {
            self.show_editor(ui, tokens, image, labels, rotate_back, resize_label);
        });
    }

    fn show_editor(
        &mut self,
        ui: &mut Ui,
        tokens: UiTokens,
        image: SizedTexture,
        labels: Labels<'_>,
        rotate_back: Option<&str>,
        resize_label: Option<&str>,
    ) {
        let width = ui.available_width();
        if width <= 0.0 {
            return;
        }
        let oriented = self.oriented_size(image.size);
        let scale = (width / oriented.x).min(220.0 / oriented.y);
        let dimensions = oriented * scale;
        let (slot, preview) = ui.allocate_exact_size(vec2(width, dimensions.y), Sense::hover());
        let rect = egui::Rect::from_center_size(slot.center(), dimensions);
        let (min, extent) = self.window(image.size);
        let crop = egui::Rect::from_min_size(rect.min + min * dimensions, extent * dimensions);
        let preview = ui.interact(crop, preview.id.with("pan"), Sense::click_and_drag());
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
                let (_, extent) = self.window(image.size);
                self.center += vec2(
                    f32::from(right) - f32::from(left),
                    f32::from(down) - f32::from(up),
                ) * extent
                    * 0.05;
            }
        }
        let grips = resize_label.map(|label| {
            std::array::from_fn::<_, 8, _>(|index| {
                let (x, y, cursor) = GRIPS[index];
                let point = crop.center() + vec2(x, y) * crop.size() * 0.5;
                ui.interact(
                    egui::Rect::from_center_size(point, Vec2::splat(16.0)),
                    preview.id.with(("resize", index)),
                    Sense::click_and_drag(),
                )
                .accessible_name(label)
                .on_hover_text(label)
                .on_hover_and_drag_cursor(cursor)
            })
        });
        let mut resized = false;
        if let Some(grips) = &grips {
            for ((x, y, _), grip) in GRIPS.into_iter().zip(grips) {
                let mut delta = grip.drag_delta();
                if grip.has_focus() {
                    let [left, right, up, down] = crate::consume_plain_keys(
                        ui,
                        [
                            Key::ArrowLeft,
                            Key::ArrowRight,
                            Key::ArrowUp,
                            Key::ArrowDown,
                        ],
                    );
                    delta += vec2(
                        f32::from(right) - f32::from(left),
                        f32::from(down) - f32::from(up),
                    ) * 3.0;
                }
                if delta != Vec2::ZERO {
                    self.resize(oriented, min, extent, vec2(x, y), delta / dimensions);
                    resized = true;
                    break;
                }
            }
        }
        if !resized && preview.dragged() {
            self.center += preview.drag_delta() / dimensions;
        }

        if ui.rect_contains_pointer(crop)
            && let Some(pointer) = ui.input(|input| input.pointer.hover_pos())
        {
            let scroll = ui.input_mut(|input| std::mem::take(&mut input.smooth_scroll_delta.y));
            if scroll.is_finite() && scroll != 0.0 {
                let anchor =
                    ((pointer - crop.min) / crop.size()).clamp(Vec2::ZERO, Vec2::splat(1.0));
                self.zoom_at(image.size, self.zoom * (scroll * 0.004).exp(), anchor);
            }
        }

        crate::layout::flex(ui, |ui| {
            ui.label(labels.zoom);
            ui.monospace(format!("{:.2}×", self.zoom));
        });
        let mut zoom = self.zoom;
        if crate::selection::logarithmic_slider(ui, Surface::Card, &mut zoom, ZOOM_RANGE)
            .accessible_name(labels.zoom)
            .changed()
        {
            self.zoom_at(image.size, zoom, Vec2::splat(0.5));
            ui.ctx().request_repaint();
        }

        if ui.is_rect_visible(rect) && rect.is_positive() {
            let (min, extent) = self.window(image.size);
            let crop = egui::Rect::from_min_size(rect.min + min * dimensions, extent * dimensions);
            let painter = ui.painter_at(rect);
            painter.add(self.image_mesh(image, rect, Vec2::ZERO, Vec2::splat(1.0), false));
            for shade in [
                egui::Rect::from_min_max(rect.min, pos2(rect.right(), crop.top())),
                egui::Rect::from_min_max(pos2(rect.left(), crop.bottom()), rect.max),
                egui::Rect::from_min_max(pos2(rect.left(), crop.top()), crop.left_bottom()),
                egui::Rect::from_min_max(crop.right_top(), pos2(rect.right(), crop.bottom())),
            ] {
                painter.rect_filled(shade, 0, Color32::from_black_alpha(150));
            }
            painter.rect_stroke(
                crop,
                0,
                egui::Stroke::new(1.5, Color32::WHITE),
                egui::StrokeKind::Inside,
            );
            if let Some(grips) = grips {
                for ((x, y, _), grip) in GRIPS.into_iter().zip(grips) {
                    let edge = vec2(x, y);
                    let point = crop.center() + edge * crop.size() * 0.5 - edge * 1.5;
                    let ink = if grip.hovered() || grip.dragged() {
                        tokens.theme.primary
                    } else {
                        Color32::WHITE
                    };
                    let stroke = egui::Stroke::new(3.0, ink);
                    let length = crop.size().min_elem().min(36.0) * 0.25;
                    if x == 0.0 || y == 0.0 {
                        let tangent = vec2(y.abs(), x.abs()) * length * 0.5;
                        painter.line_segment([point - tangent, point + tangent], stroke);
                    } else {
                        painter.line_segment([point, point - vec2(x, 0.0) * length], stroke);
                        painter.line_segment([point, point - vec2(0.0, y) * length], stroke);
                    }
                    tokens.theme.focus(ui, &grip);
                }
            }
            tokens.theme.focus(ui, &preview);
        }

        crate::layout::flex(ui, |ui| {
            if let Some(label) = rotate_back
                && crop_tool(ui, label, CropTool::Counterclockwise).clicked()
            {
                self.rotate_quarter_turn(false);
            }
            if crop_tool(ui, labels.rotate, CropTool::Clockwise).clicked() {
                self.rotate();
            }
            if crop_tool(ui, labels.reset, CropTool::Reset).clicked() {
                self.reset();
            }
        });
    }

    /// Shows the crop as it will appear in a circular avatar. Use a square aspect.
    pub fn show_circle_preview(
        mut self,
        ui: &mut Ui,
        image: SizedTexture,
        diameter: f32,
        label: &str,
    ) {
        if !image.size.is_finite() || image.size.min_elem() <= 0.0 || !diameter.is_finite() {
            return;
        }
        let diameter = crate::layout::fill_width(ui, Some(diameter));
        if diameter <= 0.0 {
            return;
        }
        let (rect, response) = ui.allocate_exact_size(Vec2::splat(diameter), Sense::hover());
        response.accessible_name(label).on_hover_text(label);
        if !ui.is_rect_visible(rect) {
            return;
        }
        let (min, extent) = self.window(image.size);
        ui.painter()
            .add(self.image_mesh(image, rect, min, extent, true));
    }

    fn image_mesh(
        self,
        image: SizedTexture,
        rect: egui::Rect,
        min: Vec2,
        extent: Vec2,
        circle: bool,
    ) -> egui::Mesh {
        let mut mesh = egui::Mesh::with_texture(image.id);
        let mut vertex = |corner: Vec2| {
            let uv = self.source_uv(min + corner * extent);
            mesh.vertices.push(egui::epaint::Vertex {
                pos: rect.lerp_inside(corner),
                uv: pos2(uv.x, uv.y),
                color: Color32::WHITE,
            });
        };
        if circle {
            vertex(Vec2::splat(0.5));
            for step in 0..=64u16 {
                vertex(
                    Vec2::splat(0.5)
                        + Vec2::angled(std::f32::consts::TAU * f32::from(step) / 64.0) * 0.5,
                );
            }
            for index in 1..=64 {
                mesh.add_triangle(0, index, index + 1);
            }
        } else {
            for corner in [Vec2::ZERO, Vec2::X, Vec2::splat(1.0), Vec2::Y] {
                vertex(corner);
            }
            mesh.indices.extend([0, 1, 2, 0, 2, 3]);
        }
        mesh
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
        let native = self.oriented_size(size) * extent;
        let output = native * (max_side as f32 / native.max_elem()).min(1.0);
        let [out_width, out_height] =
            [output.x, output.y].map(|axis| (axis.round() as usize).clamp(1, max_side));
        let mut pixels = Vec::with_capacity(out_width.checked_mul(out_height)?);
        for y in 0..out_height {
            for x in 0..out_width {
                let sample = vec2(
                    (x as f32 + 0.5) / out_width as f32,
                    (y as f32 + 0.5) / out_height as f32,
                );
                let uv = self.source_uv(min + extent * sample);
                let x = ((uv.x * size.x) as usize).min(width - 1);
                let y = ((uv.y * size.y) as usize).min(height - 1);
                pixels.push(image.pixels[y * width + x]);
            }
        }
        Some(ColorImage::new([out_width, out_height], pixels))
    }
}

#[derive(Clone, Copy)]
enum CropTool {
    Clockwise,
    Counterclockwise,
    Reset,
}

fn crop_tool(ui: &mut Ui, label: &str, tool: CropTool) -> egui::Response {
    #[cfg(feature = "icons")]
    let button_content = {
        use crate::icons::{Lucide, UiIcon};
        let glyph = match tool {
            CropTool::Clockwise => Lucide::RotateCw,
            CropTool::Counterclockwise => Lucide::RotateCcw,
            CropTool::Reset => Lucide::Scan,
        };
        crate::icons::slot(move |ui, rect, ink| {
            crate::icons::draw_centered_icon(ui, rect, UiIcon::Lucide(glyph), ink);
        })
    };
    #[cfg(not(feature = "icons"))]
    let button_content = match tool {
        CropTool::Clockwise => "↷",
        CropTool::Counterclockwise => "↶",
        CropTool::Reset => "⟲",
    };
    button(
        ui,
        Surface::Card,
        Action::Secondary,
        true,
        egui::Button::new(button_content).min_size(Vec2::splat(ui.spacing().interact_size.y)),
    )
    .accessible_name(label)
    .on_hover_text(label)
}

#[cfg(test)]
#[test]
fn crop_grips_anchor_the_opposite_edge_and_preserve_fixed_aspect() {
    let size = vec2(200.0, 100.0);
    let mut free = PhotoCrop {
        aspect: Aspect::Free,
        ..PhotoCrop::default()
    };
    let (min, old) = free.window(size);
    free.resize(size, min, old, -Vec2::X, vec2(0.2, 0.3));
    let (min, extent) = free.window(size);
    assert!((min.x - 0.2).abs() < 0.001);
    assert!((min.x + extent.x - 1.0).abs() < 0.001);
    assert!((extent.y - 1.0).abs() < 0.001);

    let mut square = PhotoCrop::default();
    let (min, old) = square.window(size);
    square.resize(size, min, old, Vec2::Y, vec2(0.0, -0.25));
    let (min, extent) = square.window(size);
    let pixels = extent * size;
    assert!((pixels.x - pixels.y).abs() < 0.001);
    assert!(min.y.abs() < 0.001);
    assert!((min.x + extent.x * 0.5 - 0.5).abs() < 0.001);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dragging_the_left_crop_border_resizes_the_frame_without_panning() {
        let ctx = egui::Context::default();
        let mut crop = PhotoCrop {
            aspect: Aspect::Free,
            ..PhotoCrop::default()
        };
        let mut frame = |events| {
            let output = ctx.run_ui(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ui| {
                    crop.show_with_tools(
                        ui,
                        UiTokens::resolve(&ctx),
                        SizedTexture::new(egui::TextureId::User(1), vec2(200.0, 100.0)),
                        Labels {
                            preview: "Photo",
                            rotate: "Rotate",
                            zoom: "Zoom",
                            reset: "Reset",
                        },
                        None,
                        Some("Resize crop"),
                    );
                },
            );
            let frame = output.shapes.iter().find_map(|shape| match &shape.shape {
                egui::Shape::Rect(rect)
                    if rect.stroke.width == 1.5 && rect.stroke.color == Color32::WHITE =>
                {
                    Some(rect.rect)
                }
                _ => None,
            });
            output.drop_without_applying_deltas();
            frame.expect("crop outline")
        };
        let before = frame(vec![]);
        let edge = before.left_center();
        let moved = edge + vec2(28.0, 0.0);
        let button = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        frame(vec![egui::Event::PointerMoved(edge), button(edge, true)]);
        frame(vec![egui::Event::PointerMoved(moved)]);
        let after = frame(vec![button(moved, false)]);
        assert!(after.left() > before.left());
        assert!((after.right() - before.right()).abs() < 0.25);
    }

    #[test]
    fn banner_and_free_crop_export_at_the_selected_aspect() {
        let image = ColorImage::filled([120, 60], Color32::WHITE);
        let mut crop = PhotoCrop::default();
        let banner = Aspect::fixed(3, 1).unwrap();
        crop.set_aspect(banner);
        assert_eq!(crop.render(&image, 90).unwrap().size, [90, 30]);
        crop.rotate_quarter_turn(false);
        assert_eq!(crop.render(&image, 90).unwrap().size, [60, 20]);
        crop.reset();
        assert_eq!(crop.aspect(), banner);
        assert_eq!(crop.render(&image, 90).unwrap().size, [90, 30]);
        crop.set_aspect(Aspect::Free);
        assert_eq!(crop.render(&image, 120).unwrap().size, [120, 60]);
        crop.rotate_quarter_turn(true);
        assert_eq!(crop.render(&image, 120).unwrap().size, [60, 120]);
        assert!(Aspect::fixed(0, 1).is_none());
    }

    #[test]
    fn zoom_keeps_the_source_point_under_the_pointer() {
        let size = vec2(900.0, 600.0);
        let mut crop = PhotoCrop::default();
        crop.rotate();
        let anchor = vec2(0.7, 0.25);
        let (min, extent) = crop.window(size);
        let before = crop.source_uv(min + anchor * extent);
        crop.zoom_at(size, 3.0, anchor);
        let (min, extent) = crop.window(size);
        assert!((crop.source_uv(min + anchor * extent) - before).length() < 1e-6);
        crop.zoom_at(size, 20.0, anchor);
        assert_eq!(crop.zoom, 4.0);
        crop.zoom_at(size, 0.25, anchor);
        assert_eq!(crop.zoom, 1.0);
    }

    #[test]
    fn scrolling_over_the_preview_zooms_and_consumes_the_vertical_scroll() {
        let ctx = egui::Context::default();
        let mut crop = PhotoCrop::default();
        let mut frame = |events| {
            let mut pointer = egui::Pos2::ZERO;
            ctx.run_ui(
                egui::RawInput {
                    events,
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        vec2(340.0, 440.0),
                    )),
                    ..Default::default()
                },
                |ui| {
                    let bounds = ui.available_rect_before_wrap();
                    pointer = pos2(bounds.center().x + 40.0, bounds.top() + 100.0);
                    crop.show(
                        ui,
                        UiTokens::resolve(&ctx),
                        SizedTexture::new(egui::TextureId::User(1), vec2(900.0, 600.0)),
                        Labels {
                            preview: "Crop position",
                            rotate: "Rotate",
                            zoom: "Zoom",
                            reset: "Reset",
                        },
                    );
                    assert_eq!(ui.input(|input| input.smooth_scroll_delta.y), 0.0);
                },
            )
            .drop_without_applying_deltas();
            pointer
        };
        let pointer = frame(vec![]);
        frame(vec![
            egui::Event::PointerMoved(pointer),
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: vec2(0.0, 80.0),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Unknown,
                modifiers: egui::Modifiers::NONE,
            },
        ]);
        assert!(crop.zoom > 1.0);
    }

    #[test]
    fn photo_limits_check_bytes_and_each_dimension_independently() {
        let limits = PhotoLimits {
            max_file_bytes: Some(100),
            min_dimensions: Some([64, 32]),
            max_dimensions: Some([128, 96]),
        };
        assert!(limits.validate_file_size(100).is_ok());
        assert_eq!(
            limits.validate_file_size(101),
            Err(PhotoLimitError::FileTooLarge)
        );
        assert!(limits.validate_dimensions([64, 96]).is_ok());
        assert_eq!(
            limits.validate_dimensions([80, 31]),
            Err(PhotoLimitError::TooSmall)
        );
        assert_eq!(
            limits.validate_dimensions([63, 64]),
            Err(PhotoLimitError::TooSmall)
        );
        assert_eq!(
            limits.validate_dimensions([129, 80]),
            Err(PhotoLimitError::TooLarge)
        );
        assert_eq!(
            limits.validate_dimensions([96, 97]),
            Err(PhotoLimitError::TooLarge)
        );
    }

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
