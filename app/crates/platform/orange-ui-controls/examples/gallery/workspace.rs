use egui::{Button, Direction, Rect, Response, Sense, Ui, pos2, vec2};
use orange_ui_controls::{
    ButtonSpec, ButtonStyle, ButtonTone, button_with, icons,
    menu::{self, MenuItem, MenuLayout, MenuTrigger},
    toolbar::{self as bars, Edge, Spacing},
};
use orange_ui_controls::{Surface, UiTokens, continuous_slider, drag_feedback, layout};
use std::{
    io::Write,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Item {
    Open,
    Save,
    SaveAs,
    Undo,
    Divider,
    Fit,
    Run,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum RailEntry {
    Command(Item),
    Spacing(usize),
}

impl Item {
    const CUSTOMIZABLE: [Self; 6] = [
        Self::Open,
        Self::Save,
        Self::Undo,
        Self::Divider,
        Self::Fit,
        Self::Run,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::Open => "Open",
            Self::Save => "Save",
            Self::SaveAs => "Save As…",
            Self::Undo => "Undo",
            Self::Divider => "Divider",
            Self::Fit => "Fit",
            Self::Run => "Run",
        }
    }

    fn glyph(self) -> char {
        match self {
            Self::Open => '\u{e2c8}',
            Self::Save | Self::SaveAs => '\u{e161}',
            Self::Undo => '\u{e166}',
            Self::Fit => '\u{e56b}',
            Self::Run => '\u{e037}',
            Self::Divider => '\u{e15b}',
        }
    }

    fn priority(self) -> u8 {
        match self {
            Self::Run => 3,
            Self::Save => 2,
            Self::Divider => 0,
            _ => 1,
        }
    }
}

pub(super) struct Workspace {
    toolbar_width: f32,
    areas: [Vec<Item>; 2],
    active: Option<Item>,
    rail_items: [Item; 3],
    hidden_rail_items: Vec<Item>,
    rail_spacing: Vec<(usize, Spacing)>,
    prefs_path: Option<PathBuf>,
}

impl Default for Workspace {
    fn default() -> Self {
        Self {
            toolbar_width: 328.0,
            areas: [Item::CUSTOMIZABLE.to_vec(), Vec::new()],
            active: None,
            rail_items: [Item::Open, Item::Fit, Item::Run],
            hidden_rail_items: Vec::new(),
            rail_spacing: vec![(2, Spacing::Divider)],
            prefs_path: None,
        }
    }
}

impl Workspace {
    pub(super) fn load(path: PathBuf) -> Self {
        let mut workspace = Self {
            prefs_path: Some(path),
            ..Self::default()
        };
        if let Some(text) = workspace
            .prefs_path
            .as_ref()
            .and_then(|path| std::fs::read_to_string(path).ok())
            && let ["gallery-toolbar-v1", toolbar, available, rail, extras @ ..] =
                text.lines().collect::<Vec<_>>().as_slice()
        {
            let mut remaining = Item::CUSTOMIZABLE.to_vec();
            workspace.areas = [*toolbar, *available].map(|line| {
                line.split_ascii_whitespace()
                    .filter_map(|label| {
                        let index = remaining.iter().position(|item| item.label() == label)?;
                        Some(remaining.remove(index))
                    })
                    .collect()
            });
            workspace.areas[1].extend(remaining);
            workspace.rail_spacing = rail
                .split_ascii_whitespace()
                .filter_map(|entry| {
                    let (position, label) = entry.split_once(':').unwrap_or(("2", entry));
                    let position = position
                        .parse::<usize>()
                        .ok()?
                        .min(workspace.rail_items.len());
                    let kind = match label {
                        "fixed" => Spacing::Fixed,
                        "flex" => Spacing::Flexible,
                        "divider" => Spacing::Divider,
                        _ => return None,
                    };
                    Some((position, kind))
                })
                .collect();
            if let [order, hidden @ ..] = extras {
                let mut remaining = workspace.rail_items.to_vec();
                for (target, label) in workspace
                    .rail_items
                    .iter_mut()
                    .zip(order.split_ascii_whitespace())
                {
                    if let Some(index) = remaining.iter().position(|item| item.label() == label) {
                        *target = remaining.remove(index);
                    } else {
                        break;
                    }
                }
                if !remaining.is_empty() {
                    workspace.rail_items = Self::default().rail_items;
                }
                if let [hidden] = hidden {
                    workspace.hidden_rail_items = workspace
                        .rail_items
                        .into_iter()
                        .filter(|item| {
                            hidden
                                .split_ascii_whitespace()
                                .any(|label| label == item.label())
                        })
                        .take(workspace.rail_items.len() - 1)
                        .collect();
                }
            }
        }
        workspace
    }

    fn save(&self, path: &Path) -> std::io::Result<()> {
        super::color_history::write_state(path, |file| {
            writeln!(file, "gallery-toolbar-v1")?;
            for area in &self.areas {
                for item in area {
                    write!(file, "{} ", item.label())?;
                }
                writeln!(file)?;
            }
            for &(position, spacing) in &self.rail_spacing {
                let label = match spacing {
                    Spacing::Fixed => "fixed",
                    Spacing::Flexible => "flex",
                    Spacing::Divider => "divider",
                };
                write!(file, "{position}:{label} ")?;
            }
            writeln!(file)?;
            for item in self.rail_items {
                write!(file, "{} ", item.label())?;
            }
            writeln!(file)?;
            for item in &self.hidden_rail_items {
                write!(file, "{} ", item.label())?;
            }
            writeln!(file)
        })
    }
    fn move_item(&mut self, item: Item, area: usize, before: Option<Item>) {
        if before == Some(item) {
            return;
        }
        for items in &mut self.areas {
            items.retain(|&current| current != item);
        }
        let items = &mut self.areas[area];
        let index = before
            .and_then(|target| items.iter().position(|&current| current == target))
            .unwrap_or(items.len());
        items.insert(index, item);
    }

    fn enabled(&self, item: Item) -> bool {
        item != Item::Undo || self.active.is_some_and(|last| last != Item::Undo)
    }

    fn rail_entries(&self) -> Vec<RailEntry> {
        (0..=self.rail_items.len())
            .flat_map(|position| {
                self.rail_spacing
                    .iter()
                    .enumerate()
                    .filter(move |&(_, &(before, _))| before == position)
                    .map(|(index, _)| RailEntry::Spacing(index))
                    .chain(
                        self.rail_items
                            .get(position)
                            .copied()
                            .map(RailEntry::Command),
                    )
            })
            .collect()
    }

    fn move_rail_entry(&mut self, entry: RailEntry, before: Option<RailEntry>) {
        if before == Some(entry) {
            return;
        }
        let mut order = self.rail_entries();
        order.retain(|&current| current != entry);
        let target = before
            .and_then(|before| order.iter().position(|&current| current == before))
            .unwrap_or(order.len());
        order.insert(target, entry);
        let mut spacing = Vec::with_capacity(self.rail_spacing.len());
        let mut position = 0;
        for entry in order {
            match entry {
                RailEntry::Command(item) => {
                    self.rail_items[position] = item;
                    position += 1;
                }
                RailEntry::Spacing(index) => spacing.push((position, self.rail_spacing[index].1)),
            }
        }
        self.rail_spacing = spacing;
    }
}

pub(super) fn show(ui: &mut Ui, tokens: UiTokens, workspace: &mut Workspace) {
    let id = ui.scope_id().with("example-workspace");
    let before = workspace.prefs_path.as_ref().map(|_| {
        (
            workspace.areas.clone(),
            workspace.rail_spacing.clone(),
            workspace.rail_items,
            workspace.hidden_rail_items.clone(),
        )
    });
    ui.heading("Workspace toolbar");
    ui.scope(|ui| {
        ui.set_width(ui.available_width().min(400.0));
        let label = ui.label(format!("Toolbar width · {:.0} pt", workspace.toolbar_width));
        continuous_slider(
            ui,
            Surface::Card,
            &mut workspace.toolbar_width,
            96.0..=400.0,
        )
        .labelled_by(label.id);
    });
    ui.scope(|ui| {
        ui.set_width(workspace.toolbar_width.min(ui.available_width()));
        layout::toolbar(ui, tokens, |ui| {
            ui.set_min_width(ui.available_width());
            toolbar(ui, tokens, id, workspace);
        });
    });
    ui.weak(workspace.active.map_or_else(
        || "Resize the preview to try overflow.".to_owned(),
        |item| format!("Last command · {}", item.label()),
    ));
    vertical_toolbar(ui, tokens, id, workspace);
    let reorder = drag_feedback::Reorder::new(id);
    let mut zones = [Rect::NOTHING; 2];
    let mut slots = Vec::new();
    let mut pending_move = None;
    ui.heading("Customize toolbar");
    ui.weak("Drag a grip to move a command, or open its menu to move it with the keyboard.");
    ui.columns(2, |columns| {
        for (area, (ui, label)) in columns
            .iter_mut()
            .zip(["Toolbar", "Available commands"])
            .enumerate()
        {
            zones[area] = layout::island(tokens, tokens.theme.radii().radius_lg)
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.set_min_height(154.0);
                    ui.strong(label);
                    if workspace.areas[area].is_empty() {
                        ui.weak("Drop commands here");
                    }
                    for (index, &item) in workspace.areas[area].iter().enumerate() {
                        let row = ui.push_id(item, |ui| {
                            ui.horizontal(|ui| {
                                let grip = orange_ui_controls::button(
                                    ui,
                                    Surface::Card,
                                    orange_ui_controls::Action::Secondary,
                                    true,
                                    Button::new(egui::Atom::paint(vec2(14.0, 14.0), |ui, args| {
                                        grip_dots(ui, args.rect, args.fallback_text_color);
                                    }))
                                    .min_size(vec2(28.0, 28.0))
                                    .sense(Sense::drag()),
                                )
                                .accessible_name(format!("Drag {}", item.label()))
                                .on_hover_text("Drag to move or reorder")
                                .on_hover_and_drag_cursor(egui::CursorIcon::Grab);
                                reorder.source(&grip, item);
                                let move_button = super::action(ui, item.label());
                                orange_ui_controls::overlay::show(
                                    ui,
                                    &move_button,
                                    move_button.id.with("move"),
                                    None,
                                    |ui| {
                                        let label = if area == 0 {
                                            "Remove from toolbar"
                                        } else {
                                            "Add to toolbar"
                                        };
                                        if super::menu_action(ui, label).clicked() {
                                            pending_move = Some((item, 1 - area, None));
                                            ui.close();
                                        }
                                        if index > 0 && super::menu_action(ui, "Move up").clicked()
                                        {
                                            pending_move = Some((
                                                item,
                                                area,
                                                Some(workspace.areas[area][index - 1]),
                                            ));
                                            ui.close();
                                        }
                                        if index + 1 < workspace.areas[area].len()
                                            && super::menu_action(ui, "Move down").clicked()
                                        {
                                            pending_move = Some((
                                                item,
                                                area,
                                                workspace.areas[area].get(index + 2).copied(),
                                            ));
                                            ui.close();
                                        }
                                    },
                                );
                            })
                        });
                        slots.push((area, item, row.response.rect));
                    }
                })
                .response
                .rect;
        }
    });
    if let Some((item, pointer)) = reorder.hover::<Item>(ui) {
        drag_feedback::preview(
            ui,
            id.with("preview"),
            pointer,
            tokens.theme.radius,
            item.label(),
            grip_dots,
        );
        if let Some((area, bounds)) = zones
            .iter()
            .enumerate()
            .find(|(_, bounds)| ui.rect_contains_pointer(**bounds))
        {
            let rows = || {
                slots
                    .iter()
                    .filter_map(|&(region, item, rect)| (region == area).then_some((item, rect)))
            };
            let before = drag_feedback::insertion(rows(), Direction::TopDown, pointer);
            let (marker, target) = if let Some((_, last)) = rows().next_back() {
                let y = before.map_or(last.bottom() + 1.0, |(_, rect)| rect.top() - 1.0);
                (
                    drag_feedback::Marker::CappedLine,
                    Rect::from_min_max(pos2(bounds.left() + 6.0, y), pos2(bounds.right() - 6.0, y)),
                )
            } else {
                (drag_feedback::Marker::Outline, bounds.shrink(2.0))
            };
            marker.paint(ui, id.with(("marker", area)), ui.clip_rect(), target);
            drag_feedback::edge_scroll(ui, ui.clip_rect(), pointer, true);
            if let Some(item) = reorder.release::<Item>(ui, *bounds) {
                workspace.move_item(*item, area, before.map(|(item, _)| item));
            }
        }
    }
    if let Some((item, area, before)) = pending_move {
        workspace.move_item(item, area, before);
    }
    if let Some((areas, rail, items, hidden)) = before
        && (areas != workspace.areas
            || rail != workspace.rail_spacing
            || items != workspace.rail_items
            || hidden != workspace.hidden_rail_items)
        && let Some(path) = &workspace.prefs_path
        && let Err(error) = workspace.save(path)
    {
        eprintln!("Gallery toolbar: {error}");
    }
}

fn vertical_toolbar(ui: &mut Ui, tokens: UiTokens, id: egui::Id, workspace: &mut Workspace) {
    ui.horizontal(|ui| {
        let width = 32.0 + 2.0 * tokens.density.spacing().sm;
        ui.allocate_ui_with_layout(
            vec2(width, 0.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                layout::island(tokens, tokens.theme.radii().radius_md).show(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.set_width(32.0);
                        let flex_count = workspace
                            .rail_spacing
                            .iter()
                            .filter(|&&(_, kind)| kind == Spacing::Flexible)
                            .count();
                        let fixed_extent: f32 = workspace
                            .rail_spacing
                            .iter()
                            .map(|(_, kind)| kind.extent(0.0))
                            .sum();
                        let flexible = ((85.0 - fixed_extent) / flex_count.max(1) as f32).max(12.0);
                        let order = workspace.rail_items;
                        let items: Vec<_> = order
                            .into_iter()
                            .filter(|item| !workspace.hidden_rail_items.contains(item))
                            .collect();
                        let reorder = bars::Reorder::new(id.with("vertical-reorder"));
                        let ids: Vec<_> = items.iter().map(|item| id.with(item)).collect();
                        let mut focus =
                            layout::ToolbarFocus::for_items(ui, id.with("rail-focus"), &ids);
                        let mut responses = Vec::with_capacity(items.len());
                        let mut slots = Vec::new();
                        for entry in workspace.rail_entries() {
                            let item = match entry {
                                RailEntry::Command(item) => item,
                                RailEntry::Spacing(index) => {
                                    let kind = workspace.rail_spacing[index].1;
                                    let cross = ui.available_width().clamp(0.0, 30.0);
                                    let response = ui
                                        .push_id(entry, |ui| {
                                            kind.drag_handle(
                                                ui,
                                                Edge::Left,
                                                cross,
                                                flexible,
                                                rail_spacing_label(kind),
                                            )
                                        })
                                        .inner;
                                    reorder.source(&response, entry);
                                    slots.push((entry, response.rect));
                                    continue;
                                }
                            };
                            let Some(index) = items.iter().position(|&visible| visible == item)
                            else {
                                continue;
                            };
                            let button = bars::rail_button(
                                ui,
                                ids[index],
                                workspace.active == Some(item),
                                None,
                                focus.sense_for(true, Sense::click_and_drag()),
                                |ui, rect, ink| {
                                    orange_ui_controls::icons::paint_centered(
                                        ui.painter(),
                                        rect.center(),
                                        item.glyph(),
                                        rect.width().min(16.0),
                                        ink,
                                    )
                                },
                            )
                            .accessible_name(item.label())
                            .on_hover_text(item.label());
                            reorder.source(&button, entry);
                            slots.push((entry, button.rect));
                            orange_ui_controls::overlay::secondary_context_menu(
                                ui,
                                &button,
                                ids[index].with("context"),
                                |ui| {
                                    rail_context(ui, workspace, &items, index);
                                },
                            );
                            if button.clicked() {
                                workspace.active = Some(item);
                            }
                            responses.push(button);
                        }
                        focus.finish_vertical(ui, &responses);
                        let bounds = slots
                            .iter()
                            .fold(Rect::NOTHING, |rect, &(_, slot)| rect.union(slot));
                        if let Some((entry, pointer)) = reorder.hover::<RailEntry>(ui) {
                            let (label, spacing) = match *entry {
                                RailEntry::Command(item) => (item.label(), None),
                                RailEntry::Spacing(index) => {
                                    let Some(&(_, kind)) = workspace.rail_spacing.get(index) else {
                                        return;
                                    };
                                    (rail_spacing_label(kind), Some(kind))
                                }
                            };
                            bars::preview(
                                ui,
                                id.with("rail-preview"),
                                pointer,
                                tokens.theme.radius,
                                label,
                                |ui, rect, ink| match spacing {
                                    Some(kind) => kind.paint(ui, rect, Edge::Left),
                                    None => grip_dots(ui, rect, ink),
                                },
                            );
                            let target = bounds.expand2(vec2(6.0, 12.0));
                            if target.contains(pointer) {
                                let before = bars::insertion(
                                    slots.iter().copied(),
                                    Direction::TopDown,
                                    pointer,
                                );
                                let y = before
                                    .map_or(bounds.bottom() + 1.0, |(_, rect)| rect.top() - 1.0);
                                let marker = Rect::from_min_max(
                                    pos2(bounds.left(), y),
                                    pos2(bounds.right(), y),
                                );
                                bars::Marker::CappedLine.paint(
                                    ui,
                                    id.with("rail-marker"),
                                    ui.clip_rect(),
                                    marker,
                                );
                                if let Some(entry) = reorder.release::<RailEntry>(ui, target) {
                                    workspace
                                        .move_rail_entry(*entry, before.map(|(entry, _)| entry));
                                    ui.request_repaint();
                                }
                            }
                        }
                    });
                });
            },
        );
        ui.vertical(|ui| {
            ui.strong("Dock rail");
            let add = super::action(ui, "Add spacing");
            if let Some(spacing) = bars::spacing_menu(
                ui,
                &add,
                Edge::Left,
                MenuTrigger::Button,
                ["Fixed spacer", "Flexible spacer", "Divider"],
            ) {
                workspace.rail_spacing.push((2, spacing));
                ui.request_repaint();
            }
            if ui
                .add_enabled(
                    !workspace.rail_spacing.is_empty(),
                    Button::new("Remove last spacing"),
                )
                .clicked()
            {
                workspace.rail_spacing.pop();
                ui.request_repaint();
            }
        });
    });
}

fn rail_spacing_label(kind: Spacing) -> &'static str {
    match kind {
        Spacing::Fixed => "Fixed spacer",
        Spacing::Flexible => "Flexible spacer",
        Spacing::Divider => "Divider",
    }
}

fn rail_context(ui: &mut Ui, workspace: &mut Workspace, visible: &[Item], index: usize) {
    use orange_ui_controls::overlay::{self, MenuCloseBehavior::CloseSelf};
    let item = visible[index];
    for (label, adjacent) in [
        (
            "Move up",
            index
                .checked_sub(1)
                .and_then(|previous| visible.get(previous)),
        ),
        ("Move down", visible.get(index + 1)),
    ] {
        if let Some(adjacent) = adjacent
            && super::menu_action(ui, label).clicked()
            && let Some(from) = workspace.rail_items.iter().position(|&entry| entry == item)
            && let Some(to) = workspace
                .rail_items
                .iter()
                .position(|entry| entry == adjacent)
        {
            workspace.rail_items.swap(from, to);
            overlay::close(ui, CloseSelf);
        }
    }
    if visible.len() > 1 && super::menu_action(ui, "Hide command").clicked() {
        workspace.hidden_rail_items.push(item);
        overlay::close(ui, CloseSelf);
    }
    let mut restore = None;
    for &hidden in &workspace.hidden_rail_items {
        if super::menu_action(ui, format!("Add {}", hidden.label())).clicked() {
            restore = Some(hidden);
        }
    }
    if let Some(restore) = restore {
        workspace.hidden_rail_items.retain(|&item| item != restore);
        overlay::close(ui, CloseSelf);
    }
}

fn grip_dots(ui: &Ui, rect: Rect, ink: egui::Color32) {
    for x in [-2.0, 2.0] {
        for y in [-4.0, 0.0, 4.0] {
            ui.painter()
                .circle_filled(rect.center() + vec2(x, y), 1.0, ink);
        }
    }
}

fn toolbar(ui: &mut Ui, tokens: UiTokens, id: egui::Id, workspace: &mut Workspace) {
    ui.spacing_mut().button_padding = vec2(3.0, 2.0);
    let size = ui.spacing().interact_size.y;
    let gap = ui.spacing().item_spacing.x;
    let caret_width = (size * 0.75).max(20.0);
    let items = &workspace.areas[0];
    let priorities = items
        .iter()
        .copied()
        .map(Item::priority)
        .collect::<Vec<_>>();
    let visible = layout::fit_toolbar(ui.available_width(), size + gap, &priorities, |shown| {
        items
            .iter()
            .zip(shown)
            .filter_map(|(&item, &shown)| {
                shown.then_some(match item {
                    Item::Divider => Spacing::Divider.extent(0.0) + gap,
                    Item::Save => size + caret_width + 2.0 * gap,
                    _ => size + gap,
                })
            })
            .sum()
    });
    let mut active = None;
    let mut responses = Vec::new();
    let mut slots = Vec::new();
    let reorder = bars::Reorder::new(id.with("horizontal-reorder"));
    let mut overflow = Vec::new();
    let enabled_count = items
        .iter()
        .zip(&visible)
        .filter(|&(&item, &shown)| shown && item != Item::Divider && workspace.enabled(item))
        .map(|(&item, _)| if item == Item::Save { 2 } else { 1 })
        .sum::<usize>();
    let has_overflow = items
        .iter()
        .zip(&visible)
        .any(|(&item, &shown)| !shown && item != Item::Divider);
    let mut focus = layout::ToolbarFocus::new(
        ui,
        id.with("toolbar-focus"),
        enabled_count + usize::from(has_overflow),
    );
    for (&item, shown) in items.iter().zip(visible) {
        if item == Item::Divider {
            if shown {
                let response = ui
                    .push_id(item, |ui| {
                        Spacing::Divider.drag_handle(ui, Edge::Top, size, 0.0, item.label())
                    })
                    .inner;
                reorder.source(&response, item);
                slots.push((item, response.rect));
            }
        } else if shown {
            let start = responses.len();
            ui.push_id(item, |ui| {
                let enabled = workspace.enabled(item);
                let (style, tone) = match item {
                    Item::Run => (ButtonStyle::Tonal, ButtonTone::Success),
                    Item::Save => (ButtonStyle::Tonal, ButtonTone::Secondary),
                    _ => (ButtonStyle::Ghost, ButtonTone::Secondary),
                };
                let command = button_with(
                    ui,
                    Surface::Panel,
                    ButtonSpec::new(style, tone).enabled(enabled),
                    icon(item.glyph(), size).sense(focus.sense(enabled)),
                )
                .accessible_name(item.label())
                .on_hover_text(item.label());
                if command.clicked() {
                    active = Some(item);
                }
                responses.push(command);
                if item == Item::Save {
                    let trigger = button_with(
                        ui,
                        Surface::Panel,
                        ButtonSpec::new(style, tone),
                        icon('\u{e5cf}', size)
                            .min_size(vec2(caret_width, size))
                            .sense(focus.sense(true)),
                    )
                    .accessible_name("Save options")
                    .on_hover_text("Save options");
                    let choices = [MenuItem {
                        id: Item::SaveAs,
                        label: Item::SaveAs.label(),
                        icon: None,
                        shortcut: None,
                        enabled: true,
                    }];
                    if let Some(item) = menu::show(
                        ui,
                        tokens,
                        &trigger,
                        MenuTrigger::Button,
                        MenuLayout::List,
                        &choices,
                    ) {
                        active = Some(item);
                    }
                    responses.push(trigger);
                }
            });
            let rect = responses[start..]
                .iter()
                .fold(Rect::NOTHING, |rect, response| rect.union(response.rect));
            slots.push((item, rect));
        } else {
            overflow.push(item);
            if item == Item::Save {
                overflow.push(Item::SaveAs);
            }
        }
    }
    let trigger = (!overflow.is_empty()).then(|| {
        ui.push_id("overflow", |ui| {
            layout::toolbar_overflow_with_sense(
                ui,
                "More commands",
                focus.sense(true),
                |ui, keyboard| {
                    let choices: Vec<Response> = overflow
                        .iter()
                        .copied()
                        .map(|item| {
                            let enabled = workspace.enabled(item);
                            let response = ui
                                .push_id(item, |ui| {
                                    orange_ui_controls::button(
                                        ui,
                                        Surface::Dialog,
                                        orange_ui_controls::Action::Menu,
                                        enabled,
                                        Button::new(item.label()),
                                    )
                                })
                                .inner;
                            if response.clicked() {
                                active = Some(item);
                                orange_ui_controls::overlay::close(
                                    ui,
                                    orange_ui_controls::overlay::MenuCloseBehavior::CloseAll,
                                );
                            }
                            response
                        })
                        .collect();
                    if keyboard {
                        if let Some(first) = choices.iter().find(|choice| choice.enabled()) {
                            first.request_focus();
                        }
                    } else {
                        layout::move_group_focus(ui, &choices, true);
                    }
                },
            )
        })
        .inner
    });
    bars::retain_overflow_focus(ui, id.with("overflow-focus"), &responses, trigger.as_ref());
    responses.extend(trigger);
    focus.finish(ui, &responses);
    if let Some((item, pointer)) = reorder.hover::<Item>(ui) {
        bars::preview(
            ui,
            id.with("divider-preview"),
            pointer,
            tokens.theme.radius,
            item.label(),
            |ui, rect, _| Spacing::Divider.paint(ui, rect, Edge::Top),
        );
        let bounds = slots
            .iter()
            .fold(Rect::NOTHING, |rect, &(_, slot)| rect.union(slot));
        let target = bounds.expand2(vec2(gap, 4.0));
        if bars::target_at(ui, pointer, [((), target)]).is_some() {
            let before = bars::insertion(slots.iter().copied(), Direction::LeftToRight, pointer);
            let x = before.map_or(bounds.right() + gap * 0.5, |(_, slot)| {
                slot.left() - gap * 0.5
            });
            bars::Marker::CappedLine.paint(
                ui,
                id.with("divider-marker"),
                ui.clip_rect(),
                Rect::from_min_max(pos2(x, bounds.top()), pos2(x, bounds.bottom())),
            );
            if let Some(item) = reorder.release::<Item>(ui, target) {
                workspace.move_item(*item, 0, before.map(|(item, _)| item));
                ui.request_repaint();
            }
        }
    }
    if let Some(item) = active {
        workspace.active = Some(item);
    }
}

fn icon(glyph: char, size: f32) -> Button<'static> {
    Button::new(egui::Atom::paint(vec2(14.0, 14.0), move |ui, args| {
        icons::paint_centered(
            ui.painter(),
            args.rect.center(),
            glyph,
            17.0,
            args.fallback_text_color,
        );
    }))
    .min_size(vec2(size, size))
}

#[test]
fn gallery_restores_toolbar_and_rail_customization_on_restart() {
    let path =
        std::env::temp_dir().join(format!("orange-gallery-toolbar-{}.txt", std::process::id()));
    let mut workspace = Workspace::default();
    workspace.move_item(Item::Run, 0, Some(Item::Open));
    workspace.move_item(Item::Undo, 1, None);
    workspace.move_item(Item::Fit, 1, Some(Item::Undo));
    workspace.rail_spacing.clear();
    workspace.rail_items.swap(0, 2);
    workspace.hidden_rail_items.push(Item::Fit);
    workspace.save(&path).unwrap();
    let restored = Workspace::load(path.clone());
    assert_eq!(restored.areas, workspace.areas);
    assert_eq!(restored.rail_spacing, workspace.rail_spacing);
    assert_eq!(restored.rail_items, workspace.rail_items);
    assert_eq!(restored.hidden_rail_items, workspace.hidden_rail_items);
    std::fs::remove_file(path).unwrap();
}

#[test]
fn keyboard_enters_toolbar_overflow_and_returns_to_its_trigger() {
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    icons::install(&ctx);
    UiTokens::install(
        &ctx,
        orange_ui_controls::ThemeMode::Dark,
        orange_ui_controls::Density::Compact,
    );
    let id = egui::Id::unique("gallery-toolbar-keyboard");
    let mut workspace = Workspace::default();
    let mut names = std::collections::HashMap::new();
    let mut frame = |width, key: Option<egui::Key>| {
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
        let mut output = ctx.run_ui(
            egui::RawInput {
                events,
                ..Default::default()
            },
            |ui| {
                let tokens = UiTokens::resolve(&ctx);
                ui.set_width(width);
                ui.horizontal(|ui| toolbar(ui, tokens, id, &mut workspace));
            },
        );
        let update = output
            .platform_output
            .accesskit_update
            .take()
            .expect("accessibility tree");
        for (id, node) in update.nodes {
            if let Some(label) = node.label() {
                names.insert(id, label.to_owned());
            }
        }
        output.drop_without_applying_deltas();
        names.get(&update.focus).cloned()
    };
    use egui::Key;
    frame(300.0, None::<Key>);
    assert_eq!(frame(300.0, Some(Key::Tab)).as_deref(), Some("Open"));
    assert_eq!(frame(100.0, None).as_deref(), Some("More commands"));
    assert_eq!(
        frame(100.0, Some(Key::End)).as_deref(),
        Some("More commands")
    );
    frame(100.0, Some(Key::Enter));
    assert_eq!(frame(100.0, None).as_deref(), Some("Open"));
    assert_eq!(
        frame(100.0, Some(Key::Escape)).as_deref(),
        Some("More commands")
    );
    assert_eq!(frame(300.0, None).as_deref(), Some("Open"));
}

#[cfg(test)]
#[test]
fn live_gallery_dividers_can_be_dragged_in_both_orientations() {
    for vertical in [false, true] {
        let ctx = egui::Context::default();
        icons::install(&ctx);
        let id = egui::Id::unique("gallery-divider-drag");
        let mut workspace = Workspace::default();
        let frame = |workspace: &mut Workspace, events| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ui| {
                    let tokens = UiTokens::resolve(&ctx);
                    if vertical {
                        vertical_toolbar(ui, tokens, id, workspace);
                    } else {
                        ui.set_width(340.0);
                        ui.horizontal(|ui| toolbar(ui, tokens, id, workspace));
                    }
                },
            );
            let shapes = std::mem::take(&mut output.shapes);
            output.drop_without_applying_deltas();
            shapes
        };
        let shapes = frame(&mut workspace, vec![]);
        let start = shapes
            .iter()
            .find_map(|clipped| match clipped.shape {
                egui::Shape::LineSegment { points: [a, b], .. } => {
                    let delta = (a - b).abs();
                    (if vertical {
                        delta.y < 0.1 && delta.x > 22.0
                    } else {
                        delta.x < 0.1 && delta.y > 10.0
                    })
                    .then_some(a.lerp(b, 0.5))
                }
                _ => None,
            })
            .expect("divider mark");
        let target = if vertical {
            let open = ctx.read_response(id.with(Item::Open)).unwrap().rect;
            pos2(open.center().x, open.top() + 3.0)
        } else {
            start - vec2(35.0, 0.0)
        };
        let button = |pos, pressed| egui::Event::PointerButton {
            pos,
            pressed,
            button: egui::PointerButton::Primary,
            modifiers: egui::Modifiers::NONE,
        };
        for events in [
            vec![egui::Event::PointerMoved(start)],
            vec![button(start, true)],
            vec![egui::Event::PointerMoved(target)],
            vec![button(target, false)],
        ] {
            frame(&mut workspace, events);
        }
        if vertical {
            assert_eq!(workspace.rail_spacing, [(0, Spacing::Divider)]);
        } else {
            assert_eq!(workspace.areas[0][2..4], [Item::Divider, Item::Undo]);
        }
    }
}

#[cfg(test)]
#[test]
fn dragging_a_vertical_rail_command_reorders_the_bar() {
    let ctx = egui::Context::default();
    icons::install(&ctx);
    let rail = egui::Id::unique("gallery-rail-reorder");
    let mut workspace = Workspace::default();
    let mut frame = |events| {
        ctx.run_ui(
            egui::RawInput {
                events,
                ..Default::default()
            },
            |ui| {
                vertical_toolbar(ui, UiTokens::resolve(&ctx), rail, &mut workspace);
            },
        )
        .drop_without_applying_deltas();
        workspace.rail_items
    };
    frame(vec![]);
    let start = ctx
        .read_response(rail.with(Item::Open))
        .unwrap()
        .rect
        .center();
    let target = ctx
        .read_response(rail.with(Item::Run))
        .unwrap()
        .rect
        .center()
        + vec2(0.0, 5.0);
    let button = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        modifiers: egui::Modifiers::NONE,
        pressed,
    };
    frame(vec![egui::Event::PointerMoved(start), button(start, true)]);
    frame(vec![egui::Event::PointerMoved(target)]);
    assert_eq!(
        frame(vec![button(target, false)]),
        [Item::Fit, Item::Run, Item::Open]
    );
}

#[cfg(test)]
#[test]
fn dock_rail_uses_one_tab_stop_and_vertical_arrows() {
    use egui::Key;

    let ctx = egui::Context::default();
    icons::install(&ctx);
    let rail = egui::Id::unique("gallery-rail-focus");
    let mut workspace = Workspace::default();
    let mut frame = |key: Option<Key>| {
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
        ctx.run_ui(
            egui::RawInput {
                events,
                ..Default::default()
            },
            |ui| {
                vertical_toolbar(ui, UiTokens::resolve(&ctx), rail, &mut workspace);
            },
        )
        .drop_without_applying_deltas();
        ctx.memory(|memory| memory.focused())
    };
    frame(None);
    assert_eq!(frame(Some(Key::Tab)), Some(rail.with(Item::Open)));
    assert_eq!(frame(Some(Key::ArrowDown)), Some(rail.with(Item::Fit)));
    assert_eq!(frame(Some(Key::End)), Some(rail.with(Item::Run)));
    let outside = frame(Some(Key::Tab)).expect("Tab focuses the spacing controls");
    assert!(
        [Item::Open, Item::Fit, Item::Run]
            .iter()
            .all(|&item| outside != rail.with(item))
    );
}

#[cfg(test)]
#[test]
fn vertical_toolbar_can_add_after_a_flexible_spacer_and_remove_the_last_item() {
    use orange_testkit::ui::{click, text_center};

    let ctx = egui::Context::default();
    orange_ui_controls::icons::install(&ctx);
    let mut workspace = Workspace::default();
    let mut frame = |events| {
        let mut output = ctx.run_ui(
            egui::RawInput {
                events,
                ..Default::default()
            },
            |ui| {
                vertical_toolbar(
                    ui,
                    UiTokens::resolve(&ctx),
                    egui::Id::unique("rail-test"),
                    &mut workspace,
                );
            },
        );
        let shapes = std::mem::take(&mut output.shapes);
        output.drop_without_applying_deltas();
        shapes
    };
    for label in [
        "Add spacing",
        "Flexible spacer",
        "Add spacing",
        "Fixed spacer",
        "Remove last spacing",
    ] {
        let shapes = frame(vec![]);
        let at = text_center(&shapes, label).unwrap_or_else(|| panic!("{label} is visible"));
        click(at, egui::PointerButton::Primary, |events| {
            frame(events);
        });
    }
    assert_eq!(
        workspace.rail_spacing,
        [(2, Spacing::Divider), (2, Spacing::Flexible)]
    );
}

#[cfg(test)]
#[test]
fn toolbar_drag_moves_a_command_between_sections_and_back() {
    use egui::{Event, PointerButton};
    use orange_testkit::ui::text_center;

    let ctx = egui::Context::default();
    icons::install(&ctx);
    let mut workspace = Workspace::default();
    let frame = |workspace: &mut Workspace, events| {
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(740.0, 680.0))),
                events,
                ..Default::default()
            },
            |ui| show(ui, UiTokens::resolve(&ctx), workspace),
        );
        let shapes = std::mem::take(&mut output.shapes);
        output.drop_without_applying_deltas();
        shapes
    };
    let drag = |workspace: &mut Workspace, destination: &str| {
        let shapes = frame(workspace, Vec::new());
        let open = text_center(&shapes, "Open").expect("customize row label");
        let grip = shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Circle(dot) if dot.radius == 1.0 && dot.center.x < open.x => {
                    Some(dot.center)
                }
                _ => None,
            })
            .min_by(|a, b| open.distance_sq(*a).total_cmp(&open.distance_sq(*b)))
            .expect("customize grip");
        let target = text_center(&shapes, destination).expect("drop region") + vec2(0.0, 20.0);
        let pointer = |pos, pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        frame(workspace, vec![Event::PointerMoved(grip)]);
        frame(workspace, vec![pointer(grip, true)]);
        frame(workspace, vec![Event::PointerMoved(target)]);
        frame(workspace, vec![pointer(target, false)]);
    };
    drag(&mut workspace, "Available commands");
    assert_eq!(workspace.areas[1], [Item::Open]);
    assert!(!workspace.areas[0].contains(&Item::Open));
    drag(&mut workspace, "Toolbar");
    assert_eq!(workspace.areas[0].first(), Some(&Item::Open));
    assert!(workspace.areas[1].is_empty());
}
