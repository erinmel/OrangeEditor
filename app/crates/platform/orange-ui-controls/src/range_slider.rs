//! Two independently focusable bounds on a shared track.
use std::ops::RangeInclusive;

use egui::{Id, Key, PointerButton, Rect, Response, Sense, Stroke, Ui, WidgetInfo, pos2, vec2};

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
    if !span.is_finite() || span <= 0.0 || rect.width() <= 0.0 {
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
    let inset = (rect.width() * 0.25).min(8.0);
    let scale = inset / 8.0;
    let travel = rect.left() + inset..=rect.right() - inset;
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
    let drag_id = id.with("drag-handle");
    let pointer = handles.iter().enumerate().find_map(|(index, handle)| {
        let dragging = handle.dragged_by(PointerButton::Primary);
        if !dragging && !handle.clicked_by(PointerButton::Primary) {
            return None;
        }
        let pointer = handle.interact_pointer_pos()?;
        let fraction = egui::remap_clamp(pointer.x, travel.clone(), 0.0..=1.0);
        let next = egui::lerp(start..=end, fraction);
        let target = |[low, high]: [f32; 2]| {
            if low != high || next == low {
                index
            } else {
                usize::from(next > low)
            }
        };
        let chosen = if dragging {
            ui.data_mut(|data| *data.get_temp_mut_or_insert_with(drag_id, || target(*values)))
        } else {
            target(*values)
        };
        Some((index, chosen, next, dragging))
    });
    if let Some((owner, index, next, _)) = pointer {
        values[index] = if index == 0 {
            next.clamp(start, values[1])
        } else {
            next.clamp(values[0], end)
        };
        if owner != index || handles[owner].drag_started() {
            handles[index].request_focus();
        }
    }
    if !pointer.is_some_and(|(_, _, _, dragging)| dragging) {
        ui.data_mut(|data| data.remove::<usize>(drag_id));
    }
    for (index, handle) in handles.iter().enumerate() {
        response |= handle.clone();
        if !handle.enabled() {
            continue;
        }
        let min = if index == 0 { start } else { values[0] };
        let max = if index == 0 { values[1] } else { end };
        let mut next = values[index];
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
    painter.hline(
        travel.clone(),
        y,
        Stroke::new(4.0 * scale, theme.bg_input()),
    );
    painter.hline(
        position(values[0])..=position(values[1]),
        y,
        Stroke::new(4.0 * scale, theme.primary),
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
        let (hover, press) = match pointer {
            Some((owner, target, _, true)) if target == index => {
                crate::pointer_state(&handles[owner])
            }
            Some((owner, _, _, true)) if owner == index => (0.0, 0.0),
            _ => crate::pointer_state(handle),
        };
        let (fill, feedback) = crate::thumb_face(theme, theme.text, (hover, press));
        painter.circle(
            center,
            (6.0 + hover * 0.85 + press * 0.45) * scale,
            fill,
            Stroke::new(feedback.width * scale, feedback.color),
        );
        if crate::visible_focus(ui, handle) {
            let focus = theme.focus_ring;
            painter.circle_stroke(
                center,
                (8.0 - focus.width * 0.5).max(0.0) * scale,
                Stroke::new(focus.width * scale, focus.color),
            );
        }
    }
    if *values != old {
        response.mark_changed();
    }
    response
}

#[cfg(test)]
#[test]
fn endpoint_thumbs_fit_inside_a_narrow_track() {
    let ctx = egui::Context::default();
    let mut bounds = Rect::NOTHING;
    let output = ctx.run_ui(egui::RawInput::default(), |ui| {
        ui.set_width(12.0);
        bounds = range_slider(
            ui,
            Id::unique("narrow-range"),
            &mut [0.0, 1.0],
            0.0..=1.0,
            0.1,
            ["Low", "High"],
        )
        .rect;
    });
    let mut count = 0;
    for shape in &output.shapes {
        if let egui::Shape::Circle(circle) = &shape.shape {
            assert_eq!(circle.center.y, bounds.center().y);
            let diameter = 2.0 * (circle.radius + circle.stroke.width * 0.5);
            assert!(bounds.contains_rect(Rect::from_center_size(
                circle.center,
                egui::Vec2::splat(diameter)
            )));
            count += 1;
        }
    }
    assert_eq!(count, 2);
    output.drop_without_applying_deltas();
}

#[cfg(test)]
#[test]
fn a_drag_from_coincident_bounds_moves_the_handle_in_the_drag_direction() {
    for direction in [-1.0, 1.0] {
        let ctx = egui::Context::default();
        let id = egui::Id::unique("coincident");
        let mut values = [50.0, 50.0];
        let mut frame = |events| {
            let mut rect = Rect::NOTHING;
            let mut drag_stopped = false;
            ctx.run_ui(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ui| {
                    ui.set_max_width(96.0);
                    let response =
                        range_slider(ui, id, &mut values, 0.0..=100.0, 1.0, ["Low", "High"]);
                    rect = response.rect;
                    drag_stopped = response.drag_stopped();
                },
            )
            .drop_without_applying_deltas();
            (rect, values, drag_stopped)
        };
        let (rect, _, _) = frame(vec![]);
        let center = rect.center();
        let moved = center + vec2(22.0 * direction, 0.0);
        let button = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        frame(vec![egui::Event::PointerMoved(center)]);
        let (_, before, _) = frame(vec![button(center, true)]);
        assert_eq!(before, [50.0, 50.0]);
        let (_, after, _) = frame(vec![egui::Event::PointerMoved(moved)]);
        if direction < 0.0 {
            assert!(after[0] < 50.0);
            assert_eq!(after[1], 50.0);
        } else {
            assert_eq!(after[0], 50.0);
            assert!(after[1] > 50.0);
        }
        let (_, released, stopped) = frame(vec![button(moved, false)]);
        assert!(stopped);
        assert_eq!(released, after);
    }
}
