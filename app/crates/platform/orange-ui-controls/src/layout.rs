//! Layout helpers that reuse egui's spacing, sizing passes and widget IDs.
use egui::{Response, Ui};

use crate::UiTokens;

pub fn flex<R>(ui: &mut Ui, contents: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<R> {
    ui.horizontal_wrapped(contents)
}

#[derive(Clone, Copy, Debug)]
pub struct ResponsiveGrid {
    pub min_cell_width: f32,
    pub max_columns: usize,
}

impl ResponsiveGrid {
    pub fn show(self, ui: &mut Ui, count: usize, mut cell: impl FnMut(&mut Ui, usize)) {
        let spacing = ui.spacing().item_spacing;
        let gap = spacing.x * 3.0;
        let width = ui.available_width();
        #[expect(
            clippy::cast_precision_loss,
            reason = "column count is bounded by viewport width"
        )]
        let columns = (1..=self.max_columns.min(count))
            .rev()
            .find(|&n| n as f32 * (self.min_cell_width + gap) - gap <= width)
            .unwrap_or(1);
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(gap, gap);
            for first in (0..count).step_by(columns) {
                ui.push_id(first, |ui| {
                    ui.columns(columns, |cells| {
                        for (offset, ui) in cells.iter_mut().take(count - first).enumerate() {
                            ui.spacing_mut().item_spacing = spacing;
                            ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                                ui.set_width(ui.available_width());
                                cell(ui, first + offset);
                            });
                        }
                    });
                });
            }
        });
    }
}

pub fn toolbar<R>(
    ui: &mut Ui,
    tokens: UiTokens,
    show: impl FnOnce(&mut Ui) -> R,
) -> egui::InnerResponse<R> {
    egui::Frame::new()
        .fill(tokens.theme.bg_elevated())
        .stroke(tokens.theme.container_border())
        .corner_radius(tokens.theme.radius)
        .inner_margin(tokens.density.spacing().sm)
        .show(ui, |ui| flex(ui, show).inner)
}

/// A toolbar overflow anchor with a caller-owned accessible label.
pub fn toolbar_overflow(ui: &mut Ui, label: &str, show: impl FnOnce(&mut Ui)) -> Response {
    let trigger = crate::icon_button(
        ui,
        ui.spacing().interact_size.y,
        None,
        None,
        |ui, rect, ink| {
            for x in [-4.0, 0.0, 4.0] {
                ui.painter()
                    .circle_filled(rect.center() + egui::vec2(x, 0.0), 1.25, ink);
            }
        },
    )
    .accessible_name(label)
    .on_hover_text(label);
    crate::overlay::show(
        ui,
        &trigger,
        trigger.id.with("toolbar-overflow"),
        None,
        show,
    );
    trigger
}

/// Fits ordered toolbar items into the available width. High priorities stay
/// visible longer, and equal priorities overflow from the end. A caller can
/// measure whole groups to account for spacing that changes with visibility.
pub fn fit_toolbar(
    available: f32,
    overflow_width: f32,
    priorities: &[u8],
    measure: impl Fn(&[bool]) -> f32,
) -> Vec<bool> {
    let mut visible = vec![true; priorities.len()];
    if measure(&visible) <= available {
        return visible;
    }
    let mut candidates = (0..priorities.len()).rev().collect::<Vec<_>>();
    candidates.sort_by_key(|&index| priorities[index]);
    for index in candidates {
        visible[index] = false;
        if measure(&visible) + overflow_width <= available {
            break;
        }
    }
    visible
}

/// Frame for a workspace region with a host-selected corner radius.
pub fn island(tokens: UiTokens, radius: u8) -> egui::Frame {
    egui::Frame::new()
        .fill(tokens.theme.layer(crate::SurfaceLayer::Raised))
        .stroke(tokens.theme.container_border())
        .corner_radius(radius)
        .inner_margin(tokens.density.spacing().md)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toolbar_overflow_reserves_the_trigger_and_keeps_priority_and_order() {
        let measure = |visible: &[bool]| visible.iter().filter(|&&show| show).map(|_| 20.0).sum();
        assert_eq!(fit_toolbar(80.0, 15.0, &[0, 1, 0, 3], measure), [true; 4]);
        assert_eq!(
            fit_toolbar(55.0, 15.0, &[0, 1, 0, 3], measure),
            [false, true, false, true]
        );
        assert_eq!(
            fit_toolbar(75.0, 15.0, &[0, 1, 0, 3], measure),
            [true, true, false, true]
        );
    }
}
