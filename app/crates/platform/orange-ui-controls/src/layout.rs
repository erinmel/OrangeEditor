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
    toolbar_overflow_with_sense(ui, label, egui::Sense::click(), show)
}

/// Overflow anchor for a toolbar that manages its own tab stop.
pub fn toolbar_overflow_with_sense(
    ui: &mut Ui,
    label: &str,
    sense: egui::Sense,
    show: impl FnOnce(&mut Ui),
) -> Response {
    let trigger = crate::icon_button_with_sense(
        ui,
        ui.spacing().interact_size.y,
        None,
        None,
        sense,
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

/// Keyboard entry and arrow navigation for one toolbar.
#[derive(Debug)]
pub struct ToolbarFocus {
    id: egui::Id,
    entry: usize,
    next: usize,
}

impl ToolbarFocus {
    /// The number of enabled responses to register in this frame.
    pub fn new(ui: &Ui, id: egui::Id, count: usize) -> Self {
        let entry = ui.data(|data| data.get_temp::<usize>(id)).unwrap_or(0);
        Self {
            id,
            entry: entry.min(count.saturating_sub(1)),
            next: 0,
        }
    }

    /// Call exactly once for each toolbar control, in draw order.
    pub fn sense(&mut self, enabled: bool) -> egui::Sense {
        let entry = enabled && self.next == self.entry;
        self.next += usize::from(enabled);
        if entry {
            egui::Sense::click()
        } else {
            egui::Sense::CLICK
        }
    }

    /// Pass the responses in the same order used to allocate their senses.
    pub fn finish(self, ui: &egui::Ui, commands: &[egui::Response]) {
        if let Some(clicked) = commands.iter().find(|command| command.clicked()) {
            clicked.request_focus();
        }
        let mut visual = commands.to_vec();
        visual.sort_by(|a, b| a.rect.left().total_cmp(&b.rect.left()));
        let moved = move_group_focus(ui, &visual, false).and_then(|index| visual.get(index));
        let focused = moved.or_else(|| commands.iter().find(|command| command.has_focus()));
        if let Some(focused) = focused
            && let Some(index) = commands
                .iter()
                .filter(|command| command.enabled())
                .position(|command| command.id == focused.id)
        {
            ui.data_mut(|data| data.insert_temp(self.id, index));
            if index != self.entry {
                ui.ctx().request_repaint();
            }
        }
    }
}

/// Moves focus among enabled responses in visual order. Returns the newly
/// focused position so a tab strip can also activate its destination.
pub fn move_group_focus(ui: &Ui, responses: &[Response], vertical: bool) -> Option<usize> {
    use egui::Key;

    let current = responses
        .iter()
        .position(|r| r.enabled() && r.has_focus())?;
    let (previous, next) = if vertical {
        (Key::ArrowUp, Key::ArrowDown)
    } else {
        (Key::ArrowLeft, Key::ArrowRight)
    };
    let [back, forward, first, last] =
        crate::consume_plain_keys(ui, [previous, next, Key::Home, Key::End]);
    let enabled = |index: usize| responses[index].enabled();
    let count = responses.len();
    let target = if first {
        (0..count).find(|&i| enabled(i))
    } else if last {
        (0..count).rev().find(|&i| enabled(i))
    } else if forward {
        (current + 1..count).chain(0..current).find(|&i| enabled(i))
    } else if back {
        (0..current)
            .rev()
            .chain((current + 1..count).rev())
            .find(|&i| enabled(i))
    } else {
        None
    }?;
    ui.memory_mut(|memory| memory.move_focus(egui::FocusDirection::None));
    responses[target].request_focus();
    responses[target].scroll_to_me(None);
    Some(target)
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

/// A row in the toolbar customizer. The host supplies the command and its labels.
#[derive(Debug)]
pub struct ToolbarSetting<'a> {
    pub title: &'a str,
    pub grip: (char, &'a str),
    pub move_label: &'a str,
    pub move_name: &'a str,
    pub trailing_width: f32,
}

/// Responses used to attach the host's drag payload and move commands.
#[derive(Debug)]
pub struct ToolbarSettingResponse {
    pub rect: egui::Rect,
    pub grip: Response,
    pub label: Response,
    pub move_button: Response,
}

#[cfg(feature = "icons")]
impl ToolbarSetting<'_> {
    pub fn show(
        self,
        ui: &mut Ui,
        visible: Option<&mut bool>,
        paint: impl FnOnce(&Ui, egui::Rect, egui::Color32),
    ) -> ToolbarSettingResponse {
        let mut leading = None;
        let mut move_button = None;
        let rect = crate::navigation::settings_row(
            ui,
            34.0,
            self.trailing_width,
            |ui| {
                let grip = crate::navigation::drag_grip(ui, self.grip.0, self.grip.1);
                let (rect, _) =
                    ui.allocate_exact_size(egui::Vec2::splat(16.0), egui::Sense::hover());
                paint(ui, rect, ui.visuals().selection.stroke.color);
                let label = ui.add(
                    egui::Label::new(egui::RichText::new(self.title).size(14.0))
                        .sense(egui::Sense::click())
                        .truncate(),
                );
                leading = Some((grip, label));
            },
            |ui| {
                move_button = Some(
                    crate::button(
                        ui,
                        crate::Surface::Panel,
                        crate::Action::Secondary,
                        true,
                        egui::Button::new(self.move_label),
                    )
                    .accessible_name(self.move_name),
                );
                if let Some(visible) = visible {
                    crate::checkbox(
                        ui,
                        crate::Surface::Dialog,
                        crate::CheckStyle::Toggle,
                        visible,
                        "",
                    )
                    .accessible_name(self.title);
                }
            },
        );
        let (grip, label) = leading.expect("settings row draws leading controls");
        let move_button = move_button.expect("settings row draws trailing controls");
        ToolbarSettingResponse {
            rect,
            grip,
            label,
            move_button,
        }
    }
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
