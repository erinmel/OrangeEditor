//! Dock rails and tool panels around a host-owned central workspace.
use egui::{Id, Rect, Ui};

/// Area being drawn by the host. Rails are ordered top left, top right, bottom left, bottom right.
#[derive(Clone, Copy, Debug)]
pub enum Region<T> {
    Rail(usize),
    Tool(T),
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
    for side in 0..2 {
        let rail = if side == 0 {
            egui::Panel::left(id.with("left-tabs"))
        } else {
            egui::Panel::right(id.with("right-tabs"))
        };
        rail.resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::NONE.fill(ui.visuals().panel_fill))
            .exact_size(rail_width)
            .show(ui, |ui| {
                let bounds = ui.max_rect().intersect(ui.clip_rect());
                for area in [side, side + 2] {
                    let at_bottom = area >= 2;
                    let mut rect = bounds.shrink2(egui::vec2(0.0, 3.0));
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
        let max = (ui.available_height() * 0.55).max(70.0);
        let panel = egui::Panel::bottom(id.with("bottom-content"))
            .resizable(false)
            .show_separator_line(false)
            .frame(
                egui::Frame::NONE
                    .fill(ui.visuals().panel_fill)
                    .inner_margin(egui::Margin::symmetric(3, 4)),
            )
            .exact_size(sizes[2].clamp(70.0, max))
            .show(ui, |ui| {
                if let [Some(left), Some(right)] = bottom {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    ui.columns(2, |columns| {
                        for (index, tool) in [left, right].into_iter().enumerate() {
                            let column = &mut columns[index];
                            let bounds = column.max_rect().intersect(column.clip_rect());
                            targets[index + 2] = targets[index + 2].union(bounds);
                            column.set_clip_rect(column.clip_rect().intersect(bounds));
                            show(column, Region::Tool(tool));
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
                    show(ui, Region::Tool(tool));
                }
            });
        let rect = panel.response.rect;
        splitters.push((
            2,
            egui::Rect::from_min_max(rect.left_top(), rect.right_top()),
            70.0,
            max,
        ));
    }
    let side_max = (ui.available_width() * 0.38).max(100.0);
    for (area, target) in targets.iter_mut().enumerate().take(2) {
        if let Some(tool) = active[area] {
            let content = if area == 0 {
                egui::Panel::left(id.with("left-content"))
            } else {
                egui::Panel::right(id.with("right-content"))
            };
            let panel = content
                .resizable(false)
                .show_separator_line(false)
                .frame(
                    egui::Frame::NONE
                        .fill(ui.visuals().panel_fill)
                        .inner_margin(egui::Margin::symmetric(3, 4)),
                )
                .exact_size(sizes[area].clamp(100.0, side_max))
                .show(ui, |ui| show(ui, Region::Tool(tool)));
            *target = panel.response.rect;
            let rect = panel.response.rect;
            let x = if area == 0 { rect.right() } else { rect.left() };
            splitters.push((
                area,
                egui::Rect::from_min_max(egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())),
                100.0,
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
