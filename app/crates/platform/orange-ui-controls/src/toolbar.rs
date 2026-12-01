//! Edge placement, spacing and positioning for host-owned toolbars and dock rails.
use egui::{AsIdSalt, Panel};

pub use crate::drag_feedback::{Marker, Reorder, edge_scroll, insertion, preview, target_at};
pub use crate::layout::{ToolbarFocus, fit_toolbar, toolbar_overflow, toolbar_overflow_with_sense};

/// The workspace edge occupied by a bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    Top,
    Bottom,
    Left,
    Right,
}

impl Edge {
    /// Builds an edge panel. The host sets its frame, extent and resize policy.
    pub fn panel(self, id: impl AsIdSalt) -> Panel {
        match self {
            Self::Top => Panel::top(id),
            Self::Bottom => Panel::bottom(id),
            Self::Left => Panel::left(id),
            Self::Right => Panel::right(id),
        }
        .show_separator_line(false)
    }

    pub fn is_horizontal(self) -> bool {
        matches!(self, Self::Top | Self::Bottom)
    }
}

/// Draws an icon rail button with an optional visible label and a separate focus ring.
/// The host sets the accessible name and handles activation or drag events.
pub fn rail_button(
    ui: &mut egui::Ui,
    id: egui::Id,
    active: bool,
    label: Option<&str>,
    sense: egui::Sense,
    paint_icon: impl FnOnce(&egui::Ui, egui::Rect, egui::Color32),
) -> egui::Response {
    use egui::{Rect, StrokeKind, TextStyle, Vec2, pos2, vec2};

    let available = ui.available_size_before_wrap().x.max(0.0);
    let side = crate::ICON_BUTTON_SIDE;
    let width = label
        .map_or(side, |_| (available - 4.0).max(side))
        .min(available);
    let height = if label.is_some() { side } else { width };
    let (_, rect) = ui.allocate_space(vec2(width, height));
    let response = ui.interact(rect, id, sense);
    let visuals = ui.visuals();
    let palette = crate::ControlColors::of(ui);
    let active_fill = palette.accent_state_fill(visuals.panel_fill);
    let ink = crate::theme::ensure_contrast(
        palette.text,
        if active {
            active_fill
        } else {
            visuals.panel_fill
        },
        crate::theme::TEXT_CONTRAST,
    );
    let base = if active {
        active_fill
    } else {
        visuals.panel_fill
    };
    let (fill, border) = crate::interaction_face(ui, &response, base, ink);
    let icon_ink = if active {
        palette.accent_state_ink(fill)
    } else {
        ink
    };
    let radius = visuals.widgets.inactive.corner_radius;
    ui.painter()
        .rect(rect, radius, fill, border, StrokeKind::Inside);
    if crate::visible_focus(ui, &response) {
        ui.painter().rect_stroke(
            rect.shrink(1.0),
            radius,
            crate::focus_against(crate::UiTokens::resolve(ui.ctx()).theme.focus_ring, fill),
            StrokeKind::Inside,
        );
    }
    let icon_slot = width.min(side);
    if icon_slot > 0.0 {
        paint_icon(
            ui,
            Rect::from_center_size(
                pos2(rect.left() + icon_slot * 0.5, rect.center().y),
                Vec2::splat((icon_slot - 4.0).clamp(0.0, 16.0)),
            ),
            icon_ink,
        );
    }
    if let Some(label) = label
        && width > 31.0
    {
        let mut job = egui::text::LayoutJob::simple_singleline(
            label.to_owned(),
            TextStyle::Small.resolve(ui.style()),
            ink,
        );
        job.wrap.max_width = width - 31.0;
        job.wrap.max_rows = 1;
        let painter = ui.painter_at(rect);
        let galley = painter.layout_job(job);
        painter.galley(
            pos2(rect.left() + 27.0, rect.center().y - galley.size().y * 0.5),
            galley,
            ink,
        );
    }
    response
}

#[cfg(test)]
#[test]
fn narrow_rail_button_keeps_its_icon_centered_in_both_axes() {
    for width in [12.0, 26.0] {
        egui::Context::default()
            .run_ui(egui::RawInput::default(), |ui| {
                ui.set_width(width);
                let mut icon = egui::Rect::NOTHING;
                let response = rail_button(
                    ui,
                    egui::Id::unique("rail-icon"),
                    false,
                    Some("Long rail label"),
                    egui::Sense::click(),
                    |_, rect, _| icon = rect,
                );
                assert_eq!(response.rect.width(), width);
                assert!(response.rect.contains_rect(icon));
                assert_eq!(response.rect.center(), icon.center());
            })
            .drop_without_applying_deltas();
    }
}

/// Spacing items used by command bars and dock rails.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Spacing {
    Fixed,
    Flexible,
    Divider,
}

impl Spacing {
    pub const ALL: [Self; 3] = [Self::Fixed, Self::Flexible, Self::Divider];
    pub const MIN_DRAG_EXTENT: f32 = 9.0;

    pub fn extent(self, flexible: f32) -> f32 {
        match self {
            Self::Fixed => 16.0,
            Self::Flexible => flexible,
            Self::Divider => 12.0,
        }
    }

    /// Allocate a pointer-draggable spacing item without adding a toolbar tab stop.
    pub fn drag_handle(
        self,
        ui: &mut egui::Ui,
        edge: Edge,
        cross_extent: f32,
        flexible: f32,
        label: &str,
    ) -> egui::Response {
        self.show(ui, edge, cross_extent, flexible, label, true)
    }

    /// Displays spacing with the same geometry in fixed and rearrangeable bars.
    pub fn show(
        self,
        ui: &mut egui::Ui,
        edge: Edge,
        cross_extent: f32,
        flexible: f32,
        label: &str,
        draggable: bool,
    ) -> egui::Response {
        let extent = self.extent(flexible).max(Self::MIN_DRAG_EXTENT);
        let size = if edge.is_horizontal() {
            egui::vec2(extent, cross_extent)
        } else {
            egui::vec2(cross_extent, extent)
        };
        let sense = if draggable {
            egui::Sense::click_and_drag()
        } else {
            egui::Sense::hover()
        };
        let (rect, response) = ui.allocate_exact_size(size, sense);
        // Outside rearranging, fixed and flexible spacing is plain room: its grip
        // marks would read as stray glyphs. A divider is always drawn.
        if draggable || self == Self::Divider {
            self.paint(ui, rect, edge);
        }
        let response = response.on_hover_text(label);
        if draggable {
            response
                .accessible_name(label)
                .on_hover_and_drag_cursor(egui::CursorIcon::Grab)
        } else {
            response
        }
    }

    pub fn paint(self, ui: &egui::Ui, rect: egui::Rect, edge: Edge) {
        if !rect.is_positive() {
            return;
        }
        let direction = if edge.is_horizontal() {
            egui::Vec2::X
        } else {
            egui::Vec2::Y
        };
        let cross = egui::vec2(direction.y, direction.x);
        let painter = ui.painter_at(rect);
        let center = rect.center();
        let colors = crate::ControlColors::of(ui);
        let background = crate::theme::surrounding_fill(ui);
        let outline =
            |ink| crate::theme::ensure_contrast(ink, background, crate::theme::UI_CONTRAST);
        match self {
            Self::Divider => {
                let half = cross * (cross.dot(rect.size()) * 0.5 - 2.0).max(0.0);
                painter.line_segment(
                    [center - half, center + half],
                    egui::Stroke::new(1.0, outline(colors.border)),
                );
            }
            Self::Fixed => {
                let ink = outline(colors.muted_text);
                for offset in [-3.0, 3.0] {
                    let tick = center + direction * offset;
                    painter.line_segment(
                        [tick - cross * 2.0, tick + cross * 2.0],
                        egui::Stroke::new(1.0, ink),
                    );
                }
            }
            Self::Flexible if direction.dot(rect.size()) >= 9.0 => {
                let ink = outline(colors.muted_text);
                for offset in [-3.0, 0.0, 3.0] {
                    painter.circle_filled(center + direction * offset, 0.9, ink);
                }
            }
            Self::Flexible => {}
        }
    }
}

/// Shows spacing choices. Labels are supplied in fixed, flexible, divider order.
pub fn spacing_menu(
    ui: &egui::Ui,
    trigger: &egui::Response,
    edge: Edge,
    kind: crate::menu::MenuTrigger,
    labels: [&str; 3],
) -> Option<Spacing> {
    let items = std::array::from_fn::<_, 3, _>(|index| crate::menu::MenuItem {
        id: Spacing::ALL[index],
        label: labels[index],
        icon: None,
        shortcut: None,
        enabled: true,
    });
    crate::menu::show_with_icons(
        ui,
        crate::UiTokens::for_surface(ui, crate::Surface::Dialog),
        trigger,
        kind,
        &items,
        |spacing, ui, rect, _| spacing.paint(ui, rect, edge),
    )
}

/// Positions leading, centered and trailing groups along the bar's length.
/// The host measures fixed content and removes overflow before fitting the groups.
#[derive(Clone, Copy, Debug)]
pub struct GroupPositions {
    pub starts: [f32; 3],
    pub extents: [f32; 3],
    pub flexible_extent: f32,
}

impl GroupPositions {
    pub fn fit(available: f32, fixed: [f32; 3], flexible: [f32; 3], spacer_limit: f32) -> Self {
        let flexible_extent = ((available - fixed.iter().sum::<f32>()).max(0.0)
            / flexible.iter().sum::<f32>().max(1.0))
        .min(spacer_limit);
        let extents = std::array::from_fn(|index| fixed[index] + flexible_extent * flexible[index]);
        let [left, middle, right] = extents;
        let trailing = (available - right).max(left + middle);
        let centered = ((available - middle) / 2.0).clamp(left, (trailing - middle).max(left));
        Self {
            starts: [0.0, centered, trailing],
            extents,
            flexible_extent,
        }
    }
}

#[derive(Clone, Default)]
struct OverflowFocus {
    visible: Vec<egui::Id>,
    trigger: Option<egui::Id>,
    displaced: Option<egui::Id>,
}

/// Transfers focus to overflow when resize hides a command, and restores it
/// when the command fits again or the trigger disappears. Call after laying out both surfaces.
pub fn retain_overflow_focus(
    ui: &egui::Ui,
    id: egui::Id,
    visible: &[egui::Response],
    trigger: Option<&egui::Response>,
) {
    let mut state = ui
        .data_mut(|data| data.remove_temp::<OverflowFocus>(id))
        .unwrap_or_default();
    let focused = ui.memory(|memory| memory.focused());
    let visible_id = |id| visible.iter().find(|item| item.id == id && item.enabled());
    let on_trigger = state.trigger.is_some() && state.trigger == focused;
    if let Some(restored) = state.displaced.filter(|_| on_trigger).and_then(visible_id) {
        restored.request_focus();
        state.displaced = None;
    } else if let Some(trigger) = trigger {
        if let Some(focused) = focused
            && state.visible.contains(&focused)
            && visible_id(focused).is_none()
        {
            state.displaced = Some(focused);
            trigger.request_focus();
        } else if on_trigger && focused != Some(trigger.id) {
            trigger.request_focus();
        }
    } else {
        let focused_child = state.trigger.is_some_and(|trigger| {
            let popup = trigger.with("toolbar-overflow");
            let child = ui.data_mut(|data| {
                data.remove_temp::<Option<egui::Id>>(popup.with("child-focus"))
                    .flatten()
            });
            crate::overlay::close_id(ui.ctx(), popup);
            child.is_some() && child == focused
        });
        if on_trigger || focused_child {
            let next = visible
                .iter()
                .find(|item| item.enabled() && !state.visible.contains(&item.id))
                .or_else(|| visible.iter().find(|item| item.enabled()));
            if let Some(next) = next {
                next.request_focus();
            }
        }
        state.displaced = None;
    }
    state.visible.clear();
    state.visible.extend(visible.iter().map(|item| item.id));
    state.trigger = trigger.map(|item| item.id);
    ui.data_mut(|data| data.insert_temp(id, state));
}

#[cfg(test)]
#[test]
fn groups_share_flexible_space_and_keep_visual_order() {
    let wide = GroupPositions::fit(300.0, [30.0, 50.0, 25.0], [1.0, 0.0, 1.0], 60.0);
    assert_eq!(wide.flexible_extent, 60.0);
    assert_eq!(wide.extents, [90.0, 50.0, 85.0]);
    assert_eq!(wide.starts, [0.0, 125.0, 215.0]);
    let narrow = GroupPositions::fit(100.0, [30.0, 50.0, 25.0], [1.0, 0.0, 1.0], 60.0);
    assert_eq!(narrow.flexible_extent, 0.0);
    assert_eq!(narrow.starts, [0.0, 30.0, 80.0]);
}

#[cfg(test)]
#[test]
fn divider_spans_each_toolbar_edge_as_a_thin_rule() {
    use egui::{Rect, Shape, pos2, vec2};

    let ctx = egui::Context::default();
    let output = ctx.run_ui(egui::RawInput::default(), |ui| {
        for (index, edge) in [Edge::Top, Edge::Bottom, Edge::Left, Edge::Right]
            .into_iter()
            .enumerate()
        {
            let size = if edge.is_horizontal() {
                vec2(12.0, 32.0)
            } else {
                vec2(32.0, 12.0)
            };
            Spacing::Divider.paint(
                ui,
                Rect::from_min_size(pos2(20.0 + index as f32 * 40.0, 20.0), size),
                edge,
            );
        }
    });
    let strokes = output
        .shapes
        .iter()
        .filter_map(|shape| match &shape.shape {
            Shape::LineSegment { points, stroke } if stroke.width == 1.0 => {
                Some(points[1] - points[0])
            }
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(
        strokes,
        [
            vec2(0.0, 28.0),
            vec2(0.0, 28.0),
            vec2(28.0, 0.0),
            vec2(28.0, 0.0)
        ]
    );
    output.drop_without_applying_deltas();
}

#[cfg(test)]
#[test]
fn vertical_spacing_choices_leave_the_parent_menu_available_for_more_additions() {
    use egui::{Event, Id, PointerButton};
    use orange_testkit::ui::{click, text_center};

    let ctx = egui::Context::default();
    let root = Id::unique("vertical-toolbar-context");
    let mut inserted = Vec::new();
    let mut frame = |events| {
        let mut output = ctx.run_ui(
            egui::RawInput {
                events,
                ..Default::default()
            },
            |ui| {
                let rail = ui.button("Vertical toolbar");
                crate::overlay::context_menu(ui, &rail, root, |ui| {
                    let trigger = ui.button("Add spacing");
                    if let Some(spacing) = spacing_menu(
                        ui,
                        &trigger,
                        Edge::Left,
                        crate::menu::MenuTrigger::Button,
                        ["Fixed spacer", "Flexible spacer", "Divider"],
                    ) {
                        inserted.push(spacing);
                    }
                });
            },
        );
        let shapes = std::mem::take(&mut output.shapes);
        output.drop_without_applying_deltas();
        shapes
    };
    let mut choose = |label: &str, button: PointerButton| {
        let shapes = frame(Vec::<Event>::new());
        click(
            text_center(&shapes, label).expect(label),
            button,
            |events| {
                frame(events);
            },
        );
    };
    choose("Vertical toolbar", PointerButton::Secondary);
    for label in ["Fixed spacer", "Flexible spacer", "Divider"] {
        choose("Add spacing", PointerButton::Primary);
        choose(label, PointerButton::Primary);
        assert!(crate::overlay::is_open(&ctx, root));
    }
    assert_eq!(inserted, Spacing::ALL);
}

#[cfg(test)]
#[test]
fn overflow_returns_focus_to_the_displaced_command_after_resize() {
    let ctx = egui::Context::default();
    let id = egui::Id::unique("test-overflow-focus");
    let command = id.with("command");
    let overflow = id.with("overflow");
    for (wide, expected) in [(true, command), (false, overflow), (true, command)] {
        ctx.run_ui(egui::RawInput::default(), |ui| {
            let widget = |ui: &mut egui::Ui, id| {
                let (_, rect) = ui.allocate_space(egui::vec2(32.0, 28.0));
                ui.interact(rect, id, egui::Sense::click())
            };
            let visible = wide.then(|| [widget(ui, command)]);
            let trigger = (!wide).then(|| widget(ui, overflow));
            if ctx.memory(|memory| memory.focused()).is_none() {
                ctx.memory_mut(|memory| memory.request_focus(command));
            }
            retain_overflow_focus(
                ui,
                id,
                visible.as_ref().map_or(&[], |items| items.as_slice()),
                trigger.as_ref(),
            );
        })
        .drop_without_applying_deltas();
        assert!(ctx.memory(|memory| memory.has_focus(expected)));
    }
}

#[cfg(test)]
#[test]
fn widening_the_toolbar_closes_overflow_and_recovers_focused_child() {
    let ctx = egui::Context::default();
    let key = egui::Id::unique("open-overflow-resize");
    let frame = |wide: bool, events| {
        let mut ids = (egui::Id::NULL, egui::Id::NULL);
        ctx.run_ui(
            egui::RawInput {
                events,
                ..Default::default()
            },
            |ui| {
                let visible = wide.then(|| ui.button("Save"));
                let trigger = (!wide).then(|| {
                    toolbar_overflow_with_sense(ui, "More", egui::Sense::click(), |ui, entered| {
                        let command = ui.button("Save");
                        if entered {
                            command.request_focus();
                        }
                    })
                });
                retain_overflow_focus(ui, key, visible.as_slice(), trigger.as_ref());
                ids = (
                    trigger
                        .as_ref()
                        .map_or(egui::Id::NULL, |response| response.id),
                    visible
                        .as_ref()
                        .map_or(egui::Id::NULL, |response| response.id),
                );
            },
        )
        .drop_without_applying_deltas();
        ids
    };
    let (trigger, _) = frame(false, vec![]);
    ctx.memory_mut(|memory| memory.request_focus(trigger));
    frame(
        false,
        vec![egui::Event::Key {
            key: egui::Key::Enter,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }],
    );
    frame(false, vec![]);
    assert!(
        ctx.memory(|memory| memory.focused())
            .is_some_and(|id| id != trigger)
    );
    let (_, visible) = frame(true, vec![]);
    assert!(ctx.memory(|memory| memory.has_focus(visible)));
    assert!(!crate::overlay::is_open(
        &ctx,
        trigger.with("toolbar-overflow")
    ));
}
