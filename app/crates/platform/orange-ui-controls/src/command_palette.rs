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
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaletteEvent<T> {
    Activate(T),
    Dismiss,
}

impl CommandPalette {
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
        if popup.should_close() {
            Some(PaletteEvent::Dismiss)
        } else {
            popup.inner.map(PaletteEvent::Activate)
        }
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
