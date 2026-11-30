use super::*;
use egui::{Id, Rect, ScrollArea, Vec2};
use std::ops::Range;

#[derive(Clone, Default)]
struct Cursor {
    row: Option<Id>,
    viewport: Range<usize>,
}

struct Visible<'n, 'a, K> {
    id: Id,
    depth: usize,
    open: Option<bool>,
    node: &'n TreeNode<'a, K>,
}

fn visible_rows<'n, 'a, K: std::hash::Hash + std::fmt::Debug>(
    data: &egui::util::IdTypeMap,
    id: Id,
    depth: usize,
    default_open: bool,
    nodes: &'n [TreeNode<'a, K>],
    visible: &mut Vec<Visible<'n, 'a, K>>,
) {
    for node in nodes {
        let id = id.with(&node.key);
        let open = (node.lazy || !node.children.is_empty()).then(|| {
            data.get_temp(id)
                .unwrap_or_else(|| node.default_open.unwrap_or(default_open))
        });
        visible.push(Visible {
            id,
            depth,
            open,
            node,
        });
        if open == Some(true) {
            visible_rows(data, id, depth + 1, default_open, &node.children, visible);
        }
    }
}

impl TreeView<'_> {
    /// A fixed-height row tree for large collections. Traversal visits expanded
    /// nodes and only rows within the scroll viewport become widgets. The host
    /// supplies the tree after any application-specific filtering.
    #[expect(
        clippy::too_many_lines,
        reason = "one virtual viewport and its navigation"
    )]
    pub fn show_virtualized<K: Copy + Eq + std::hash::Hash + std::fmt::Debug>(
        self,
        ui: &mut Ui,
        nodes: &[TreeNode<'_, K>],
        selected: Option<K>,
        viewport_height: f32,
    ) -> TreeResponse<K> {
        let id = ui.make_persistent_id(self.id_salt).with("virtual");
        let height = self
            .row_height
            .unwrap_or_else(|| {
                crate::UiTokens::for_surface(ui, self.surface)
                    .density
                    .row_height()
            })
            .max(1.0);
        let mut output = TreeResponse {
            activated: None,
            events: Vec::new(),
        };
        let mut rows = Vec::new();
        ui.data(|data| visible_rows(data, id, 0, self.default_open, nodes, &mut rows));
        if rows.is_empty() {
            return output;
        }
        let columns = self.column_width(ui);
        self.draw_headers(ui, height, columns);
        let mut cursor: Cursor = ui.data(|data| data.get_temp(id).unwrap_or_default());
        let viewport_height = viewport_height.max(height);
        let bounds = Rect::from_min_size(
            ui.next_widget_position(),
            Vec2::new(ui.available_width(), viewport_height),
        );
        let anchor = ui.interact(bounds, id, Sense::focusable_noninteractive());
        anchor.widget_info(|| egui::WidgetInfo::new(egui::Role::Tree));
        let active = anchor.has_focus();
        let before = cursor
            .row
            .and_then(|id| rows.iter().position(|row| row.id == id))
            .unwrap_or_else(|| cursor.viewport.start.min(rows.len() - 1));
        let mut at = before;
        let [up, down, left, right, home, end, enter, space, menu] = if active {
            crate::consume_plain_keys(
                ui,
                [
                    Key::ArrowUp,
                    Key::ArrowDown,
                    Key::ArrowLeft,
                    Key::ArrowRight,
                    Key::Home,
                    Key::End,
                    Key::Enter,
                    Key::Space,
                    Key::Menu,
                ],
            )
        } else {
            [false; 9]
        };
        if up || down || left || right {
            ui.memory_mut(|memory| memory.move_focus(egui::FocusDirection::None));
        }
        let row = &rows[at];
        let mut expanded = row.open;
        if home {
            at = 0;
        } else if end {
            at = rows.len() - 1;
        } else if up {
            at = at.saturating_sub(1);
        } else if down {
            at = (at + 1).min(rows.len() - 1);
        } else if (left && row.open == Some(true)) || (right && row.open == Some(false)) {
            expanded = Some(right);
        } else if left {
            at = rows[..at]
                .iter()
                .rposition(|parent| parent.depth < row.depth)
                .unwrap_or(at);
        } else if right && row.open == Some(true) {
            at = rows
                .get(at + 1)
                .filter(|child| child.depth > row.depth)
                .map_or(at, |_| at + 1);
        } else if enter || space {
            if let Some(open) = row.open {
                expanded = Some(!open);
            } else {
                activate(row.node, &mut output);
            }
        }
        if expanded != row.open
            && let Some(open) = expanded
        {
            ui.data_mut(|data| data.insert_temp(row.id, open));
            ui.ctx().request_repaint();
        }
        let mut scroll = ScrollArea::vertical()
            .id_salt(id)
            .max_height(viewport_height);
        if active
            && (at != before || enter || right || left || anchor.gained_focus())
            && !cursor.viewport.contains(&at)
        {
            #[expect(
                clippy::cast_precision_loss,
                reason = "a scroll offset is a UI coordinate"
            )]
            let offset = at as f32 * (height + ui.spacing().item_spacing.y);
            scroll = scroll.vertical_scroll_offset(offset);
        }
        cursor.row = Some(rows[at].id);
        let mut active_response = None;
        scroll.show_rows(ui, height, rows.len(), |ui, visible| {
            cursor.viewport = visible.clone();
            for index in visible {
                let row = &rows[index];
                let response = ui
                    .push_id(row.id, |ui| {
                        let current = (active && at == index)
                            || (selected == Some(row.node.key) && row.open.is_none());
                        let row_data = LeafRow {
                            node: row.node,
                            index,
                            current,
                            surface: self.surface,
                            height,
                        };
                        let sense = if self.draggable && row.open.is_none() {
                            Sense::CLICK | Sense::DRAG
                        } else {
                            Sense::CLICK
                        };
                        #[expect(
                            clippy::cast_precision_loss,
                            reason = "depth only affects visual indentation"
                        )]
                        let inset = (row.depth as f32 * branch_indent(ui, self.style))
                            .min(ui.available_width() * 0.6);
                        self.draw_node(ui, &row_data, sense, row.open, inset, columns)
                    })
                    .inner;
                if response.clicked() {
                    cursor.row = Some(row.id);
                    anchor.request_focus();
                    if let Some(open) = row.open {
                        ui.data_mut(|data| data.insert_temp(row.id, !open));
                        ui.ctx().request_repaint();
                    } else {
                        activate(row.node, &mut output);
                    }
                }
                if active && at == index {
                    active_response = Some(response.id);
                    let keyboard_menu = menu
                        || ui.input(|input| input.modifiers.shift && input.key_pressed(Key::F10));
                    if keyboard_menu {
                        output.events.push(TreeEvent::ContextMenu(
                            row.node.key,
                            response.rect.left_bottom(),
                        ));
                    }
                }
                if row.node.lazy && row.open == Some(true) {
                    output.events.push(TreeEvent::LoadChildren(row.node.key));
                }
                collect_row_events(
                    ui,
                    &mut output.events,
                    row.node.key,
                    &response,
                    self.draggable && row.open.is_none(),
                );
            }
        });
        if let Some(active_response) = active_response {
            ui.ctx().accesskit_node_builder(id, |node| {
                node.set_active_descendant(egui::accesskit::NodeId(active_response.value()));
            });
        }
        ui.data_mut(|data| data.insert_temp(id, cursor));
        output
    }
}

fn activate<K: Copy>(node: &TreeNode<'_, K>, output: &mut TreeResponse<K>) {
    if let Some(checked) = node.checked {
        output.events.push(TreeEvent::Checked(node.key, !checked));
    } else {
        output.activated = Some(node.key);
    }
}
