//! Layout helpers that reuse egui's spacing, sizing passes and widget IDs.
use egui::{Rect, Response, Ui, UiBuilder, pos2, vec2};

use crate::UiTokens;

pub fn flex<R>(ui: &mut Ui, contents: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<R> {
    ui.horizontal_wrapped(contents)
}

// A fill control needs a natural width in an unbounded scrolling or sizing pass.
// The paint clip can move independently of the parent's layout.
pub(crate) fn fill_width(ui: &Ui, preferred: Option<f32>) -> f32 {
    let available = ui.available_size_before_wrap().x;
    let preferred = preferred.filter(|width| width.is_finite());
    if available.is_finite() {
        preferred.unwrap_or(available).min(available).max(0.0)
    } else {
        preferred.unwrap_or(ui.spacing().text_edit_width).max(0.0)
    }
}

/// Reserves a fixed-size slot. Child painting and hit tests are clipped to the slot.
pub fn slot<R>(
    ui: &mut Ui,
    size: egui::Vec2,
    layout: egui::Layout,
    contents: impl FnOnce(&mut Ui) -> R,
) -> egui::InnerResponse<R> {
    let (rect, response) = ui.allocate_exact_size(size.max(egui::Vec2::ZERO), egui::Sense::hover());
    let mut child = clipped_child(ui, UiBuilder::new().layout(layout), rect, rect);
    egui::InnerResponse::new(contents(&mut child), response)
}

pub(crate) fn clipped_child(ui: &mut Ui, builder: UiBuilder, rect: Rect, clip: Rect) -> Ui {
    let mut child = ui.new_child(builder.max_rect(rect));
    child.set_clip_rect(ui.clip_rect().intersect(clip));
    child
}

fn column(ui: &mut Ui, builder: UiBuilder, bounds: Rect, width: f32) -> Ui {
    let rect = Rect::from_min_max(bounds.min, pos2(bounds.left() + width, bounds.bottom()));
    let clip = Rect::from_x_y_ranges(rect.x_range(), ui.clip_rect().y_range());
    let layout = egui::Layout::top_down(egui::Align::Min);
    let mut child = clipped_child(ui, builder.layout(layout), rect, clip);
    child.set_width(width);
    child
}

/// Reserves a capped width and measures the child's height. Horizontal overflow
/// is clipped at the assigned width.
pub fn bounded_width<R>(
    ui: &mut Ui,
    max_width: f32,
    contents: impl FnOnce(&mut Ui) -> R,
) -> egui::InnerResponse<R> {
    bounded_column(ui, max_width, UiBuilder::new(), contents)
}

pub(crate) fn bounded_column<R>(
    ui: &mut Ui,
    max_width: f32,
    builder: UiBuilder,
    contents: impl FnOnce(&mut Ui) -> R,
) -> egui::InnerResponse<R> {
    let width = fill_width(ui, Some(max_width));
    ui.allocate_ui_with_layout(
        vec2(width, 0.0),
        egui::Layout::top_down(egui::Align::Min),
        |ui| {
            let bounds = ui.available_rect_before_wrap();
            let mut child = column(ui, builder, bounds, width);
            let inner = contents(&mut child);
            ui.advance_cursor_after_rect(Rect::from_min_size(
                bounds.min,
                vec2(width, child.min_size().y),
            ));
            inner
        },
    )
}

/// Centers a vertical group in the available width, capped at `max_width`.
pub fn centered<R>(
    ui: &mut Ui,
    max_width: f32,
    contents: impl FnOnce(&mut Ui) -> R,
) -> egui::InnerResponse<R> {
    ui.vertical_centered(|ui| bounded_width(ui, max_width, contents).inner)
}

#[derive(Clone, Copy, Debug)]
pub struct ResponsiveGrid {
    pub min_cell_width: f32,
    pub max_columns: usize,
}

impl ResponsiveGrid {
    /// Fits equal-width columns into the parent. Cells may increase their row's height.
    pub fn show(self, ui: &mut Ui, count: usize, cell: impl FnMut(&mut Ui, usize)) {
        let gap = ui.spacing().item_spacing.x * 3.0;
        self.show_with_gap(ui, count, egui::Vec2::splat(gap), cell);
    }

    /// Sets column and row gaps independently. Nested cells keep the parent
    /// widget spacing and report only their measured height to the grid.
    #[expect(
        clippy::cast_precision_loss,
        reason = "column count is bounded by viewport width"
    )]
    pub fn show_with_gap(
        self,
        ui: &mut Ui,
        count: usize,
        gap: egui::Vec2,
        mut cell: impl FnMut(&mut Ui, usize),
    ) {
        if count == 0 {
            return;
        }
        let grid_id = ui.next_auto_id();
        let spacing = ui.spacing().item_spacing;
        let gap = gap.max(egui::Vec2::ZERO);
        let width = fill_width(ui, None);
        let columns = (1..=self.max_columns.min(count))
            .rev()
            .find(|&n| n as f32 * (self.min_cell_width + gap.x) - gap.x <= width)
            .unwrap_or(1);
        let cell_width = ((width - gap.x * (columns - 1) as f32) / columns as f32).max(0.0);
        ui.scope_builder(
            UiBuilder::new().layout(egui::Layout::top_down(egui::Align::Min)),
            |ui| {
                ui.spacing_mut().item_spacing = gap;
                for first in (0..count).step_by(columns) {
                    let bounds = ui.available_rect_before_wrap();
                    let mut height: f32 = 0.0;
                    for offset in 0..columns.min(count - first) {
                        let left = bounds.left() + offset as f32 * (cell_width + gap.x);
                        let bounds = Rect::from_min_max(pos2(left, bounds.top()), bounds.max);
                        let mut child = column(
                            ui,
                            UiBuilder::new().scope_id(grid_id.with(first + offset)),
                            bounds,
                            cell_width,
                        );
                        child.spacing_mut().item_spacing = spacing;
                        cell(&mut child, first + offset);
                        height = height.max(child.min_size().y);
                    }
                    ui.advance_cursor_after_rect(Rect::from_min_size(
                        bounds.min,
                        vec2(width, height),
                    ));
                }
            },
        );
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
    toolbar_overflow_with_sense(ui, label, egui::Sense::click(), |ui, _| show(ui))
}

/// Overflow anchor for a toolbar that manages its own tab stop.
/// The callback receives whether focus should enter the menu from the keyboard.
pub fn toolbar_overflow_with_sense(
    ui: &mut Ui,
    label: &str,
    sense: egui::Sense,
    show: impl FnOnce(&mut Ui, bool),
) -> Response {
    let width = ui
        .spacing()
        .interact_size
        .y
        .min(ui.available_width())
        .max(0.0);
    let trigger = crate::icon_button_with_sense(ui, width, None, None, sense, |ui, rect, ink| {
        let scale = (rect.width() / 12.0).min(1.0);
        for x in [-4.0, 0.0, 4.0] {
            ui.painter()
                .circle_filled(rect.center() + vec2(x * scale, 0.0), 1.25 * scale, ink);
        }
    })
    .accessible_name(label)
    .on_hover_text(label);
    let id = trigger.id.with("toolbar-overflow");
    let pending_focus = id.with("pending-focus");
    let child_focus = id.with("child-focus");
    if trigger.clicked() {
        let keyboard = !trigger.clicked_by(egui::PointerButton::Primary);
        ui.data_mut(|data| data.insert_temp(pending_focus, keyboard));
    }
    let popup = crate::overlay::show(ui, &trigger, id, None, |ui| {
        let enter = !ui.is_sizing_pass()
            && ui.data_mut(|data| data.remove_temp::<bool>(pending_focus).unwrap_or(false));
        show(ui, enter);
        if !ui.is_sizing_pass() {
            let owned = ui
                .memory(|memory| memory.focused())
                .and_then(|id| ui.ctx().read_response(id))
                .filter(|response| response.layer_id == ui.layer_id())
                .map(|response| response.id);
            ui.data_mut(|data| data.insert_temp(child_focus, owned));
        }
    });
    if !crate::overlay::is_open(ui.ctx(), id) {
        ui.data_mut(|data| data.remove::<Option<egui::Id>>(child_focus));
        if popup.is_some() {
            trigger.request_focus();
        }
    }
    trigger
}

/// Keyboard entry and arrow navigation for one toolbar.
#[derive(Debug)]
pub struct ToolbarFocus {
    id: egui::Id,
    entry: usize,
    next: usize,
}

fn focused_bar_item(ui: &Ui) -> egui::Id {
    egui::Id::unique(("orange-focused-bar-item", ui.ctx().viewport_id()))
}

impl ToolbarFocus {
    /// The number of enabled responses to register in this frame.
    pub fn new(ui: &Ui, id: egui::Id, count: usize) -> Self {
        Self::with_items(ui, id, count, &[])
    }

    /// Uses stable item IDs when a rail's items may be hidden or rearranged.
    pub fn for_items(ui: &Ui, id: egui::Id, items: &[egui::Id]) -> Self {
        Self::with_items(ui, id, items.len(), items)
    }

    fn with_items(ui: &Ui, id: egui::Id, count: usize, items: &[egui::Id]) -> Self {
        let previous = ui.data(|data| data.get_temp::<(usize, egui::Id)>(id));
        let entry = previous.map_or(0, |(index, focused)| {
            items
                .iter()
                .position(|&item| item == focused)
                .unwrap_or(index)
        });
        Self {
            id,
            entry: entry.min(count.saturating_sub(1)),
            next: 0,
        }
    }

    /// Call exactly once for each toolbar control, in draw order.
    pub fn sense(&mut self, enabled: bool) -> egui::Sense {
        self.sense_for(enabled, egui::Sense::click())
    }

    /// Preserves pointer behavior while exposing just one item to Tab.
    pub fn sense_for(&mut self, enabled: bool, sense: egui::Sense) -> egui::Sense {
        let entry = enabled && self.next == self.entry;
        self.next += usize::from(enabled);
        if entry {
            sense | egui::Sense::FOCUSABLE
        } else {
            sense.difference(egui::Sense::FOCUSABLE)
        }
    }

    /// Whether the focused widget was registered as a bar command last frame.
    pub fn has_focus(ui: &Ui) -> bool {
        let focused = ui.memory(|memory| memory.focused());
        let frame = ui.ctx().cumulative_frame_nr();
        let key = focused_bar_item(ui);
        ui.data(|data| data.get_temp::<(u64, egui::Id)>(key))
            .is_some_and(|(seen, id)| focused == Some(id) && seen.saturating_add(1) >= frame)
    }

    /// Pass the responses in the same order used to allocate their senses.
    pub fn finish(self, ui: &Ui, commands: &[Response]) {
        self.finish_on_axis(ui, commands, false);
    }

    /// Uses Up/Down navigation for a vertical rail, regardless of draw direction.
    pub fn finish_vertical(self, ui: &Ui, commands: &[Response]) {
        self.finish_on_axis(ui, commands, true);
    }

    fn finish_on_axis(self, ui: &Ui, commands: &[Response], vertical: bool) {
        if let Some(clicked) = commands
            .iter()
            .find(|command| command.clicked_by(egui::PointerButton::Primary))
        {
            clicked.request_focus();
        }
        let Some(focused) = commands
            .iter()
            .find(|command| command.enabled() && command.has_focus())
        else {
            return;
        };
        let mut visual = commands.to_vec();
        let coordinate = |response: &Response| {
            if vertical {
                response.rect.top()
            } else {
                response.rect.left()
            }
        };
        visual.sort_by(|a, b| coordinate(a).total_cmp(&coordinate(b)));
        let moved = move_group_focus(ui, &visual, vertical).and_then(|index| visual.get(index));
        let focused = moved.unwrap_or(focused);
        if let Some(index) = commands
            .iter()
            .filter(|command| command.enabled())
            .position(|command| command.id == focused.id)
        {
            let frame = ui.ctx().cumulative_frame_nr();
            let key = focused_bar_item(ui);
            ui.data_mut(|data| {
                data.insert_temp(self.id, (index, focused.id));
                data.insert_temp(key, (frame, focused.id));
            });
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
    pub rect: Rect,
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
        paint: impl FnOnce(&Ui, Rect, egui::Color32),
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
                let theme = UiTokens::resolve(ui.ctx()).theme;
                let ink = crate::theme::ensure_contrast(
                    theme.text,
                    ui.visuals().panel_fill,
                    crate::theme::UI_CONTRAST,
                );
                paint(ui, rect, ink);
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
        #[expect(
            clippy::expect_used,
            reason = "both closures above always run and set their controls"
        )]
        let ((grip, label), move_button) = (
            leading.expect("settings row draws leading controls"),
            move_button.expect("settings row draws trailing controls"),
        );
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
    fn a_grid_nested_in_a_flex_row_stacks_its_own_rows() {
        egui::Context::default()
            .run_ui(Default::default(), |ui| {
                slot(
                    ui,
                    vec2(230.0, 150.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        flex(ui, |ui| {
                            let mut placements = Vec::new();
                            ResponsiveGrid {
                                min_cell_width: 78.0,
                                max_columns: 2,
                            }
                            .show(ui, 4, |ui, _| {
                                placements.push(ui.label("Cell").rect.min);
                            });
                            assert!(placements[1].x > placements[0].x);
                            assert_eq!(placements[0].y, placements[1].y);
                            assert_eq!(placements[0].x, placements[2].x);
                            assert!(placements[2].y > placements[0].y);
                        });
                    },
                );
            })
            .drop_without_applying_deltas();
    }

    #[test]
    fn centered_stacks_use_the_available_width_without_overflowing() {
        let ctx = egui::Context::default();
        ctx.run_ui(egui::RawInput::default(), |ui| {
            for (width, expected) in [(340.0, 220.0), (160.0, 160.0)] {
                ui.scope(|ui| {
                    ui.set_width(width);
                    let bounds = ui.available_rect_before_wrap();
                    let stacked = centered(ui, 220.0, |ui| {
                        let bounds = ui.available_rect_before_wrap();
                        ui.allocate_exact_size(vec2(900.0, 40.0), egui::Sense::hover());
                        bounds
                    });
                    assert!((stacked.inner.width() - expected).abs() < 0.5);
                    assert!((stacked.inner.center().x - bounds.center().x).abs() < 0.5);
                    assert!(stacked.response.rect.right() <= bounds.right() + 0.5);
                    assert!(stacked.response.rect.height() >= 40.0);
                });
            }
        })
        .drop_without_applying_deltas();
    }

    #[test]
    fn bounded_children_in_flex_rows_reserve_width_but_report_height() {
        let ctx = egui::Context::default();
        ctx.run_ui(egui::RawInput::default(), |ui| {
            for child_width in [40.0, 500.0] {
                let spacing = ui.spacing().item_spacing.x;
                let row = flex(ui, |ui| {
                    let child = bounded_width(ui, 120.0, |ui| {
                        let clip = ui.clip_rect();
                        ui.allocate_exact_size(vec2(child_width, 50.0), egui::Sense::hover());
                        clip
                    });
                    let sibling = ui
                        .allocate_exact_size(vec2(40.0, 20.0), egui::Sense::hover())
                        .0;
                    assert!((child.inner.width() - 120.0).abs() < 0.5);
                    assert!((sibling.left() - child.response.rect.right() - spacing).abs() < 0.5);
                    assert!((child.response.rect.height() - 50.0).abs() < 0.5);
                });
                assert!((row.response.rect.width() - (160.0 + spacing)).abs() < 0.5);
            }
        })
        .drop_without_applying_deltas();
    }

    #[test]
    fn grid_keeps_column_edges_when_one_child_is_too_wide() {
        let ctx = egui::Context::default();
        ctx.run_ui(egui::RawInput::default(), |ui| {
            ui.scope(|ui| {
                ui.set_width(320.5);
                let bounds = ui.available_rect_before_wrap();
                let mut cells = Vec::new();
                ResponsiveGrid {
                    min_cell_width: 100.0,
                    max_columns: 2,
                }
                .show(ui, 4, |ui, offset| {
                    cells.push(ui.available_rect_before_wrap());
                    ui.allocate_exact_size(
                        vec2(if offset == 0 { 900.0 } else { 30.0 }, 40.0),
                        egui::Sense::hover(),
                    );
                });
                assert_eq!(cells[0].left(), cells[2].left());
                assert_eq!(cells[1].left(), cells[3].left());
                assert!((cells[1].right() - bounds.right()).abs() < 0.5);
                assert!(cells[2].top() >= cells[0].top() + 40.0);
                assert!(ui.min_rect().right() <= bounds.right() + 0.5);
            });
        })
        .drop_without_applying_deltas();
    }

    #[test]
    fn grid_reflow_preserves_control_ids_and_focused_widget() {
        let ctx = egui::Context::default();
        let mut first = Vec::new();
        for width in [340.0, 125.0] {
            let mut ids = Vec::new();
            ctx.run_ui(Default::default(), |ui| {
                ui.set_width(width);
                ResponsiveGrid {
                    min_cell_width: 100.0,
                    max_columns: 3,
                }
                .show(ui, 4, |ui, index| {
                    let button = ui.button("Action");
                    ids.push(button.id);
                    if index == 2 {
                        if first.is_empty() {
                            button.request_focus();
                        } else {
                            assert!(button.has_focus());
                        }
                    }
                });
            })
            .drop_without_applying_deltas();
            if first.is_empty() {
                first = ids;
            } else {
                assert_eq!(ids, first);
            }
        }
    }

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

    #[test]
    fn toolbar_overflow_anchor_fits_a_column_narrower_than_the_icon() {
        let ctx = egui::Context::default();
        ctx.run_ui(egui::RawInput::default(), |ui| {
            ui.set_width(14.0);
            let bounds = ui.available_rect_before_wrap();
            let trigger = toolbar_overflow(ui, "More commands", |_| {});
            assert_eq!(trigger.rect.width(), 14.0);
            assert!(bounds.contains_rect(trigger.rect));
        })
        .drop_without_applying_deltas();
    }
}
