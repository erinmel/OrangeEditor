//! Shared feedback for reordering controls.
use egui::{Color32, Id, LayerId, Order, Pos2, Rect, Stroke, StrokeKind, Ui, Vec2, vec2};

/// Insertion marker styles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Marker {
    Line,
    CappedLine,
    Outline,
}

impl Marker {
    /// Paints a segment from the rectangle's minimum to maximum, or outlines the rectangle.
    pub fn paint(self, ui: &Ui, id: Id, clip: Rect, target: Rect) {
        let painter = ui
            .ctx()
            .layer_painter(LayerId::new(Order::Foreground, id))
            .with_clip_rect(clip);
        let color = ui.visuals().selection.stroke.color;
        let stroke = Stroke::new(1.0, color);
        if self == Self::Outline {
            painter.rect_stroke(target, 4, stroke, StrokeKind::Inside);
        } else {
            painter.line_segment([target.min, target.max], stroke);
            if self == Self::CappedLine {
                for end in [target.min, target.max] {
                    painter.circle_filled(end, 2.0, color);
                }
            }
        }
    }
}

/// Paints a noninteractive drag label with a host-provided icon.
pub fn preview(
    ui: &mut Ui,
    id: Id,
    pointer: Pos2,
    radius: u8,
    label: &str,
    icon: impl FnOnce(&Ui, Rect, Color32),
) {
    let bounds = ui.ctx().content_rect().shrink(4.0);
    let painter = ui
        .ctx()
        .layer_painter(LayerId::new(Order::Tooltip, id))
        .with_clip_rect(bounds);
    let theme = super::Theme::of(ui);
    let font = egui::TextStyle::Body.resolve(ui.style());
    let galley = painter.layout(
        label.to_owned(),
        font,
        theme.text,
        (bounds.width() - 40.0).max(1.0),
    );
    let size = galley.size() + vec2(40.0, 12.0);
    let y = if pointer.y + 12.0 + size.y > bounds.bottom() {
        -size.y - 12.0
    } else {
        12.0
    };
    let anchor = (pointer + vec2(14.0, y))
        .min((bounds.max - size).max(bounds.min))
        .max(bounds.min);
    let rect = Rect::from_min_size(anchor, size);
    painter.rect_filled(
        rect.translate(vec2(0.0, 2.0)),
        radius,
        Color32::from_black_alpha(65),
    );
    painter.rect(
        rect,
        radius,
        theme.dialog,
        Stroke::new(1.0, theme.border),
        StrokeKind::Inside,
    );
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .id_salt(id)
            .layer_id(painter.layer_id())
            .max_rect(rect),
    );
    child.set_clip_rect(bounds);
    icon(
        &child,
        Rect::from_center_size(rect.left_center() + vec2(15.0, 0.0), Vec2::splat(16.0)),
        theme.text,
    );
    painter.galley(anchor + vec2(28.0, 6.0), galley, theme.text);
}
