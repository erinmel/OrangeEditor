use egui::{Button, Direction, Rect, Sense, Ui, pos2, vec2};
use orange_ui_controls::{Surface, UiTokens, continuous_slider, drag_feedback, layout};
use orange_ui_controls::{
    menu::MenuTrigger,
    toolbar::{self as bars, Edge, Spacing},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Item {
    Open,
    Save,
    Undo,
    Divider,
    Fit,
    Run,
}

impl Item {
    fn label(self) -> &'static str {
        match self {
            Self::Open => "Open",
            Self::Save => "Save",
            Self::Undo => "Undo",
            Self::Divider => "Divider",
            Self::Fit => "Fit",
            Self::Run => "Run",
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

#[derive(Clone)]
struct Workspace {
    toolbar_width: f32,
    areas: [Vec<Item>; 2],
    active: Option<Item>,
    rail_spacing: Vec<Spacing>,
}

impl Default for Workspace {
    fn default() -> Self {
        Self {
            toolbar_width: 248.0,
            areas: [
                vec![
                    Item::Open,
                    Item::Save,
                    Item::Undo,
                    Item::Divider,
                    Item::Fit,
                    Item::Run,
                ],
                Vec::new(),
            ],
            active: None,
            rail_spacing: vec![Spacing::Divider],
        }
    }
}

impl Workspace {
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
}

pub(super) fn show(ui: &mut Ui, tokens: UiTokens) {
    let id = ui.scope_id().with("example-workspace");
    let mut workspace = ui
        .data(|data| data.get_temp::<Workspace>(id))
        .unwrap_or_default();
    let label = ui.label(format!("Toolbar width · {:.0} px", workspace.toolbar_width));
    continuous_slider(
        ui,
        Surface::Card,
        &mut workspace.toolbar_width,
        112.0..=400.0,
    )
    .labelled_by(label.id);
    ui.scope(|ui| {
        ui.set_width(workspace.toolbar_width.min(ui.available_width()));
        layout::toolbar(ui, tokens, |ui| toolbar(ui, &mut workspace));
    });
    ui.label(workspace.active.map_or("No command selected", Item::label));
    vertical_toolbar(ui, tokens, id, &mut workspace);
    let reorder = drag_feedback::Reorder::new(id);
    let mut zones = [Rect::NOTHING; 2];
    let mut slots = Vec::new();
    let mut pending_move = None;
    ui.weak("Drag a grip to reorder or move a command. Open a command for keyboard actions.");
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
                                egui::Popup::menu(&move_button).show(|ui| {
                                    let label = if area == 0 {
                                        "Remove from toolbar"
                                    } else {
                                        "Add to toolbar"
                                    };
                                    if super::menu_action(ui, label).clicked() {
                                        pending_move = Some((item, 1 - area, None));
                                        ui.close();
                                    }
                                    if index > 0 && super::menu_action(ui, "Move up").clicked() {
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
                                });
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
    ui.data_mut(|data| data.insert_temp(id, workspace));
}

fn vertical_toolbar(ui: &mut Ui, tokens: UiTokens, id: egui::Id, workspace: &mut Workspace) {
    ui.horizontal(|ui| {
        layout::island(tokens, tokens.theme.radii().radius_md).show(ui, |ui| {
            ui.vertical_centered(|ui| {
                ui.set_width(32.0);
                let flex_count = workspace
                    .rail_spacing
                    .iter()
                    .filter(|&&kind| kind == Spacing::Flexible)
                    .count();
                let fixed_extent: f32 = workspace
                    .rail_spacing
                    .iter()
                    .map(|kind| kind.extent(0.0))
                    .sum();
                let flexible = ((85.0 - fixed_extent) / flex_count.max(1) as f32).max(12.0);
                for (index, (item, glyph)) in [(Item::Open, '\u{e2c8}'), (Item::Run, '\u{e037}')]
                    .into_iter()
                    .enumerate()
                {
                    if index == 1 {
                        for &spacing in &workspace.rail_spacing {
                            let (rect, _) = ui.allocate_exact_size(
                                vec2(30.0, spacing.extent(flexible)),
                                Sense::hover(),
                            );
                            spacing.paint(ui, rect, Edge::Left);
                        }
                    }
                    let button = bars::rail_button(
                        ui,
                        id.with(item),
                        workspace.active == Some(item),
                        None,
                        Sense::click(),
                        |ui, rect, ink| {
                            orange_ui_controls::icons::paint_centered(
                                ui.painter(),
                                rect.center(),
                                glyph,
                                16.0,
                                ink,
                            )
                        },
                    )
                    .accessible_name(item.label())
                    .on_hover_text(item.label());
                    if button.clicked() {
                        workspace.active = Some(item);
                    }
                }
            });
        });
        ui.vertical(|ui| {
            ui.strong("Vertical toolbar");
            let add = super::action(ui, "Add spacing");
            if let Some(spacing) = bars::spacing_menu(
                ui,
                &add,
                Edge::Left,
                MenuTrigger::Button,
                ["Fixed spacer", "Flexible spacer", "Divider"],
            ) {
                workspace.rail_spacing.push(spacing);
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

fn grip_dots(ui: &Ui, rect: Rect, ink: egui::Color32) {
    for x in [-2.0, 2.0] {
        for y in [-4.0, 0.0, 4.0] {
            ui.painter()
                .circle_filled(rect.center() + vec2(x, y), 1.0, ink);
        }
    }
}

fn toolbar(ui: &mut Ui, workspace: &mut Workspace) {
    let font = egui::TextStyle::Button.resolve(ui.style());
    let size = ui.spacing().interact_size;
    let gap = ui.spacing().item_spacing.x;
    let padding = ui.spacing().button_padding.x * 2.0;
    let items = &workspace.areas[0];
    let widths = ui.fonts_mut(|fonts| {
        items
            .iter()
            .map(|item| {
                if *item == Item::Divider {
                    return Spacing::Divider.extent(0.0) + gap;
                }
                let title = fonts.layout_no_wrap(
                    item.label().to_owned(),
                    font.clone(),
                    egui::Color32::WHITE,
                );
                (title.size().x + padding).max(size.x) + gap
            })
            .collect::<Vec<_>>()
    });
    let priorities = items
        .iter()
        .copied()
        .map(Item::priority)
        .collect::<Vec<_>>();
    let visible = layout::fit_toolbar(ui.available_width(), size.y + gap, &priorities, |show| {
        widths
            .iter()
            .zip(show)
            .filter_map(|(&width, &show)| show.then_some(width))
            .sum()
    });
    let mut active = None;
    let mut overflow = Vec::new();
    for (&item, shown) in items.iter().zip(visible) {
        if item == Item::Divider {
            if shown {
                let (rect, _) = ui.allocate_exact_size(
                    vec2(Spacing::Divider.extent(0.0), size.y),
                    Sense::hover(),
                );
                Spacing::Divider.paint(ui, rect, Edge::Top);
            }
            continue;
        }
        if shown {
            if ui
                .add_sized(vec2(0.0, size.y), Button::new(item.label()))
                .clicked()
            {
                active = Some(item);
            }
        } else {
            overflow.push(item);
        }
    }
    if !overflow.is_empty() {
        layout::toolbar_overflow(ui, "More commands", |ui| {
            for item in overflow {
                if super::menu_action(ui, item.label()).clicked() {
                    active = Some(item);
                    orange_ui_controls::overlay::close(
                        ui,
                        orange_ui_controls::overlay::MenuCloseBehavior::CloseAll,
                    );
                }
            }
        });
    }
    if let Some(item) = active {
        workspace.active = Some(item);
    }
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
        [Spacing::Divider, Spacing::Flexible]
    );
}
