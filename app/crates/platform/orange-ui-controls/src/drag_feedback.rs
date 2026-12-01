//! Shared feedback for reordering controls.
use egui::{Color32, Id, LayerId, Order, Pos2, Rect, Stroke, StrokeKind, Ui, Vec2, vec2};

/// Resolves the first visible destination under the pointer. Order overlapping
/// targets with the most specific first, such as a rail before its panel.
pub fn target_at<T>(
    ui: &Ui,
    pointer: Pos2,
    targets: impl IntoIterator<Item = (T, Rect)>,
) -> Option<(T, Rect)> {
    targets.into_iter().find(|(_, rect)| {
        rect.intersect(ui.clip_rect()).contains(pointer) && ui.rect_contains_pointer(*rect)
    })
}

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
        let theme = crate::ControlColors::of(ui);
        let color = crate::theme::ensure_contrast(
            theme.primary,
            crate::theme::surrounding_fill(ui),
            crate::theme::UI_CONTRAST,
        );
        let stroke = Stroke::new(2.0, color);
        if self == Self::Outline {
            painter.rect_stroke(target, 4, stroke, StrokeKind::Inside);
        } else {
            painter.line_segment([target.min, target.max], stroke);
            if self == Self::CappedLine {
                for end in [target.min, target.max] {
                    painter.circle_filled(end, 2.5, color);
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
    let theme = super::ControlColors::of(ui);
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

/// A typed drag source and destination scope. Use a stable ID per collection of
/// compatible targets, including when one collection spans several UI regions.
#[derive(Debug)]
pub struct Reorder {
    id: Id,
}

struct Payload<T> {
    scope: Id,
    item: std::sync::Arc<T>,
}

impl Reorder {
    pub const fn new(id: Id) -> Self {
        Self { id }
    }

    pub fn source<T: Send + Sync + 'static>(&self, response: &egui::Response, item: T) {
        if response.drag_started_by(egui::PointerButton::Primary) {
            egui::DragAndDrop::set_payload(
                &response.ctx,
                Payload {
                    scope: self.id,
                    item: std::sync::Arc::new(item),
                },
            );
        }
    }

    /// Returns the current payload and pointer for computing and painting a destination.
    pub fn hover<T: Send + Sync + 'static>(&self, ui: &Ui) -> Option<(std::sync::Arc<T>, Pos2)> {
        let payload = egui::DragAndDrop::payload::<Payload<T>>(ui.ctx())?;
        if payload.scope != self.id || !ui.is_enabled() || ui.is_sizing_pass() {
            return None;
        }
        let pointer = ui.input(|input| input.pointer.interact_pos())?;
        Some((std::sync::Arc::clone(&payload.item), pointer))
    }

    /// Call only after resolving an eligible destination. The first accepted
    /// release consumes the payload and any subsequent receiver sees no release.
    pub fn release<T: Send + Sync + 'static>(
        &self,
        ui: &Ui,
        target: Rect,
    ) -> Option<std::sync::Arc<T>> {
        let (_, pointer) = self.hover::<T>(ui)?;
        target_at(ui, pointer, [((), target)])?;
        if !ui.input(|input| input.pointer.primary_released()) {
            return None;
        }
        let payload = egui::DragAndDrop::take_payload::<Payload<T>>(ui.ctx())?;
        Some(std::sync::Arc::clone(&payload.item))
    }
}

/// Selects the first slot ahead of the pointer along the bar, using its midpoint.
/// A missing item represents insertion after the final slot.
pub fn insertion<T>(
    slots: impl IntoIterator<Item = (T, Rect)>,
    axis: egui::Direction,
    pointer: Pos2,
) -> Option<(T, Rect)> {
    slots
        .into_iter()
        .filter(|(_, rect)| coordinate(axis, rect.center()) > coordinate(axis, pointer))
        .min_by(|(_, a), (_, b)| {
            coordinate(axis, a.center()).total_cmp(&coordinate(axis, b.center()))
        })
}

fn coordinate(axis: egui::Direction, point: Pos2) -> f32 {
    match axis {
        egui::Direction::LeftToRight => point.x,
        egui::Direction::RightToLeft => -point.x,
        egui::Direction::TopDown => point.y,
        egui::Direction::BottomUp => -point.y,
    }
}

/// Scrolls the containing scroll area while an active drag enters either edge.
pub fn edge_scroll(ui: &Ui, viewport: Rect, pointer: Pos2, vertical: bool) {
    let viewport = viewport.intersect(ui.clip_rect());
    if !viewport.contains(pointer)
        || !ui.rect_contains_pointer(viewport)
        || !ui.input(|input| input.pointer.primary_down())
    {
        return;
    }
    let (start, end, position) = if vertical {
        (viewport.top(), viewport.bottom(), pointer.y)
    } else {
        (viewport.left(), viewport.right(), pointer.x)
    };
    let edge = ((end - start) * 0.5).clamp(0.0, 28.0);
    let delta = ((start + edge - position).clamp(0.0, edge)
        - (position - end + edge).clamp(0.0, edge))
        * 0.48;
    if delta != 0.0 {
        let vector = if vertical { Vec2::Y } else { Vec2::X };
        ui.scroll_with_delta_animation(vector * delta, egui::style::ScrollAnimation::none());
        ui.request_repaint();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yellow_insertion_marker_is_contrasted_against_the_visible_frame() {
        let ctx = egui::Context::default();
        let background = Color32::WHITE;
        let output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let mut colors = crate::ControlColors::of(ui);
            colors.primary = Color32::YELLOW;
            crate::ControlColors::set(&ctx, Some(colors));
            egui::Frame::new().fill(background).show(ui, |ui| {
                let rect = Rect::from_min_max(egui::pos2(15.0, 15.0), egui::pos2(120.0, 15.0));
                Marker::Line.paint(ui, Id::unique("contrast-marker"), ui.clip_rect(), rect);
            });
        });
        let ink = output
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::LineSegment { stroke, .. } if stroke.width == 2.0 => {
                    Some(stroke.color)
                }
                _ => None,
            })
            .unwrap();
        assert!(crate::theme::contrast(ink, background) >= crate::theme::UI_CONTRAST);
        output.drop_without_applying_deltas();
    }

    #[test]
    fn insertion_uses_visual_order_and_respects_direction() {
        let first = Rect::from_min_size(egui::pos2(10.0, 0.0), vec2(20.0, 20.0));
        let second = first.translate(vec2(30.0, 0.0));
        let slots = [("second", second), ("first", first)];
        assert_eq!(
            insertion(slots, egui::Direction::LeftToRight, egui::pos2(19.0, 0.0)),
            Some(("first", first))
        );
        assert_eq!(
            insertion(slots, egui::Direction::RightToLeft, egui::pos2(45.0, 0.0)),
            Some(("first", first))
        );
        assert_eq!(
            insertion(slots, egui::Direction::LeftToRight, egui::pos2(50.0, 0.0)),
            None
        );
    }

    #[test]
    fn only_matching_scope_and_type_can_consume_one_release() {
        let ctx = egui::Context::default();
        let scope = Reorder::new(Id::unique("scope"));
        let foreign = Reorder::new(Id::unique("foreign"));
        let pointer = egui::pos2(30.0, 30.0);
        let button = |pressed| egui::Event::PointerButton {
            pos: pointer,
            button: egui::PointerButton::Primary,
            modifiers: egui::Modifiers::NONE,
            pressed,
        };
        ctx.run_ui(
            egui::RawInput {
                events: vec![egui::Event::PointerMoved(pointer), button(true)],
                ..Default::default()
            },
            |_| {},
        )
        .drop_without_applying_deltas();
        egui::DragAndDrop::set_payload(
            &ctx,
            Payload {
                scope: scope.id,
                item: std::sync::Arc::new(3_u32),
            },
        );
        ctx.run_ui(
            egui::RawInput {
                events: vec![button(false)],
                ..Default::default()
            },
            |ui| {
                assert!(foreign.release::<u32>(ui, ui.clip_rect()).is_none());
                assert!(scope.release::<i32>(ui, ui.clip_rect()).is_none());
                assert!(scope.release::<u32>(ui, Rect::NOTHING).is_none());
                assert_eq!(
                    scope.release::<u32>(ui, ui.clip_rect()).as_deref(),
                    Some(&3)
                );
                assert!(scope.release::<u32>(ui, ui.clip_rect()).is_none());
            },
        )
        .drop_without_applying_deltas();
    }
}
