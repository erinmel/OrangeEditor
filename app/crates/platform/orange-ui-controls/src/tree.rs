//! Trees: expandable branches with guides and disclosure arrows, keyboard navigation
//! across visible rows, and [`TreeView`], a data-driven tree that filters, reveals and
//! activates rows the same way while browsing and while searching.
//!
//! Browsing uses one Tab stop per tree: Up/Down move between visible rows, Left/Right
//! collapse, expand or move between parent and child, Home/End jump to the ends.
//! While searching, focus stays in the search field and Up/Down/Enter drive the
//! current result through [`crate::catalogue::CatalogueState`].
mod virtualized;

use crate::catalogue::SearchNavigation;
use crate::{
    Action, AnimationConfig, ControlColors, SPACE_MEDIUM, SPACE_SMALL, Surface, paint_chevron,
    widget_states, with_style,
};
use egui::{Id, Key, Response, Sense, Stroke, Ui};

/// Presentation choices for expandable tree branches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TreeStyle {
    pub guides: bool,
    pub arrows: bool,
    pub branch_background: bool,
}

impl Default for TreeStyle {
    fn default() -> Self {
        Self {
            guides: true,
            arrows: true,
            branch_background: false,
        }
    }
}

/// Optional styling shared by the plain and virtualized tree renderers.
#[derive(Clone, Copy, Debug, Default)]
pub struct TreeAppearance {
    pub indent: Option<f32>,
    pub guide_color: Option<egui::Color32>,
    pub branch_fill: Option<egui::Color32>,
    pub disclosure: Option<fn(&Ui, egui::Rect, f32, egui::Color32)>,
}

impl TreeAppearance {
    const TAG: &str = "orange-tree-appearance";

    pub fn scope<R>(self, ui: &mut Ui, contents: impl FnOnce(&mut Ui) -> R) -> R {
        let info = egui::UiStackInfo::default().with_tag_value(Self::TAG, self);
        ui.scope_builder(egui::UiBuilder::new().ui_stack_info(info), contents)
            .inner
    }

    fn of(ui: &Ui) -> Self {
        ui.stack()
            .iter()
            .find_map(|stack| stack.tags().get_downcast::<Self>(Self::TAG).copied())
            .unwrap_or_default()
    }
}

/// Draws a compact disclosure row with native keyboard and expanded-state semantics.
pub fn section<R>(
    ui: &mut Ui,
    surface: Surface,
    header: egui::CollapsingHeader,
    contents: impl FnOnce(&mut Ui) -> R,
) -> egui::CollapsingResponse<R> {
    section_styled(ui, surface, header, TreeStyle::default(), contents)
}

/// Draws a branch with optional guides, arrows, and a grouped surface.
pub fn section_styled<R>(
    ui: &mut Ui,
    surface: Surface,
    header: egui::CollapsingHeader,
    tree: TreeStyle,
    contents: impl FnOnce(&mut Ui) -> R,
) -> egui::CollapsingResponse<R> {
    let theme = ControlColors::of(ui);
    let body_style = ui.style().clone();
    let ui_tokens = crate::UiTokens::for_surface(ui, surface);
    crate::layout::bounded_width(ui, f32::INFINITY, |ui| {
        let right = ui.available_rect_before_wrap().right();
        AnimationConfig::with_native_selection(ui, |ui| {
            with_style(ui, surface, Action::Menu, |ui| {
                let spacing = ui.spacing_mut();
                spacing.interact_size.y = 26.0;
                spacing.button_padding = egui::vec2(SPACE_MEDIUM, 3.0);
                spacing.indent_ends_with_horizontal_line = false;
                spacing.indent = if tree.arrows || tree.guides {
                    20.0
                } else {
                    9.0
                };
                spacing.item_spacing.x = SPACE_SMALL;
                let background = branch_fill(ui, ui_tokens, true);
                let visuals = ui.visuals_mut();
                visuals.collapsing_header_frame = true;
                visuals.indent_has_left_vline = tree.guides;
                visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, theme.border);
                let radius = visuals.widgets.inactive.corner_radius;
                for state in widget_states(&mut visuals.widgets) {
                    state.bg_stroke = Stroke::NONE;
                    state.corner_radius = radius;
                    state.expansion = 0.0;
                }
                visuals.widgets.inactive.weak_bg_fill = if tree.branch_background {
                    background
                } else {
                    egui::Color32::TRANSPARENT
                };
                visuals.widgets.active.bg_stroke = Stroke::new(1.0, theme.focus);
                header
                    .icon(move |ui, openness, response| {
                        if tree.arrows {
                            let angle = (openness - 1.0) * std::f32::consts::FRAC_PI_2;
                            paint_chevron(ui, response.rect.center(), angle, theme.muted_text);
                        }
                    })
                    .show(ui, |ui| {
                        ui.set_style(body_style);
                        let width = right - ui.available_rect_before_wrap().left();
                        crate::layout::bounded_width(ui, width, |ui| {
                            if tree.branch_background {
                                egui::Frame::new()
                                    .fill(background)
                                    .corner_radius(radius)
                                    .inner_margin(3)
                                    .show(ui, contents)
                                    .inner
                            } else {
                                contents(ui)
                            }
                        })
                        .inner
                    })
            })
        })
    })
    .inner
}

#[derive(Clone, Default)]
struct TreeRows {
    /// Set while [`keyboard`] collects rows; branches outside one ignore it.
    active: bool,
    depth: usize,
    entry: usize,
    rows: Vec<(Response, usize, Option<bool>)>,
}

fn tree_rows_id() -> Id {
    Id::unique("orange-catalogue-tree-rows")
}

/// The index the next row takes in the enclosing keyboard tree, if one is collecting.
fn tree_position(ui: &Ui) -> Option<usize> {
    ui.data_mut(|data| {
        let tree = data.get_temp_mut_or_default::<TreeRows>(tree_rows_id());
        tree.active.then_some(tree.rows.len())
    })
}

/// Groups the branches and result rows drawn by `contents` into a keyboard tree.
/// Use it for browsing. Search results can keep navigation in their search field.
pub fn keyboard<R>(ui: &mut Ui, contents: impl FnOnce(&mut Ui) -> R) -> R {
    let id = tree_rows_id();
    let entry_id = ui.scope_id().with("tree-tab-entry");
    let previous = ui.data_mut(|data| {
        let previous = data.remove_temp::<TreeRows>(id).filter(|tree| tree.active);
        let entry = data.get_temp(entry_id).unwrap_or(0);
        data.insert_temp(
            id,
            TreeRows {
                active: true,
                entry,
                ..TreeRows::default()
            },
        );
        previous
    });
    let result = contents(ui);
    let rows = ui.data_mut(|data| {
        let rows = data.remove_temp::<TreeRows>(id).unwrap_or_default();
        if let Some(previous) = previous {
            data.insert_temp(id, previous);
        }
        rows
    });
    navigate_tree(ui, &rows.rows);
    let entry = rows
        .rows
        .iter()
        .position(|(row, _, _)| row.has_focus())
        .unwrap_or({
            if rows.entry < rows.rows.len() {
                rows.entry
            } else {
                0
            }
        });
    if entry != rows.entry {
        ui.data_mut(|data| data.insert_temp(entry_id, entry));
        ui.ctx().request_repaint();
    }
    result
}

fn navigate_tree(ui: &Ui, rows: &[(Response, usize, Option<bool>)]) {
    let Some(index) = rows
        .iter()
        .position(|(row, _, _)| row.enabled() && row.has_focus())
    else {
        return;
    };
    let [up, down, left, right, first, last] = crate::consume_plain_keys(
        ui,
        [
            Key::ArrowUp,
            Key::ArrowDown,
            Key::ArrowLeft,
            Key::ArrowRight,
            Key::Home,
            Key::End,
        ],
    );
    if !(up || down || left || right || first || last) {
        return;
    }
    ui.memory_mut(|memory| memory.move_focus(egui::FocusDirection::None));
    let (row, depth, expanded) = &rows[index];
    if (left && *expanded == Some(true)) || (right && *expanded == Some(false)) {
        if let Some(mut state) = egui::collapsing_header::CollapsingState::load(ui.ctx(), row.id) {
            state.set_open(right);
            state.store(ui.ctx());
            ui.request_repaint();
        }
        return;
    }
    let enabled = |(row, _, _): &&(Response, usize, Option<bool>)| row.enabled();
    let target = if first {
        rows.iter().find(enabled)
    } else if last {
        rows.iter().rev().find(enabled)
    } else if up {
        rows[..index].iter().rev().find(enabled)
    } else if down {
        rows[index + 1..].iter().find(enabled)
    } else if left {
        rows[..index]
            .iter()
            .rev()
            .find(|(row, parent_depth, _)| row.enabled() && parent_depth < depth)
    } else if right && *expanded == Some(true) {
        rows[index + 1..]
            .iter()
            .take_while(|(_, child_depth, _)| child_depth > depth)
            .find(|(row, child_depth, _)| row.enabled() && *child_depth == depth + 1)
    } else {
        None
    };
    if let Some((next, _, _)) = target {
        next.request_focus();
        next.scroll_to_me(None);
    }
}

/// Draw a branch. Filtered trees open their matching branches independently of browse state.
#[allow(clippy::too_many_arguments)]
pub fn branch<R>(
    ui: &mut Ui,
    surface: Surface,
    salt: impl std::hash::Hash + std::fmt::Debug,
    label: impl Into<egui::WidgetText>,
    default_open: bool,
    searching: bool,
    style: TreeStyle,
    contents: impl FnOnce(&mut Ui) -> R,
) -> egui::CollapsingResponse<R> {
    let Some(position) = tree_position(ui) else {
        return section_styled(
            ui,
            surface,
            egui::CollapsingHeader::new(label)
                .id_salt((salt, searching))
                .default_open(default_open || searching)
                .open(searching.then_some(true)),
            style,
            contents,
        );
    };
    let tree_id = tree_rows_id();
    let id = ui.make_persistent_id((salt, searching));
    let mut state = egui::collapsing_header::CollapsingState::load_with_default_open(
        ui.ctx(),
        id,
        default_open,
    );
    let sense = tree_sense(ui, position, Sense::click());
    let height = crate::UiTokens::for_surface(ui, surface)
        .density
        .row_height();
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), height), Sense::hover());
    let row = ui.interact(rect, id, sense);
    if row.clicked() {
        row.request_focus();
        state.toggle(ui);
    }
    let label = label.into();
    row.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::TreeItem, row.enabled(), label.text())
    });
    ui.ctx()
        .accesskit_node_builder(row.id, |node| node.set_expanded(state.is_open()));
    let tokens = crate::UiTokens::for_surface(ui, surface);
    crate::paint_list_row(
        ui,
        surface,
        &row,
        false,
        branch_fill(ui, tokens, style.branch_background),
    );
    let openness = state.openness(ui.ctx());
    let inset = branch_indent(ui, style);
    if ui.is_rect_visible(rect) {
        let colors = ControlColors::of(ui);
        if style.arrows {
            paint_disclosure(
                ui,
                egui::pos2(rect.left() + 11.0, rect.center().y),
                (openness - 1.0) * std::f32::consts::FRAC_PI_2,
                colors.muted_text,
            );
        }
        let galley = label.into_galley(
            ui,
            Some(egui::TextWrapMode::Truncate),
            (rect.width() - inset - SPACE_SMALL).max(0.0),
            egui::TextStyle::Body,
        );
        let top = rect.center().y - galley.size().y * 0.5;
        ui.painter_at(rect)
            .galley(egui::pos2(rect.left() + inset, top), galley, colors.text);
    }
    ui.data_mut(|data| {
        let tree = data.get_temp_mut_or_default::<TreeRows>(tree_id);
        tree.rows
            .push((row.clone(), tree.depth, Some(state.is_open())));
        tree.depth += 1;
    });
    let body = AnimationConfig::with_native_selection(ui, |ui| {
        ui.scope(|ui| {
            // Keep a usable leaf column even when several branches are nested.
            ui.spacing_mut().indent = inset.min((rect.width() - 88.0).max(0.0));
            ui.spacing_mut().indent_ends_with_horizontal_line = false;
            ui.visuals_mut().indent_has_left_vline = style.guides;
            ui.visuals_mut().widgets.noninteractive.bg_stroke = Stroke::new(
                1.0,
                TreeAppearance::of(ui)
                    .guide_color
                    .unwrap_or(tokens.theme.border_subtle().color),
            );
            state.show_body_indented(&row, ui, |ui| {
                crate::layout::bounded_width(ui, f32::INFINITY, contents).inner
            })
        })
        .inner
    });
    ui.data_mut(|data| data.get_temp_mut_or_default::<TreeRows>(tree_id).depth -= 1);
    let (body_response, body_returned) =
        body.map_or((None, None), |body| (Some(body.response), Some(body.inner)));
    egui::CollapsingResponse {
        header_response: row,
        body_response,
        body_returned,
        openness,
    }
}

fn branch_indent(ui: &Ui, style: TreeStyle) -> f32 {
    TreeAppearance::of(ui)
        .indent
        .filter(|indent| indent.is_finite() && *indent >= 4.0)
        .unwrap_or(if style.arrows { 22.0 } else { SPACE_MEDIUM })
}

fn paint_disclosure(ui: &Ui, center: egui::Pos2, angle: f32, ink: egui::Color32) {
    if let Some(draw) = TreeAppearance::of(ui).disclosure {
        draw(
            ui,
            egui::Rect::from_center_size(center, egui::Vec2::splat(14.0)),
            angle,
            ink,
        );
    } else {
        paint_chevron(ui, center, angle, ink);
    }
}

fn branch_fill(ui: &Ui, tokens: crate::UiTokens, enabled: bool) -> egui::Color32 {
    if let Some(fill) = TreeAppearance::of(ui).branch_fill {
        return fill;
    }
    if enabled {
        tokens.theme.layer(crate::SurfaceLayer::Elevated)
    } else {
        egui::Color32::TRANSPARENT
    }
}

fn tree_sense(ui: &Ui, position: usize, sense: Sense) -> Sense {
    let entry = ui.data_mut(|data| {
        data.get_temp_mut_or_default::<TreeRows>(tree_rows_id())
            .entry
    });
    if entry == position {
        sense
    } else {
        sense - Sense::FOCUSABLE
    }
}

/// Allocate a result with shared selection chrome and a plain-text accessible name.
/// The caller draws the result's text, icons, or preview inside the returned rectangle.
pub fn leaf(
    ui: &mut Ui,
    surface: Surface,
    height: f32,
    name: &str,
    current: bool,
    sense: Sense,
) -> Response {
    let row = tree_row(ui, height, name, current, sense);
    crate::list_row(ui, surface, &row, current);
    row
}

pub(crate) fn tree_row(
    ui: &mut Ui,
    height: f32,
    name: &str,
    current: bool,
    sense: Sense,
) -> Response {
    let position = tree_position(ui);
    let sense = position.map_or(sense, |position| tree_sense(ui, position, sense));
    let (_, row) = ui.allocate_exact_size(egui::vec2(ui.available_width(), height), sense);
    if position.is_some() && row.clicked() {
        row.request_focus();
    }
    row.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::accesskit::Role::Button,
            ui.is_enabled(),
            current,
            name,
        )
    });
    ui.data_mut(|data| {
        let tree = data.get_temp_mut_or_default::<TreeRows>(tree_rows_id());
        if tree.active {
            tree.rows.push((row.clone(), tree.depth, None));
        }
    });
    row
}

/// Draws a leaf with its label, shared selection chrome and keyboard-tree registration.
pub fn label_leaf(
    ui: &mut Ui,
    surface: Surface,
    height: f32,
    label: &str,
    current: bool,
) -> Response {
    let row = tree_row(ui, height, label, current, Sense::click());
    let ink = if current {
        selected_row_ink(ui, surface, &row)
    } else {
        crate::list_row(ui, surface, &row, false);
        ControlColors::of(ui).text
    };
    if ui.is_rect_visible(row.rect) {
        let inset = row.rect.shrink2(egui::vec2(SPACE_MEDIUM, 0.0));
        let font = egui::TextStyle::Body.resolve(ui.style());
        let mut job = egui::text::LayoutJob::simple_singleline(label.to_owned(), font, ink);
        job.wrap.max_width = inset.width().max(1.0);
        job.wrap.max_rows = 1;
        let galley = ui.painter().layout_job(job);
        let top = inset.center().y - galley.size().y * 0.5;
        ui.painter_at(row.rect)
            .galley(egui::pos2(inset.left(), top), galley, ink);
    }
    row
}

fn selected_row_ink(ui: &Ui, surface: Surface, row: &Response) -> egui::Color32 {
    let colors = ControlColors::of(ui);
    let theme = crate::UiTokens::for_surface(ui, surface).theme;
    let surrounding = colors.background(surface);
    let base = surrounding.lerp_to_gamma(colors.primary, 0.88);
    let (hover, press) = crate::pointer_state(row);
    let fill = base.lerp_to_gamma(
        crate::solid_accent_ink(surrounding),
        hover * 0.08 + press * 0.08,
    );
    let ink = crate::solid_accent_ink(fill);
    if ui.is_rect_visible(row.rect) {
        let outline = if crate::visible_focus(ui, row) {
            crate::focus_against(theme.focus_ring, fill)
        } else {
            theme.control_outline()
        };
        ui.painter_at(row.rect).rect(
            row.rect,
            theme.radii().radius_sm,
            fill,
            outline,
            egui::StrokeKind::Inside,
        );
    }
    ink
}

/// One node of a [`TreeView`]. A node without children is a leaf.
#[derive(Clone, Debug)]
pub struct TreeNode<'a, K> {
    pub key: K,
    pub label: &'a str,
    /// Extra search terms that are not shown, such as synonyms or translations.
    pub keywords: &'a str,
    /// A branch's hover help and accessible description.
    pub description: &'a str,
    /// A coloured glyph drawn before a branch's label.
    pub icon: Option<TreeIcon>,
    /// Whether a branch starts open while browsing; `None` follows
    /// [`TreeView::default_open`].
    pub default_open: Option<bool>,
    pub children: Vec<TreeNode<'a, K>>,
    /// The host has not supplied this branch's children yet.
    pub lazy: bool,
    /// An optional checkbox whose state belongs to the host.
    pub checked: Option<bool>,
    /// Additional values, displayed in end-aligned columns.
    pub columns: Vec<&'a str>,
}

/// A glyph from an icon font, drawn before a branch label.
#[derive(Clone, Debug, PartialEq)]
pub struct TreeIcon {
    pub glyph: char,
    pub color: egui::Color32,
    pub family: egui::FontFamily,
}

impl<'a, K> TreeNode<'a, K> {
    pub const fn leaf(key: K, label: &'a str) -> Self {
        Self::branch(key, label, Vec::new())
    }

    pub const fn branch(key: K, label: &'a str, children: Vec<Self>) -> Self {
        Self {
            key,
            label,
            keywords: "",
            description: "",
            icon: None,
            default_open: None,
            children,
            lazy: false,
            checked: None,
            columns: Vec::new(),
        }
    }

    /// Creates an unloaded branch. Replace it with a node that has loaded children
    /// when the host has handled its load request.
    pub const fn lazy(key: K, label: &'a str) -> Self {
        let mut node = Self::branch(key, label, Vec::new());
        node.lazy = true;
        node
    }

    #[must_use]
    pub const fn checked(mut self, value: bool) -> Self {
        self.checked = Some(value);
        self
    }

    #[must_use]
    pub fn columns(mut self, values: Vec<&'a str>) -> Self {
        self.columns = values;
        self
    }

    #[must_use]
    pub fn keywords(mut self, keywords: &'a str) -> Self {
        self.keywords = keywords;
        self
    }

    #[must_use]
    pub fn description(mut self, description: &'a str) -> Self {
        self.description = description;
        self
    }

    #[must_use]
    pub fn icon(mut self, icon: TreeIcon) -> Self {
        self.icon = Some(icon);
        self
    }

    #[must_use]
    pub fn default_open(mut self, open: bool) -> Self {
        self.default_open = Some(open);
        self
    }

    fn mentions(&self, term: &str) -> bool {
        contains_folded(self.label, term) || contains_folded(self.keywords, term)
    }
}

fn contains_folded(text: &str, term: &str) -> bool {
    text.to_lowercase().contains(term)
}

/// What a leaf drawer receives for one visible leaf.
#[derive(Clone, Copy, Debug)]
pub struct LeafRow<'n, 'a, K> {
    pub node: &'n TreeNode<'a, K>,
    /// The leaf's position among visible leaves, in drawing order.
    pub index: usize,
    /// Whether the leaf is selected or is the search's current result.
    pub current: bool,
    pub surface: Surface,
    pub height: f32,
}

/// The leaf a person activated this frame, by pointer or by Enter in the search field.
#[derive(Clone, Debug, PartialEq)]
pub struct TreeResponse<K> {
    pub activated: Option<K>,
    pub events: Vec<TreeEvent<K>>,
}

/// Host actions requested by a data-driven tree.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TreeEvent<K> {
    /// Repeated while an unloaded branch is open. The host deduplicates loading work.
    LoadChildren(K),
    Checked(K, bool),
    ContextMenu(K, egui::Pos2),
    DragStarted(K),
    DragReleased(K, egui::Pos2),
}

/// A data-driven tree of branches and leaves.
///
/// The host owns the nodes, the selection and, while searching, a
/// [`crate::catalogue::CatalogueState`]. Searching matches every whitespace-separated
/// term against a leaf's label, keywords and ancestors, opens the branches that hold
/// matches and keeps their browse disclosure unchanged.
#[derive(Clone, Copy, Debug)]
pub struct TreeView<'a> {
    pub id_salt: &'a str,
    pub surface: Surface,
    pub style: TreeStyle,
    /// Leaf height; `None` uses the density's row height.
    pub row_height: Option<f32>,
    /// Whether branches start open while browsing.
    pub default_open: bool,
    /// The host already filtered the nodes for the query, for example with its own
    /// ranking. The tree then shows every node and uses the query only to open
    /// branches and keep navigation in the search field.
    pub prefiltered: bool,
    /// Headers for the columns after the node label.
    pub column_headers: &'a [&'a str],
    /// Reports pointer drags on leaves as tree events.
    pub draggable: bool,
}

impl<'a> TreeView<'a> {
    pub const fn new(id_salt: &'a str) -> Self {
        Self {
            id_salt,
            surface: Surface::Panel,
            style: TreeStyle {
                guides: true,
                arrows: true,
                branch_background: false,
            },
            row_height: None,
            default_open: true,
            prefiltered: false,
            column_headers: &[],
            draggable: false,
        }
    }

    /// Counts the leaves visible for `query`, so a search state can bound its navigation
    /// before the tree is drawn.
    pub fn match_count<K>(nodes: &[TreeNode<'_, K>], query: &str) -> usize {
        let terms = terms(query);
        let mut count = 0;
        visit_matches(nodes, &terms, &mut Vec::new(), &mut |_| count += 1);
        count
    }

    /// The keys of the leaves visible for `query`, in drawing order.
    pub fn matching_keys<K: Copy>(nodes: &[TreeNode<'_, K>], query: &str) -> Vec<K> {
        let terms = terms(query);
        let mut keys = Vec::new();
        visit_matches(nodes, &terms, &mut Vec::new(), &mut |node| {
            keys.push(node.key)
        });
        keys
    }

    /// Draws the tree with labelled leaves.
    pub fn show<K: Copy + PartialEq + std::hash::Hash + std::fmt::Debug>(
        self,
        ui: &mut Ui,
        nodes: &[TreeNode<'_, K>],
        selected: Option<K>,
        query: &str,
        navigation: &SearchNavigation,
    ) -> TreeResponse<K> {
        let columns = self.column_width(ui);
        self.show_with(ui, nodes, selected, query, navigation, |ui, row| {
            self.draw_leaf(ui, &row, columns)
        })
    }

    fn draw_leaf<K>(self, ui: &mut Ui, leaf_row: &LeafRow<'_, '_, K>, columns: f32) -> Response {
        let sense = if self.draggable {
            Sense::click_and_drag()
        } else {
            Sense::click()
        };
        if !self.draggable
            && self.column_headers.is_empty()
            && leaf_row.node.checked.is_none()
            && leaf_row.node.icon.is_none()
        {
            return label_leaf(
                ui,
                leaf_row.surface,
                leaf_row.height,
                leaf_row.node.label,
                leaf_row.current,
            );
        }
        self.draw_node(ui, leaf_row, sense, None, 0.0, columns)
    }

    fn draw_node<K>(
        self,
        ui: &mut Ui,
        leaf_row: &LeafRow<'_, '_, K>,
        sense: Sense,
        open: Option<bool>,
        inset: f32,
        column_width: f32,
    ) -> Response {
        let LeafRow {
            node,
            surface,
            height,
            current,
            ..
        } = *leaf_row;
        let row = tree_row(ui, height, node.label, current, sense);
        if let Some(open) = open {
            row.widget_info(|| {
                egui::WidgetInfo::labeled(egui::Role::TreeItem, row.enabled(), node.label)
            });
            ui.ctx()
                .accesskit_node_builder(row.id, |access| access.set_expanded(open));
        }
        let selection_ink = if current {
            Some(selected_row_ink(ui, surface, &row))
        } else {
            if open.is_some() {
                let tokens = crate::UiTokens::for_surface(ui, surface);
                crate::paint_list_row(
                    ui,
                    surface,
                    &row,
                    false,
                    branch_fill(ui, tokens, self.style.branch_background),
                );
            } else {
                crate::list_row(ui, surface, &row, false);
            }
            None
        };
        if let Some(checked) = node.checked {
            row.widget_info(|| {
                egui::WidgetInfo::selected(egui::Role::CheckBox, row.enabled(), checked, node.label)
            });
        }
        if ui.is_rect_visible(row.rect) {
            let colors = ControlColors::of(ui);
            let mut text = row.rect.shrink2(egui::vec2(SPACE_MEDIUM, 0.0));
            if self.style.guides && inset > 0.0 {
                let step = branch_indent(ui, self.style);
                let mut x = row.rect.left() + step * 0.5;
                while x < row.rect.left() + inset {
                    ui.painter_at(row.rect).vline(
                        x,
                        row.rect.y_range(),
                        Stroke::new(
                            1.0,
                            TreeAppearance::of(ui).guide_color.unwrap_or(colors.border),
                        ),
                    );
                    x += step;
                }
            }
            text.min.x += inset;
            if let Some(open) = open
                && self.style.arrows
            {
                paint_disclosure(
                    ui,
                    text.left_center() + egui::vec2(5.0, 0.0),
                    if open {
                        0.0
                    } else {
                        -std::f32::consts::FRAC_PI_2
                    },
                    selection_ink.unwrap_or(colors.muted_text),
                );
                text.min.x += 15.0;
            }
            for (index, value) in node
                .columns
                .iter()
                .take(self.column_headers.len())
                .enumerate()
            {
                let column = column_rect(text, self.column_headers.len(), index, column_width);
                row_text(
                    ui,
                    column,
                    (*value).into(),
                    selection_ink.unwrap_or(colors.muted_text),
                );
            }
            for _ in self.column_headers {
                text.max.x -= column_width;
            }
            if let Some(checked) = node.checked {
                let side = (height * 0.60).clamp(12.0, 18.0);
                let tokens = crate::UiTokens::for_surface(ui, surface);
                let theme = tokens.theme;
                let mark = egui::Rect::from_center_size(
                    text.left_center() + egui::vec2(side * 0.5, 0.0),
                    egui::Vec2::splat(side),
                );
                let fill = if checked {
                    theme.accent_primary()
                } else {
                    theme.bg_input()
                };
                let border = crate::theme::ensure_contrast(
                    colors.muted_text,
                    fill,
                    crate::theme::UI_CONTRAST,
                );
                ui.painter_at(row.rect).rect(
                    mark,
                    3,
                    fill,
                    Stroke::new(1.0, border),
                    egui::StrokeKind::Inside,
                );
                if checked {
                    let ink = crate::theme::ensure_contrast(
                        theme.on_primary,
                        fill,
                        crate::theme::UI_CONTRAST,
                    );
                    crate::patterns::check_mark(ui, mark, ink);
                }
                text.min.x += side + SPACE_SMALL;
            }
            row_text(
                ui,
                text,
                branch_label(ui, node),
                selection_ink.unwrap_or(colors.text),
            );
        }
        row
    }

    /// Draws the tree; `draw_leaf` paints each visible leaf and returns its response,
    /// typically from [`leaf`] or [`label_leaf`] so it joins keyboard navigation.
    pub fn show_with<K: Copy + PartialEq + std::hash::Hash + std::fmt::Debug>(
        self,
        ui: &mut Ui,
        nodes: &[TreeNode<'_, K>],
        selected: Option<K>,
        query: &str,
        navigation: &SearchNavigation,
        mut draw_leaf: impl FnMut(&mut Ui, LeafRow<'_, '_, K>) -> Response,
    ) -> TreeResponse<K> {
        let terms = terms(query);
        let searching = !terms.is_empty();
        let height = self.row_height.unwrap_or_else(|| {
            crate::UiTokens::for_surface(ui, self.surface)
                .density
                .row_height()
        });
        let mut walk = Walk {
            view: self,
            height,
            searching,
            filtering: searching && !self.prefiltered,
            selected,
            navigation,
            index: 0,
            activated: None,
            events: Vec::new(),
        };
        let columns = self.column_width(ui);
        ui.push_id(self.id_salt, |ui| {
            self.draw_headers(ui, height, columns);
            if searching {
                walk.nodes(ui, nodes, &terms, &mut Vec::new(), &mut draw_leaf);
            } else {
                keyboard(ui, |ui| {
                    walk.nodes(ui, nodes, &[], &mut Vec::new(), &mut draw_leaf);
                });
            }
        });
        TreeResponse {
            activated: walk.activated,
            events: walk.events,
        }
    }

    fn draw_headers(self, ui: &mut Ui, height: f32, width: f32) {
        if !self.column_headers.is_empty() {
            let (rect, _) =
                ui.allocate_exact_size(egui::vec2(ui.available_width(), height), Sense::hover());
            let rect = rect.shrink2(egui::vec2(SPACE_MEDIUM, 0.0));
            let ink = ControlColors::of(ui).muted_text;
            for (index, label) in self.column_headers.iter().enumerate() {
                let column = column_rect(rect, self.column_headers.len(), index, width);
                row_text(ui, column, (*label).into(), ink);
            }
        }
    }

    fn column_width(self, ui: &Ui) -> f32 {
        if self.column_headers.is_empty() {
            return 0.0;
        }
        #[expect(
            clippy::cast_precision_loss,
            reason = "the column count fits an on-screen row"
        )]
        let count = self.column_headers.len() as f32;
        (ui.available_width().max(0.0) * 0.36 / count).min(120.0)
    }
}

fn column_rect(rect: egui::Rect, count: usize, index: usize, width: f32) -> egui::Rect {
    #[expect(
        clippy::cast_precision_loss,
        reason = "the column count fits an on-screen row"
    )]
    let right = rect.right() - (count - index - 1) as f32 * width;
    egui::Rect::from_x_y_ranges(right - width..=right - SPACE_SMALL, rect.y_range())
}

fn row_text(ui: &Ui, rect: egui::Rect, text: egui::WidgetText, ink: egui::Color32) {
    if rect.is_positive() {
        let galley = text.into_galley(
            ui,
            Some(egui::TextWrapMode::Truncate),
            rect.width(),
            egui::TextStyle::Body,
        );
        let top = rect.center().y - galley.size().y * 0.5;
        ui.painter_at(rect)
            .galley(egui::pos2(rect.left(), top), galley, ink);
    }
}

/// A branch label, led by its icon when it has one.
fn branch_label<K>(ui: &Ui, node: &TreeNode<'_, K>) -> egui::WidgetText {
    let Some(icon) = &node.icon else {
        return node.label.into();
    };
    let size = egui::TextStyle::Body.resolve(ui.style()).size;
    let mut job = egui::text::LayoutJob::default();
    let mut glyph = [0; 4];
    job.append(
        icon.glyph.encode_utf8(&mut glyph),
        0.0,
        egui::TextFormat::simple(egui::FontId::new(size, icon.family.clone()), icon.color),
    );
    // The label takes the row's text color when painted, as a branch without an icon
    // does: `TextFormat::default()` would fix it to egui's gray, which reads as
    // disabled on light themes.
    job.append(
        node.label,
        SPACE_SMALL + 2.0,
        egui::TextFormat::simple(
            egui::TextStyle::Body.resolve(ui.style()),
            egui::Color32::PLACEHOLDER,
        ),
    );
    job.into()
}

fn terms(query: &str) -> Vec<String> {
    query.split_whitespace().map(str::to_lowercase).collect()
}

/// Whether a leaf matches every term, counting its ancestors' labels and keywords.
fn leaf_matches<K>(
    node: &TreeNode<'_, K>,
    ancestors: &[&TreeNode<'_, K>],
    terms: &[String],
) -> bool {
    terms
        .iter()
        .all(|term| node.mentions(term) || ancestors.iter().any(|ancestor| ancestor.mentions(term)))
}

fn visit_matches<'n, 'a, K>(
    nodes: &'n [TreeNode<'a, K>],
    terms: &[String],
    ancestors: &mut Vec<&'n TreeNode<'a, K>>,
    found: &mut impl FnMut(&'n TreeNode<'a, K>),
) {
    for node in nodes {
        if node.children.is_empty() {
            if leaf_matches(node, ancestors, terms) {
                found(node);
            }
        } else {
            ancestors.push(node);
            visit_matches(&node.children, terms, ancestors, found);
            ancestors.pop();
        }
    }
}

fn has_match<'n, 'a, K>(
    node: &'n TreeNode<'a, K>,
    terms: &[String],
    ancestors: &mut Vec<&'n TreeNode<'a, K>>,
) -> bool {
    let mut any = false;
    visit_matches(std::slice::from_ref(node), terms, ancestors, &mut |_| {
        any = true;
    });
    any
}

struct Walk<'s, K> {
    view: TreeView<'s>,
    height: f32,
    searching: bool,
    /// Whether nodes are matched against the query here rather than by the host.
    filtering: bool,
    selected: Option<K>,
    navigation: &'s SearchNavigation,
    index: usize,
    activated: Option<K>,
    events: Vec<TreeEvent<K>>,
}

impl<K: Copy + PartialEq + std::hash::Hash + std::fmt::Debug> Walk<'_, K> {
    fn nodes<'n, 'a>(
        &mut self,
        ui: &mut Ui,
        nodes: &'n [TreeNode<'a, K>],
        terms: &[String],
        ancestors: &mut Vec<&'n TreeNode<'a, K>>,
        draw_leaf: &mut impl FnMut(&mut Ui, LeafRow<'_, '_, K>) -> Response,
    ) {
        for node in nodes {
            if node.children.is_empty() && !node.lazy {
                if self.filtering && !leaf_matches(node, ancestors, terms) {
                    continue;
                }
                let index = self.index;
                self.index += 1;
                let current = self.navigation.is_current(index)
                    || (!self.searching && self.selected == Some(node.key));
                let row = ui
                    .push_id(node.key, |ui| {
                        crate::layout::bounded_width(ui, f32::INFINITY, |ui| {
                            draw_leaf(
                                ui,
                                LeafRow {
                                    node,
                                    index,
                                    current,
                                    surface: self.view.surface,
                                    height: self.height,
                                },
                            )
                        })
                        .inner
                    })
                    .inner;
                if self.navigation.reveal(index) {
                    row.scroll_to_me(None);
                }
                if row.clicked() || self.navigation.activate(index) {
                    if let Some(checked) = node.checked {
                        self.events.push(TreeEvent::Checked(node.key, !checked));
                    } else {
                        self.activated = Some(node.key);
                    }
                }
                collect_row_events(ui, &mut self.events, node.key, &row, self.view.draggable);
            } else {
                if self.filtering && !has_match(node, terms, ancestors) {
                    continue;
                }
                ancestors.push(node);
                let response = branch(
                    ui,
                    self.view.surface,
                    node.key,
                    branch_label(ui, node),
                    node.default_open.unwrap_or(self.view.default_open),
                    self.searching,
                    self.view.style,
                    |ui| self.nodes(ui, &node.children, terms, ancestors, draw_leaf),
                );
                let header = response.header_response;
                if node.lazy && response.body_returned.is_some() {
                    self.events.push(TreeEvent::LoadChildren(node.key));
                }
                collect_row_events(ui, &mut self.events, node.key, &header, false);
                if !node.description.is_empty() {
                    ui.ctx().accesskit_node_builder(header.id, |access| {
                        access.set_label(node.label);
                        access.set_description(node.description);
                    });
                    header.on_hover_text(node.description);
                }
                ancestors.pop();
            }
        }
    }
}

fn collect_row_events<K: Copy>(
    ui: &Ui,
    events: &mut Vec<TreeEvent<K>>,
    key: K,
    row: &Response,
    draggable: bool,
) {
    let keyboard_menu = row.has_focus()
        && ui.input(|input| {
            input.key_pressed(Key::Menu) || (input.modifiers.shift && input.key_pressed(Key::F10))
        });
    if row.secondary_clicked() || keyboard_menu {
        let position = row.interact_pointer_pos().unwrap_or(row.rect.left_bottom());
        events.push(TreeEvent::ContextMenu(key, position));
    }
    if draggable && row.drag_started() {
        events.push(TreeEvent::DragStarted(key));
    }
    if draggable
        && row.drag_stopped()
        && let Some(position) = row
            .interact_pointer_pos()
            .or_else(|| ui.input(|input| input.pointer.latest_pos()))
    {
        events.push(TreeEvent::DragReleased(key, position));
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<TreeNode<'static, u8>> {
        vec![
            TreeNode::branch(
                1,
                "Inputs",
                vec![
                    TreeNode::leaf(2, "Text field"),
                    TreeNode::leaf(3, "Password").keywords("secret"),
                ],
            ),
            TreeNode::branch(4, "Media", vec![TreeNode::leaf(5, "Audio player")]),
        ]
    }

    #[test]
    fn deep_tree_preserves_a_leaf_column_in_a_narrow_panel() {
        let ctx = egui::Context::default();
        let nodes = (1..8)
            .rev()
            .fold(vec![TreeNode::leaf(8, "Leaf")], |children, key| {
                vec![TreeNode::branch(key, "Folder", children)]
            });
        let mut leaf_width = 0.0;
        for _ in 0..2 {
            ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(136.0, 480.0),
                    )),
                    ..Default::default()
                },
                |ui| {
                    let view = TreeView::new("deep-narrow-tree");
                    view.show_with(
                        ui,
                        &nodes,
                        None,
                        "",
                        &SearchNavigation::default(),
                        |ui, row| {
                            let response = label_leaf(
                                ui,
                                row.surface,
                                row.height,
                                row.node.label,
                                row.current,
                            );
                            leaf_width = response.rect.width();
                            response
                        },
                    );
                },
            )
            .drop_without_applying_deltas();
        }
        assert!(leaf_width >= 80.0, "{leaf_width}");
    }

    #[test]
    fn search_matches_labels_keywords_and_ancestors() {
        let nodes = sample();
        assert_eq!(TreeView::match_count(&nodes, ""), 3);
        assert_eq!(TreeView::match_count(&nodes, "secret"), 1);
        assert_eq!(TreeView::match_count(&nodes, "inputs"), 2);
        assert_eq!(TreeView::match_count(&nodes, "media audio"), 1);
        assert_eq!(TreeView::match_count(&nodes, "media text"), 0);
        assert_eq!(TreeView::matching_keys(&nodes, "inputs"), [2, 3]);
    }

    #[test]
    fn oversized_custom_leaf_keeps_nested_and_root_rows_aligned() {
        let context = egui::Context::default();
        context
            .run_ui(egui::RawInput::default(), |ui| {
                ui.scope(|ui| {
                    ui.set_width(300.5);
                    let outer = ui.available_rect_before_wrap();
                    let nodes = [
                        TreeNode::branch(
                            0,
                            "Group",
                            vec![
                                TreeNode::leaf(1, "Large preview"),
                                TreeNode::leaf(2, "Nested"),
                            ],
                        ),
                        TreeNode::leaf(3, "Root"),
                    ];
                    let mut rows = Vec::new();
                    TreeView::new("bounded-tree").show_with(
                        ui,
                        &nodes,
                        None,
                        "",
                        &Default::default(),
                        |ui, leaf| {
                            let response = label_leaf(
                                ui,
                                leaf.surface,
                                leaf.height,
                                leaf.node.label,
                                leaf.current,
                            );
                            if leaf.node.key == 1 {
                                ui.allocate_exact_size(egui::vec2(900.0, 35.0), Sense::hover());
                            }
                            rows.push(response.rect);
                            response
                        },
                    );
                    assert_eq!(rows.len(), 3);
                    assert_eq!(rows[0].left(), rows[1].left());
                    assert!(rows[2].left() < rows[1].left());
                    for row in &rows {
                        assert!((row.right() - outer.right()).abs() < 0.5);
                    }
                    assert!(rows[1].top() >= rows[0].bottom() + 35.0);
                    assert!(ui.min_rect().right() <= outer.right() + 0.5);
                });
            })
            .drop_without_applying_deltas();
    }

    #[test]
    fn oversized_disclosure_title_does_not_expand_its_body_or_parent() {
        let context = egui::Context::default();
        context
            .run_ui(egui::RawInput::default(), |ui| {
                ui.scope(|ui| {
                    ui.set_width(200.0);
                    let right = ui.available_rect_before_wrap().right();
                    let section = section(
                        ui,
                        Surface::Panel,
                        egui::CollapsingHeader::new("A long section title ".repeat(10))
                            .default_open(true),
                        |ui| ui.available_rect_before_wrap(),
                    );
                    assert!((section.body_returned.unwrap().right() - right).abs() < 0.5);
                    assert!(ui.min_rect().right() <= right + 0.5);
                });
            })
            .drop_without_applying_deltas();
    }

    #[test]
    fn search_opens_matching_branches_without_changing_browse_disclosure() {
        let context = egui::Context::default();
        for searching in [false, true, false] {
            context
                .run_ui(egui::RawInput::default(), |ui| {
                    let response = branch(
                        ui,
                        Surface::Panel,
                        "tools",
                        "Tools",
                        false,
                        searching,
                        TreeStyle::default(),
                        |ui| ui.label("Measure"),
                    );
                    assert_eq!(response.body_returned.is_some(), searching);
                })
                .drop_without_applying_deltas();
        }
    }

    #[test]
    fn enter_in_the_search_field_activates_the_current_leaf() {
        let nodes = sample();
        let context = egui::Context::default();
        let mut state = crate::catalogue::CatalogueState::default();
        *state.query_mut() = "audio".into();
        let mut activated = None;
        for enter in [false, true] {
            let events = if enter {
                vec![egui::Event::Key {
                    key: Key::Enter,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                }]
            } else {
                Vec::new()
            };
            context
                .run_ui(
                    egui::RawInput {
                        events,
                        ..Default::default()
                    },
                    |ui| {
                        let id = ui.make_persistent_id("search");
                        ui.memory_mut(|memory| memory.request_focus(id));
                        let input = state.search_input(ui, id);
                        let field = ui.add(egui::TextEdit::singleline(state.query_mut()).id(id));
                        let count = TreeView::match_count(&nodes, state.query());
                        let navigation = state.update(input, &field, count);
                        let query = state.query().to_owned();
                        let response =
                            TreeView::new("tree").show(ui, &nodes, None, &query, &navigation);
                        activated = activated.or(response.activated);
                    },
                )
                .drop_without_applying_deltas();
        }
        assert_eq!(activated, Some(5));
    }
}

#[cfg(test)]
#[test]
fn branch_background_toggles_the_painted_header_in_both_tree_renderers() {
    for virtualized in [false, true] {
        let context = egui::Context::default();
        crate::UiTokens::install(&context, crate::ThemeMode::Dark, crate::Density::Compact);
        let nodes = [TreeNode::branch(
            0,
            "Branch",
            vec![TreeNode::leaf(1, "Leaf")],
        )];
        for enabled in [false, true, false] {
            let output = context.run_ui(egui::RawInput::default(), |ui| {
                let view = TreeView {
                    surface: Surface::Card,
                    style: TreeStyle {
                        branch_background: enabled,
                        ..TreeStyle::default()
                    },
                    ..TreeView::new("styled-tree")
                };
                if virtualized {
                    view.show_virtualized(ui, &nodes, None, 160.0);
                } else {
                    view.show(ui, &nodes, None, "", &SearchNavigation::default());
                }
            });
            let fill = crate::UiTokens::resolve(&context)
                .theme
                .layer(crate::SurfaceLayer::Elevated);
            let header = orange_testkit::ui::text_center(&output.shapes, "Branch")
                .expect("the branch header should render");
            let painted = output.shapes.iter().any(|clipped| match &clipped.shape {
                egui::Shape::Rect(rect) => rect.fill == fill && rect.rect.contains(header),
                _ => false,
            });
            output.drop_without_applying_deltas();
            assert_eq!(painted, enabled, "virtualized={virtualized}");
        }
    }
}

#[cfg(test)]
#[test]
fn an_iconed_branch_label_takes_the_theme_text_color_in_both_tree_renderers() {
    for virtualized in [false, true] {
        let context = egui::Context::default();
        crate::UiTokens::install(&context, crate::ThemeMode::Light, crate::Density::Compact);
        let nodes = [
            TreeNode::branch(0, "Branch", vec![TreeNode::leaf(1, "Leaf")]).icon(TreeIcon {
                glyph: 'x',
                color: egui::Color32::RED,
                family: egui::FontFamily::Proportional,
            }),
        ];
        let output = context.run_ui(egui::RawInput::default(), |ui| {
            let view = TreeView::new("iconed-tree");
            if virtualized {
                view.show_virtualized(ui, &nodes, None, 160.0);
            } else {
                view.show(ui, &nodes, None, "", &SearchNavigation::default());
            }
        });
        let text = crate::UiTokens::resolve(&context).theme.text;
        let shape = orange_testkit::ui::painted_text(&output.shapes)
            .find(|shape| shape.galley.text().contains("Branch"))
            .expect("the branch label should render");
        // The label follows the icon, so it is the job's last section.
        let section = shape.galley.job.sections.last().unwrap();
        let painted = if section.format.color == egui::Color32::PLACEHOLDER {
            shape.fallback_color
        } else {
            section.format.color
        };
        output.drop_without_applying_deltas();
        assert_eq!(painted, text, "virtualized: {virtualized}");
    }
}
