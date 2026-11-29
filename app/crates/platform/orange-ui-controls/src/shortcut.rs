//! Keyboard shortcuts: recording a chord while a dedicated control owns input, and
//! the one text form hosts store and show (`Ctrl+Shift+K`, `Cmd+K` on macOS).
use egui::{Button, Event, Key, KeyboardShortcut, Modifiers, Response, Ui};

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

/// Folds the platform's command key into `command`: Ctrl on Windows and Linux, Cmd on
/// macOS. Stored and compared shortcuts use this form.
pub fn normalize_modifiers(mut modifiers: Modifiers) -> Modifiers {
    if cfg!(target_os = "macos") {
        modifiers.command |= modifiers.mac_cmd;
        modifiers.mac_cmd = false;
    } else {
        modifiers.command |= modifiers.ctrl;
        modifiers.ctrl = false;
    }
    modifiers
}

/// A shortcut with its modifiers normalized.
pub fn normalize(modifiers: Modifiers, key: Key) -> KeyboardShortcut {
    KeyboardShortcut::new(normalize_modifiers(modifiers), key)
}

/// Reads `Ctrl+Shift+K`, `Cmd+K`, `Alt+Plus` or a bare key. Modifier and key names are
/// case-insensitive and accept the Spanish keyboard names (Mayús, Intro, Supr).
pub fn parse(text: &str) -> Option<KeyboardShortcut> {
    let text = text.trim();
    let (prefix, key) = if text == "+" {
        ("", "Plus")
    } else if let Some(prefix) = text.strip_suffix("++") {
        (prefix, "Plus")
    } else {
        text.rsplit_once('+').unwrap_or(("", text))
    };
    let mut modifiers = Modifiers::NONE;
    for name in prefix.split('+').filter(|_| !prefix.is_empty()) {
        match name.trim().to_ascii_lowercase().as_str() {
            "ctrl" | "control" => modifiers.ctrl = true,
            "cmd" | "command" => modifiers.command = true,
            "alt" | "option" => modifiers.alt = true,
            "shift" | "mayús" | "mayus" => modifiers.shift = true,
            _ => return None,
        }
    }
    let key = key.trim();
    let key = Key::from_name(key).or_else(|| match key.to_ascii_lowercase().as_str() {
        "esc" => Some(Key::Escape),
        "return" | "intro" => Some(Key::Enter),
        "del" | "supr" => Some(Key::Delete),
        _ => Key::ALL
            .iter()
            .copied()
            .find(|candidate| candidate.name().eq_ignore_ascii_case(key)),
    })?;
    Some(normalize(modifiers, key))
}

/// The modifiers as a prefix such as `Ctrl+Shift+`, in the order [`parse`] reads.
pub fn modifier_prefix(modifiers: Modifiers) -> String {
    format!(
        "{}{}{}{}",
        if modifiers.command || modifiers.mac_cmd {
            if cfg!(target_os = "macos") {
                "Cmd+"
            } else {
                "Ctrl+"
            }
        } else {
            ""
        },
        if modifiers.ctrl && cfg!(target_os = "macos") {
            "Ctrl+"
        } else {
            ""
        },
        if modifiers.alt { "Alt+" } else { "" },
        if modifiers.shift { "Shift+" } else { "" },
    )
}

/// The text form of a shortcut, which [`parse`] reads back.
pub fn format(binding: KeyboardShortcut) -> String {
    modifier_prefix(binding.modifiers) + binding.logical_key.name()
}

/// A button that records a shortcut: click, press the chord, then Enter to keep it or
/// Escape to cancel.
#[derive(Debug, Default)]
pub struct Recorder {
    recording: bool,
    draft: Option<KeyboardShortcut>,
}

impl Recorder {
    pub fn recording(&self) -> bool {
        self.recording
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        value: &mut Option<KeyboardShortcut>,
        idle: &str,
        listening: &str,
    ) -> Response {
        let before = *value;
        if self.recording {
            match capture(ui) {
                Capture::Waiting => {}
                Capture::Chord(chord) => {
                    self.draft = Some(normalize(chord.modifiers, chord.logical_key))
                }
                Capture::Accept => {
                    *value = self.draft;
                    self.recording = false;
                }
                Capture::Cancel => self.recording = false,
            }
        }
        let active = if self.recording { self.draft } else { *value };
        let text = active.map_or_else(
            || (if self.recording { listening } else { idle }).to_owned(),
            format,
        );
        let mut response = crate::button(
            ui,
            crate::Surface::Panel,
            crate::Action::Toggle(self.recording),
            true,
            Button::new(text),
        )
        .accessible_name(if self.recording { listening } else { idle });
        if response.clicked() {
            self.recording = !self.recording;
            self.draft = *value;
        }
        if *value != before {
            response.mark_changed();
        }
        response
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_round_trips_and_rejects_unknown_modifiers() {
        for typed in ["Ctrl+Shift+K", "Alt+Plus", "F5", "ctrl+mayús+intro"] {
            let binding = parse(typed).expect(typed);
            assert_eq!(parse(&format(binding)), Some(binding));
        }
        assert_eq!(parse("Ctrl+Alt"), None);
        assert_eq!(parse("Hyper+S"), None);
        assert_eq!(parse("control+k"), Some(normalize(Modifiers::CTRL, Key::K)));
    }
}
