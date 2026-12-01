//! Workspace tool placement, independent of the graph document.
use super::*;
use crate::bar_spacing::{Spacing, SpacingLabels};
use orange_ui_controls::toolbar::{self, Edge, ToolbarFocus};
use serde_json::{Value as Json, json};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tool {
    Nodes,
    Properties,
    Variables,
    Types,
    Connections,
    GraphInfo,
    Problems,
    Log,
}

impl Tool {
    const ALL: [Self; 8] = [
        Self::Nodes,
        Self::Properties,
        Self::Variables,
        Self::Types,
        Self::Connections,
        Self::GraphInfo,
        Self::Problems,
        Self::Log,
    ];

    fn key(self) -> &'static str {
        match self {
            Self::Nodes => "nodes",
            Self::Properties => "properties",
            Self::Variables => "variables",
            Self::Types => "types",
            Self::Connections => "connections",
            Self::GraphInfo => "graph-info",
            Self::Problems => "problems",
            Self::Log => "log",
        }
    }

    fn icon(self) -> char {
        match self {
            Self::Nodes => icons::ARRANGE,
            Self::Properties => icons::PROPERTIES,
            Self::Variables => icons::VARIABLE,
            Self::Types => icons::TYPES,
            Self::Connections => icons::CONNECTIONS,
            Self::GraphInfo => icons::INFO,
            Self::Problems => icons::ERROR,
            Self::Log => icons::RUN_LOG,
        }
    }

    const CATALOGUE: [Self; 4] = [Self::Nodes, Self::Variables, Self::Types, Self::Connections];

    fn tab(self) -> Option<Tab> {
        match self {
            Self::Nodes => Some(Tab::Nodes),
            Self::Variables => Some(Tab::Variables),
            Self::Types => Some(Tab::Types),
            Self::Connections => Some(Tab::Connections),
            _ => None,
        }
    }

    fn read(value: &Json) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|tool| value.as_str() == Some(tool.key()))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DockItem {
    Tool(Tool),
    Spacing { kind: Spacing, id: u32 },
}

impl DockItem {
    fn preference(self) -> Json {
        match self {
            Self::Tool(tool) => json!(tool.key()),
            Self::Spacing { kind, id } => json!({"spacing": kind.key(), "id": id}),
        }
    }

    fn read(value: &Json) -> Option<Self> {
        if let Some(tool) = Tool::read(value) {
            return Some(Self::Tool(tool));
        }
        let kind = value["spacing"].as_str().and_then(Spacing::read)?;
        let id = u32::try_from(value["id"].as_u64()?).ok()?;
        Some(Self::Spacing { kind, id })
    }
}

const AREA_LABELS: [&str; 4] = [
    "dock-left",
    "dock-right",
    "dock-bottom-left",
    "dock-bottom-right",
];
const RAIL: f32 = 30.0;
const DOCK_DROP_HIT_SLOP: f32 = 8.0;

fn dock_drop_bounds(target: egui::Rect, clip: egui::Rect) -> egui::Rect {
    target.expand(DOCK_DROP_HIT_SLOP).intersect(clip)
}

fn dock_marker_y(bounds: egui::Rect, y: f32) -> f32 {
    let inset = 2.0_f32.min(bounds.height().max(0.0) * 0.5);
    y.clamp(bounds.top() + inset, bounds.bottom() - inset)
}
pub(super) use orange_ui_controls::docking::Splitter as DockSplitter;

fn dock_insertion_before(
    area: usize,
    pointer: egui::Pos2,
    slots: &[(DockItem, egui::Rect)],
    dock: &Dock,
) -> Option<DockItem> {
    toolbar::insertion(
        slots
            .iter()
            .copied()
            .filter(|(item, _)| dock.item_area(*item) == Some(area)),
        egui::Direction::TopDown,
        pointer,
    )
    .map(|(item, _)| item)
}

pub(super) use orange_ui_controls::navigation::inset_scrollbar as workspace_scroll;

#[derive(Clone, Debug)]
pub(super) struct Dock {
    items: [Vec<DockItem>; 4],
    active: [Option<Tool>; 4],
    sizes: [f32; 3],
    hidden: Vec<Tool>,
    pub(super) names: bool,
    tab: Tab,
    next_spacing_id: u32,
}

impl Default for Dock {
    fn default() -> Self {
        Self {
            items: [
                Tool::CATALOGUE.into_iter().map(DockItem::Tool).collect(),
                vec![DockItem::Tool(Tool::Properties)],
                vec![DockItem::Tool(Tool::GraphInfo)],
                vec![DockItem::Tool(Tool::Problems), DockItem::Tool(Tool::Log)],
            ],
            active: [Some(Tool::Nodes), Some(Tool::Properties), None, None],
            sizes: [280.0, 280.0, 170.0],
            hidden: Vec::new(),
            names: false,
            tab: Tab::Nodes,
            next_spacing_id: 0,
        }
    }
}

impl Dock {
    fn area(&self, tool: Tool) -> Option<usize> {
        self.item_area(DockItem::Tool(tool))
    }

    fn item_area(&self, item: DockItem) -> Option<usize> {
        self.items.iter().position(|items| items.contains(&item))
    }

    fn visible(&self, tool: Tool) -> bool {
        self.active.contains(&Some(tool))
    }

    fn show(&mut self, tool: Tool, visible: bool) {
        if visible && self.hidden.contains(&tool) {
            return;
        }
        let Some(area) = self.area(tool) else {
            return;
        };
        if visible || self.active[area] == Some(tool) {
            self.active[area] = visible.then_some(tool);
        }
    }

    fn hide(&mut self, tool: Tool) {
        self.show(tool, false);
        if !self.hidden.contains(&tool) {
            self.hidden.push(tool);
        }
    }

    fn move_tool(&mut self, tool: Tool, destination: usize, before: Option<Tool>) {
        self.move_item(
            DockItem::Tool(tool),
            destination,
            before.map(DockItem::Tool),
        );
    }

    fn move_item(&mut self, item: DockItem, destination: usize, before: Option<DockItem>) {
        if before == Some(item) || destination >= self.items.len() {
            return;
        }
        let Some(source) = self.item_area(item) else {
            return;
        };
        if let DockItem::Tool(tool) = item {
            self.show(tool, false);
        }
        self.items[source].retain(|current| *current != item);
        let Some(items) = self.items.get_mut(destination) else {
            return;
        };
        let index = before
            .and_then(|target| items.iter().position(|current| *current == target))
            .unwrap_or(items.len());
        items.insert(index, item);
        if let DockItem::Tool(tool) = item {
            self.hidden.retain(|hidden| *hidden != tool);
            self.active[destination] = Some(tool);
        }
    }

    fn add_spacing(&mut self, kind: Spacing, area: usize) -> bool {
        let Some(next_id) = self.next_spacing_id.checked_add(1) else {
            return false;
        };
        let Some(items) = self.items.get_mut(area) else {
            return false;
        };
        items.push(DockItem::Spacing {
            kind,
            id: self.next_spacing_id,
        });
        self.next_spacing_id = next_id;
        true
    }

    fn remove_spacing(&mut self, item: DockItem) {
        if matches!(item, DockItem::Spacing { .. }) {
            for items in &mut self.items {
                items.retain(|current| *current != item);
            }
        }
    }

    pub(super) fn preferences(&self) -> Json {
        let items = self.items.each_ref().map(|items| {
            items
                .iter()
                .copied()
                .map(DockItem::preference)
                .collect::<Vec<_>>()
        });
        json!({"tools": items, "active": self.active.map(|tool| tool.map(Tool::key)), "sizes": self.sizes, "names": self.names, "hidden": self.hidden.iter().map(|tool| tool.key()).collect::<Vec<_>>() })
    }

    pub(super) fn restore(&mut self, value: &Json) {
        let Some(groups) = value["tools"].as_array().filter(|groups| groups.len() == 4) else {
            return;
        };
        let defaults = Self::default();
        let mut seen = Vec::new();
        let mut next_spacing_id = 0;
        self.items = std::array::from_fn(|area| {
            groups[area]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(DockItem::read)
                .filter(|item| {
                    if seen.contains(item) {
                        return false;
                    }
                    if let DockItem::Spacing { id, .. } = item {
                        next_spacing_id = next_spacing_id.max(id.saturating_add(1));
                    }
                    seen.push(*item);
                    true
                })
                .collect()
        });
        self.next_spacing_id = next_spacing_id;
        for (area, items) in defaults.items.iter().enumerate() {
            self.items[area].extend(items.iter().copied().filter(|item| !seen.contains(item)));
        }
        self.names = value["names"].as_bool().unwrap_or(false);
        self.hidden = value["hidden"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Tool::read)
            .collect();
        self.active = std::array::from_fn(|area| {
            Tool::read(&value["active"][area]).filter(|tool| {
                self.items[area].contains(&DockItem::Tool(*tool)) && !self.hidden.contains(tool)
            })
        });
        for (index, size) in self.sizes.iter_mut().enumerate() {
            *size = value["sizes"][index]
                .as_f64()
                .filter(|size| (70.0..=1600.0).contains(size))
                .map_or(defaults.sizes[index], |size| size as f32);
        }
    }
}

impl Editor {
    fn sync_visibility(dock: &mut Dock, panels: Panels, log_events: bool, tab: Tab) {
        if !panels.nodes {
            for tool in Tool::CATALOGUE {
                dock.show(tool, false);
            }
        } else if dock.tab != tab || !Tool::CATALOGUE.into_iter().any(|tool| dock.visible(tool)) {
            let visible_icons = Tool::CATALOGUE
                .into_iter()
                .filter(|tool| !dock.hidden.contains(tool));
            let tool = visible_icons
                .clone()
                .find(|tool| tool.tab() == Some(tab))
                .or_else(|| visible_icons.into_iter().next());
            if let Some(tool) = tool {
                dock.show(tool, true);
            }
        }
        dock.tab = tab;
        dock.show(Tool::Properties, panels.properties);
        if panels.log {
            let requested = if log_events {
                Tool::Log
            } else {
                Tool::Problems
            };
            dock.show(requested, true);
        } else {
            dock.show(Tool::Log, false);
            dock.show(Tool::Problems, false);
        }
    }

    pub(super) fn dock_preferences(&self) -> Json {
        let mut dock = self.dock.clone();
        Self::sync_visibility(&mut dock, self.panels, self.log_events, self.tab);
        dock.preferences()
    }

    fn remember_catalogue_tool(&mut self, tool: Tool) {
        if let Some(tab) = tool.tab() {
            self.tab = tab;
            self.preferred_tab = tab;
            self.dock.tab = tab;
            self.catalogue.reset_current();
        }
    }

    fn move_dock_tool(&mut self, tool: Tool, area: usize, before: Option<Tool>) {
        self.dock.move_tool(tool, area, before);
        self.remember_catalogue_tool(tool);
        self.sync_panels_from_dock();
    }

    fn sync_panels_from_dock(&mut self) {
        self.panels.nodes = Tool::CATALOGUE
            .into_iter()
            .any(|tool| self.dock.visible(tool));
        self.panels.properties = self.dock.visible(Tool::Properties);
        let log = self.dock.visible(Tool::Log);
        let problems = self.dock.visible(Tool::Problems);
        self.panels.log = log || problems;
        if log != problems {
            self.log_events = log;
        }
    }

    pub(super) fn restore_dock(&mut self, value: &Json) {
        if value["tools"]
            .as_array()
            .is_some_and(|groups| groups.len() == 4)
        {
            self.dock.restore(value);
            self.dock.tab = self.tab;
            self.sync_panels_from_dock();
        }
    }

    pub(super) fn dock_layout(&mut self, ui: &mut egui::Ui, host: &mut Host) -> Vec<DockSplitter> {
        Self::sync_visibility(&mut self.dock, self.panels, self.log_events, self.tab);
        self.sync_panels_from_dock();
        let reorder = toolbar::Reorder::new(ui.scope_id().with("dock-reorder"));
        use orange_ui_controls::docking::{self, Region};
        let mut slots = Vec::new();
        let layout = docking::show(
            ui,
            egui::Id::unique("orange-dock"),
            if self.dock.names { 112.0 } else { RAIL },
            self.dock.active,
            self.dock.sizes,
            |ui, region| match region {
                Region::Rail(area) => {
                    if area < 2 {
                        let edge = if area == 0 { Edge::Left } else { Edge::Right };
                        self.side_toolbar_commands(ui, host, edge);
                    }
                    self.dock_tabs(ui, area, &mut slots, &reorder);
                }
                Region::Tool(tool) => self.dock_surface(ui, host, tool),
            },
        );
        self.dock_drop(ui, layout.targets, layout.rails, &slots, &reorder);
        layout.splitters
    }

    pub(super) fn resize_docks(&mut self, ui: &egui::Ui, splitters: Vec<DockSplitter>) {
        for (area, edge, min, max) in splitters {
            let id = ui.scope_id().with(("dock-resize", area));
            let inward = match area {
                0 => -egui::Vec2::X,
                1 => egui::Vec2::X,
                _ => egui::Vec2::Y,
            };
            let response =
                orange_ui_controls::navigation::splitter(ui, id, edge, inward, t("dock-resize"));
            let origin_id = id.with("origin");
            if response.has_focus() {
                let (back, forward) = if area == 2 {
                    (egui::Key::ArrowUp, egui::Key::ArrowDown)
                } else {
                    (egui::Key::ArrowLeft, egui::Key::ArrowRight)
                };
                let steps = ui.input_mut(|input| {
                    i8::from(input.consume_key(egui::Modifiers::NONE, forward))
                        - i8::from(input.consume_key(egui::Modifiers::NONE, back))
                });
                if steps != 0 {
                    let direction = if area == 0 { 1.0 } else { -1.0 };
                    self.dock.sizes[area] = (self.dock.sizes[area].clamp(min, max)
                        + 12.0 * f32::from(steps) * direction)
                        .clamp(min, max);
                    ui.request_repaint();
                }
            }
            if response.drag_started() {
                let shown = self.dock.sizes[area];
                let axis = usize::from(area == 2);
                if let Some(press) = ui.input(|input| input.pointer.press_origin()) {
                    ui.ctx().data_mut(|data| {
                        data.insert_temp(origin_id, (press[axis], shown.clamp(min, max)))
                    });
                }
            }
            if (response.dragged() || response.drag_stopped())
                && let Some(pointer) = response.interact_pointer_pos()
                && let Some((press, initial)) =
                    ui.ctx().data(|data| data.get_temp::<(f32, f32)>(origin_id))
            {
                let delta = pointer[usize::from(area == 2)] - press;
                let size = (initial + if area == 0 { delta } else { -delta }).clamp(min, max);
                if self.dock.sizes[area] != size {
                    self.dock.sizes[area] = size;
                    ui.request_repaint();
                }
            }
        }
    }

    fn dock_tabs(
        &mut self,
        ui: &mut egui::Ui,
        area: usize,
        slots: &mut Vec<(DockItem, egui::Rect)>,
        reorder: &toolbar::Reorder,
    ) {
        let mut items = self.dock.items[area]
            .iter()
            .copied()
            .filter(|item| match item {
                DockItem::Tool(tool) => !self.dock.hidden.contains(tool),
                DockItem::Spacing { .. } => true,
            })
            .collect::<Vec<_>>();
        if area >= 2 {
            items.reverse();
        }
        let scope = ui.scope_id();
        let tool_id = |tool: Tool| scope.with(("dock-tool", tool.key()));
        let tool_ids = items
            .iter()
            .filter_map(|item| match item {
                DockItem::Tool(tool) => Some(tool_id(*tool)),
                DockItem::Spacing { .. } => None,
            })
            .collect::<Vec<_>>();
        let mut focus = ToolbarFocus::for_items(ui, scope.with("rail-focus"), &tool_ids);
        let mut responses = Vec::new();
        let mut removed = None;
        let flexible_count = items
            .iter()
            .filter(|item| {
                matches!(
                    item,
                    DockItem::Spacing {
                        kind: Spacing::Flexible,
                        ..
                    }
                )
            })
            .count();
        let fixed_height = items
            .iter()
            .map(|item| match item {
                DockItem::Tool(_) => 26.0,
                DockItem::Spacing { kind, .. } => kind.extent(0.0).max(Spacing::MIN_DRAG_EXTENT),
            })
            .sum::<f32>()
            + ui.spacing().item_spacing.y * items.len().saturating_sub(1) as f32;
        let flexible = ((ui.available_height() - fixed_height).max(0.0)
            / flexible_count.max(1) as f32)
            .max(0.0);
        for item in items {
            if let DockItem::Spacing { kind, id } = item {
                let response = ui
                    .push_id(("dock-spacing", id), |ui| {
                        kind.drag_handle(
                            ui,
                            Edge::Left,
                            ui.available_width(),
                            flexible + Spacing::MIN_DRAG_EXTENT,
                            t(kind.key()),
                        )
                    })
                    .inner;
                slots.push((item, response.rect));
                reorder.source(&response, item);
                response.context_menu(|ui| {
                    if crate::menu::menu_item(
                        ui,
                        t("bar-remove-spacing"),
                        Some(icons::DELETE),
                        true,
                    )
                    .clicked()
                    {
                        self.dock.remove_spacing(item);
                        ui.close();
                    }
                });
                continue;
            }
            let DockItem::Tool(tool) = item else {
                continue;
            };
            let active = self.dock.active[area] == Some(tool);
            let label = match tool {
                Tool::Nodes => format!(
                    "{} ({})",
                    t(tool.key()),
                    self.canvas.keys.label("left-panel")
                ),
                Tool::Properties => format!(
                    "{} ({})",
                    t(tool.key()),
                    self.canvas.keys.label("right-panel")
                ),
                _ => t(tool.key()).to_owned(),
            };
            let response = toolbar::rail_button(
                ui,
                tool_id(tool),
                active,
                self.dock.names.then(|| t(tool.key())),
                focus.sense_for(true, egui::Sense::click_and_drag()),
                |ui, rect, ink| icons::paint_command(ui, rect, tool.icon(), ink),
            );
            response.widget_info(|| {
                egui::WidgetInfo::selected(egui::Role::Button, true, active, t(tool.key()))
            });
            let response = response.on_hover_text(label);
            slots.push((item, response.rect));
            reorder.source(&response, item);
            if response.clicked() {
                self.dock.show(tool, !active);
                if !active {
                    self.remember_catalogue_tool(tool);
                }
                self.sync_panels_from_dock();
            }
            orange_ui_controls::overlay::secondary_context_menu(
                ui,
                &response,
                response.id.with("context"),
                |ui| {
                    ui.set_width(ui.available_width().min(190.0));
                    ui.spacing_mut().item_spacing.y = 0.0;
                    if crate::menu::menu_item(ui, t("dock-hide-icon"), Some(icons::CLOSE), true)
                        .clicked()
                    {
                        self.dock.hide(tool);
                        self.sync_panels_from_dock();
                        removed = Some(responses.len());
                        ui.close();
                    }
                    ui.checkbox(&mut self.dock.names, t("dock-show-names"));
                    self.dock_add_menu(ui, area);
                    self.dock_add_spacing_menu(ui, area);
                    ui.add_space(4.0);
                    for (destination, label) in AREA_LABELS.into_iter().enumerate() {
                        if crate::menu::menu_item(ui, t(label), None, destination != area).clicked()
                        {
                            self.move_dock_tool(tool, destination, None);
                            removed = Some(responses.len());
                            ui.close();
                        }
                    }
                },
            );
            responses.push(response);
        }
        if let Some(index) = removed {
            responses.remove(index).surrender_focus();
            if let Some(next) = responses.get(index.min(responses.len().saturating_sub(1))) {
                next.request_focus();
            }
        }
        focus.finish_vertical(ui, &responses);
        let rest = ui.available_rect_before_wrap().intersect(ui.clip_rect());
        if rest.is_positive() {
            let sense = if responses.is_empty() {
                egui::Sense::click()
            } else {
                egui::Sense::CLICK
            };
            let empty = ui
                .interact(rest, scope.with("empty-rail"), sense)
                .accessible_name(t("dock-add-icon"));
            if responses.is_empty() && removed.is_some() {
                empty.request_focus();
            }
            orange_ui_controls::overlay::context_menu(ui, &empty, empty.id.with("context"), |ui| {
                ui.set_width(ui.available_width().min(190.0));
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.checkbox(&mut self.dock.names, t("dock-show-names"));
                self.dock_add_menu(ui, area);
                self.dock_add_spacing_menu(ui, area);
            });
        }
    }

    fn dock_add_menu(&mut self, ui: &mut egui::Ui, area: usize) {
        let available = |dock: &Dock, tool| dock.hidden.contains(&tool);
        let enabled = Tool::ALL
            .into_iter()
            .any(|tool| available(&self.dock, tool));
        crate::menu::submenu(ui, t("dock-add-icon"), 170.0, enabled, |ui| {
            for tool in Tool::ALL {
                if available(&self.dock, tool)
                    && crate::menu::menu_item(ui, t(tool.key()), Some(tool.icon()), true).clicked()
                {
                    self.move_dock_tool(tool, area, None);
                    orange_ui_controls::overlay::close(
                        ui,
                        orange_ui_controls::overlay::MenuCloseBehavior::CloseAll,
                    );
                    break;
                }
            }
        });
    }

    fn dock_add_spacing_menu(&mut self, ui: &mut egui::Ui, area: usize) {
        crate::menu::submenu(ui, t("toolbar-add-spacing"), 190.0, true, |ui| {
            for kind in Spacing::ALL {
                if crate::menu::menu_item(ui, t(kind.add_key()), None, true).clicked() {
                    self.dock.add_spacing(kind, area);
                    orange_ui_controls::overlay::close(
                        ui,
                        orange_ui_controls::overlay::MenuCloseBehavior::CloseAll,
                    );
                    break;
                }
            }
        });
    }

    fn dock_drop(
        &mut self,
        ui: &mut egui::Ui,
        targets: [egui::Rect; 4],
        rails: [egui::Rect; 4],
        slots: &[(DockItem, egui::Rect)],
        reorder: &toolbar::Reorder,
    ) {
        let Some((item, pointer)) = reorder.hover::<DockItem>(ui) else {
            return;
        };
        self.dock_drag_preview(ui, *item, pointer);
        let clip = ui.clip_rect();
        let candidates = rails
            .into_iter()
            .enumerate()
            .map(|(area, target)| ((area, target, true), dock_drop_bounds(target, clip)))
            .chain(
                targets
                    .into_iter()
                    .enumerate()
                    .map(|(area, target)| ((area, target, false), dock_drop_bounds(target, clip))),
            );
        let Some(((area, target, over_rail), hit_bounds)) =
            toolbar::target_at(ui, pointer, candidates)
        else {
            return;
        };
        let before = over_rail
            .then(|| dock_insertion_before(area, pointer, slots, &self.dock))
            .flatten();
        let marker = ui.scope_id().with(("dock-drop", area));
        if !over_rail {
            toolbar::Marker::Outline.paint(ui, marker, ui.clip_rect(), target.shrink(1.0));
        } else {
            let area_slots = slots
                .iter()
                .filter(|(slot, _)| self.dock.item_area(*slot) == Some(area))
                .collect::<Vec<_>>();
            let y = before
                .and_then(|item| {
                    area_slots
                        .iter()
                        .find(|(slot, _)| *slot == item)
                        .map(|(_, rect)| rect.top())
                })
                .or_else(|| {
                    area_slots
                        .iter()
                        .map(|(_, rect)| rect.bottom())
                        .max_by(f32::total_cmp)
                })
                .unwrap_or(pointer.y);
            let y = dock_marker_y(rails[area], y);
            toolbar::Marker::CappedLine.paint(
                ui,
                marker,
                rails[area],
                egui::Rect::from_min_max(
                    egui::pos2(rails[area].left() + 5.0, y),
                    egui::pos2(rails[area].right() - 5.0, y),
                ),
            );
        }
        if let Some(item) = reorder.release::<DockItem>(ui, hit_bounds) {
            self.dock.move_item(*item, area, before);
            if let DockItem::Tool(tool) = *item {
                self.remember_catalogue_tool(tool);
                self.sync_panels_from_dock();
            }
            ui.ctx().request_repaint();
        }
    }

    fn dock_drag_preview(&self, ui: &mut egui::Ui, item: DockItem, pointer: egui::Pos2) {
        let (label, icon, spacing) = match item {
            DockItem::Tool(tool) => (t(tool.key()), Some(tool.icon()), None),
            DockItem::Spacing { kind, .. } => (t(kind.key()), None, Some(kind)),
        };
        toolbar::preview(
            ui,
            ui.scope_id().with("dock-drag-preview"),
            pointer,
            self.corners.docks,
            label,
            |ui, rect, ink| {
                if let Some(kind) = spacing {
                    kind.paint(ui, rect, Edge::Left);
                }
                if let Some(icon) = icon {
                    icons::paint_command(ui, rect, icon, ink);
                }
            },
        );
    }

    fn dock_surface(&mut self, ui: &mut egui::Ui, host: &mut Host, tool: Tool) {
        let tokens = orange_ui_controls::UiTokens::for_surface(ui, Surface::Panel);
        orange_ui_controls::layout::island(tokens, self.corners.docks).show(ui, |ui| {
            ui.set_clip_rect(ui.clip_rect().intersect(ui.max_rect()));
            let assigned_size = ui.available_size();
            ui.set_max_size(assigned_size);
            ui.set_min_size(assigned_size);
            if tool != Tool::GraphInfo {
                ui.strong(t(tool.key()));
                ui.add_space(4.0);
            }
            self.dock_content(ui, host, tool);
        });
    }

    fn dock_content(&mut self, ui: &mut egui::Ui, host: &mut Host, tool: Tool) {
        ui.style_mut().spacing.scroll = workspace_scroll();
        match tool {
            Tool::Nodes => self.node_catalogue(ui, host),
            Tool::Variables => self.variables_tab(ui, host),
            Tool::Types => self.types_tab(ui, host),
            Tool::Connections => self.connections_tab(ui, host),
            Tool::Properties => self.right_panel(ui, host),
            Tool::Log | Tool::Problems => {
                let previous = std::mem::replace(&mut self.log_events, tool == Tool::Log);
                self.log_panel(ui);
                self.log_events = previous;
            }
            Tool::GraphInfo => {
                ui.strong(t("graph-info"));
                if let Some(path) = self.path().filter(|path| !path.is_empty()) {
                    let name = std::path::Path::new(path)
                        .file_name()
                        .map_or_else(|| path.into(), std::ffi::OsStr::to_string_lossy);
                    ui.add(egui::Label::new(name).truncate())
                        .on_hover_text(path);
                }
                ui.label(t(if self.is_running() {
                    "running"
                } else if self.document.is_some() {
                    "stopped"
                } else {
                    "no-graph"
                }));
                if self.is_unsaved() {
                    ui.weak(t("unsaved"));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_icon_moves_and_restores_a_hidden_tool_through_a_bounded_submenu() {
        use orange_testkit::ui::{click, text_center};
        let ctx = egui::Context::default();
        let mut editor = Editor::new();
        editor.dock.hide(Tool::Types);
        let mut frame = |events| {
            let output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(760.0, 480.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| {
                    ui.set_width(30.0);
                    let anchor = ui.allocate_response(egui::vec2(30.0, 30.0), egui::Sense::click());
                    orange_ui_controls::overlay::context_menu(
                        ui,
                        &anchor,
                        egui::Id::unique("add-icons-test"),
                        |ui| {
                            ui.set_width(170.0);
                            editor.dock_add_menu(ui, 1);
                        },
                    );
                },
            );
            let add = text_center(&output.shapes, t("dock-add-icon"));
            let target = text_center(&output.shapes, t(Tool::Types.key()));
            if let Some(target) = target {
                assert!(output.shapes.iter().filter(|shape| matches!(&shape.shape, egui::Shape::Text(text) if text.galley.text() == t(Tool::Types.key())))
                    .any(|shape| shape.clip_rect.contains(target) && shape.clip_rect.width() <= 200.0));
            }
            output.drop_without_applying_deltas();
            (add, target)
        };
        frame(vec![]);
        click(
            egui::pos2(15.0, 15.0),
            egui::PointerButton::Secondary,
            |events| {
                frame(events);
            },
        );
        let add = frame(vec![]).0.unwrap();
        click(add, egui::PointerButton::Primary, |events| {
            frame(events);
        });
        let tool = frame(vec![]).1.unwrap();
        click(tool, egui::PointerButton::Primary, |events| {
            frame(events);
        });
        assert_eq!(editor.dock.area(Tool::Types), Some(1));
        assert!(editor.dock.visible(Tool::Types));
        assert!(!editor.dock.hidden.contains(&Tool::Types));
    }

    #[test]
    fn rail_has_one_tab_stop_and_uses_the_remapped_palette_shortcut() {
        let ctx = egui::Context::default();
        icons::install(&ctx);
        let (mut host, _) = Host::new(orange_host::HostOptions::default()).unwrap();
        let mut editor = Editor::new();
        editor.canvas.keys.0.insert(
            "command-palette".into(),
            Some(egui::KeyboardShortcut::new(
                egui::Modifiers::NONE,
                egui::Key::F6,
            )),
        );
        let frame = |editor: &mut Editor, host: &mut Host, key: Option<egui::Key>, pressed| {
            let mut ids = [egui::Id::NULL; 4];
            let events = key
                .into_iter()
                .map(|key| egui::Event::Key {
                    key,
                    physical_key: None,
                    pressed,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                })
                .collect();
            ctx.run_ui(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ui| {
                    editor.keyboard(ui, host);
                    ids[0] = ui.button("Before rail").id;
                    ui.push_id("test-dock-rail", |ui| {
                        ids[1] = ui.scope_id().with(("dock-tool", Tool::Nodes.key()));
                        ids[2] = ui.scope_id().with(("dock-tool", Tool::Variables.key()));
                        editor.dock_tabs(
                            ui,
                            0,
                            &mut Vec::new(),
                            &toolbar::Reorder::new(ui.scope_id()),
                        );
                    });
                    ids[3] = ui.button("After rail").id;
                    editor.show_command_palette(ui, host);
                },
            )
            .drop_without_applying_deltas();
            ids
        };
        let [before, nodes, variables, after] = frame(&mut editor, &mut host, None, false);
        ctx.memory_mut(|memory| memory.request_focus(before));
        frame(&mut editor, &mut host, Some(egui::Key::Tab), true);
        assert!(ctx.memory(|memory| memory.has_focus(nodes)));
        frame(&mut editor, &mut host, Some(egui::Key::Tab), false);
        frame(&mut editor, &mut host, Some(egui::Key::ArrowDown), true);
        assert!(ctx.memory(|memory| memory.has_focus(variables)));
        frame(&mut editor, &mut host, Some(egui::Key::ArrowDown), false);
        frame(&mut editor, &mut host, Some(egui::Key::Tab), true);
        assert_eq!(ctx.memory(|memory| memory.focused()), Some(after));
        frame(&mut editor, &mut host, Some(egui::Key::Tab), false);
        ctx.memory_mut(|memory| memory.request_focus(variables));
        frame(&mut editor, &mut host, None, false);
        frame(&mut editor, &mut host, Some(egui::Key::F6), true);
        assert!(editor.command_palette.is_some());
        frame(&mut editor, &mut host, Some(egui::Key::F6), false);
        frame(&mut editor, &mut host, Some(egui::Key::Escape), true);
        assert!(editor.command_palette.is_none());
        frame(&mut editor, &mut host, Some(egui::Key::Escape), false);
        assert_eq!(ctx.memory(|memory| memory.focused()), Some(variables));
        frame(&mut editor, &mut host, None, false);
        frame(&mut editor, &mut host, Some(egui::Key::Tab), true);
        assert_eq!(ctx.memory(|memory| memory.focused()), Some(after));
    }

    #[test]
    fn dock_drop_inserts_before_the_next_visible_slot_between_items() {
        let mut dock = Dock::default();
        let divider = DockItem::Spacing {
            kind: Spacing::Divider,
            id: 8,
        };
        let tool = DockItem::Tool(Tool::Variables);
        dock.items[0] = vec![DockItem::Tool(Tool::Nodes), divider, tool];
        let slots = [
            (
                DockItem::Tool(Tool::Nodes),
                egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(30.0, 26.0)),
            ),
            (
                divider,
                egui::Rect::from_min_size(egui::pos2(0.0, 30.0), egui::vec2(30.0, 8.0)),
            ),
            (
                tool,
                egui::Rect::from_min_size(egui::pos2(0.0, 44.0), egui::vec2(30.0, 26.0)),
            ),
        ];

        assert_eq!(
            dock_insertion_before(0, egui::pos2(15.0, 43.0), &slots, &dock),
            Some(tool)
        );
        assert_eq!(
            dock_insertion_before(0, egui::pos2(15.0, 80.0), &slots, &dock),
            None
        );
    }

    #[test]
    fn dock_drop_hit_bounds_include_nearby_points_and_stay_inside_the_clip() {
        let clip = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(100.0, 80.0));
        let target = egui::Rect::from_min_max(egui::pos2(20.0, 20.0), egui::pos2(40.0, 60.0));
        let hit_bounds = dock_drop_bounds(target, clip);

        assert!(hit_bounds.contains(egui::pos2(14.0, 40.0)));
        assert!(clip.contains_rect(hit_bounds));
        assert!(!hit_bounds.contains(egui::pos2(11.0, 40.0)));
    }

    #[test]
    fn dock_drop_marker_stays_visible_inside_a_short_rail() {
        let rail = egui::Rect::from_min_max(egui::pos2(0.0, 10.0), egui::pos2(30.0, 12.0));

        assert_eq!(dock_marker_y(rail, 2.0), 11.0);
    }

    #[test]
    fn narrow_side_panels_keep_their_rounded_islands_inside_the_panel() {
        let ctx = egui::Context::default();
        let (mut host, _) = Host::new(orange_host::HostOptions::default()).unwrap();
        let mut editor = Editor::new();
        editor.dock.move_tool(Tool::Connections, 0, None);
        editor.dock.sizes[0] = 100.0;
        editor.dock.sizes[1] = 100.0;
        icons::install(&ctx);
        let output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(600.0, 420.0),
                )),
                ..Default::default()
            },
            |ui| {
                editor.ui(ui, &mut host);
            },
        );

        let rounded_islands = output
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                egui::Shape::Rect(rect)
                    if rect.corner_radius != egui::CornerRadius::ZERO
                        && rect.rect.height() > 300.0 =>
                {
                    Some((rect.rect, shape.clip_rect))
                }
                _ => None,
            })
            .collect::<Vec<_>>();
        let narrow_islands = rounded_islands
            .iter()
            .filter(|(rect, _)| (85.0..=90.0).contains(&rect.width()))
            .count();
        assert_eq!(
            narrow_islands, 2,
            "both narrow side islands should retain rounded bounds: {rounded_islands:?}"
        );
        assert!(
            rounded_islands
                .iter()
                .filter(|(rect, _)| (85.0..=90.0).contains(&rect.width()))
                .all(|(rect, clip)| clip.contains_rect(*rect))
        );
        output.drop_without_applying_deltas();
    }

    #[test]
    fn dragging_an_icon_moves_it_to_an_empty_area_and_persists() {
        let mut editor = Editor::new();
        let ctx = egui::Context::default();
        icons::install(&ctx);
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(600.0, 400.0));
        let (mut host, _) = Host::new(orange_host::HostOptions::default()).unwrap();
        editor.dock.move_tool(Tool::Problems, 2, None);
        editor.dock.move_tool(Tool::Log, 2, None);
        editor.dock.show(Tool::Log, false);

        let positions = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let painted = positions.clone();
        icons::set_command_painter(
            &ctx,
            Some(std::sync::Arc::new(move |_, rect, icon, _| {
                painted.lock().unwrap().push((icon, rect.center()));
                true
            })),
        );
        let mut frame = |editor: &mut Editor, events| {
            positions.lock().unwrap().clear();
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(screen),
                    events,
                    ..Default::default()
                },
                |ui| {
                    editor.dock_layout(ui, &mut host);
                },
            );
            let shapes = std::mem::take(&mut output.shapes);
            output.drop_without_applying_deltas();
            shapes
        };
        let _ = frame(&mut editor, vec![]);
        let start = {
            let positions = positions.lock().unwrap();
            let at = |tool: Tool| {
                positions
                    .iter()
                    .find(|(icon, _)| *icon == tool.icon())
                    .unwrap()
                    .1
            };
            let nodes = at(Tool::Nodes);
            let info = at(Tool::GraphInfo);
            assert!(nodes.x < RAIL && info.x < RAIL);
            assert!(nodes.y < screen.center().y && info.y > screen.center().y);
            assert!(at(Tool::Properties).x > screen.right() - RAIL);
            nodes
        };
        // Drop just outside the rail's original bounds but inside its nearby hit area.
        let destination = egui::pos2(screen.right() - RAIL - 4.0, screen.bottom() - 28.0);
        let button = |pos, pressed| egui::Event::PointerButton {
            pos,
            pressed,
            button: egui::PointerButton::Primary,
            modifiers: egui::Modifiers::NONE,
        };
        let _ = frame(&mut editor, vec![egui::Event::PointerMoved(start)]);
        let _ = frame(&mut editor, vec![button(start, true)]);
        let _ = frame(
            &mut editor,
            vec![egui::Event::PointerMoved(start + egui::vec2(12.0, 0.0))],
        );
        let shapes = frame(&mut editor, vec![egui::Event::PointerMoved(destination)]);
        assert!(
            positions.lock().unwrap().iter().any(|(icon, center)| {
                *icon == Tool::Nodes.icon() && center.x > screen.center().x
            }),
            "the dragged tool icon follows the pointer"
        );
        assert!(
            shapes.iter().any(|shape| matches!(
                &shape.shape,
                egui::Shape::LineSegment { points: [a,b], stroke }
                    if (16.0..=RAIL).contains(&(b.x-a.x)) && a.y == b.y && stroke.width == 2.0
            )),
            "the insertion marker is visible between dock slots"
        );
        let _ = frame(&mut editor, vec![button(destination, false)]);
        assert_eq!(editor.dock.area(Tool::Nodes), Some(3));
        assert_eq!(editor.dock.active[3], Some(Tool::Nodes));
        let mut restored = Editor::new();
        restored.restore_preferences(&editor.preferences());
        assert_eq!(restored.dock.area(Tool::Nodes), Some(3));
        assert_eq!(restored.dock.active[3], Some(Tool::Nodes));
    }

    #[test]
    fn right_clicking_empty_bottom_rail_offers_to_restore_a_hidden_icon() {
        let mut editor = Editor::new();
        let (mut host, _) = Host::new(orange_host::HostOptions::default()).unwrap();
        editor.dock.hide(Tool::Variables);
        let ctx = egui::Context::default();
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(700.0, 500.0));
        let at = egui::pos2(screen.right() - RAIL / 2.0, screen.bottom() - 108.0);
        let menu = t("dock-add-icon");
        let spacing_menu = t("toolbar-add-spacing");
        let mut menu_shown = false;
        let mut spacing_menu_shown = false;
        for events in [
            vec![],
            vec![egui::Event::PointerMoved(at)],
            vec![egui::Event::PointerButton {
                pos: at,
                pressed: true,
                button: egui::PointerButton::Secondary,
                modifiers: egui::Modifiers::NONE,
            }],
            vec![egui::Event::PointerButton {
                pos: at,
                pressed: false,
                button: egui::PointerButton::Secondary,
                modifiers: egui::Modifiers::NONE,
            }],
            vec![],
        ] {
            let output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(screen),
                    events,
                    ..Default::default()
                },
                |ui| {
                    editor.dock_layout(ui, &mut host);
                },
            );
            for shape in &output.shapes {
                if let egui::Shape::Text(text) = &shape.shape {
                    menu_shown |= text.galley.text() == menu;
                    spacing_menu_shown |= text.galley.text() == spacing_menu;
                }
            }
            output.drop_without_applying_deltas();
        }
        assert!(menu_shown);
        assert!(spacing_menu_shown);
    }

    #[test]
    fn icon_rail_edges_do_not_offer_resize_cursors() {
        let ctx = egui::Context::default();
        let (mut host, _) = Host::new(orange_host::HostOptions::default()).unwrap();
        let mut editor = Editor::new();
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, 800.0));
        for names in [false, true] {
            editor.dock.names = names;
            let width = if names { 112.0 } else { RAIL };
            for x in [width, screen.width() - width] {
                for _ in 0..2 {
                    let output = ctx.run_ui(
                        egui::RawInput {
                            screen_rect: Some(screen),
                            events: vec![egui::Event::PointerMoved(egui::pos2(x, 270.0))],
                            ..Default::default()
                        },
                        |ui| editor.ui(ui, &mut host),
                    );
                    let cursor = output.platform_output.cursor_icon;
                    output.drop_without_applying_deltas();
                    assert_ne!(cursor, egui::CursorIcon::ResizeHorizontal);
                }
            }
        }
    }

    #[test]
    fn splitter_grips_stay_inside_docks_and_drag_without_jumping() {
        let ctx = egui::Context::default();
        let (mut host, _) = Host::new(orange_host::HostOptions::default()).unwrap();
        let mut editor = Editor::new();
        editor.dock.show(Tool::GraphInfo, true);
        let mut handles = [egui::Rect::NOTHING; 3];
        let mut frame = |editor: &mut Editor, events| {
            let output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1200.0, 800.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| {
                    let root = ui.scope_id();
                    editor.ui(ui, &mut host);
                    for (area, handle) in handles.iter_mut().enumerate() {
                        if let Some(response) = ui.read_response(root.with(("dock-resize", area))) {
                            *handle = response.rect;
                        }
                    }
                },
            );
            let grips = std::array::from_fn::<_, 3, _>(|area| {
                let inward = [-egui::Vec2::X, egui::Vec2::X, egui::Vec2::Y][area];
                let size = if area == 2 {
                    egui::vec2(40.0, 3.0)
                } else {
                    egui::vec2(3.0, 40.0)
                };
                let expected =
                    egui::Rect::from_center_size(handles[area].center() + 3.5 * inward, size);
                output.shapes.iter().any(|shape| matches!(&shape.shape, egui::Shape::Rect(rect) if rect.rect == expected))
            });
            output.drop_without_applying_deltas();
            (handles, grips)
        };
        let button = |pos, pressed| egui::Event::PointerButton {
            pos,
            pressed,
            button: egui::PointerButton::Primary,
            modifiers: egui::Modifiers::NONE,
        };
        for (area, motion) in [
            egui::vec2(25.0, 0.0),
            egui::vec2(-25.0, 0.0),
            egui::vec2(0.0, -25.0),
        ]
        .into_iter()
        .enumerate()
        {
            let before = editor.dock.sizes;
            let (handles, grips) = frame(&mut editor, vec![]);
            assert!(
                grips[area],
                "dock {area} grip must be inset with matching dimensions"
            );
            let handle = handles[area];
            assert!(handle.is_positive());
            let start = handle.center() + motion.normalized() * 6.0;
            let end = start + motion;
            for events in [
                vec![egui::Event::PointerMoved(start)],
                vec![button(start, true)],
                vec![egui::Event::PointerMoved(end)],
                vec![button(end, false)],
            ] {
                frame(&mut editor, events);
            }
            let mut expected = before;
            expected[area] += 25.0;
            assert_eq!(editor.dock.sizes, expected);
        }
    }

    #[test]
    fn hidden_tools_stay_hidden_until_added_to_a_rail() {
        let mut dock = Dock::default();
        assert_eq!(dock.items[0], Tool::CATALOGUE.map(DockItem::Tool));
        dock.hide(Tool::Nodes);
        dock.names = true;
        let mut restored = Dock::default();
        restored.restore(&dock.preferences());
        assert_eq!(restored.hidden, [Tool::Nodes]);
        assert!(restored.names);
        restored.show(Tool::Nodes, true);
        assert!(!restored.visible(Tool::Nodes));
        restored.move_tool(Tool::Nodes, 3, None);
        assert!(restored.hidden.is_empty());
        assert!(restored.visible(Tool::Nodes));
        assert_eq!(restored.area(Tool::Nodes), Some(3));
    }

    #[test]
    fn tabs_can_be_reordered_and_fit_into_each_area() {
        let mut dock = Dock::default();
        dock.move_tool(Tool::Connections, 1, Some(Tool::Properties));
        assert_eq!(
            dock.items[1],
            [
                DockItem::Tool(Tool::Connections),
                DockItem::Tool(Tool::Properties)
            ]
        );
        for area in [0, 2, 3, 1] {
            dock.move_tool(Tool::Connections, area, None);
            assert_eq!(dock.area(Tool::Connections), Some(area));
            assert_eq!(dock.active[area], Some(Tool::Connections));
        }
        let mut restored = Dock::default();
        restored.restore(&dock.preferences());
        assert_eq!(restored.items, dock.items);
        assert_eq!(restored.active, dock.active);
    }

    #[test]
    fn spacing_items_can_be_reordered_removed_and_restored() {
        let mut dock = Dock::default();
        assert!(dock.add_spacing(Spacing::Flexible, 0));
        assert!(dock.add_spacing(Spacing::Fixed, 0));
        assert!(dock.add_spacing(Spacing::Divider, 0));
        let flexible = dock.items[0][Tool::CATALOGUE.len()];
        dock.move_item(flexible, 2, Some(DockItem::Tool(Tool::GraphInfo)));
        assert_eq!(dock.item_area(flexible), Some(2));

        let mut restored = Dock::default();
        restored.restore(&dock.preferences());
        assert_eq!(restored.items, dock.items);
        assert!(restored.add_spacing(Spacing::Flexible, 3));
        let next = *restored.items[3].last().unwrap();
        assert_ne!(next, flexible);

        restored.remove_spacing(flexible);
        assert_eq!(restored.item_area(flexible), None);
        assert_eq!(restored.item_area(DockItem::Tool(Tool::GraphInfo)), Some(2));
    }
}
