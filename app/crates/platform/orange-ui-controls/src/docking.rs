//! Dock rails and tool panels around a host-owned central workspace.
use crate::toolbar::Edge;
use egui::{Id, Rect, Ui};

/// Vertical spacing between a side-panel boundary and its island surface.
pub const PANEL_CONTENT_VERTICAL_INSET: i8 = 4;
/// Spacing between a side-panel island and the central workspace.
pub const PANEL_WORKSPACE_GUTTER: i8 = 8;
const PANEL_EDGE_INSET: i8 = 3;

/// Area being drawn by the host. Rails are ordered top left, top right, bottom left, bottom right.
#[derive(Clone, Copy, Debug)]
pub enum Region<T> {
    Rail(usize),
    Tool(T),
}

#[cfg(test)]
#[test]
fn narrow_workspace_keeps_center_space_with_all_docks_open() {
    for size in [egui::vec2(160.0, 100.0), egui::vec2(1280.0, 720.0)] {
        egui::Context::default()
            .run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, size)),
                    ..Default::default()
                },
                |ui| {
                    let before = ui.available_rect_before_wrap();
                    let layout = show(
                        ui,
                        Id::unique("responsive-dock"),
                        112.0,
                        [Some(0); 4],
                        [400.0; 3],
                        |ui, region| {
                            if matches!(region, Region::Tool(_)) {
                                assert!(ui.clip_rect().expand(0.5).contains_rect(ui.max_rect()));
                                ui.allocate_exact_size(
                                    egui::vec2(800.0, 800.0),
                                    egui::Sense::hover(),
                                );
                            }
                        },
                    );
                    let center = ui.available_rect_before_wrap();
                    assert!(
                        center.width() >= before.width() * 0.10 - 1.0,
                        "{before:?} -> {center:?}"
                    );
                    assert!(
                        center.height() >= before.height() * 0.40 - 1.0,
                        "{before:?} -> {center:?}"
                    );
                    for (_, edge, min, max) in layout.splitters {
                        assert!(min <= max);
                        assert!(
                            before.expand(1.0).contains_rect(edge),
                            "{edge:?} outside {before:?}"
                        );
                    }
                },
            )
            .drop_without_applying_deltas();
    }
}

/// Panel index, inner drag edge, minimum extent, and maximum extent.
pub type Splitter = (usize, Rect, f32, f32);

/// Geometry of a dock after reserving space for the tools and rails.
#[derive(Debug)]
pub struct Layout {
    pub targets: [Rect; 4],
    pub rails: [Rect; 4],
    pub splitters: Vec<Splitter>,
}

/// Draws four tool slots and two split rails, leaving the center available to the host.
pub fn show<T: Copy>(
    ui: &mut Ui,
    id: Id,
    rail_width: f32,
    active: [Option<T>; 4],
    sizes: [f32; 3],
    mut show: impl FnMut(&mut Ui, Region<T>),
) -> Layout {
    let mut targets = [egui::Rect::NOTHING; 4];
    let mut rails = [egui::Rect::NOTHING; 4];
    let rail_width = rail_width.clamp(0.0, ui.available_width().max(0.0) * 0.20);
    for side in 0..2 {
        let rail = if side == 0 {
            Edge::Left.panel(id.with("left-tabs"))
        } else {
            Edge::Right.panel(id.with("right-tabs"))
        };
        rail.resizable(false)
            .frame(egui::Frame::NONE.fill(ui.visuals().panel_fill))
            .exact_size(rail_width)
            .show(ui, |ui| {
                let bounds = ui.max_rect().intersect(ui.clip_rect());
                for area in [side, side + 2] {
                    let at_bottom = area >= 2;
                    let inset = (bounds.height() * 0.25).clamp(0.0, 3.0);
                    let mut rect = bounds.shrink2(egui::vec2(0.0, inset));
                    if at_bottom {
                        rect.min.y = bounds.center().y;
                    } else {
                        rect.max.y = bounds.center().y;
                    }
                    rails[area] = rect;
                    let layout = if at_bottom {
                        egui::Layout::bottom_up(egui::Align::Center)
                    } else {
                        egui::Layout::top_down(egui::Align::Center)
                    };
                    let mut rail = ui.new_child(
                        egui::UiBuilder::new()
                            .id_salt(area)
                            .max_rect(rect)
                            .layout(layout),
                    );
                    rail.set_clip_rect(rect);
                    rail.spacing_mut().item_spacing.y = 2.0;
                    show(&mut rail, Region::Rail(area));
                }
            });
    }
    let mut splitters = Vec::new();
    let bottom = [active[2], active[3]];
    if bottom.iter().any(Option::is_some) {
        let max = ui.available_height().max(0.0) * 0.55;
        let min = 70.0_f32.min(max);
        let panel = Edge::Bottom
            .panel(id.with("bottom-content"))
            .resizable(false)
            .frame(
                egui::Frame::NONE
                    .fill(ui.visuals().panel_fill)
                    .inner_margin(egui::Margin::symmetric(3, 4)),
            )
            .exact_size(sizes[2].clamp(min, max))
            .show(ui, |ui| {
                if let [Some(left), Some(right)] = bottom {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    ui.columns(2, |columns| {
                        for (index, tool) in [left, right].into_iter().enumerate() {
                            let column = &mut columns[index];
                            let bounds = column.max_rect().intersect(column.clip_rect());
                            targets[index + 2] = targets[index + 2].union(bounds);
                            show_tool(column, bounds, tool, &mut show);
                        }
                    });
                } else if let Some(tool) = bottom[0].or(bottom[1]) {
                    let bounds = ui.max_rect().intersect(ui.clip_rect());
                    let center = bounds.center().x;
                    targets[2] = targets[2].union(egui::Rect::from_min_max(
                        bounds.min,
                        egui::pos2(center, bounds.bottom()),
                    ));
                    targets[3] = targets[3].union(egui::Rect::from_min_max(
                        egui::pos2(center, bounds.top()),
                        bounds.max,
                    ));
                    show_tool(ui, bounds, tool, &mut show);
                }
            });
        let rect = panel.response.rect;
        splitters.push((
            2,
            egui::Rect::from_min_max(rect.left_top(), rect.right_top()),
            min,
            max,
        ));
    }
    let side_max = ui.available_width().max(0.0) * 0.38;
    let side_min = 100.0_f32.min(side_max);
    for (area, target) in targets.iter_mut().enumerate().take(2) {
        if let Some(tool) = active[area] {
            let content = if area == 0 {
                Edge::Left.panel(id.with("left-content"))
            } else {
                Edge::Right.panel(id.with("right-content"))
            };
            let panel = content
                .resizable(false)
                .frame(
                    egui::Frame::NONE
                        .fill(ui.visuals().panel_fill)
                        .inner_margin(egui::Margin {
                            left: if area == 0 {
                                PANEL_EDGE_INSET
                            } else {
                                PANEL_WORKSPACE_GUTTER
                            },
                            right: if area == 0 {
                                PANEL_WORKSPACE_GUTTER
                            } else {
                                PANEL_EDGE_INSET
                            },
                            top: PANEL_CONTENT_VERTICAL_INSET,
                            bottom: PANEL_CONTENT_VERTICAL_INSET,
                        }),
                )
                .exact_size(sizes[area].clamp(side_min, side_max))
                .show(ui, |ui| {
                    let bounds = ui.max_rect().intersect(ui.clip_rect());
                    show_tool(ui, bounds, tool, &mut show);
                });
            *target = panel.response.rect;
            let rect = panel.response.rect;
            let x = if area == 0 { rect.right() } else { rect.left() };
            splitters.push((
                area,
                egui::Rect::from_min_max(egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())),
                side_min,
                side_max,
            ));
        }
    }
    Layout {
        targets,
        rails,
        splitters,
    }
}

fn show_tool<T>(ui: &mut Ui, bounds: Rect, tool: T, show: &mut impl FnMut(&mut Ui, Region<T>)) {
    let bounds = Rect::from_min_max(bounds.min, bounds.max.max(bounds.min));
    let layout = *ui.layout();
    let mut content = crate::layout::clipped_child(
        ui,
        egui::UiBuilder::new().id_salt("dock-tool").layout(layout),
        bounds,
        bounds,
    );
    show(&mut content, Region::Tool(tool));
}
