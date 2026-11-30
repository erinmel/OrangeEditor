use std::sync::LazyLock;

use egui::{Id, Ui};
use orange_ui_controls::{
    Surface, TreeStyle, UiTokens,
    tree::{TreeEvent, TreeNode, TreeView},
};

#[derive(Clone, Default)]
struct State {
    checked: [bool; 3],
    drag: Option<&'static str>,
    message: String,
    selected: Option<usize>,
    selected_track: Option<&'static str>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Variant {
    Settings,
    Checkable,
    Columns,
    Large,
}

pub(super) fn scroll(ui: &mut Ui, salt: &str, height: f32, show: impl FnOnce(&mut Ui)) {
    egui::ScrollArea::vertical()
        .id_salt(salt)
        .max_height(height)
        .auto_shrink([false, false])
        .show(ui, show);
}

pub(super) fn show(
    ui: &mut Ui,
    tokens: UiTokens,
    style: TreeStyle,
    variant: Variant,
    id: Id,
    height: f32,
) {
    let mut state: State = ui.data(|data| data.get_temp(id)).unwrap_or_default();
    let view = TreeView {
        surface: Surface::Card,
        style,
        ..TreeView::new(match variant {
            Variant::Settings => "settings-tree",
            Variant::Checkable => "checkable-tree",
            Variant::Columns => "column-tree",
            Variant::Large => "large-tree",
        })
    };
    const TASKS: [&str; 3] = ["Room tone", "Voice track", "Music bed"];
    match variant {
        Variant::Settings => scroll(ui, view.id_salt, height, |ui| {
            use orange_ui_controls::{icons, navigation, tree::TreeAppearance};
            let nodes = [
                TreeNode::branch(
                    10,
                    "Appearance",
                    vec![TreeNode::leaf(0, "Display"), TreeNode::leaf(1, "Panels")],
                ),
                TreeNode::branch(
                    11,
                    "Workspace",
                    vec![TreeNode::leaf(2, "Canvas"), TreeNode::leaf(3, "Shortcuts")],
                ),
            ];
            let result = TreeAppearance {
                indent: style.arrows.then_some(18.0),
                ..Default::default()
            }
            .scope(ui, |ui| {
                view.show_with(
                    ui,
                    &nodes,
                    state.selected.or(Some(0)),
                    "",
                    &Default::default(),
                    |ui, row| {
                        let glyph =
                            ['\u{e40a}', '\u{f114}', '\u{e3ec}', icons::KEYBOARD][row.node.key];
                        navigation::sidebar_row(
                            ui,
                            row.node.label,
                            row.current,
                            None,
                            |ui, rect, ink| {
                                icons::paint_centered(
                                    ui.painter(),
                                    rect.center(),
                                    glyph,
                                    15.0,
                                    ink,
                                );
                            },
                        )
                    },
                )
            });
            if let Some(selected) = result.activated {
                state.selected = Some(selected);
            }
        }),
        Variant::Checkable => scroll(ui, view.id_salt, height, |ui| {
            let nodes = session_tree(
                TASKS
                    .into_iter()
                    .enumerate()
                    .map(|(key, name)| TreeNode::leaf(name, name).checked(state.checked[key])),
            );
            for event in view.show(ui, &nodes, None, "", &Default::default()).events {
                if let TreeEvent::Checked(key, checked) = event
                    && let Some(index) = TASKS.iter().position(|&task| task == key)
                {
                    state.checked[index] = checked;
                }
            }
        }),
        Variant::Columns => scroll(ui, view.id_salt, height, |ui| {
            let nodes = session_tree(
                TASKS
                    .into_iter()
                    .zip(["Ready", "Recording", "Draft"])
                    .map(|(name, status)| TreeNode::leaf(name, name).columns(vec![status])),
            );
            let tree = TreeView {
                column_headers: &["Status"],
                draggable: true,
                ..view
            }
            .show(ui, &nodes, state.selected_track, "", &Default::default());
            if let Some(track) = tree.activated {
                state.selected_track = Some(track);
            }
            if let Some(track) = state.selected_track {
                let group = if track == TASKS[2] { "Music" } else { "Voice" };
                ui.horizontal_wrapped(|ui| {
                    ui.weak("Session");
                    ui.weak("›");
                    ui.weak(group);
                    ui.weak("›");
                    ui.label(track);
                });
            }
            let (drop, _) = ui.allocate_exact_size(
                egui::vec2(ui.available_width(), tokens.density.row_height()),
                egui::Sense::hover(),
            );
            let drop_active = (state.drag.is_some()
                || tree
                    .events
                    .iter()
                    .any(|event| matches!(event, TreeEvent::DragStarted(_))))
                && ui.rect_contains_pointer(drop);
            ui.painter().rect_stroke(
                drop.shrink(1.0),
                4,
                if drop_active {
                    tokens.theme.focus_ring
                } else {
                    tokens.theme.control_border()
                },
                egui::StrokeKind::Inside,
            );
            ui.painter().text(
                drop.center(),
                egui::Align2::CENTER_CENTER,
                "Drop a track here",
                egui::TextStyle::Body.resolve(ui.style()),
                tokens.theme.text_muted,
            );
            for event in tree.events {
                match event {
                    TreeEvent::DragStarted(name) => state.drag = Some(name),
                    TreeEvent::DragReleased(name, position) => {
                        if drop.contains(position) {
                            state.message = format!("Dropped {name}");
                        }
                        state.drag = None;
                    }
                    TreeEvent::ContextMenu(name, _) => {
                        state.message = format!("Context request for {name}")
                    }
                    _ => {}
                }
            }
            if let Some(drag) = state.drag
                && let Some(at) = ui.input(|input| input.pointer.latest_pos())
            {
                orange_ui_controls::drag_feedback::preview(
                    ui,
                    id.with("drag-preview"),
                    at,
                    4,
                    drag,
                    |_, _, _| {},
                );
            }
            if !ui.input(|input| input.pointer.primary_down()) {
                state.drag = None;
            }
            if !state.message.is_empty() {
                ui.weak(&state.message);
            }
        }),
        Variant::Large => {
            let response =
                view.show_virtualized_cached(ui, &*LARGE_TREE, state.selected, height, 0);
            if let Some(selected) = response.activated {
                state.selected = Some(selected);
            }
        }
    }
    ui.data_mut(|data| data.insert_temp(id, state));
}

fn session_tree(
    mut tracks: impl Iterator<Item = TreeNode<'static, &'static str>>,
) -> [TreeNode<'static, &'static str>; 1] {
    let voice = TreeNode::branch("Voice", "Voice", tracks.by_ref().take(2).collect());
    let music = TreeNode::branch("Music", "Music", tracks.collect());
    [TreeNode::branch("Session", "Session", vec![voice, music])]
}

static TRACK_NAMES: LazyLock<Vec<String>> = LazyLock::new(|| {
    (1..=1000)
        .map(|number| format!("Track {number:04}"))
        .collect()
});

static LARGE_TREE: LazyLock<[TreeNode<'static, usize>; 1]> = LazyLock::new(|| {
    let sessions = TRACK_NAMES
        .chunks(250)
        .enumerate()
        .map(|(session, tracks)| {
            let sections = tracks.chunks(25).enumerate().map(|(section, tracks)| {
                let start = session * 250 + section * 25;
                let leaves = tracks
                    .iter()
                    .enumerate()
                    .map(|(index, name)| TreeNode::leaf(start + index, name));
                let takes = [
                    "Take 01", "Take 02", "Take 03", "Take 04", "Take 05", "Take 06", "Take 07",
                    "Take 08", "Take 09", "Take 10",
                ];
                TreeNode::branch(1010 + start, takes[section], leaves.collect())
            });
            let labels = ["Session 01", "Session 02", "Session 03", "Session 04"];
            TreeNode::branch(1001 + session, labels[session], sections.collect())
        });
    [TreeNode::branch(1000, "1,000 tracks", sessions.collect())]
});

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, PointerButton, RawInput, Rect, pos2, vec2};

    type Frame<'a> = dyn FnMut(Vec<Event>) -> Vec<egui::epaint::ClippedShape> + 'a;

    #[test]
    fn all_tree_modes_keep_the_same_height_and_show_nested_levels() {
        use super::super::{Gallery, TreePreview};
        use orange_ui_controls::{Density, ThemeMode};
        for (width, density) in [(230.0, Density::Compact), (640.0, Density::Comfy)] {
            let ctx = egui::Context::default();
            UiTokens::install(&ctx, ThemeMode::Dark, density);
            let mut gallery = Gallery::default();
            let mut reference_height: Option<f32> = None;
            for (mode, hierarchy) in [
                (TreePreview::Tree, ["Audio", "Effects", "Noise Gate"]),
                (TreePreview::Alphabetical, ["Commands", "A", "Audio Output"]),
                (TreePreview::Search, ["Audio", "Effects", "Noise Gate"]),
                (
                    TreePreview::Variant(Variant::Settings),
                    ["Appearance", "Display", "Panels"],
                ),
                (
                    TreePreview::Variant(Variant::Checkable),
                    ["Session", "Voice", "Room tone"],
                ),
                (
                    TreePreview::Variant(Variant::Columns),
                    ["Session", "Voice", "Room tone"],
                ),
                (
                    TreePreview::Variant(Variant::Large),
                    ["1,000 tracks", "Session 01", "Track 0006"],
                ),
            ] {
                gallery.catalogue_mode = mode;
                let mut height = 0.0;
                let output = ctx.run_ui(
                    RawInput {
                        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(width, 720.0))),
                        ..Default::default()
                    },
                    |ui| {
                        // A gallery card may receive little available height from the outer scroller.
                        ui.set_max_height(124.0);
                        height = ui
                            .scope(|ui| {
                                gallery.catalogue_example(ui, UiTokens::resolve(ui.ctx()));
                            })
                            .response
                            .rect
                            .height();
                    },
                );
                let positions = hierarchy.map(|label| {
                    output.shapes.iter().find_map(|item| match &item.shape {
                        egui::Shape::Text(text) if text.galley.text() == label => {
                            let center = text.pos + text.galley.mesh_bounds.center().to_vec2();
                            item.clip_rect.contains(center).then_some(center)
                        }
                        _ => None,
                    })
                });
                output.drop_without_applying_deltas();
                let centers = std::array::from_fn::<_, 3, _>(|index| {
                    positions[index].unwrap_or_else(|| {
                        panic!("{} should be visible at {width} points", hierarchy[index])
                    })
                });
                assert!(
                    (height - *reference_height.get_or_insert(height)).abs() < 1.0,
                    "viewport height changed for {} at {width} points",
                    hierarchy[0]
                );
                assert!(
                    centers.windows(2).all(|rows| rows[0].y < rows[1].y),
                    "expected nested rows in order for {}",
                    hierarchy[0]
                );
            }
        }
    }

    #[test]
    fn gallery_shows_one_tree_and_preserves_each_variants_state() {
        for width in [230.0, 640.0] {
            let ctx = egui::Context::default();
            orange_ui_controls::AnimationConfig::set_enabled(&ctx, false);
            let mut gallery = super::super::Gallery::default();
            let state_id = std::cell::Cell::new(egui::Id::NULL);
            let mut frame = |events: Vec<Event>| {
                let mut output = ctx.run_ui(
                    RawInput {
                        events,
                        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(width, 570.0))),
                        ..Default::default()
                    },
                    |ui| {
                        state_id.set(ui.make_persistent_id("tree-variants"));
                        gallery.catalogue_example(ui, UiTokens::resolve(ui.ctx()));
                    },
                );
                let shapes = std::mem::take(&mut output.shapes);
                output.drop_without_applying_deltas();
                shapes
            };
            let locate = |frame: &mut Frame<'_>, text| {
                orange_testkit::ui::text_center(&frame(Vec::new()), text)
                    .unwrap_or_else(|| panic!("{text} missing at {width} points"))
            };
            let click = |frame: &mut Frame<'_>, text| {
                let at = locate(frame, text);
                orange_testkit::ui::click(at, PointerButton::Primary, |events| {
                    frame(events);
                });
            };
            let shapes = frame(Vec::new());
            assert!(orange_testkit::ui::text_center(&shapes, "Noise Gate").is_some());
            assert!(orange_testkit::ui::text_center(&shapes, "Room tone").is_none());
            click(&mut frame, "Checkable");
            assert!(orange_testkit::ui::text_center(&frame(Vec::new()), "Noise Gate").is_none());
            click(&mut frame, "Room tone");
            click(&mut frame, "Session");
            assert!(orange_testkit::ui::text_center(&frame(Vec::new()), "Room tone").is_none());
            click(&mut frame, "Columns");
            let shapes = frame(Vec::new());
            let column_x = |label| {
                shapes
                    .iter()
                    .find_map(|item| match &item.shape {
                        egui::Shape::Text(text) if text.galley.text() == label => Some(text.pos.x),
                        _ => None,
                    })
                    .expect(label)
            };
            assert!((column_x("Status") - column_x("Ready")).abs() < 1.0);
            let track = locate(&mut frame, "Room tone");
            let target = locate(&mut frame, "Drop a track here");
            let pointer = |pos, pressed| Event::PointerButton {
                pos,
                pressed,
                button: PointerButton::Primary,
                modifiers: egui::Modifiers::NONE,
            };
            frame(vec![Event::PointerMoved(track), pointer(track, true)]);
            frame(vec![Event::PointerMoved(target)]);
            frame(vec![pointer(target, false)]);
            locate(&mut frame, "Dropped Room tone");
            click(&mut frame, "Large tree");
            let shapes = frame(Vec::new());
            assert!(orange_testkit::ui::text_center(&shapes, "Track 0001").is_some());
            assert!(orange_testkit::ui::text_center(&shapes, "Status").is_none());
            click(&mut frame, "Checkable");
            assert!(orange_testkit::ui::text_center(&frame(Vec::new()), "Room tone").is_none());
            click(&mut frame, "Session");
            locate(&mut frame, "Room tone");
            assert!(ctx.data(|data| data.get_temp::<State>(state_id.get()).unwrap().checked[0]));
        }
    }
}
