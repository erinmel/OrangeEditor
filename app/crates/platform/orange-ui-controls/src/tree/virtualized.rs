use super::*;
use egui::{Id, Rect, ScrollArea, Vec2};
use std::{ops::Range, sync::Arc};

#[derive(Clone, Default)]
struct Cursor {
    row: Option<(usize, Id)>,
    viewport: Range<usize>,
}

struct Row {
    id: Id,
    depth: usize,
    open: Option<bool>,
    parent: Option<usize>,
    sibling: usize,
}

#[derive(Clone)]
struct RowIndex {
    revision: u64,
    default_open: bool,
    rows: Arc<Vec<Row>>,
}

fn visible_rows<K: std::hash::Hash + std::fmt::Debug>(
    data: &egui::util::IdTypeMap,
    root: Id,
    default_open: bool,
    nodes: &[TreeNode<'_, K>],
) -> Vec<Row> {
    let mut rows: Vec<Row> = Vec::new();
    let mut stack = vec![(None::<usize>, nodes.iter().enumerate())];
    while let Some((parent, siblings)) = stack.last_mut() {
        let Some((sibling, node)) = siblings.next() else {
            stack.pop();
            continue;
        };
        let parent = *parent;
        let id = parent.map_or(root, |index| rows[index].id).with(&node.key);
        let open = (node.lazy || !node.children.is_empty()).then(|| {
            data.get_temp(id)
                .unwrap_or_else(|| node.default_open.unwrap_or(default_open))
        });
        let index = rows.len();
        rows.push(Row {
            id,
            depth: stack.len() - 1,
            open,
            parent,
            sibling,
        });
        if open == Some(true) && !node.children.is_empty() {
            stack.push((Some(index), node.children.iter().enumerate()));
        }
    }
    rows
}

fn resolve_row<'n, 'a, K: std::hash::Hash + std::fmt::Debug>(
    root: Id,
    mut nodes: &'n [TreeNode<'a, K>],
    rows: &[Row],
    index: usize,
    path: &mut Vec<usize>,
) -> Option<&'n TreeNode<'a, K>> {
    path.clear();
    let mut current = Some(index);
    while let Some(index) = current {
        path.push(index);
        current = rows[index].parent;
    }
    let mut id = root;
    let mut node = None;
    for &index in path.iter().rev() {
        let row = &rows[index];
        let next = nodes.get(row.sibling)?;
        id = id.with(&next.key);
        if id != row.id || row.open.is_some() != (next.lazy || !next.children.is_empty()) {
            return None;
        }
        node = Some(next);
        nodes = &next.children;
    }
    node
}

impl TreeView<'_> {
    /// A fixed-height row tree for large collections. Traversal visits expanded
    /// nodes and only rows within the scroll viewport become widgets. The host
    /// supplies the tree after any application-specific filtering.
    pub fn show_virtualized<K: Copy + Eq + std::hash::Hash + std::fmt::Debug>(
        self,
        ui: &mut Ui,
        nodes: &[TreeNode<'_, K>],
        selected: Option<K>,
        viewport_height: f32,
    ) -> TreeResponse<K> {
        self.show_virtual_rows(ui, nodes, selected, viewport_height, None)
    }

    /// Retains the expanded row index across frames. Change `revision` when
    /// roots or children are added, removed, reordered or reparented, or their
    /// keys, lazy state or default expansion change. Labels, selection, icons
    /// and checked values are read from the current nodes.
    pub fn show_virtualized_cached<K: Copy + Eq + std::hash::Hash + std::fmt::Debug>(
        self,
        ui: &mut Ui,
        nodes: &[TreeNode<'_, K>],
        selected: Option<K>,
        viewport_height: f32,
        revision: u64,
    ) -> TreeResponse<K> {
        self.show_virtual_rows(ui, nodes, selected, viewport_height, Some(revision))
    }

    #[expect(
        clippy::too_many_lines,
        reason = "virtual viewport interaction and navigation"
    )]
    fn show_virtual_rows<K: Copy + Eq + std::hash::Hash + std::fmt::Debug>(
        self,
        ui: &mut Ui,
        nodes: &[TreeNode<'_, K>],
        selected: Option<K>,
        viewport_height: f32,
        revision: Option<u64>,
    ) -> TreeResponse<K> {
        let id = ui.make_persistent_id(self.id_salt).with("virtual");
        let cache_id = id.with(("row-index", ui.ctx().viewport_id()));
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
        let rows = revision
            .and_then(|revision| {
                ui.data(|data| data.get_temp::<RowIndex>(cache_id))
                    .filter(|index| {
                        index.revision == revision && index.default_open == self.default_open
                    })
                    .map(|index| index.rows)
            })
            .unwrap_or_else(|| {
                let rows =
                    Arc::new(ui.data(|data| visible_rows(data, id, self.default_open, nodes)));
                if let Some(revision) = revision {
                    ui.data_mut(|data| {
                        data.insert_temp(
                            cache_id,
                            RowIndex {
                                revision,
                                default_open: self.default_open,
                                rows: rows.clone(),
                            },
                        )
                    });
                }
                rows
            });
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
            .and_then(|(previous, id)| {
                if rows.get(previous).is_some_and(|row| row.id == id) {
                    Some(previous)
                } else {
                    rows.iter().position(|row| row.id == id)
                }
            })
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
        let mut path = Vec::new();
        let mut index_changed = false;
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
            at = row.parent.unwrap_or(at);
        } else if right && row.open == Some(true) {
            at = rows
                .get(at + 1)
                .filter(|child| child.depth > row.depth)
                .map_or(at, |_| at + 1);
        } else if enter || space {
            if let Some(open) = row.open {
                expanded = Some(!open);
            } else if let Some(node) = resolve_row(id, nodes, &rows, at, &mut path) {
                activate(node, &mut output);
            } else {
                index_changed = true;
            }
        }
        if expanded != row.open
            && let Some(open) = expanded
        {
            ui.data_mut(|data| data.insert_temp(row.id, open));
            index_changed = true;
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
        cursor.row = Some((at, rows[at].id));
        let mut active_response = None;
        scroll.show_rows(ui, height, rows.len(), |ui, visible| {
            cursor.viewport = visible.clone();
            for index in visible {
                let row = &rows[index];
                let Some(node) = resolve_row(id, nodes, &rows, index, &mut path) else {
                    index_changed = true;
                    ui.allocate_space(egui::vec2(0.0, height));
                    continue;
                };
                let response = ui
                    .push_id(row.id, |ui| {
                        let current = (active && at == index)
                            || (selected == Some(node.key) && row.open.is_none());
                        let row_data = LeafRow {
                            node,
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
                    cursor.row = Some((index, row.id));
                    anchor.request_focus();
                    if let Some(open) = row.open {
                        ui.data_mut(|data| data.insert_temp(row.id, !open));
                        index_changed = true;
                    } else {
                        activate(node, &mut output);
                    }
                }
                if active && at == index {
                    active_response = Some(response.id);
                    let keyboard_menu = menu
                        || ui.input(|input| input.modifiers.shift && input.key_pressed(Key::F10));
                    if keyboard_menu {
                        output.events.push(TreeEvent::ContextMenu(
                            node.key,
                            response.rect.left_bottom(),
                        ));
                    }
                }
                if node.lazy && row.open == Some(true) {
                    output.events.push(TreeEvent::LoadChildren(node.key));
                }
                collect_row_events(
                    ui,
                    &mut output.events,
                    node.key,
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
        ui.data_mut(|data| {
            data.insert_temp(id, cursor);
            if index_changed && revision.is_some() {
                data.remove::<RowIndex>(cache_id);
            }
        });
        if index_changed {
            ui.request_repaint();
        }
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

#[cfg(test)]
#[test]
fn cached_tree_hashes_only_visible_rows_until_topology_changes() {
    use std::hash::{Hash, Hasher};
    use std::sync::atomic::{AtomicUsize, Ordering};

    static HASHES: AtomicUsize = AtomicUsize::new(0);
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    struct Key(usize);
    impl Hash for Key {
        fn hash<H: Hasher>(&self, state: &mut H) {
            HASHES.fetch_add(1, Ordering::Relaxed);
            self.0.hash(state);
        }
    }

    let ctx = egui::Context::default();
    let mut nodes = (0..2_000)
        .map(|key| TreeNode::leaf(Key(key), "Track"))
        .collect::<Vec<_>>();
    let frame = |nodes: &[TreeNode<'_, Key>], revision| {
        HASHES.store(0, Ordering::Relaxed);
        ctx.run_ui(Default::default(), |ui| {
            TreeView::new("cached-tree").show_virtualized_cached(ui, nodes, None, 160.0, revision);
        })
        .drop_without_applying_deltas();
        HASHES.load(Ordering::Relaxed)
    };
    assert!(frame(&nodes, 0) >= 2_000);
    nodes[0].label = "Changed presentation";
    assert!(frame(&nodes, 0) < 50);
    nodes.swap(0, 1);
    assert!(frame(&nodes, 1) >= 2_000);
    assert!(frame(&nodes, 1) < 50);
}

#[cfg(test)]
#[test]
fn cached_tree_updates_after_user_expands_and_collapses_a_branch() {
    use orange_testkit::ui::{click, text_center};

    let ctx = egui::Context::default();
    let nodes = [TreeNode::branch(
        0,
        "Group",
        vec![TreeNode::leaf(1, "Child")],
    )];
    let frame = |events| {
        let output = ctx.run_ui(
            egui::RawInput {
                events,
                ..Default::default()
            },
            |ui| {
                TreeView {
                    default_open: false,
                    ..TreeView::new("cached-expand")
                }
                .show_virtualized_cached(ui, &nodes, None, 160.0, 0);
            },
        );
        let group = text_center(&output.shapes, "Group").unwrap();
        let shows_child = text_center(&output.shapes, "Child").is_some();
        output.drop_without_applying_deltas();
        (group, shows_child)
    };
    let (group, shows_child) = frame(vec![]);
    assert!(!shows_child);
    click(group, egui::PointerButton::Primary, |events| {
        frame(events);
    });
    assert!(frame(vec![]).1);
    click(group, egui::PointerButton::Primary, |events| {
        frame(events);
    });
    assert!(!frame(vec![]).1);
}
