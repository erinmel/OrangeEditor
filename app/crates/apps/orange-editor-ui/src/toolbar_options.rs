//! Main toolbar actions and persistent customization.
use super::*;
use crate::bar_spacing::{Spacing, SpacingLabels};
use orange_ui_controls::icons::Lucide;
use orange_ui_controls::toolbar::{self, Edge, GroupPositions, ToolbarFocus};

const GROUP_GAP: f32 = 4.0;
const BAR_EDGES: [(Edge, &str, &str); 4] = [
    (Edge::Top, "top", "toolbar-edge-top"),
    (Edge::Bottom, "bottom", "toolbar-edge-bottom"),
    (Edge::Left, "left", "toolbar-edge-left"),
    (Edge::Right, "right", "toolbar-edge-right"),
];

#[derive(Clone, Copy)]
enum PaletteCommand {
    Toolbar(Action),
    Settings,
    Problems,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Action {
    New,
    Open,
    Save,
    SaveAs,
    Undo,
    Redo,
    Group,
    Ungroup,
    Arrange,
    Unlink,
    Fit,
    Snap,
    Grid,
    Check,
    Run,
    Spacer,
    SpacerTwo,
    SpacerThree,
    Fixed,
    FixedTwo,
    FixedThree,
    Divider,
    DividerTwo,
    DividerThree,
    ZoomWidget,
    UnsavedWidget,
    CpuWidget,
    NetworkWidget,
}

impl Action {
    const ALL: [Self; 28] = [
        Self::New,
        Self::Open,
        Self::Save,
        Self::SaveAs,
        Self::Undo,
        Self::Redo,
        Self::Group,
        Self::Ungroup,
        Self::Arrange,
        Self::Unlink,
        Self::Fit,
        Self::Snap,
        Self::Grid,
        Self::Check,
        Self::Run,
        Self::Spacer,
        Self::SpacerTwo,
        Self::SpacerThree,
        Self::Fixed,
        Self::FixedTwo,
        Self::FixedThree,
        Self::Divider,
        Self::DividerTwo,
        Self::DividerThree,
        Self::ZoomWidget,
        Self::UnsavedWidget,
        Self::CpuWidget,
        Self::NetworkWidget,
    ];

    fn details(self) -> (&'static str, char, &'static str, &'static str) {
        match self {
            Self::New => ("new-graph", icons::NEW, "new", "file"),
            Self::Open => ("open-graph", icons::OPEN, "open", "file"),
            Self::Save => ("save", icons::SAVE, "save", "file"),
            Self::SaveAs => ("save-as", icons::SAVE_AS, "save-as", "file"),
            Self::Undo => ("undo", icons::UNDO, "undo", "edit"),
            Self::Redo => ("redo", icons::REDO, "redo", "edit"),
            Self::Group => ("group-selection", icons::GROUP, "group", "canvas"),
            Self::Ungroup => ("ungroup", icons::UNGROUP, "ungroup", "canvas"),
            Self::Arrange => ("arrange-selection", icons::ARRANGE, "arrange", "canvas"),
            Self::Unlink => ("unlink-wire", icons::DISCONNECT, "delete", "canvas"),
            Self::Fit => ("fit-to-view", icons::FIT, "fit", "canvas"),
            Self::Snap => ("snap-grid", icons::SNAP, "snap", "canvas"),
            Self::Grid => ("grid-settings", icons::GRID, "", "canvas"),
            Self::Check => ("toolbar-check-graph", icons::CHECK, "", "run"),
            Self::Run => ("toolbar-run-graph", icons::RUN, "run", "run"),
            Self::Spacer => ("toolbar-flex-spacer", icons::DRAG, "", "spacer"),
            Self::SpacerTwo => ("flex-spacer-2", icons::DRAG, "", "spacer"),
            Self::SpacerThree => ("flex-spacer-3", icons::DRAG, "", "spacer"),
            Self::Fixed => ("fixed-layout", icons::FIT, "", "spacer"),
            Self::FixedTwo => ("fixedtwo-layout", icons::FIT, "", "spacer"),
            Self::FixedThree => ("fixedthree-layout", icons::FIT, "", "spacer"),
            Self::Divider => ("divider-layout", icons::MINIMIZE, "", "spacer"),
            Self::DividerTwo => ("dividertwo-layout", icons::MINIMIZE, "", "spacer"),
            Self::DividerThree => ("dividerthree-layout", icons::MINIMIZE, "", "spacer"),
            Self::ZoomWidget => ("zoom-controls", icons::ZOOM, "", "status"),
            Self::UnsavedWidget => ("toolbar-unsaved-indicator", icons::SAVE, "", "status"),
            Self::CpuWidget => ("status-cpu", icons::DISPLAY, "", "status"),
            Self::NetworkWidget => ("status-network", icons::NETWORK, "", "status"),
        }
    }

    fn is_workspace_widget(self) -> bool {
        matches!(
            self,
            Self::ZoomWidget | Self::UnsavedWidget | Self::CpuWidget | Self::NetworkWidget
        )
    }

    fn can_drop_on(self, edge: Edge) -> bool {
        match edge {
            Edge::Top => false,
            Edge::Bottom => true,
            Edge::Left | Edge::Right => self.spacing().is_none() && !self.is_workspace_widget(),
        }
    }

    fn supported(self, dialogs: bool) -> bool {
        dialogs || !matches!(self, Self::New | Self::Open | Self::SaveAs)
    }

    fn spacing(self) -> Option<Spacing> {
        match self {
            Self::Spacer | Self::SpacerTwo | Self::SpacerThree => Some(Spacing::Flexible),
            Self::Fixed | Self::FixedTwo | Self::FixedThree => Some(Spacing::Fixed),
            Self::Divider | Self::DividerTwo | Self::DividerThree => Some(Spacing::Divider),
            _ => None,
        }
    }

    fn title(self) -> &'static str {
        t(self.spacing().map_or(self.details().0, Spacing::key))
    }

    fn priority(self) -> u8 {
        match self {
            Self::Run => 3,
            Self::Check | Self::Save => 2,
            action if action.spacing().is_some() => 0,
            _ => 1,
        }
    }

    fn default_group(self) -> usize {
        usize::from(matches!(self, Self::Check | Self::Run)) * 2
    }

    fn default_edge(self) -> Edge {
        if self.is_workspace_widget() {
            Edge::Bottom
        } else {
            Edge::Top
        }
    }

    fn widget_width(self) -> f32 {
        match self {
            Self::ZoomWidget => 72.0,
            Self::UnsavedWidget => icons::BUTTON_WIDTH,
            Self::CpuWidget => 58.0,
            Self::NetworkWidget => 76.0,
            _ => icons::BUTTON_WIDTH,
        }
    }
}

impl Editor {
    pub(super) fn workspace_widgets_without_host(
        &mut self,
        ui: &mut egui::Ui,
        trailing: f32,
    ) -> (ToolbarFocus, Vec<egui::Response>) {
        let gap = ui.spacing().item_spacing.x;
        let button = icons::BUTTON_WIDTH + gap;
        let groups = std::array::from_fn(|group| {
            self.toolbar_options
                .actions(Edge::Bottom, group, self.file_dialogs, false)
                .into_iter()
                .filter(|action| action.is_workspace_widget())
                .collect::<Vec<_>>()
        });
        let base = groups
            .each_ref()
            .map(|actions| Toolbar::group_width(actions, button));
        let spacer_counts = [0.0; 3];
        let available = (ui.available_width() - trailing).max(0.0);
        let mut positions = GroupPositions::fit(available, base, spacer_counts, 96.0);
        let center_width = (positions.extents[1] - gap).max(0.0);
        positions.starts[1] = (ui.max_rect().center().x - ui.cursor().left() - center_width * 0.5)
            .clamp(
                positions.extents[0],
                (positions.starts[2] - positions.extents[1]).max(positions.extents[0]),
            );
        let count = groups.iter().flatten().count();
        let mut focus =
            ToolbarFocus::new(ui, ui.scope_id().with("bottom-workspace-widgets"), count);
        let mut responses = Vec::new();
        let mut zones = Vec::new();
        let mut slots = Vec::new();
        let origin = ui.cursor().left();
        for (group, actions) in groups.iter().enumerate() {
            if actions.is_empty() {
                continue;
            }
            let distance = origin + positions.starts[group] - ui.cursor().left();
            if distance > 0.0 {
                ui.add_space(distance);
            }
            let mut bounds = egui::Rect::NOTHING;
            for &action in actions {
                let sense = focus.sense_for(true, egui::Sense::click_and_drag());
                let response = self.toolbar_workspace_widget(ui, action, sense);
                live_toolbar_reorder(ui).source(&response, action);
                bounds = bounds.union(response.rect);
                slots.push((group, action, response.rect));
                responses.push(response);
            }
            zones.push((group, bounds.expand2(egui::vec2(gap * 0.5, 3.0))));
        }
        for (group, actions) in groups.iter().enumerate() {
            if actions.is_empty() {
                let x = positions.starts[group];
                zones.push((
                    group,
                    egui::Rect::from_min_max(
                        egui::pos2(origin + (x - 12.0).max(0.0), ui.cursor().top()),
                        egui::pos2(
                            origin + (x + 12.0).min(available),
                            ui.cursor().top() + ui.spacing().interact_size.y,
                        ),
                    ),
                ));
            }
        }
        self.toolbar_drop_live(ui, Edge::Bottom, &zones, &slots);
        (focus, responses)
    }

    pub(super) fn show_command_palette(&mut self, ui: &egui::Ui, host: &mut Host) {
        use orange_ui_controls::command_palette::{Command, CommandPalette, PaletteEvent};

        let id = egui::Id::unique("orange-command-palette");
        let Some(mut palette) = self.command_palette.take() else {
            CommandPalette::restore_focus(ui, id);
            return;
        };
        let open = self.document.is_some();
        let mut entries = Vec::new();
        for action in Action::ALL {
            if action.spacing().is_some() || action.is_workspace_widget() || action == Action::Grid
            {
                continue;
            }
            let (label, _, key, _) = action.details();
            let (label, key) = if action == Action::Run && self.is_running() {
                ("stop", "stop")
            } else {
                (label, key)
            };
            entries.push((
                PaletteCommand::Toolbar(action),
                t(label),
                self.canvas.keys.label(key),
                self.toolbar_command_disabled_reason(action, open),
            ));
        }
        entries.push((
            PaletteCommand::Settings,
            t("editor-command-settings"),
            self.canvas.keys.label("settings"),
            None,
        ));
        entries.push((
            PaletteCommand::Problems,
            t("editor-command-problems"),
            String::new(),
            (!open).then(|| t("editor-command-needs-graph")),
        ));
        let commands: Vec<_> = entries
            .iter()
            .map(|(id, label, shortcut, disabled_reason)| Command {
                id: *id,
                label,
                shortcut,
                disabled_reason: *disabled_reason,
            })
            .collect();
        match palette.show(
            ui,
            id,
            [
                t("editor-command-palette"),
                t("editor-command-search"),
                t("editor-command-empty"),
            ],
            &commands,
        ) {
            None => self.command_palette = Some(palette),
            Some(PaletteEvent::Dismiss) => {}
            Some(PaletteEvent::Activate(command)) => match command {
                PaletteCommand::Toolbar(action) => self.execute_toolbar_command(ui, host, action),
                PaletteCommand::Settings => self.settings_open = true,
                PaletteCommand::Problems => {
                    self.panels.log = true;
                    self.log_events = false;
                    self.problems_filter = None;
                    self.problems_search.clear();
                }
            },
        }
    }
}

#[derive(Debug)]
pub(super) struct Toolbar {
    order: Vec<Action>,
    hidden: Vec<Action>,
    center: Vec<Action>,
    right: Vec<Action>,
    edges: Vec<(Action, Edge)>,
    pub(super) customize_edge: Option<Edge>,
}

impl Default for Toolbar {
    fn default() -> Self {
        Self {
            order: Action::ALL.to_vec(),
            hidden: Action::ALL
                .into_iter()
                .filter(|action| {
                    action.spacing().is_some()
                        || matches!(action, Action::CpuWidget | Action::NetworkWidget)
                })
                .collect(),
            center: Vec::new(),
            right: vec![Action::Check, Action::Run],
            edges: Vec::new(),
            customize_edge: None,
        }
    }
}

impl Toolbar {
    fn visible(&self, action: Action) -> bool {
        !self.hidden.contains(&action)
    }

    fn set_visible(&mut self, action: Action, visible: bool) {
        self.hidden.retain(|hidden| *hidden != action);
        if !visible {
            self.hidden.push(action);
        }
    }

    fn group(&self, action: Action) -> usize {
        if self.right.contains(&action) {
            2
        } else if self.center.contains(&action) {
            1
        } else {
            0
        }
    }

    fn place(&mut self, action: Action, group: usize, before: Option<Action>) {
        if before == Some(action) {
            return;
        }
        self.center.retain(|item| *item != action);
        self.right.retain(|item| *item != action);
        match group {
            1 => self.center.push(action),
            2 => self.right.push(action),
            _ => {}
        }
        self.order.retain(|item| *item != action);
        let index = before
            .and_then(|before| self.order.iter().position(|item| *item == before))
            .unwrap_or(self.order.len());
        self.order.insert(index, action);
    }

    fn edge(&self, action: Action) -> Edge {
        self.edges
            .iter()
            .find(|(item, _)| *item == action)
            .map_or(action.default_edge(), |(_, edge)| *edge)
    }

    fn set_edge(&mut self, action: Action, edge: Edge) {
        self.edges.retain(|(item, _)| *item != action);
        if action.is_workspace_widget() && edge != Edge::Bottom {
            return;
        }
        if edge != Edge::Top && (edge.is_horizontal() || action.spacing().is_none()) {
            self.edges.push((action, edge));
        }
    }

    fn actions(
        &self,
        edge: Edge,
        group: usize,
        dialogs: bool,
        include_hidden: bool,
    ) -> Vec<Action> {
        self.order
            .iter()
            .copied()
            .filter(|&action| {
                self.edge(action) == edge
                    && (!edge.is_horizontal() || self.group(action) == group)
                    && action.supported(dialogs)
                    && (include_hidden || self.visible(action))
            })
            .collect()
    }

    fn group_width(actions: &[Action], button: f32) -> f32 {
        let mut previous = None;
        let mut width = 0.0;
        for &action in actions {
            if let Some(kind) = action.spacing() {
                width +=
                    kind.extent(0.0).max(Spacing::MIN_DRAG_EXTENT) + button - icons::BUTTON_WIDTH;
                continue;
            }
            let category = action.details().3;
            if previous.is_some_and(|group| group != category) {
                width += GROUP_GAP;
            }
            previous = Some(category);
            width += action.widget_width() + button - icons::BUTTON_WIDTH;
        }
        width
    }

    pub(super) fn preferences(&self) -> serde_json::Value {
        serde_json::json!({
            "workspace_items": 1,
            "order": self.order.iter().map(|action| action.details().0).collect::<Vec<_>>(),
            "groups": self.order.iter().map(|action| (action.details().0, self.group(*action))).collect::<std::collections::BTreeMap<_, _>>(),
            "hidden": self.hidden.iter().map(|action| action.details().0).collect::<Vec<_>>(),
            "customize_edge": self.customize_edge.and_then(|edge| BAR_EDGES.iter().find(|(candidate, _, _)| *candidate == edge).map(|(_, key, _)| *key)),
            "edges": self.edges.iter().filter_map(|(action, edge)| {
                BAR_EDGES.iter().find(|(candidate, _, _)| candidate == edge)
                    .map(|(_, key, _)| (action.details().0, key))
            }).collect::<std::collections::BTreeMap<_, _>>(),
        })
    }

    pub(super) fn restore(&mut self, value: &serde_json::Value, legacy: &serde_json::Value) {
        *self = Self::default();
        self.customize_edge = BAR_EDGES.iter().find_map(|(edge, key, _)| {
            (value["customize_edge"].as_str() == Some(*key)).then_some(*edge)
        });
        let read = |value: &serde_json::Value| {
            Action::ALL
                .into_iter()
                .find(|action| Some(action.details().0) == value.as_str())
        };
        if let Some(order) = value["order"].as_array() {
            self.order.clear();
            for action in order.iter().filter_map(read).chain(Action::ALL) {
                if !self.order.contains(&action) {
                    self.order.push(action);
                }
            }
        }
        for action in Action::ALL {
            if let Some((edge, _, _)) = BAR_EDGES
                .iter()
                .find(|(_, key, _)| value["edges"][action.details().0].as_str() == Some(*key))
            {
                self.set_edge(action, *edge);
            }
            let group = value["groups"][action.details().0]
                .as_u64()
                .unwrap_or(action.default_group() as u64);
            self.center.retain(|item| *item != action);
            self.right.retain(|item| *item != action);
            if group == 1 {
                self.center.push(action);
            } else if group == 2 {
                self.right.push(action);
            }
        }
        if let Some(hidden) = value["hidden"].as_array() {
            self.hidden.clear();
            for action in hidden.iter().filter_map(read) {
                self.set_visible(action, false);
            }
            for spacer in Action::ALL
                .into_iter()
                .filter(|action| action.spacing().is_some())
            {
                if value["groups"][spacer.details().0].is_null() {
                    self.set_visible(spacer, false);
                }
            }
        } else {
            for action in Action::ALL {
                self.set_visible(
                    action,
                    action.spacing().is_none()
                        && legacy[action.details().3].as_bool().unwrap_or(true),
                );
            }
        }
        if value["workspace_items"].as_u64() != Some(1) {
            for (action, key, fallback) in [
                (Action::ZoomWidget, "zoom", true),
                (Action::UnsavedWidget, "graph_state", true),
                (Action::CpuWidget, "cpu", false),
                (Action::NetworkWidget, "network", false),
            ] {
                self.set_edge(action, Edge::Bottom);
                self.set_visible(action, legacy[key].as_bool().unwrap_or(fallback));
            }
        }
    }

    pub(super) fn samples_status(&self) -> bool {
        (self.visible(Action::CpuWidget) && self.edge(Action::CpuWidget) == Edge::Bottom)
            || (self.visible(Action::NetworkWidget)
                && self.edge(Action::NetworkWidget) == Edge::Bottom)
    }

    pub(super) fn samples_cpu(&self) -> bool {
        self.visible(Action::CpuWidget) && self.edge(Action::CpuWidget) == Edge::Bottom
    }
}

fn close_toolbar_overflow(ui: &mut egui::Ui) {
    orange_ui_controls::overlay::close(
        ui,
        orange_ui_controls::overlay::MenuCloseBehavior::CloseAll,
    );
}

fn group_insertion(
    slots: &[(usize, Action, egui::Rect)],
    group: usize,
    direction: egui::Direction,
    pointer: egui::Pos2,
) -> Option<(Action, egui::Rect)> {
    toolbar::insertion(
        slots
            .iter()
            .filter_map(|&(index, action, rect)| (index == group).then_some((action, rect))),
        direction,
        pointer,
    )
}

fn toolbar_reorder(ui: &egui::Ui) -> toolbar::Reorder {
    toolbar::Reorder::new(ui.scope_id().with("toolbar-reorder"))
}

fn live_toolbar_reorder(ui: &egui::Ui) -> toolbar::Reorder {
    toolbar::Reorder::new(egui::Id::unique((
        "live-toolbar-reorder",
        ui.ctx().viewport_id(),
    )))
}

impl Editor {
    pub(super) fn toolbar_search_rank(
        &self,
        query: &orange_host::SearchQuery,
    ) -> Option<orange_host::SearchRank> {
        Action::ALL
            .into_iter()
            .filter(|action| {
                action.supported(self.file_dialogs)
                    && action.spacing().is_none()
                    && !action.is_workspace_widget()
            })
            .filter_map(|action| i18n::message_relevance(query, &[action.details().0], &[]))
            .min()
    }

    pub(super) fn toolbar_options(&mut self, ui: &mut egui::Ui, full: bool) {
        let edge = if full {
            self.toolbar_options.customize_edge.unwrap_or(Edge::Top)
        } else {
            Edge::Top
        };
        self.toolbar_options_for(ui, full, edge);
    }

    pub(super) fn toolbar_options_for(&mut self, ui: &mut egui::Ui, full: bool, mut edge: Edge) {
        if !full {
            ui.set_width(ui.available_width().min(226.0));
            ui.spacing_mut().item_spacing.y = 0.0;
            if menu::menu_item(ui, t("customize-toolbar"), Some(icons::SETTINGS), true).clicked() {
                self.toolbar_options.customize_edge = Some(edge);
                self.settings_open = true;
                self.settings_tab = settings::Section::Toolbar;
                self.settings_search.clear();
                ui.close();
            }
            menu::submenu(
                ui,
                t("toolbar-add-spacing"),
                184.0,
                edge.is_horizontal(),
                |ui| {
                    for (group, label) in ["toolbar-left", "toolbar-center", "toolbar-right"]
                        .into_iter()
                        .enumerate()
                    {
                        menu::submenu(ui, t(label), 190.0, true, |ui| {
                            self.toolbar_spacing_menu(ui, edge, group)
                        });
                    }
                },
            );
            ui.add_space(4.0);
        }
        if full {
            let options = BAR_EDGES.map(|(edge, _, label)| (edge, t(label)));
            let caption = options
                .iter()
                .find(|(candidate, _)| *candidate == edge)
                .map_or("", |(_, label)| *label);
            let id = ui.make_persistent_id("toolbar-edge");
            orange_ui_controls::select(ui, Surface::Dialog, id, &mut edge, caption, &options);
            self.toolbar_options.customize_edge = Some(edge);
            let reorder = toolbar_reorder(ui);
            let mut zones = Vec::new();
            let mut rows = Vec::new();
            let move_title = t("toolbar-move-action");
            let font = egui::TextStyle::Button.resolve(ui.style());
            let move_width = ui.fonts_mut(|fonts| {
                fonts
                    .layout_no_wrap(move_title.to_owned(), font, egui::Color32::WHITE)
                    .size()
                    .x
            }) + 2.0 * ui.spacing().button_padding.x;
            for (group, label) in ["toolbar-left", "toolbar-center", "toolbar-right"]
                .into_iter()
                .enumerate()
            {
                if !edge.is_horizontal() && group != 0 {
                    continue;
                }
                let actions: Vec<_> = self
                    .toolbar_options
                    .actions(edge, group, self.file_dialogs, true)
                    .into_iter()
                    .filter(|action| {
                        action.spacing().is_none() || self.toolbar_options.visible(*action)
                    })
                    .collect();
                let frame = egui::Frame::new()
                    .fill(ui.visuals().faint_bg_color)
                    .corner_radius(self.corners.docks)
                    .inner_margin(8)
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.horizontal(|ui| {
                            if edge.is_horizontal() {
                                ui.strong(t(label));
                            }
                            let add = controls::button(
                                ui,
                                Surface::Panel,
                                controls::Action::Secondary,
                                edge.is_horizontal(),
                                egui::Button::new(t("toolbar-add-spacing")),
                            );
                            orange_ui_controls::overlay::show(
                                ui,
                                &add,
                                add.id.with("toolbar-spacing"),
                                None,
                                |ui| self.toolbar_spacing_menu(ui, edge, group),
                            );
                        });
                        for &action in &actions {
                            let (label, icon, _, _) = action.details();
                            let title = action.title();
                            let mut visible = self.toolbar_options.visible(action);
                            let row = ui
                                .push_id(label, |ui| {
                                    orange_ui_controls::layout::ToolbarSetting {
                                        title,
                                        grip: (icons::DRAG, t("toolbar-drag-action")),
                                        move_label: move_title,
                                        move_name: &tf(
                                            "toolbar-move-action-name",
                                            &[("command", title.into())],
                                        ),
                                        trailing_width: move_width + 50.0,
                                    }
                                    .show(
                                        ui,
                                        action.spacing().is_none().then_some(&mut visible),
                                        |ui, rect, ink| {
                                            paint_toolbar_item(ui, rect, ink, action, icon)
                                        },
                                    )
                                })
                                .inner;
                            reorder.source(&row.grip, action);
                            self.toolbar_options.set_visible(action, visible);
                            orange_ui_controls::overlay::show(
                                ui,
                                &row.move_button,
                                row.move_button.id.with("toolbar-move"),
                                None,
                                |ui| self.toolbar_action_menu_contents(ui, action, group, &actions),
                            );
                            self.toolbar_action_menu(ui, &row.label, action, group, &actions);
                            rows.push((group, action, row.rect));
                        }
                    });
                zones.push((group, frame.response.rect));
                ui.add_space(6.0);
            }
            if edge == Edge::Bottom {
                orange_ui_controls::settings::group(ui, t("status-visibility"), |ui| {
                    orange_ui_controls::settings::switch_row(
                        ui,
                        &mut self.bars.status,
                        t("status-show"),
                    );
                });
            }
            self.toolbar_drop(ui, &zones, &rows);
            if orange_ui_controls::button(
                ui,
                Surface::Panel,
                orange_ui_controls::Action::Secondary,
                true,
                egui::Button::new(t("toolbar-reset")),
            )
            .clicked()
            {
                self.toolbar_options = Toolbar::default();
            }
        } else {
            for action in self
                .toolbar_options
                .order
                .clone()
                .into_iter()
                .filter(|action| {
                    self.toolbar_options.edge(*action) == edge
                        && action.supported(self.file_dialogs)
                        && action.spacing().is_none()
                })
                .collect::<Vec<_>>()
            {
                let (label, _, _, _) = action.details();
                let mut visible = self.toolbar_options.visible(action);
                if ui.checkbox(&mut visible, t(label)).changed() {
                    self.toolbar_options.set_visible(action, visible);
                }
            }
        }
    }

    fn toolbar_spacing_menu(&mut self, ui: &mut egui::Ui, edge: Edge, group: usize) {
        for kind in Spacing::ALL {
            let unused = Action::ALL.into_iter().find(|action| {
                action.spacing() == Some(kind) && !self.toolbar_options.visible(*action)
            });
            if menu::menu_item(ui, t(kind.add_key()), None, unused.is_some()).clicked()
                && let Some(action) = unused
            {
                self.toolbar_options.set_edge(action, edge);
                self.toolbar_options.place(action, group, None);
                self.toolbar_options.set_visible(action, true);
                ui.close();
            }
        }
    }

    fn toolbar_action_menu(
        &mut self,
        ui: &egui::Ui,
        options: &egui::Response,
        action: Action,
        group: usize,
        actions: &[Action],
    ) {
        orange_ui_controls::overlay::context_menu(
            ui,
            options,
            options.id.with("toolbar-row-context"),
            |ui| self.toolbar_action_menu_contents(ui, action, group, actions),
        );
    }

    fn toolbar_action_menu_contents(
        &mut self,
        ui: &mut egui::Ui,
        action: Action,
        group: usize,
        actions: &[Action],
    ) {
        let edge = self.toolbar_options.edge(action);
        ui.set_width(ui.available_width().min(210.0));
        ui.spacing_mut().item_spacing.y = 0.0;
        let index = actions.iter().position(|item| *item == action);
        if let Some(index) = index {
            for (offset, label) in [(-1, "toolbar-move-earlier"), (1, "toolbar-move-later")] {
                let other = index
                    .checked_add_signed(offset)
                    .and_then(|target| actions.get(target));
                if menu::menu_item(
                    ui,
                    t(label),
                    Some(if offset < 0 {
                        icons::MOVE_UP
                    } else {
                        icons::MOVE_DOWN
                    }),
                    other.is_some(),
                )
                .clicked()
                    && let Some(other) = other
                {
                    let before = if offset < 0 {
                        Some(*other)
                    } else {
                        actions.get(index + 2).copied()
                    };
                    self.toolbar_options.place(action, group, before);
                    ui.close();
                }
            }
        }
        if edge.is_horizontal() {
            ui.separator();
            for (target, (glyph, label)) in [
                (icons::LEFT_CLOSE, "toolbar-left"),
                (icons::ARRANGE, "toolbar-center"),
                (icons::RIGHT_CLOSE, "toolbar-right"),
            ]
            .into_iter()
            .enumerate()
            {
                if menu::menu_item(ui, t(label), Some(glyph), group != target).clicked() {
                    self.toolbar_options.place(action, target, None);
                    ui.close();
                }
            }
        }
        ui.separator();
        for (target, _, label) in BAR_EDGES {
            if (if action.is_workspace_widget() {
                target == Edge::Bottom
            } else {
                target.is_horizontal() || action.spacing().is_none()
            }) && menu::menu_item(ui, t(label), None, target != edge).clicked()
            {
                self.toolbar_options.set_edge(action, target);
                close_toolbar_overflow(ui);
            }
        }
        if action.spacing().is_some() {
            ui.separator();
            if menu::menu_item(ui, t("bar-remove-spacing"), Some(icons::DELETE), true).clicked() {
                self.toolbar_options.set_visible(action, false);
                ui.close();
            }
        }
    }

    fn toolbar_drop(
        &mut self,
        ui: &mut egui::Ui,
        zones: &[(usize, egui::Rect)],
        rows: &[(usize, Action, egui::Rect)],
    ) {
        let reorder = toolbar_reorder(ui);
        let Some((action, pointer)) = reorder.hover::<Action>(ui) else {
            return;
        };
        self.toolbar_drag_preview(ui, *action, pointer);
        let clip = ui.clip_rect();
        toolbar::edge_scroll(ui, clip, pointer, true);
        let Some((group, zone)) = toolbar::target_at(ui, pointer, zones.iter().copied()) else {
            return;
        };
        let before = group_insertion(rows, group, egui::Direction::TopDown, pointer);
        let visible = zone.intersect(clip);
        let target = before
            .map_or(zone.bottom() - 3.0, |(_, rect)| rect.top())
            .clamp(visible.top(), visible.bottom());
        let inset = (zone.width() * 0.25).min(12.0);
        toolbar::Marker::CappedLine.paint(
            ui,
            ui.scope_id().with(("toolbar-drop-marker", group)),
            clip,
            egui::Rect::from_min_max(
                egui::pos2(zone.left() + inset, target),
                egui::pos2(zone.right() - inset, target),
            ),
        );
        if let Some(action) = reorder.release::<Action>(ui, zone) {
            self.toolbar_options
                .place(*action, group, before.map(|(action, _)| action));
            ui.request_repaint();
        }
    }

    fn toolbar_drag_preview(&self, ui: &mut egui::Ui, action: Action, pointer: egui::Pos2) {
        let (_, icon, _, _) = action.details();
        let label = action.title();
        toolbar::preview(
            ui,
            ui.scope_id().with("toolbar-drag-preview"),
            pointer,
            self.corners.docks,
            label,
            |ui, rect, ink| paint_toolbar_item(ui, rect, ink, action, icon),
        );
    }

    pub(super) fn toolbar_groups(
        &mut self,
        ui: &mut egui::Ui,
        host: &mut Host,
        open: bool,
        trailing: (f32, usize),
    ) -> (ToolbarFocus, Vec<egui::Response>) {
        self.toolbar_groups_at(ui, host, open, Edge::Top, trailing)
    }

    pub(super) fn toolbar_groups_at(
        &mut self,
        ui: &mut egui::Ui,
        host: &mut Host,
        open: bool,
        edge: Edge,
        (trailing, trailing_count): (f32, usize),
    ) -> (ToolbarFocus, Vec<egui::Response>) {
        let gap = ui.spacing().item_spacing.x;
        let button = icons::BUTTON_WIDTH + gap;
        let groups = [0, 1, 2].map(|group| {
            self.toolbar_options
                .actions(edge, group, self.file_dialogs, false)
        });
        let available = (ui.available_width() - trailing).max(1.0);
        let priorities = groups
            .iter()
            .flatten()
            .map(|action| action.priority())
            .collect::<Vec<_>>();
        let filter_groups = |visible: &[bool]| {
            let mut included = visible.iter().copied();
            groups.each_ref().map(|items| {
                items
                    .iter()
                    .copied()
                    .filter(|_| included.next() == Some(true))
                    .collect::<Vec<_>>()
            })
        };
        let base_widths = |groups: &[Vec<Action>; 3]| {
            groups
                .each_ref()
                .map(|actions| Toolbar::group_width(actions, button))
        };
        let overflow_width = ui.spacing().interact_size.y + gap;
        let visible = toolbar::fit_toolbar(available, overflow_width, &priorities, |visible| {
            base_widths(&filter_groups(visible)).iter().sum()
        });
        let overflow = groups
            .iter()
            .flatten()
            .copied()
            .zip(&visible)
            .filter_map(|(action, &shown)| (!shown && action.spacing().is_none()).then_some(action))
            .collect::<Vec<_>>();
        let groups = filter_groups(&visible);
        let base = base_widths(&groups);
        let spacers = groups.each_ref().map(|actions| {
            actions
                .iter()
                .filter(|action| action.spacing() == Some(Spacing::Flexible))
                .map(|_| 1.0)
                .sum::<f32>()
        });
        let command_width = if overflow.is_empty() {
            available
        } else {
            (available - overflow_width).max(0.0)
        };
        let GroupPositions {
            mut starts,
            extents: widths,
            flexible_extent: spacer,
        } = GroupPositions::fit(command_width, base, spacers, 96.0);
        let origin = ui.cursor().left();
        let center = ui.max_rect().center().x - origin;
        let middle_width = (widths[1] - gap).max(0.0);
        starts[1] =
            (center - middle_width * 0.5).clamp(widths[0], (starts[2] - widths[1]).max(widths[0]));
        if edge == Edge::Top {
            self.toolbar_open_space(ui, command_width, starts, widths, &groups);
        }
        let enabled_count = groups
            .iter()
            .flatten()
            .filter(|&&action| {
                action.spacing().is_none() && self.toolbar_command_enabled(action, open)
            })
            .count()
            + usize::from(!overflow.is_empty());
        let mut focus = ToolbarFocus::new(
            ui,
            ui.scope_id().with("toolbar-focus"),
            enabled_count + trailing_count,
        );
        let mut commands = Vec::new();
        let mut slots = Vec::new();
        let mut zones = Vec::new();
        let top = ui.cursor().top();
        let height = ui.spacing().interact_size.y;
        for (index, actions) in groups.iter().enumerate() {
            if actions.is_empty() {
                continue;
            }
            let distance = origin + starts[index] - ui.cursor().left();
            if distance > 0.0 {
                ui.add_space(distance);
            }
            let (group_commands, group_slots) = self.toolbar_edit_commands(
                ui,
                host,
                open,
                actions,
                spacer,
                Some((edge, &mut focus)),
            );
            self.live_command_menus(ui, edge, index, actions, &group_commands, &group_slots);
            let bounds = group_slots
                .iter()
                .fold(egui::Rect::NOTHING, |rect, &(_, slot)| rect.union(slot));
            zones.push((index, bounds.expand2(egui::vec2(gap * 0.5, 3.0))));
            slots.extend(
                group_slots
                    .into_iter()
                    .map(|(action, rect)| (index, action, rect)),
            );
            commands.extend(group_commands);
        }
        for (index, actions) in groups.iter().enumerate() {
            if actions.is_empty() {
                let (left, right) = if groups.iter().all(Vec::is_empty) {
                    let third = command_width / 3.0;
                    [
                        (0.0, third),
                        (third, 2.0 * third),
                        (2.0 * third, command_width),
                    ][index]
                } else {
                    let x = starts[index];
                    ((x - 12.0).max(0.0), (x + 12.0).min(command_width))
                };
                if right > left {
                    zones.push((
                        index,
                        egui::Rect::from_min_max(
                            egui::pos2(origin + left, top),
                            egui::pos2(origin + right, top + height),
                        ),
                    ));
                }
            }
        }
        self.toolbar_drop_live(ui, edge, &zones, &slots);
        let overflow_button = if overflow.is_empty() {
            None
        } else {
            let distance = origin + command_width - ui.cursor().left();
            if distance > 0.0 {
                ui.add_space(distance);
            }
            let overflow_button = ui
                .push_id("toolbar-command-overflow", |ui| {
                    toolbar::toolbar_overflow_with_sense(
                        ui,
                        t("toolbar-more-commands"),
                        focus.sense(true),
                        |ui, keyboard| {
                            let (commands, _) =
                                self.toolbar_edit_commands(ui, host, open, &overflow, 0.0, None);
                            if keyboard {
                                if let Some(first) =
                                    commands.iter().find(|command| command.enabled())
                                {
                                    first.request_focus();
                                }
                            } else {
                                orange_ui_controls::layout::move_group_focus(ui, &commands, true);
                            }
                        },
                    )
                })
                .inner;
            Some(overflow_button)
        };
        toolbar::retain_overflow_focus(
            ui,
            ui.scope_id().with("overflow-focus"),
            &commands,
            overflow_button.as_ref(),
        );
        commands.extend(overflow_button);
        (focus, commands)
    }

    fn live_command_menus(
        &mut self,
        ui: &egui::Ui,
        edge: Edge,
        group: usize,
        actions: &[Action],
        commands: &[egui::Response],
        slots: &[(Action, egui::Rect)],
    ) {
        for &(action, rect) in slots {
            if let Some(response) = commands.iter().find(|response| response.rect == rect) {
                if action.can_drop_on(edge) {
                    live_toolbar_reorder(ui).source(response, action);
                }
                orange_ui_controls::overlay::secondary_context_menu(
                    ui,
                    response,
                    response.id.with("command-placement"),
                    |ui| self.toolbar_action_menu_contents(ui, action, group, actions),
                );
            }
        }
    }

    pub(super) fn side_toolbar_commands(&mut self, ui: &mut egui::Ui, host: &mut Host, edge: Edge) {
        let zone = ui.available_rect_before_wrap().intersect(ui.clip_rect());
        let actions = self
            .toolbar_options
            .actions(edge, 0, self.file_dialogs, false);
        if actions.is_empty() {
            self.side_toolbar_drop(ui, edge, zone, &[]);
            return;
        }
        let open = self.document.is_some();
        let limit = ui.available_height() / 32.0;
        let visible = actions.len().min(
            (0_u8..6)
                .take_while(|&index| f32::from(index + 3) <= limit)
                .count(),
        );
        let (shown, overflow) = actions.split_at(visible);
        let enabled = shown
            .iter()
            .filter(|&&action| self.toolbar_command_enabled(action, open))
            .count();
        let mut focus = ToolbarFocus::new(
            ui,
            ui.scope_id().with("side-commands"),
            enabled + usize::from(!overflow.is_empty()),
        );
        let (mut commands, slots) =
            self.toolbar_edit_commands(ui, host, open, shown, 0.0, Some((edge, &mut focus)));
        self.live_command_menus(ui, edge, 0, &actions, &commands, &slots);
        if !overflow.is_empty() {
            commands.push(toolbar::toolbar_overflow_with_sense(
                ui,
                t("toolbar-more-commands"),
                focus.sense(true),
                |ui, keyboard| {
                    ui.set_width(ui.available_width().min(210.0));
                    let (commands, _) =
                        self.toolbar_edit_commands(ui, host, open, overflow, 0.0, None);
                    if keyboard
                        && let Some(first) = commands.iter().find(|command| command.enabled())
                    {
                        first.request_focus();
                    } else {
                        orange_ui_controls::layout::move_group_focus(ui, &commands, true);
                    }
                },
            ));
        }
        focus.finish_vertical(ui, &commands);
        self.side_toolbar_drop(ui, edge, zone, &slots);
    }

    fn side_toolbar_drop(
        &mut self,
        ui: &mut egui::Ui,
        edge: Edge,
        zone: egui::Rect,
        slots: &[(Action, egui::Rect)],
    ) {
        let reorder = live_toolbar_reorder(ui);
        if let Some((action, pointer)) = reorder.hover::<Action>(ui)
            && action.can_drop_on(edge)
            && zone.contains(pointer)
        {
            self.toolbar_drag_preview(ui, *action, pointer);
            let before =
                toolbar::insertion(slots.iter().copied(), egui::Direction::TopDown, pointer);
            let y = before.map_or_else(
                || slots.last().map_or(zone.top(), |(_, rect)| rect.bottom()),
                |(_, rect)| rect.top(),
            );
            toolbar::Marker::CappedLine.paint(
                ui,
                ui.scope_id().with("side-drop"),
                zone,
                egui::Rect::from_min_max(egui::pos2(zone.left(), y), egui::pos2(zone.right(), y)),
            );
            if let Some(action) = reorder.release::<Action>(ui, zone) {
                self.toolbar_options.set_edge(*action, edge);
                self.toolbar_options
                    .place(*action, 0, before.map(|(action, _)| action));
                ui.request_repaint();
            }
        }
    }

    fn toolbar_drop_live(
        &mut self,
        ui: &mut egui::Ui,
        edge: Edge,
        zones: &[(usize, egui::Rect)],
        slots: &[(usize, Action, egui::Rect)],
    ) {
        let reorder = live_toolbar_reorder(ui);
        let Some((action, pointer)) = reorder.hover::<Action>(ui) else {
            return;
        };
        if !action.can_drop_on(edge) {
            return;
        }
        let Some((group, zone)) = toolbar::target_at(ui, pointer, zones.iter().copied()) else {
            return;
        };
        self.toolbar_drag_preview(ui, *action, pointer);
        let before = group_insertion(slots, group, egui::Direction::LeftToRight, pointer);
        let x = before.map_or_else(
            || {
                slots
                    .iter()
                    .rev()
                    .find(|(index, _, _)| *index == group)
                    .map_or(zone.center().x, |(_, _, rect)| rect.right())
            },
            |(_, rect)| rect.left(),
        );
        toolbar::Marker::CappedLine.paint(
            ui,
            ui.scope_id().with("live-toolbar-drop"),
            ui.clip_rect(),
            egui::Rect::from_x_y_ranges(x..=x, (zone.top() + 3.0)..=(zone.bottom() - 3.0)),
        );
        if let Some(action) = reorder.release::<Action>(ui, zone) {
            self.toolbar_options.set_edge(*action, edge);
            self.toolbar_options
                .place(*action, group, before.map(|(action, _)| action));
            ui.request_repaint();
        }
    }

    fn toolbar_open_space(
        &mut self,
        ui: &mut egui::Ui,
        available: f32,
        starts: [f32; 3],
        widths: [f32; 3],
        groups: &[Vec<Action>; 3],
    ) {
        let mut from = 0.0;
        let mut largest: (f32, f32) = (0.0, 0.0);
        for (index, actions) in groups.iter().enumerate() {
            if actions.is_empty() {
                continue;
            }
            if (starts[index] - from) > (largest.1 - largest.0) {
                largest = (from, starts[index]);
            }
            from = starts[index] + widths[index];
        }
        if available - from > largest.1 - largest.0 {
            largest = (from, available);
        }
        if largest.1 - largest.0 < 12.0 {
            return;
        }
        let top = ui.cursor().min;
        let rect = egui::Rect::from_min_size(
            top + egui::vec2(largest.0, 0.0),
            egui::vec2(largest.1 - largest.0, ui.spacing().interact_size.y),
        );
        let response = ui.interact(
            rect,
            ui.scope_id().with("toolbar-open-space"),
            egui::Sense::CLICK | egui::Sense::DRAG,
        );
        orange_ui_controls::overlay::context_menu(
            ui,
            &response,
            response.id.with("toolbar-options"),
            |ui| {
                self.toolbar_options(ui, false);
            },
        );
        if self.window_toolbar {
            if rect.width() > 100.0 {
                let name = self
                    .path()
                    .and_then(|path| std::path::Path::new(path).file_name())
                    .map_or_else(|| "OrangeEditor".into(), std::ffi::OsStr::to_string_lossy);
                ui.painter()
                    .with_clip_rect(rect.shrink2(egui::vec2(8.0, 0.0)))
                    .text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        name,
                        egui::FontId::proportional(12.0),
                        ui.visuals().weak_text_color(),
                    );
            }
            if response.double_clicked() {
                let maximized = ui.input(|input| input.viewport().maximized.unwrap_or(false));
                ui.ctx()
                    .send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
            } else if response.drag_started() && ui.input(|input| input.pointer.primary_down()) {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
            }
        }
    }

    fn toolbar_run(
        &mut self,
        ui: &mut egui::Ui,
        host: &mut Host,
        open: bool,
        menu: Option<egui::Sense>,
    ) -> egui::Response {
        let in_menu = menu.is_none();
        let running = self.is_running();
        let blocked = self
            .document
            .as_ref()
            .is_some_and(|document| document.run_blocked);
        let enabled = self.toolbar_command_enabled(Action::Run, open);
        let (hint, key) = if running {
            ("stop-with-key", "stop")
        } else {
            ("run-with-key", "run")
        };
        let response = if in_menu {
            ui.add_enabled(enabled, egui::Button::new(t(key)))
        } else {
            icons::run_button(
                ui,
                enabled,
                running,
                menu.unwrap_or_else(egui::Sense::click),
            )
        };
        let response = response
            .on_hover_text(tf(hint, &[("key", self.canvas.keys.label(key).into())]))
            .on_disabled_hover_text(t(if blocked {
                "run-blocked-hint"
            } else {
                "run-hint"
            }));
        if response.clicked() {
            if in_menu {
                close_toolbar_overflow(ui);
            }
            self.execute_toolbar_command(ui, host, Action::Run);
        }
        response
    }

    fn toolbar_edit_commands(
        &mut self,
        ui: &mut egui::Ui,
        host: &mut Host,
        open: bool,
        actions: &[Action],
        spacer: f32,
        mut focus: Option<(Edge, &mut ToolbarFocus)>,
    ) -> (Vec<egui::Response>, Vec<(Action, egui::Rect)>) {
        let in_menu = focus.is_none();
        let reorder = live_toolbar_reorder(ui);
        let mut previous = None;
        let mut commands = Vec::new();
        let mut slots = Vec::new();
        for action in actions.iter().copied() {
            if let Some(kind) = action.spacing() {
                let draggable = focus
                    .as_ref()
                    .is_some_and(|(edge, _)| action.can_drop_on(*edge));
                let height = ui.spacing().interact_size.y;
                let response = ui
                    .push_id(action.details().0, |ui| {
                        kind.show(
                            ui,
                            Edge::Top,
                            height,
                            Spacing::MIN_DRAG_EXTENT + spacer,
                            action.title(),
                            draggable,
                        )
                    })
                    .inner;
                if draggable {
                    reorder.source(&response, action);
                }
                slots.push((action, response.rect));
                continue;
            }
            let (label, icon, key, category) = action.details();
            if previous.is_some_and(|group| group != category) {
                if in_menu {
                    ui.separator();
                } else {
                    ui.add_space(GROUP_GAP);
                }
            }
            previous = Some(category);
            let enabled = self.toolbar_command_enabled(action, open);
            let sense = focus
                .as_mut()
                .map_or_else(egui::Sense::click, |(edge, group)| {
                    let sense = if action.can_drop_on(*edge) {
                        egui::Sense::click_and_drag()
                    } else {
                        egui::Sense::click()
                    };
                    group.sense_for(enabled, sense)
                });
            if action.is_workspace_widget() {
                let response = self.toolbar_workspace_widget(ui, action, sense);
                slots.push((action, response.rect));
                commands.push(response);
                continue;
            }
            match action {
                Action::Run => {
                    let response = ui
                        .push_id(label, |ui| {
                            self.toolbar_run(ui, host, open, (!in_menu).then_some(sense))
                        })
                        .inner;
                    slots.push((action, response.rect));
                    commands.push(response);
                    continue;
                }
                Action::Check => {
                    let response = ui
                        .push_id(label, |ui| {
                            if in_menu {
                                ui.add_enabled(
                                    open,
                                    egui::Button::new((icons::centered(icon), t(label))),
                                )
                            } else {
                                icons::button_with_sense(
                                    ui,
                                    open,
                                    icons::CHECK,
                                    t("check-graph-hint"),
                                    "",
                                    sense,
                                )
                            }
                        })
                        .inner;
                    if response.clicked() {
                        self.execute_toolbar_command(ui, host, Action::Check);
                        if in_menu {
                            close_toolbar_overflow(ui);
                        }
                    }
                    slots.push((action, response.rect));
                    commands.push(response);
                    continue;
                }
                _ => {}
            }
            let shortcut = if key.is_empty() {
                String::new()
            } else {
                self.canvas.keys.label(key)
            };
            if action == Action::Grid {
                if in_menu {
                    let trigger = controls::button(
                        ui,
                        Surface::Dialog,
                        controls::Action::Menu,
                        true,
                        egui::Button::new(t(label)),
                    );
                    orange_ui_controls::overlay::show(
                        ui,
                        &trigger,
                        trigger.id.with("toolbar-overflow-grid"),
                        None,
                        |ui| self.grid_menu(ui),
                    );
                    commands.push(trigger);
                    continue;
                }
                let grid = ui
                    .push_id(label, |ui| {
                        icons::button_with_sense(ui, enabled, icon, t(label), "", sense)
                    })
                    .inner;
                egui::Popup::menu(&grid)
                    .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                    .show(|ui| {
                        ui.set_width(ui.available_width().min(250.0));
                        self.grid_menu(ui);
                    });
                slots.push((action, grid.rect));
                commands.push(grid);
                continue;
            }
            let response = ui
                .push_id(label, |ui| {
                    if in_menu {
                        ui.add_enabled(
                            enabled,
                            egui::Button::new((icons::centered(icon), t(label)))
                                .selected(action == Action::Snap && self.canvas.snap),
                        )
                        .on_hover_text(shortcut)
                    } else if action == Action::Snap {
                        icons::toggle_button_with_sense(
                            ui,
                            icon,
                            self.canvas.snap,
                            t(label),
                            &shortcut,
                            sense,
                        )
                        .on_hover_text(t("snap-grid-hint"))
                    } else {
                        icons::button_with_sense(ui, enabled, icon, t(label), &shortcut, sense)
                    }
                })
                .inner;
            if response.clicked() {
                if in_menu {
                    close_toolbar_overflow(ui);
                }
                self.execute_toolbar_command(ui, host, action);
            }
            slots.push((action, response.rect));
            commands.push(response);
        }
        (commands, slots)
    }

    fn toolbar_workspace_widget(
        &mut self,
        ui: &mut egui::Ui,
        action: Action,
        sense: egui::Sense,
    ) -> egui::Response {
        let (label, _, _, _) = action.details();
        let height = if action == Action::UnsavedWidget {
            icons::BUTTON_WIDTH
        } else {
            ui.spacing().interact_size.y
        };
        let (rect, response) =
            ui.allocate_exact_size(egui::vec2(action.widget_width(), height), sense);
        let fill = if response.hovered() {
            ui.visuals().widgets.hovered.weak_bg_fill
        } else {
            ui.visuals().panel_fill
        };
        let palette = orange_ui_controls::ControlColors::of(ui);
        let ink = orange_ui_controls::theme::ensure_contrast(
            palette.text,
            fill,
            orange_ui_controls::theme::TEXT_CONTRAST,
        );
        ui.painter().rect(
            rect,
            ui.visuals().widgets.inactive.corner_radius,
            fill,
            ui.visuals().widgets.inactive.bg_stroke,
            egui::StrokeKind::Inside,
        );
        let detail = match action {
            Action::ZoomWidget => format!("{:.0}%", self.canvas.zoom() * 100.0),
            Action::UnsavedWidget => {
                if self.is_unsaved() {
                    t("unsaved").to_owned()
                } else {
                    t("toolbar-saved-indicator").to_owned()
                }
            }
            Action::CpuWidget => self.system_status.cpu_percent.map_or_else(
                || t("status-cpu-unavailable").to_owned(),
                |percent| {
                    tf(
                        "status-cpu-reading",
                        &[("percent", format!("{percent:.0}").into())],
                    )
                },
            ),
            Action::NetworkWidget => self.system_status.network_kib_per_second.map_or_else(
                || t("status-network-unavailable").to_owned(),
                |[rx, tx]| {
                    tf(
                        "status-network-reading",
                        &[("rx", rx.to_string().into()), ("tx", tx.to_string().into())],
                    )
                },
            ),
            _ => unreachable!("only workspace widgets are drawn here"),
        };
        let display = match action {
            Action::ZoomWidget => detail.clone(),
            Action::UnsavedWidget => String::new(),
            // No reading shows the icon alone, dimmed, rather than a dash that reads
            // like a broken value; the hover and the menu say why.
            Action::CpuWidget => self
                .system_status
                .cpu_percent
                .map_or_else(String::new, |percent| format!("{percent:.0}%")),
            Action::NetworkWidget => self
                .system_status
                .network_kib_per_second
                .map_or_else(String::new, |[rx, tx]| format!("↓{rx} ↑{tx}")),
            _ => unreachable!("only workspace widgets are drawn here"),
        };
        let has_value = !display.is_empty();
        let reading = display.clone();
        let icon_rect = if has_value {
            egui::Rect::from_center_size(
                egui::pos2(rect.left() + 11.0, rect.center().y),
                egui::vec2(14.0, 14.0),
            )
        } else {
            egui::Rect::from_center_size(rect.center(), egui::vec2(18.0, 18.0))
        };
        let theme = orange_ui_controls::UiTokens::resolve(ui.ctx()).theme;
        let (icon_ink, unsaved) = match action {
            Action::UnsavedWidget if self.is_unsaved() => (
                orange_ui_controls::theme::ensure_contrast(
                    theme.primary,
                    fill,
                    orange_ui_controls::theme::UI_CONTRAST,
                ),
                true,
            ),
            Action::UnsavedWidget => (
                orange_ui_controls::theme::ensure_contrast(
                    theme.success(),
                    fill,
                    orange_ui_controls::theme::UI_CONTRAST,
                ),
                false,
            ),
            Action::CpuWidget | Action::NetworkWidget if !has_value => (palette.muted_text, false),
            _ => (ink, false),
        };
        match action {
            Action::UnsavedWidget => {
                icons::paint_command(ui, icon_rect, icons::SAVE, icon_ink);
                if unsaved {
                    let badge = egui::Rect::from_center_size(
                        egui::pos2(icon_rect.right() - 2.5, icon_rect.bottom() - 2.5),
                        egui::vec2(10.0, 10.0),
                    );
                    ui.painter()
                        .circle_filled(badge.center(), badge.width() * 0.5, theme.primary);
                    ui.painter().circle_stroke(
                        badge.center(),
                        badge.width() * 0.5,
                        egui::Stroke::new(0.75, theme.on_primary),
                    );
                    orange_ui_controls::icons::paint_svg(
                        ui,
                        badge.shrink(2.0),
                        Lucide::X,
                        theme.on_primary,
                    );
                }
            }
            Action::CpuWidget => {
                orange_ui_controls::icons::paint_svg(ui, icon_rect, Lucide::Cpu, icon_ink)
            }
            Action::NetworkWidget => {
                orange_ui_controls::icons::paint_svg(ui, icon_rect, Lucide::Network, icon_ink)
            }
            _ => icons::paint_command(ui, icon_rect, icons::ZOOM, icon_ink),
        }
        if has_value {
            let value_rect = egui::Rect::from_min_max(
                egui::pos2(rect.left() + 21.0, rect.top()),
                egui::pos2(rect.right() - 4.0, rect.bottom()),
            );
            ui.painter_at(value_rect).text(
                value_rect.center(),
                egui::Align2::CENTER_CENTER,
                display,
                egui::TextStyle::Body.resolve(ui.style()),
                ink,
            );
        }
        let description = format!("{}: {detail}", t(label));
        let accessible_name = if action == Action::UnsavedWidget {
            detail.clone()
        } else {
            description.clone()
        };
        let response = response
            .accessible_name(accessible_name)
            .on_hover_text(description);
        if matches!(action, Action::CpuWidget | Action::NetworkWidget) {
            orange_ui_controls::overlay::show(
                ui,
                &response,
                response.id.with("status-details"),
                Some(248.0),
                |ui| self.status_widget_menu(ui, action, &reading),
            );
        }
        if action == Action::ZoomWidget {
            orange_ui_controls::overlay::show(
                ui,
                &response,
                response.id.with("canvas-zoom"),
                Some(216.0),
                |ui| self.workspace_zoom_menu(ui),
            );
            if response.hovered() {
                let delta = ui.input_mut(|input| {
                    let delta = input.smooth_scroll_delta.y;
                    input.smooth_scroll_delta.y = 0.0;
                    delta
                });
                if delta != 0.0 {
                    self.canvas
                        .zoom_around_center(self.canvas.zoom() * (delta * 0.002).exp());
                }
            }
        }
        response
    }

    fn workspace_zoom_menu(&mut self, ui: &mut egui::Ui) {
        ui.set_width(ui.available_width().min(216.0));
        let zoom_now = self.canvas.zoom();
        let label = ui
            .horizontal(|ui| {
                let label = ui.strong(t("canvas-zoom"));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(format!("{:.0}%", zoom_now * 100.0));
                });
                label
            })
            .inner;
        let mut zoom = zoom_now;
        if orange_ui_controls::continuous_slider(ui, Surface::Dialog, &mut zoom, canvas::ZOOM_RANGE)
            .labelled_by(label.id)
            .changed()
        {
            self.canvas.zoom_around_center(zoom);
        }
        // Common steps, one click each; the current one is marked.
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for preset in [0.5_f32, 0.75, 1.0, 1.5] {
                let current = (zoom_now - preset).abs() < 0.005;
                if orange_ui_controls::button(
                    ui,
                    Surface::Dialog,
                    orange_ui_controls::Action::Toggle(current),
                    true,
                    egui::Button::new(format!("{:.0}%", preset * 100.0))
                        .min_size(egui::vec2(44.0, 0.0)),
                )
                .clicked()
                {
                    self.canvas.zoom_around_center(preset);
                }
            }
        });
        orange_ui_controls::settings::switch_row(
            ui,
            &mut self.canvas.zoomed_out_summaries,
            t("zoomed-out-summaries"),
        );
        ui.separator();
        let tokens = orange_ui_controls::UiTokens::for_surface(ui, Surface::Dialog);
        let fit_key = self.canvas.keys.label("fit");
        let fit_key = (fit_key != t("unassigned")).then_some(fit_key.as_str());
        let rows: [(&str, char, Option<&str>, u8); 3] = [
            (t("fit-readable"), icons::FIT, fit_key, 0),
            (t("fit-whole-graph"), icons::FIT, None, 1),
            (t("actual-size"), icons::ACTUAL_SIZE, None, 2),
        ];
        for (label, icon, shortcut, which) in rows {
            if orange_ui_controls::menu::row_with_icon(
                ui,
                tokens,
                label,
                shortcut,
                false,
                |ui, rect, ink| icons::paint_command(ui, rect, icon, ink),
            )
            .clicked()
            {
                match which {
                    0 => self.canvas.fit(),
                    1 => self.canvas.fit_whole(),
                    _ => self.canvas.reset_zoom(),
                }
                ui.close();
            }
        }
    }

    /// What a status reading means, and a way to take it off the status bar.
    fn status_widget_menu(&mut self, ui: &mut egui::Ui, action: Action, reading: &str) {
        ui.set_width(ui.available_width().min(248.0));
        let (title, about) = match action {
            Action::CpuWidget => (t("status-cpu"), t("status-cpu-about")),
            _ => (t("status-network"), t("status-network-about")),
        };
        ui.strong(title);
        let reading = if reading.is_empty() {
            t("status-no-reading")
        } else {
            reading
        };
        ui.label(egui::RichText::new(reading).heading());
        ui.add(egui::Label::new(egui::RichText::new(about).weak()).wrap());
        ui.separator();
        let tokens = orange_ui_controls::UiTokens::for_surface(ui, Surface::Dialog);
        if orange_ui_controls::menu::row_with_icon(
            ui,
            tokens,
            t("status-hide"),
            None,
            false,
            |ui, rect, ink| icons::paint_command(ui, rect, icons::CLOSE, ink),
        )
        .clicked()
        {
            self.toolbar_options.set_visible(action, false);
            ui.close();
        }
    }

    fn toolbar_command_enabled(&self, action: Action, open: bool) -> bool {
        let selection = self.canvas.selection();
        let group = self.canvas.selected_group();
        match action {
            action if action.is_workspace_widget() => true,
            Action::New | Action::Open => self.file_dialogs,
            Action::Grid => true,
            Action::SaveAs => open && self.file_dialogs,
            Action::Undo => self.can_undo().0,
            Action::Redo => self.can_undo().1,
            Action::Group => open && !selection.is_empty() && group.is_none(),
            Action::Ungroup => group.is_some(),
            Action::Arrange => open && selection.len() > 1,
            Action::Unlink => {
                selection.is_empty() && group.is_none() && self.canvas.selected_wire().is_some()
            }
            Action::Run => {
                self.is_running()
                    || (open
                        && !self
                            .document
                            .as_ref()
                            .is_some_and(|document| document.run_blocked))
            }
            _ => open,
        }
    }

    fn toolbar_command_disabled_reason(&self, action: Action, open: bool) -> Option<&'static str> {
        if self.toolbar_command_enabled(action, open) {
            return None;
        }
        let key = match action {
            Action::New | Action::Open => "editor-command-needs-file-dialog",
            _ if !open => "editor-command-needs-graph",
            Action::SaveAs => "editor-command-needs-file-dialog",
            Action::Undo => "editor-command-nothing-to-undo",
            Action::Redo => "editor-command-nothing-to-redo",
            Action::Group => "editor-command-select-ungrouped-nodes",
            Action::Ungroup => "editor-command-select-group",
            Action::Arrange => "editor-command-select-multiple-nodes",
            Action::Unlink => "editor-command-select-wire",
            Action::Run => "run-blocked-hint",
            _ => "editor-command-needs-graph",
        };
        Some(t(key))
    }

    fn execute_toolbar_command(&mut self, ui: &egui::Ui, host: &mut Host, action: Action) {
        match action {
            Action::New => self.ask(FileRequest::New),
            Action::Open => self.ask(FileRequest::Open),
            Action::Save => {
                if let Err(error) = self.save() {
                    self.say(error);
                }
            }
            Action::SaveAs => self.ask(FileRequest::SaveAs),
            Action::Undo => self.undo(host),
            Action::Redo => self.redo(host),
            Action::Group => {
                let _ = self.group_selection(host, t("group"));
            }
            Action::Ungroup => {
                if let Some(id) = self.canvas.selected_group().map(|group| group.id.clone()) {
                    let _ = self.ungroup(host, &id);
                }
            }
            Action::Arrange => {
                let _ = self.arrange_selection();
            }
            Action::Unlink => {
                if let Some(wire) = self.canvas.selected_wire().cloned() {
                    let _ = self.remove_wire(host, &wire);
                }
            }
            Action::Fit => self.canvas.fit(),
            Action::Snap => self.canvas.snap = !self.canvas.snap,
            Action::Check => self.check(host),
            Action::Run if self.is_running() => self.stop(host),
            Action::Run => {
                ui.memory_mut(egui::Memory::stop_text_input);
                self.run_asked = true;
            }
            _ => {}
        }
    }
}

fn paint_toolbar_item(
    ui: &egui::Ui,
    rect: egui::Rect,
    ink: egui::Color32,
    action: Action,
    icon: char,
) {
    if let Some(spacing) = action.spacing() {
        spacing.paint(ui, rect, Edge::Top);
    } else {
        icons::paint_command(ui, rect, icon, ink);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zoom_popup_opens_and_actual_size_restores_one_hundred_percent() {
        let ctx = egui::Context::default();
        icons::install(&ctx);
        let mut editor = Editor::new();
        editor.canvas.zoom_around_center(1.5);
        let frame = |editor: &mut Editor, events| {
            let mut trigger = egui::Pos2::ZERO;
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(640.0, 480.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| {
                    trigger = editor
                        .toolbar_workspace_widget(ui, Action::ZoomWidget, egui::Sense::click())
                        .rect
                        .center();
                },
            );
            let shapes = std::mem::take(&mut output.shapes);
            output.drop_without_applying_deltas();
            (trigger, shapes)
        };
        let (trigger, _) = frame(&mut editor, vec![]);
        orange_testkit::ui::click(trigger, egui::PointerButton::Primary, |events| {
            frame(&mut editor, events);
        });
        let (_, shapes) = frame(&mut editor, vec![]);
        let actual_size = orange_testkit::ui::text_center(&shapes, t("actual-size"))
            .expect("actual size command in the zoom popup");
        orange_testkit::ui::click(actual_size, egui::PointerButton::Primary, |events| {
            frame(&mut editor, events);
        });
        assert_eq!(editor.canvas.zoom(), 1.0);
    }

    #[test]
    fn command_edges_and_bottom_alignment_round_trip_as_single_placements() {
        let mut editor = Editor::new();
        editor.toolbar_options.customize_edge = Some(Edge::Bottom);
        editor.toolbar_options.set_edge(Action::Fit, Edge::Bottom);
        editor.toolbar_options.place(Action::Fit, 1, None);
        editor.toolbar_options.set_edge(Action::Snap, Edge::Left);
        let saved = editor.preferences();
        let mut restored = Editor::new();
        restored.restore_preferences(&saved);
        let options = &mut restored.toolbar_options;
        assert_eq!(options.customize_edge, Some(Edge::Bottom));
        assert_eq!(options.actions(Edge::Bottom, 1, true, false), [Action::Fit]);
        assert_eq!(options.actions(Edge::Left, 0, true, false), [Action::Snap]);
        assert!(
            !options
                .actions(Edge::Top, 0, true, false)
                .contains(&Action::Fit)
        );
        options.set_edge(Action::Fit, Edge::Right);
        assert!(options.actions(Edge::Bottom, 1, true, false).is_empty());
        assert_eq!(options.actions(Edge::Right, 0, true, false), [Action::Fit]);
    }

    #[test]
    fn legacy_status_preferences_migrate_to_bottom_widget_visibility() {
        let mut toolbar = Toolbar::default();
        toolbar.restore(
            &serde_json::json!({}),
            &serde_json::json!({
                "zoom": false,
                "graph_state": true,
                "cpu": true,
                "network": false
            }),
        );
        assert_eq!(toolbar.edge(Action::ZoomWidget), Edge::Bottom);
        assert_eq!(toolbar.edge(Action::CpuWidget), Edge::Bottom);
        assert!(!toolbar.visible(Action::ZoomWidget));
        assert!(toolbar.visible(Action::UnsavedWidget));
        assert!(toolbar.visible(Action::CpuWidget));
        assert!(!toolbar.visible(Action::NetworkWidget));

        toolbar.place(Action::CpuWidget, 1, None);
        let saved = toolbar.preferences();
        let mut restored = Toolbar::default();
        restored.restore(&saved, &serde_json::Value::Null);
        assert_eq!(restored.group(Action::CpuWidget), 1);
        assert!(restored.samples_status());
    }

    #[test]
    fn process_cpu_sampling_requires_the_cpu_widget_not_only_network() {
        let mut editor = Editor::new();
        editor.bars.status = true;
        editor.toolbar_options.set_visible(Action::CpuWidget, false);
        editor
            .toolbar_options
            .set_visible(Action::NetworkWidget, true);
        assert!(editor.system_status_requested());
        assert!(!editor.process_cpu_status_requested());

        editor.toolbar_options.set_visible(Action::CpuWidget, true);
        assert!(editor.process_cpu_status_requested());
    }

    #[test]
    fn bottom_status_widgets_show_icons_with_compact_values() {
        use orange_testkit::ui::text_center;

        let mut editor = Editor::new();
        let (mut host, _) = Host::new(orange_host::HostOptions::default()).unwrap();
        editor.open_untitled(&mut host, orange_host::new_document().unwrap());
        editor.set_system_status(SystemStatus {
            cpu_percent: Some(37.0),
            network_kib_per_second: Some([12, 5]),
        });
        for action in [
            Action::ZoomWidget,
            Action::UnsavedWidget,
            Action::CpuWidget,
            Action::NetworkWidget,
        ] {
            editor.toolbar_options.set_visible(action, true);
            editor.toolbar_options.set_edge(action, Edge::Bottom);
        }

        let ctx = egui::Context::default();
        icons::install(&ctx);
        let painted = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let captured = painted.clone();
        icons::set_command_painter(
            &ctx,
            Some(std::sync::Arc::new(move |_, _, icon, _| {
                if [icons::ZOOM, icons::SAVE].contains(&icon) {
                    captured.lock().unwrap().push(icon);
                    true
                } else {
                    false
                }
            })),
        );
        let output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1100.0, 72.0),
                )),
                ..Default::default()
            },
            |ui| editor.workspace_bar_with_commands(ui, &mut host),
        );

        let painted = painted.lock().unwrap();
        for icon in [icons::ZOOM, icons::SAVE] {
            assert!(painted.contains(&icon), "missing status icon {icon:?}");
        }
        assert!(text_center(&output.shapes, "100%").is_some());
        assert!(text_center(&output.shapes, "37%").is_some());
        assert!(text_center(&output.shapes, "↓12 ↑5").is_some());
        assert_eq!(Action::NetworkWidget.widget_width(), 76.0);
        output.drop_without_applying_deltas();
    }

    #[test]
    fn save_and_save_as_keep_separate_icons_when_the_toolbar_has_room() {
        let mut editor = Editor::new();
        editor.file_dialogs = true;
        let (mut host, _) = Host::new(orange_host::HostOptions::default()).unwrap();
        editor.open_untitled(&mut host, orange_host::new_document().unwrap());
        let ctx = egui::Context::default();
        icons::install(&ctx);
        let painted = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let captured = painted.clone();
        icons::set_command_painter(
            &ctx,
            Some(std::sync::Arc::new(move |_, rect, icon, _| {
                if icon == icons::SAVE || icon == icons::SAVE_AS {
                    captured.lock().unwrap().push((icon, rect));
                    true
                } else {
                    false
                }
            })),
        );
        ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1200.0, 64.0),
                )),
                ..Default::default()
            },
            |ui| editor.toolbar(ui, &mut host),
        )
        .drop_without_applying_deltas();
        let painted = painted.lock().unwrap();
        let save = painted
            .iter()
            .find(|(icon, _)| *icon == icons::SAVE)
            .unwrap()
            .1;
        let save_as = painted
            .iter()
            .find(|(icon, _)| *icon == icons::SAVE_AS)
            .unwrap()
            .1;
        assert!(save.right() < save_as.left() || save_as.right() < save.left());
    }

    #[test]
    fn top_toolbar_rejects_live_drag_in_both_directions() {
        let mut editor = Editor::new();
        let (mut host, _) = Host::new(orange_host::HostOptions::default()).unwrap();
        editor.open_untitled(&mut host, orange_host::new_document().unwrap());
        let ctx = egui::Context::default();
        let position = std::sync::Arc::new(std::sync::Mutex::new(None));
        let painted = position.clone();
        icons::set_command_painter(
            &ctx,
            Some(std::sync::Arc::new(move |_, rect, icon, _| {
                if icon == icons::FIT {
                    *painted.lock().unwrap() = Some(rect.center());
                }
                true
            })),
        );
        let mut frame = |editor: &mut Editor, events| {
            ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1100.0, 500.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| {
                    editor.toolbar(ui, &mut host);
                    editor.workspace_bar_with_commands(ui, &mut host);
                    editor.dock_layout(ui, &mut host);
                },
            )
            .drop_without_applying_deltas();
        };
        frame(&mut editor, vec![]);
        let from = position.lock().unwrap().unwrap();
        let to = egui::pos2(540.0, 483.0);
        for events in orange_testkit::ui::drag_frames(from, to) {
            frame(&mut editor, events);
        }
        assert_eq!(editor.toolbar_options.edge(Action::Fit), Edge::Top);
        editor.toolbar_options.set_edge(Action::Fit, Edge::Bottom);
        editor.toolbar_options.place(Action::Fit, 1, None);
        frame(&mut editor, vec![]);
        let from = position.lock().unwrap().unwrap();
        assert!((from.x - 550.0).abs() < 6.0, "bottom Center is at {from:?}");
        for events in orange_testkit::ui::drag_frames(from, egui::pos2(540.0, 18.0)) {
            frame(&mut editor, events);
        }
        assert_eq!(editor.toolbar_options.edge(Action::Fit), Edge::Bottom);
        frame(&mut editor, vec![]);
        let from = position.lock().unwrap().unwrap();
        let to = egui::pos2(15.0, 100.0);
        for events in orange_testkit::ui::drag_frames(from, to) {
            frame(&mut editor, events);
        }
        assert_eq!(editor.toolbar_options.edge(Action::Fit), Edge::Left);
    }

    #[test]
    fn top_toolbar_divider_stays_in_place_on_drag() {
        let mut editor = Editor::new();
        let (mut host, _) = Host::new(orange_host::HostOptions::default()).unwrap();
        editor.toolbar_options.place(Action::Divider, 0, None);
        editor.toolbar_options.set_visible(Action::Divider, true);
        let ctx = egui::Context::default();
        icons::install(&ctx);
        let mut frame = |editor: &mut Editor, events| {
            let mut end = egui::Pos2::ZERO;
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1200.0, 200.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| {
                    ui.spacing_mut().interact_size.y = 28.0;
                    ui.horizontal(|ui| {
                        let (_, commands) = editor.toolbar_groups(ui, &mut host, true, (0.0, 0));
                        end = commands.last().unwrap().rect.center() + egui::vec2(3.0, 0.0);
                    });
                },
            );
            let shapes = std::mem::take(&mut output.shapes);
            output.drop_without_applying_deltas();
            (end, shapes)
        };
        let (end, shapes) = frame(&mut editor, vec![]);
        let start = shapes
            .iter()
            .find_map(|clipped| match clipped.shape {
                egui::Shape::LineSegment { points: [a, b], .. }
                    if (a.x - b.x).abs() < 0.1 && (a.y - b.y).abs() >= 23.0 =>
                {
                    Some(a.lerp(b, 0.5))
                }
                _ => None,
            })
            .expect("rendered divider");
        for events in orange_testkit::ui::drag_frames(start, end) {
            frame(&mut editor, events);
        }
        assert_eq!(editor.toolbar_options.group(Action::Divider), 0);
    }

    #[test]
    fn narrow_toolbar_overflow_invokes_the_same_command_without_reordering() {
        use orange_testkit::ui::{click, text_center};

        let mut editor = Editor::new();
        let (mut host, _) = Host::new(orange_host::HostOptions::default()).unwrap();
        let ctx = egui::Context::default();
        icons::install(&ctx);
        let before = editor.toolbar_options.preferences();
        let snap = editor.canvas.snap;
        let overflow_id = std::cell::Cell::new(egui::Id::NULL);
        let mut frame = |events| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(250.0, 350.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| {
                    ui.spacing_mut().interact_size.y = 28.0;
                    ui.horizontal(|ui| {
                        let (focus, commands) =
                            editor.toolbar_groups(ui, &mut host, true, (54.0, 0));
                        overflow_id.set(commands.last().unwrap().id);
                        focus.finish(ui, &commands);
                    });
                },
            );
            let shapes = std::mem::take(&mut output.shapes);
            output.drop_without_applying_deltas();
            shapes
        };
        frame(vec![]);
        let shapes = frame(vec![]);
        let dots = shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                egui::Shape::Circle(dot) if (dot.radius - 1.25).abs() < 0.01 => Some(dot.center),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(dots.len(), 3);
        click(dots[1], egui::PointerButton::Primary, |events| {
            frame(events);
        });
        let command = text_center(&frame(vec![]), Action::Snap.title())
            .expect("snap can be reached on the overflow menu");
        click(command, egui::PointerButton::Primary, |events| {
            frame(events);
        });
        assert!(text_center(&frame(vec![]), Action::Snap.title()).is_none());
        let trigger = overflow_id.get();
        let key = |key| egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        ctx.memory_mut(|memory| memory.request_focus(trigger));
        frame(vec![key(egui::Key::Enter)]);
        let shapes = frame(vec![]);
        assert!(text_center(&shapes, Action::Snap.title()).is_some());
        let focused = ctx.memory(|memory| memory.focused());
        assert!(
            focused.is_some_and(|id| id != trigger),
            "{focused:?}, trigger {trigger:?}"
        );
        frame(vec![key(egui::Key::Escape)]);
        assert!(ctx.memory(|memory| memory.has_focus(trigger)));
        assert!(text_center(&frame(vec![]), Action::Snap.title()).is_none());
        assert_ne!(editor.canvas.snap, snap);
        assert_eq!(editor.toolbar_options.preferences(), before);
    }

    #[test]
    fn toolbar_settings_and_preview_use_the_toolbar_command_painter() {
        let mut editor = Editor::new();
        let (mut host, _) = Host::new(orange_host::HostOptions::default()).unwrap();
        let ctx = egui::Context::default();
        icons::install(&ctx);
        let painted = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let capture = painted.clone();
        icons::set_command_painter(
            &ctx,
            Some(std::sync::Arc::new(move |painter, rect, icon, _| {
                capture
                    .lock()
                    .unwrap()
                    .push((icon, painter.layer_id().order, rect.size()));
                true
            })),
        );

        let render = |draw: &mut dyn FnMut(&mut egui::Ui)| {
            ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1000.0, 850.0),
                    )),
                    ..Default::default()
                },
                draw,
            )
            .drop_without_applying_deltas();
            std::mem::take(&mut *painted.lock().unwrap())
        };
        let toolbar = render(&mut |ui| editor.toolbar(ui, &mut host));
        let settings = render(&mut |ui| editor.toolbar_options(ui, true));
        for icon in [icons::GROUP, icons::UNGROUP, icons::ARRANGE, icons::SNAP] {
            assert!(
                toolbar
                    .iter()
                    .any(|entry| entry.0 == icon && entry.2 == egui::Vec2::splat(16.0))
            );
            assert!(
                settings
                    .iter()
                    .any(|entry| entry.0 == icon && entry.2 == egui::Vec2::splat(16.0))
            );
        }
        let preview = render(&mut |ui| {
            editor.toolbar_drag_preview(ui, Action::Snap, egui::pos2(150.0, 150.0));
        });
        assert_eq!(
            preview,
            [(icons::SNAP, egui::Order::Tooltip, egui::Vec2::splat(16.0))]
        );
    }

    #[test]
    fn bottom_widget_can_be_dragged_between_settings_groups() {
        let mut editor = Editor::new();
        editor.toolbar_options.customize_edge = Some(Edge::Bottom);
        let ctx = egui::Context::default();
        icons::install(&ctx);
        let render = |editor: &mut Editor, events| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1000.0, 900.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| {
                    egui::ScrollArea::vertical()
                        .max_height(850.0)
                        .show(ui, |ui| editor.toolbar_options(ui, true));
                },
            );
            let shapes = std::mem::take(&mut output.shapes);
            output.drop_without_applying_deltas();
            shapes
        };
        let shapes = render(&mut editor, vec![]);
        let title = Action::ZoomWidget.title();
        let label = shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Text(text) if text.galley.text() == title => Some(text),
                _ => None,
            })
            .expect("zoom widget row is visible");
        let row_y = label.pos.y + label.galley.size().y * 0.5;
        let grip = shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Text(text)
                    if text.galley.text() == icons::DRAG.to_string()
                        && (text.pos.y + text.galley.size().y * 0.5 - row_y).abs() < 2.0 =>
                {
                    Some(text.pos + text.galley.size() * 0.5)
                }
                _ => None,
            })
            .expect("zoom row has a drag grip");
        let center = shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Text(text) if text.galley.text() == t("toolbar-center") => {
                    Some(text.pos + text.galley.size() * 0.5)
                }
                _ => None,
            })
            .expect("center group is visible");
        let target = center + egui::vec2(220.0, 5.0);
        for events in
            orange_testkit::ui::staged_drag_frames(grip, grip + egui::vec2(12.0, 0.0), target)
        {
            render(&mut editor, events);
        }
        assert_eq!(editor.toolbar_options.group(Action::ZoomWidget), 1);
        assert_eq!(
            editor.toolbar_options.edge(Action::ZoomWidget),
            Edge::Bottom
        );
    }

    #[test]
    fn dragging_commands_and_spacing_uses_the_same_preview_and_drop_target() {
        for action in [Action::New, Action::Fixed, Action::Spacer, Action::Divider] {
            assert_toolbar_item_drags_to_center(action);
        }
    }

    fn assert_toolbar_item_drags_to_center(action: Action) {
        let mut editor = Editor::new();
        editor.file_dialogs = true;
        if action.spacing().is_some() {
            editor.toolbar_options.place(action, 0, Some(Action::New));
            editor.toolbar_options.set_visible(action, true);
        }
        let ctx = egui::Context::default();
        icons::install(&ctx);
        let frame = |editor: &mut Editor, events| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(680.0, 900.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| {
                    egui::ScrollArea::vertical()
                        .max_height(760.0)
                        .show(ui, |ui| editor.toolbar_options(ui, true));
                },
            );
            let shapes = std::mem::take(&mut output.shapes);
            output.drop_without_applying_deltas();
            shapes
        };
        frame(&mut editor, vec![]);
        let shapes = frame(&mut editor, vec![]);
        let at = |label: &str| {
            orange_testkit::ui::label_centers(&shapes, label)
                .next()
                .unwrap()
        };
        let grip = at(&icons::DRAG.to_string());
        let center = at(t("toolbar-center"));
        let target = center + egui::vec2(180.0, 3.0);
        let mut saw_preview = false;
        let mut saw_drop_marker = false;
        for (step, events) in
            orange_testkit::ui::staged_drag_frames(grip, grip + egui::vec2(12.0, 0.0), target)
                .into_iter()
                .enumerate()
        {
            let shapes = frame(&mut editor, events);
            if step == 3 {
                saw_preview = shapes
                    .iter()
                    .filter(|shape| {
                        matches!(&shape.shape,
                            egui::Shape::Text(text) if text.galley.text() == action.title()
                        )
                    })
                    .count()
                    >= 2;
                saw_drop_marker = shapes.iter().any(|shape| {
                    let egui::Shape::LineSegment {
                        points: [a, b],
                        stroke,
                    } = &shape.shape
                    else {
                        return false;
                    };
                    b.x - a.x > 200.0
                        && a.y == b.y
                        && stroke.width == 2.0
                        && [a, b].into_iter().all(|end| {
                            shapes.iter().any(|shape| {
                                matches!(&shape.shape, egui::Shape::Circle(cap)
                                if cap.center == *end && cap.fill == stroke.color)
                            })
                        })
                });
            }
        }
        assert!(saw_preview, "the command label follows the pointer");
        assert!(
            saw_drop_marker,
            "the insertion marker follows the target row"
        );
        assert_eq!(editor.toolbar_options.group(action), 1);
        let mut restored = Editor::new();
        restored.restore_preferences(&editor.preferences());
        assert_eq!(restored.toolbar_options.group(action), 1);
    }

    #[test]
    fn removing_a_spacer_from_the_row_menu_stays_removed() {
        let mut editor = Editor::new();
        editor
            .toolbar_options
            .place(Action::Spacer, 0, Some(Action::New));
        editor.toolbar_options.set_visible(Action::Spacer, true);
        let ctx = egui::Context::default();
        icons::install(&ctx);
        let mut frame = |events| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    events,
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(820.0, 900.0),
                    )),
                    ..Default::default()
                },
                |ui| editor.toolbar_options(ui, true),
            );
            let shapes = std::mem::take(&mut output.shapes);
            output.drop_without_applying_deltas();
            shapes
        };
        let text_at = |shapes: Vec<egui::epaint::ClippedShape>, label: &str| {
            shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    egui::Shape::Text(text) if text.galley.text().contains(label) => {
                        Some(text.pos + text.galley.rect.center().to_vec2())
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("missing {label}"))
        };
        let event = |pos, button, pressed| egui::Event::PointerButton {
            pos,
            button,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        frame(vec![]);
        let spacer = text_at(frame(vec![]), Action::Spacer.title());
        let mut click = |pos, button| {
            frame(vec![
                egui::Event::PointerMoved(pos),
                event(pos, button, true),
            ]);
            frame(vec![event(pos, button, false)]);
            frame(vec![])
        };
        let menu = click(spacer, egui::PointerButton::Secondary);
        let remove = text_at(menu, t("bar-remove-spacing"));
        click(remove, egui::PointerButton::Primary);
        assert!(!editor.toolbar_options.visible(Action::Spacer));
    }

    #[test]
    fn toolbar_migrates_groups_and_round_trips_individual_settings() {
        let mut editor = Editor::new();
        editor.restore_preferences(
            &serde_json::json!({"version": 1, "bars": {"file": false}, "corner_radius": 0}),
        );
        assert!(!editor.toolbar_options.visible(Action::Save));
        assert!(editor.toolbar_options.visible(Action::Undo));
        assert_eq!(editor.corners.docks, 0);
        assert_eq!(editor.corners.windows, Some(0));
        editor.corners.menus = Some(9);
        editor.toolbar_options.set_visible(Action::Save, true);
        editor.toolbar_options.set_visible(Action::Run, false);
        editor.toolbar_options.order.swap(2, 0);

        let mut restored = Editor::new();
        restored.restore_preferences(&editor.preferences());
        assert_eq!(restored.toolbar_options.order[0], Action::Save);
        assert!(restored.toolbar_options.visible(Action::Save));
        assert!(!restored.toolbar_options.visible(Action::Run));
        assert_eq!(restored.corners.menus, Some(9));
        assert_eq!(restored.corners.controls, Some(0));
        restored.toolbar_options.place(Action::Run, 1, None);
        restored
            .toolbar_options
            .place(Action::Spacer, 2, Some(Action::Check));
        restored.toolbar_options.set_visible(Action::Spacer, true);
        editor.restore_preferences(&restored.preferences());
        assert_eq!(editor.toolbar_options.group(Action::Run), 1);
        assert_eq!(
            editor.toolbar_options.actions(Edge::Top, 2, true, false),
            [Action::Spacer, Action::Check]
        );
    }
}
