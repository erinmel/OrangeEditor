//! Input and shape helpers for headless egui tests.

use egui::epaint::TextShape;
use egui::{Color32, Event, Modifiers, PointerButton, Pos2, Rect, Shape, epaint::ClippedShape};

/// Sends each half of a click on a separate frame.
pub fn click(pos: Pos2, button: PointerButton, mut frame: impl FnMut(Vec<Event>)) {
    frame(vec![Event::PointerMoved(pos)]);
    for pressed in [true, false] {
        frame(vec![Event::PointerButton {
            pos,
            button,
            pressed,
            modifiers: Modifiers::NONE,
        }]);
    }
}

/// A primary-button event for tests that send intermediate drag frames.
pub fn primary_button(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

/// One primary-button drag, with each pointer change delivered in its own frame.
pub fn drag_frames(start: Pos2, end: Pos2) -> [Vec<Event>; 4] {
    [
        vec![Event::PointerMoved(start)],
        vec![primary_button(start, true)],
        vec![Event::PointerMoved(end)],
        vec![primary_button(end, false)],
    ]
}

/// A drag that crosses the threshold before moving to its destination.
pub fn staged_drag_frames(start: Pos2, via: Pos2, end: Pos2) -> [Vec<Event>; 5] {
    let [hover, press, destination, release] = drag_frames(start, end);
    [
        hover,
        press,
        vec![Event::PointerMoved(via)],
        destination,
        release,
    ]
}

pub fn painted_text(shapes: &[ClippedShape]) -> impl DoubleEndedIterator<Item = &TextShape> {
    shapes.iter().filter_map(|shape| match &shape.shape {
        Shape::Text(text) => Some(text),
        _ => None,
    })
}

/// Returns label centers using the full text layout bounds.
pub fn label_centers<'a>(
    shapes: &'a [ClippedShape],
    label: &'a str,
) -> impl DoubleEndedIterator<Item = Pos2> + 'a {
    painted_text(shapes)
        .filter(move |text| text.galley.text() == label)
        .map(|text| text.pos + text.galley.size() * 0.5)
}

/// Finds the visual center of a rendered label.
pub fn text_center(shapes: &[ClippedShape], label: &str) -> Option<Pos2> {
    shapes.iter().find_map(|item| match &item.shape {
        Shape::Text(text) if text.galley.text() == label => {
            Some(text.pos + text.galley.mesh_bounds.center().to_vec2())
        }
        _ => None,
    })
}

/// Finds the fill of a rectangle emitted at the given bounds.
pub fn rect_fill(shapes: &[ClippedShape], rect: Rect) -> Option<Color32> {
    shapes.iter().find_map(|item| match &item.shape {
        Shape::Rect(shape) if shape.rect == rect => Some(shape.fill),
        _ => None,
    })
}
