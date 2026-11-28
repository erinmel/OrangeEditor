//! Keyboard shortcut recording while a dedicated editor owns input.
use egui::{Event, Key, KeyboardShortcut, Ui};

/// Result of one recording frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Capture {
    Waiting,
    Accept,
    Cancel,
    Chord(KeyboardShortcut),
}

/// Captures one non-repeating chord and consumes recording input before it reaches
/// other widgets. Bare Enter accepts the draft and bare Escape cancels recording.
pub fn capture(ui: &Ui) -> Capture {
    ui.input_mut(|input| {
        if !input.focused {
            return Capture::Waiting;
        }
        let captured = input.events.iter().find_map(|event| match *event {
            Event::Key {
                key,
                modifiers,
                pressed: true,
                repeat: false,
                ..
            } if !is_modifier_key(key) => Some(match key {
                Key::Enter if modifiers.is_none() => Capture::Accept,
                Key::Escape if modifiers.is_none() => Capture::Cancel,
                _ => Capture::Chord(KeyboardShortcut::new(modifiers, key)),
            }),
            _ => None,
        });
        input.events.retain(|event| {
            !matches!(
                event,
                Event::Key { pressed: true, .. }
                    | Event::Text(_)
                    | Event::Copy
                    | Event::Cut
                    | Event::Paste(_)
                    | Event::PasteImage(_)
            )
        });
        captured.unwrap_or(Capture::Waiting)
    })
}

fn is_modifier_key(key: Key) -> bool {
    matches!(
        key.name().to_ascii_lowercase().as_str(),
        "alt"
            | "altleft"
            | "altright"
            | "control"
            | "controlleft"
            | "controlright"
            | "shift"
            | "shiftleft"
            | "shiftright"
            | "meta"
            | "metaleft"
            | "metaright"
            | "super"
            | "superleft"
            | "superright"
    )
}
