//! Searchable command selection. Execution and command availability belong to the host.
use egui::{Id, Ui};

use crate::{Action, Surface, UiTokens, catalogue::CatalogueState, navigation::search_rank_folded};

#[derive(Clone, Copy, Debug)]
pub struct Command<'a, T> {
    pub id: T,
    pub label: &'a str,
    pub shortcut: &'a str,
    /// Localized explanation when the action is unavailable.
    pub disabled_reason: Option<&'a str>,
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

    /// Call from the host after drawing the workspace when the palette is closed.
    /// The modal's previous layer still blocks its launcher during dismissal.
    pub fn restore_focus(ui: &Ui, id: Id) {
        let target = ui
            .data_mut(|data| data.remove_temp::<Option<Id>>(id.with("return-focus")))
            .flatten();
        if let Some(target) = target {
            let focused = ui.memory(|memory| memory.focused());
            if focused.is_none_or(|focused| {
                ui.ctx()
                    .read_response(focused)
                    .is_none_or(|response| response.layer_id.id == id)
            }) {
                ui.memory_mut(|memory| memory.request_focus(target));
                ui.request_repaint();
            }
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
        if event.is_some() {
            if let Some(return_focus) = self.return_focus.take() {
                ui.data_mut(|data| data.insert_temp(id.with("return-focus"), Some(return_focus)));
            }
            ui.request_repaint();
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
        let query = self.search.query().to_lowercase();
        let mut results: Vec<_> = commands
            .iter()
            .filter_map(|entry| {
                search_rank_folded(&query, entry.label)
                    .or_else(|| {
                        search_rank_folded(&query, entry.shortcut)
                            .map(|rank| rank.saturating_add(8))
                    })
                    .map(|rank| (rank, entry))
            })
            .collect();
        results.sort_by_key(|&(rank, entry)| (rank, entry.disabled_reason.is_some()));
        let navigation = self
            .search
            .update_navigation(input, &field, results.len(), true);
        if results.is_empty() {
            ui.weak(empty);
        }
        let show_reason = |index| self.search.is_searching() || navigation.is_current(index);
        let variable_height = results
            .iter()
            .enumerate()
            .any(|(index, (_, entry))| entry.disabled_reason.is_some() && show_reason(index));
        let mut scroll = egui::ScrollArea::vertical()
            .id_salt("commands")
            .max_height(280.0);
        let font = egui::TextStyle::Button.resolve(ui.style());
        let text_height = ui.fonts_mut(|fonts| fonts.row_height(&font));
        let row_height = crate::single_line_height(ui)
            .max(text_height + 2.0 * ui.spacing().button_padding.y)
            .ceil();
        let render = |ui: &mut Ui, range: std::ops::Range<usize>| {
            let mut chosen = None;
            for index in range {
                let (_, entry) = results[index];
                let row = crate::button(
                    ui,
                    Surface::Dialog,
                    Action::Toggle(navigation.is_current(index)),
                    entry.disabled_reason.is_none(),
                    egui::Button::new((entry.label, egui::Atom::grow(), entry.shortcut))
                        .truncate()
                        .min_size(egui::vec2(ui.available_width(), row_height)),
                );
                if let Some(reason) = entry.disabled_reason {
                    if show_reason(index) {
                        ui.add(egui::Label::new(egui::RichText::new(reason).weak()).wrap());
                    }
                    ui.ctx()
                        .accesskit_node_builder(row.id, |node| node.set_description(reason));
                }
                if navigation.reveal(index) {
                    row.scroll_to_me(None);
                }
                if entry.disabled_reason.is_none() && (row.clicked() || navigation.activate(index))
                {
                    chosen = Some(entry.id);
                }
            }
            chosen
        };
        let viewport = id.with("visible-command-rows");
        if variable_height {
            ui.data_mut(|data| data.remove::<std::ops::Range<usize>>(viewport));
            return scroll.show(ui, |ui| render(ui, 0..results.len())).inner;
        }
        if let Some(index) = navigation.reveal_index()
            && !ui
                .data(|data| data.get_temp::<std::ops::Range<usize>>(viewport))
                .is_some_and(|range| range.contains(&index))
        {
            #[expect(clippy::cast_precision_loss, reason = "scroll offset is in UI points")]
            let offset = index as f32 * (row_height + ui.spacing().item_spacing.y);
            scroll = scroll.vertical_scroll_offset(offset);
        }
        scroll
            .show_rows(ui, row_height, results.len(), |ui, range| {
                ui.data_mut(|data| data.insert_temp(viewport, range.clone()));
                render(ui, range)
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
    ctx.run_ui(egui::RawInput::default(), |ui| {
        let _ = ui.button("Launch");
        CommandPalette::restore_focus(ui, modal);
    })
    .drop_without_applying_deltas();
    assert!(ctx.memory(|memory| memory.has_focus(launcher)));
}

#[cfg(test)]
#[test]
fn searching_finds_disabled_commands_without_activating_them() {
    let ctx = egui::Context::default();
    let id = Id::unique("test-disabled-command");
    let mut palette = CommandPalette::default();
    *palette.search.query_mut() = "check".into();
    let command = Command {
        id: 1,
        label: "Check Graph",
        shortcut: "F6",
        disabled_reason: Some("Open a graph first."),
    };
    for key in [None, None, Some(egui::Key::Enter)] {
        let events = key
            .into_iter()
            .map(|key| egui::Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            })
            .collect();
        let output = ctx.run_ui(
            egui::RawInput {
                events,
                ..Default::default()
            },
            |ui| {
                assert_eq!(
                    palette.show(ui, id, ["Commands", "Search", "Empty"], &[command]),
                    None
                );
            },
        );
        if key.is_some() {
            assert!(orange_testkit::ui::text_center(&output.shapes, "Check Graph").is_some());
            assert!(
                orange_testkit::ui::text_center(&output.shapes, "Open a graph first.").is_some()
            );
        }
        output.drop_without_applying_deltas();
    }
}

#[cfg(test)]
#[test]
fn a_large_command_list_only_builds_visible_rows_and_can_activate_a_distant_match() {
    let ctx = egui::Context::default();
    let id = Id::unique("virtual-commands");
    let commands = (0..1_000)
        .map(|id| Command {
            id,
            label: "Command",
            shortcut: "",
            disabled_reason: None,
        })
        .collect::<Vec<_>>();
    let mut palette = CommandPalette::default();
    let mut frame = |events| {
        let mut chosen = None;
        ctx.run_ui(
            egui::RawInput {
                events,
                ..Default::default()
            },
            |ui| {
                chosen = palette.contents(ui, id, ["Commands", "Search", "Empty"], &commands);
            },
        )
        .drop_without_applying_deltas();
        chosen
    };
    let range = || {
        ctx.data(|data| {
            data.get_temp::<std::ops::Range<usize>>(id.with("visible-command-rows"))
                .unwrap()
        })
    };
    let key = |key| egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    };
    frame(vec![]);
    frame(vec![]);
    assert!(range().len() < 30);
    let moves = vec![key(egui::Key::ArrowDown); 48];
    assert!(frame(moves).is_none());
    assert!(range().contains(&48));
    assert_eq!(frame(vec![key(egui::Key::Enter)]), Some(48));
}
