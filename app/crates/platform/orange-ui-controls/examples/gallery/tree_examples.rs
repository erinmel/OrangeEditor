use egui::Ui;
use orange_ui_controls::{
    Surface, TreeStyle, UiTokens,
    tree::{TreeEvent, TreeNode, TreeView},
};

#[derive(Clone, Default)]
struct State {
    mode: u8,
    checked: [bool; 3],
    drag: Option<&'static str>,
    message: String,
    selected: Option<usize>,
}

pub(super) fn show(ui: &mut Ui, tokens: UiTokens, style: TreeStyle) {
    let id = ui.make_persistent_id("tree-variants");
    let mut state: State = ui.data(|data| data.get_temp(id)).unwrap_or_default();
    let heading = ui.heading("Tree variants");
    orange_ui_controls::pill_segmented(
        ui,
        tokens,
        &heading,
        &mut state.mode,
        &[(0, "Checkable"), (1, "Columns"), (2, "Large tree")],
    );
    let view = TreeView {
        surface: Surface::Card,
        style,
        ..TreeView::new(match state.mode {
            0 => "checkable-tree",
            1 => "column-tree",
            _ => "large-tree",
        })
    };
    const TASKS: [&str; 3] = ["Room tone", "Voice track", "Music bed"];
    match state.mode {
        0 => {
            let nodes = [TreeNode::branch(
                3,
                "Session",
                TASKS
                    .into_iter()
                    .enumerate()
                    .map(|(key, name)| TreeNode::leaf(key, name).checked(state.checked[key]))
                    .collect(),
            )];
            for event in view.show(ui, &nodes, None, "", &Default::default()).events {
                if let TreeEvent::Checked(key, checked) = event {
                    state.checked[key] = checked;
                }
            }
        }
        1 => {
            let nodes = [TreeNode::branch(
                "Session",
                "Session",
                TASKS
                    .into_iter()
                    .zip(["Ready", "Recording", "Draft"])
                    .map(|(name, status)| TreeNode::leaf(name, name).columns(vec![status]))
                    .collect(),
            )];
            let events = TreeView {
                column_headers: &["Status"],
                draggable: true,
                ..view
            }
            .show(ui, &nodes, None, "", &Default::default())
            .events;
            let (drop, _) = ui.allocate_exact_size(
                egui::vec2(ui.available_width(), tokens.density.row_height()),
                egui::Sense::hover(),
            );
            let drop_active = state.drag.is_some() && ui.rect_contains_pointer(drop);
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
            for event in events {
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
        }
        _ => {
            let names = (1..=1000)
                .map(|number| format!("Track {number:04}"))
                .collect::<Vec<_>>();
            let nodes = [TreeNode::branch(
                1000,
                "1,000 tracks",
                names
                    .iter()
                    .enumerate()
                    .map(|(id, label)| TreeNode::leaf(id, label))
                    .collect(),
            )];
            let response = view.show_virtualized(ui, &nodes, state.selected, 210.0);
            if let Some(selected) = response.activated {
                state.selected = Some(selected);
            }
            if let Some(selected) = state.selected {
                ui.weak(format!("Selected {}", names[selected]));
            }
        }
    }
    ui.data_mut(|data| data.insert_temp(id, state));
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, PointerButton, RawInput, Rect, pos2, vec2};

    type Frame<'a> = dyn FnMut(Vec<Event>) -> Vec<egui::epaint::ClippedShape> + 'a;

    #[test]
    fn switching_gallery_variants_keeps_checked_rows_and_disclosure_separate() {
        for width in [230.0, 640.0] {
            let ctx = egui::Context::default();
            orange_ui_controls::AnimationConfig::set_enabled(&ctx, false);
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
                        show(ui, UiTokens::resolve(ui.ctx()), TreeStyle::default());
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
            locate(&mut frame, "Track 0001");
            click(&mut frame, "Checkable");
            assert!(orange_testkit::ui::text_center(&frame(Vec::new()), "Room tone").is_none());
            click(&mut frame, "Session");
            locate(&mut frame, "Room tone");
            assert!(ctx.data(|data| data.get_temp::<State>(state_id.get()).unwrap().checked[0]));
        }
    }
}
