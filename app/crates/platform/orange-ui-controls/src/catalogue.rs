//! Keyboard navigation and presentation for searchable catalogues.
use crate::{Surface, TreeStyle};
use egui::{Id, Key, Modifiers, Response, Sense, Ui};

/// Holds the query and current result independently of a catalogue's data and ranking.
#[derive(Debug, Default)]
pub struct CatalogueState {
    query: String,
    current: usize,
    composing: bool,
}

/// Navigation keys taken from the focused search field before it handles input.
#[derive(Debug, Default)]
pub struct SearchInput {
    up: usize,
    down: usize,
    enter: bool,
}

/// The current result and its requested action for this frame.
#[derive(Debug, Default)]
pub struct SearchNavigation {
    current: Option<usize>,
    activate: bool,
    reveal: bool,
}

impl CatalogueState {
    pub fn query(&self) -> &str {
        &self.query
    }

    pub fn query_mut(&mut self) -> &mut String {
        &mut self.query
    }

    pub fn is_searching(&self) -> bool {
        !self.query.trim().is_empty()
    }

    pub fn reset_current(&mut self) {
        self.current = 0;
    }

    /// Returns to browsing when an optional search field is dismissed.
    pub fn clear_search(&mut self) {
        self.query.clear();
        self.reset_current();
        self.composing = false;
    }

    /// Call before drawing the search field so its caret and focus survive navigation.
    pub fn search_input(&mut self, ui: &mut Ui, search_id: Id) -> SearchInput {
        if !ui.memory(|memory| memory.has_focus(search_id)) {
            self.composing = false;
            return SearchInput::default();
        }
        let keys = ui.input_mut(|input| {
            let mut ime_event = false;
            for event in &input.events {
                if let egui::Event::Ime(event) = event {
                    self.composing = matches!(
                        event,
                        egui::ImeEvent::Preedit { text, .. } if !text.is_empty()
                    );
                    ime_event = true;
                }
            }
            if self.composing || ime_event || !self.is_searching() {
                return SearchInput::default();
            }
            let mut keys = SearchInput::default();
            input.events.retain(|event| {
                let egui::Event::Key {
                    key,
                    pressed: true,
                    repeat,
                    modifiers: Modifiers::NONE,
                    ..
                } = event
                else {
                    return true;
                };
                match key {
                    Key::ArrowUp => keys.up += 1,
                    Key::ArrowDown => keys.down += 1,
                    Key::Enter => keys.enter |= !repeat,
                    _ => return true,
                }
                false
            });
            keys
        });
        if keys.up > 0 || keys.down > 0 {
            ui.memory_mut(|memory| memory.move_focus(egui::FocusDirection::None));
        }
        keys
    }

    /// Resolve navigation in the same order in which filtered results are drawn.
    pub fn update(
        &mut self,
        input: SearchInput,
        field: &Response,
        result_count: usize,
    ) -> SearchNavigation {
        if field.changed() || result_count == 0 {
            self.reset_current();
        }
        let previous = self.current;
        let last = result_count.saturating_sub(1);
        self.current = previous
            .min(last)
            .saturating_add(input.down)
            .min(last)
            .saturating_sub(input.up);
        SearchNavigation {
            current: (self.is_searching() && field.has_focus() && result_count != 0)
                .then_some(self.current),
            activate: input.enter,
            reveal: field.changed() || input.up != 0 || input.down != 0 || self.current != previous,
        }
    }
}

impl SearchNavigation {
    pub fn is_current(&self, index: usize) -> bool {
        self.current == Some(index)
    }

    pub fn activate(&self, index: usize) -> bool {
        self.activate && self.is_current(index)
    }

    pub fn reveal(&self, index: usize) -> bool {
        self.reveal && self.is_current(index)
    }
}

/// Draw a branch. Filtered trees open their matching branches independently of browse state.
#[allow(clippy::too_many_arguments)]
pub fn branch<R>(
    ui: &mut Ui,
    surface: Surface,
    salt: impl std::hash::Hash + std::fmt::Debug,
    label: impl Into<egui::WidgetText>,
    default_open: bool,
    searching: bool,
    style: TreeStyle,
    contents: impl FnOnce(&mut Ui) -> R,
) -> egui::CollapsingResponse<R> {
    crate::tree_section_styled(
        ui,
        surface,
        egui::CollapsingHeader::new(label)
            .id_salt((salt, searching))
            .default_open(default_open || searching)
            .open(searching.then_some(true)),
        style,
        contents,
    )
}

/// Allocate a result with shared selection chrome and a plain-text accessible name.
/// The caller draws the result's text, icons, or preview inside the returned rectangle.
pub fn result_row(
    ui: &mut Ui,
    surface: Surface,
    height: f32,
    name: &str,
    current: bool,
    sense: Sense,
) -> Response {
    let (_, row) = ui.allocate_exact_size(egui::vec2(ui.available_width(), height), sense);
    row.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::accesskit::Role::Button,
            ui.is_enabled(),
            current,
            name,
        )
    });
    crate::list_row(ui, surface, &row, current);
    row
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dismissing_search_clears_session_state() {
        let mut state = CatalogueState {
            query: "gain".into(),
            current: 2,
            composing: true,
        };
        state.clear_search();
        assert!(!state.is_searching());
        assert_eq!(state.current, 0);
        assert!(!state.composing);
    }

    #[test]
    fn search_opens_matching_branches_without_changing_browse_disclosure() {
        let context = egui::Context::default();
        for searching in [false, true, false] {
            context
                .run_ui(egui::RawInput::default(), |ui| {
                    let response = branch(
                        ui,
                        Surface::Panel,
                        "tools",
                        "Tools",
                        false,
                        searching,
                        TreeStyle::default(),
                        |ui| ui.label("Measure"),
                    );
                    assert_eq!(response.body_returned.is_some(), searching);
                })
                .drop_without_applying_deltas();
        }
    }

    #[test]
    fn moving_and_activating_results_keeps_search_focus_and_respects_bounds() {
        let context = egui::Context::default();
        let mut state = CatalogueState::default();
        *state.query_mut() = "tools".into();
        for (key, count, expected, activated) in [
            (None, 3, Some(0), false),
            (Some(Key::ArrowDown), 3, Some(1), false),
            (Some(Key::Enter), 3, Some(1), true),
            (Some(Key::ArrowDown), 2, Some(1), false),
            (Some(Key::Enter), 0, None, false),
        ] {
            let events = key
                .into_iter()
                .map(|key| egui::Event::Key {
                    key,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: Modifiers::NONE,
                })
                .collect();
            context
                .run_ui(
                    egui::RawInput {
                        events,
                        ..Default::default()
                    },
                    |ui| {
                        let id = ui.make_persistent_id("search");
                        if key.is_none() {
                            ui.memory_mut(|memory| memory.request_focus(id));
                        }
                        let input = state.search_input(ui, id);
                        let field = ui.add(egui::TextEdit::singleline(state.query_mut()).id(id));
                        let navigation = state.update(input, &field, count);
                        assert_eq!(navigation.current, expected);
                        assert_eq!(
                            (0..count).any(|index| navigation.activate(index)),
                            activated
                        );
                        assert!(field.has_focus());
                    },
                )
                .drop_without_applying_deltas();
        }
    }
}
