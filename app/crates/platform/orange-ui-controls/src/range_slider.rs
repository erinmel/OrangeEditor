//! Two independently focusable bounds on a shared track.
use std::ops::RangeInclusive;

use egui::{Id, Key, Rect, Response, Sense, Stroke, Ui, WidgetInfo, pos2, vec2};

use crate::UiTokens;

/// Draws two linked bounds. Input values are clamped and ordered. A key step is
/// an increment for arrow keys; pointer motion stays continuous.
pub fn range_slider(
    ui: &mut Ui,
    id: Id,
    values: &mut [f32; 2],
    limits: RangeInclusive<f32>,
    key_step: f32,
    labels: [&str; 2],
) -> Response {
    let start = *limits.start();
    let end = *limits.end();
    let span = end - start;
    let tokens = UiTokens::resolve(ui.ctx());
    let (rect, mut response) = ui.allocate_exact_size(
        vec2(ui.available_width(), tokens.density.row_height()),
        Sense::hover(),
    );
    if !span.is_finite() || span <= 0.0 || rect.width() <= 16.0 {
        return response;
    }

    let old = *values;
    let bound = |value: f32, fallback: f32| {
        if value.is_finite() {
            value.clamp(start, end)
        } else {
            fallback
        }
    };
    *values = [bound(values[0], start), bound(values[1], end)];
    if values[0] > values[1] {
        values.swap(0, 1);
    }
    let step = if key_step.is_finite() && key_step > 0.0 {
        key_step
    } else {
        span * 0.01
    };
    let travel = rect.left() + 8.0..=rect.right() - 8.0;
    let position = |value| egui::lerp(travel.clone(), (value - start) / span);
    let midpoint = position(values[0]).midpoint(position(values[1]));
    let halves = [
        Rect::from_min_max(rect.min, pos2(midpoint, rect.bottom())),
        Rect::from_min_max(pos2(midpoint, rect.top()), rect.max),
    ];
    let handles = std::array::from_fn::<_, 2, _>(|index| {
        ui.interact(halves[index], id.with(index), Sense::click_and_drag())
            .on_hover_and_drag_cursor(egui::CursorIcon::ResizeHorizontal)
    });
    for (index, handle) in handles.iter().enumerate() {
        response |= handle.clone();
        if !handle.enabled() {
            continue;
        }
        let min = if index == 0 { start } else { values[0] };
        let max = if index == 0 { values[1] } else { end };
        let mut next = values[index];
        if let Some(pointer) = handle.interact_pointer_pos() {
            let fraction = egui::remap_clamp(pointer.x, travel.clone(), 0.0..=1.0);
            next = egui::lerp(start..=end, fraction);
        }
        if handle.has_focus() {
            let [left, right, down, up, first, last] = crate::consume_plain_keys(
                ui,
                [
                    Key::ArrowLeft,
                    Key::ArrowRight,
                    Key::ArrowDown,
                    Key::ArrowUp,
                    Key::Home,
                    Key::End,
                ],
            );
            if left || right || down || up {
                ui.memory_mut(|memory| memory.move_focus(egui::FocusDirection::None));
            }
            next = if first {
                min
            } else if last {
                max
            } else {
                next + step * (f32::from(right || up) - f32::from(left || down))
            };
        }
        values[index] = next.clamp(min, max);
    }
    let theme = tokens.theme;
    let painter = ui.painter_at(rect);
    let y = rect.center().y;
    painter.hline(travel.clone(), y, Stroke::new(4.0, theme.bg_input()));
    painter.hline(
        position(values[0])..=position(values[1]),
        y,
        Stroke::new(4.0, theme.primary),
    );
    for (index, handle) in handles.iter().enumerate() {
        handle.widget_info(|| {
            WidgetInfo::labeled(egui::Role::Slider, handle.enabled(), labels[index])
        });
        ui.ctx().accesskit_node_builder(handle.id, |node| {
            node.set_numeric_value(f64::from(values[index]));
            node.set_min_numeric_value(f64::from(if index == 0 { start } else { values[0] }));
            node.set_max_numeric_value(f64::from(if index == 0 { values[1] } else { end }));
            node.set_numeric_value_step(f64::from(step));
        });
        let center = pos2(position(values[index]), y);
        let (hover, press) = crate::pointer_state(handle);
        let (fill, feedback) = crate::thumb_face(theme, theme.text, (hover, press));
        painter.circle(center, 6.0 + hover * 0.85 + press * 0.45, fill, feedback);
        if crate::visible_focus(ui, handle) {
            painter.circle_stroke(center, 8.0, theme.focus_ring);
        }
    }
    if *values != old {
        response.mark_changed();
    }
    response
}
