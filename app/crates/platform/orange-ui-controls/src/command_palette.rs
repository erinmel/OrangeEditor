//! Searchable command selection. Execution and command availability belong to the host.
use egui::{Id, Ui};

use crate::{Action, Surface, UiTokens, catalogue::CatalogueState, navigation::search_rank};

#[derive(Clone, Copy, Debug)]
pub struct Command<'a, T> {
    pub id: T,
    pub label: &'a str,
    pub shortcut: &'a str,
    pub enabled: bool,
}

#[derive(Debug, Default)]
pub struct CommandPalette {
    search: CatalogueState,
    focused: bool,
    return_focus: Option<Id>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaletteEvent<T> {
    Activate(T),
    Dismiss,
}

impl CommandPalette {
    /// Opens with a fresh query and remembers the control to focus on close.
    pub fn new(return_focus: Option<Id>) -> Self {
        Self {
            return_focus,
            ..Self::default()
        }
    }

    /// Draws a modal palette. Create fresh state for each opening.
    pub fn show<T: Copy>(
        &mut self,
        ui: &Ui,
        id: Id,
        labels: [&str; 3],
        commands: &[Command<'_, T>],
    ) -> Option<PaletteEvent<T>> {
        let tokens = UiTokens::resolve(ui.ctx());
        let popup = crate::modal(ui.ctx(), id).show(ui.ctx(), |ui| {
            tokens.scope(ui, Some(crate::Density::Comfy), |ui, _| {
                self.contents(ui, id, labels, commands)
            })
        });
        let event = if popup.should_close() {
            Some(PaletteEvent::Dismiss)
        } else {
            popup.inner.map(PaletteEvent::Activate)
        };
        if event.is_some()
            && let Some(return_focus) = self.return_focus.take()
        {
            ui.memory_mut(|memory| memory.request_focus(return_focus));
        }
        event
    }

    fn contents<T: Copy>(
        &mut self,
        ui: &mut Ui,
        id: Id,
        [title, hint, empty]: [&str; 3],
        commands: &[Command<'_, T>],
    ) -> Option<T> {
        ui.set_width((ui.ctx().content_rect().width() - 48.0).clamp(100.0, 440.0));
        ui.heading(title);
        let field_id = id.with("query");
        if !self.focused && !ui.is_sizing_pass() {
            self.focused = true;
            ui.memory_mut(|memory| memory.request_focus(field_id));
        }
        let input = self.search.navigation_input(ui, field_id, true);
        let field = crate::fields::TextField {
            placeholder: hint,
            char_limit: Some(crate::MAX_SEARCH_CHARS),
            ..Default::default()
        }
        .show(ui, field_id, self.search.query_mut())
        .accessible_name(hint);
        let mut results: Vec<_> = commands
            .iter()
            .filter(|entry| entry.enabled)
            .filter_map(|entry| {
                let label = search_rank(self.search.query(), entry.label);
                let shortcut = search_rank(self.search.query(), entry.shortcut);
                label
                    .or(shortcut.map(|rank| rank.saturating_add(8)))
                    .map(|rank| (rank, entry))
            })
            .collect();
        results.sort_by_key(|&(rank, _)| rank);
        let navigation = self
            .search
            .update_navigation(input, &field, results.len(), true);
        if results.is_empty() {
            ui.weak(empty);
        }
        egui::ScrollArea::vertical()
            .max_height(280.0)
            .show(ui, |ui| {
                let mut chosen = None;
                for (index, (_, entry)) in results.into_iter().enumerate() {
                    let row = crate::button(
                        ui,
                        Surface::Dialog,
                        Action::Toggle(navigation.is_current(index)),
                        true,
                        egui::Button::new((entry.label, egui::Atom::grow(), entry.shortcut))
                            .truncate()
                            .min_size(egui::vec2(ui.available_width(), 0.0)),
                    );
                    if navigation.reveal(index) {
                        row.scroll_to_me(None);
                    }
                    if row.clicked() || navigation.activate(index) {
                        chosen = Some(entry.id);
                    }
                }
                chosen
            })
            .inner
    }
}

#[cfg(test)]
#[test]
fn dismissing_the_palette_returns_focus_to_the_launcher() {
    let ctx = egui::Context::default();
    let modal = Id::unique("test-command-palette");
    let mut palette = CommandPalette::default();
    let mut launcher = Id::NULL;
    for events in [
        vec![],
        vec![],
        vec![egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }],
    ] {
        let dismiss = !events.is_empty();
        ctx.run_ui(
            egui::RawInput {
                events,
                ..Default::default()
            },
            |ui| {
                let response = ui.button("Launch");
                if launcher == Id::NULL {
                    launcher = response.id;
                    palette = CommandPalette::new(Some(launcher));
                }
                let event = palette.show::<()>(ui, modal, ["Commands", "Search", "Empty"], &[]);
                if dismiss {
                    assert_eq!(event, Some(PaletteEvent::Dismiss));
                } else {
                    assert_eq!(event, None);
                }
            },
        )
        .drop_without_applying_deltas();
    }
    assert!(ctx.memory(|memory| memory.has_focus(launcher)));
}
