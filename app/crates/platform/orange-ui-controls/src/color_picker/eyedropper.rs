use std::{
    collections::HashMap,
    sync::{Arc, OnceLock},
    time::Duration,
};

use crate::{
    Action, CONTROL_HEIGHT, Surface, button,
    overlay::{self, MenuCloseBehavior},
};
use egui::{Color32, Id, Pos2, Rect, Response, Sense, Stroke, Ui, Vec2, pos2, vec2};

use super::{EyedropperLabels, pointer};

pub(super) fn native_active(ui: &Ui, id: Id) -> bool {
    let id = desktop_sample_id(ui, id);
    ui.data(|data| data.get_temp::<crate::screen_picker::Session>(id).is_some())
}

#[derive(Clone)]
struct PixelCapture {
    image: Arc<OnceLock<Arc<egui::ColorImage>>>,
    texture: Option<egui::TextureHandle>,
    deadline: f64,
}

#[derive(Clone, Copy)]
enum PickResource {
    Desktop,
    Viewport,
}

type ActivePicks = HashMap<(egui::ViewportId, Id), (u64, PickResource)>;

/// End-of-pass cleanup also runs when an enclosing popup, gallery page or inline
/// control stops drawing.
fn keep_pick_alive(ui: &Ui, resource: Id, kind: PickResource) {
    let ctx = ui.ctx();
    let key = Id::unique("orange-active-color-picks");
    let frame = ctx.cumulative_frame_nr();
    let viewport = ctx.viewport_id();
    let install = ctx.data_mut(|data| {
        data.get_temp_mut_or_default::<ActivePicks>(key)
            .insert((viewport, resource), (frame, kind));
        let install = data.get_temp::<bool>(key).is_none();
        if install {
            data.insert_temp(key, true);
        }
        install
    });
    if install {
        ctx.on_end_pass(
            "orange color pick cleanup",
            Arc::new(move |ctx| cleanup_picks(ctx, key)),
        );
    }
}

fn cleanup_picks(ctx: &egui::Context, key: Id) {
    if ctx.will_discard() {
        return;
    }
    let Some(mut active) = ctx.data_mut(|data| data.remove_temp::<ActivePicks>(key)) else {
        return;
    };
    let viewport = ctx.viewport_id();
    let frame = ctx.cumulative_frame_nr();
    let stale = ctx.input(|input| {
        active
            .extract_if(|(owner, _), (seen, _)| {
                if *owner == viewport {
                    *seen != frame
                } else {
                    !input.raw.viewports.contains_key(owner)
                }
            })
            .collect::<Vec<_>>()
    });
    ctx.data_mut(|data| {
        for ((_, id), (_, kind)) in stale {
            match kind {
                PickResource::Desktop => data.remove::<crate::screen_picker::Session>(id),
                PickResource::Viewport => data.remove::<PixelCapture>(id),
            }
        }
        if !active.is_empty() {
            data.insert_temp(key, active);
        }
    });
}

fn eyedropper_trigger(ui: &mut Ui, label: &str, active: bool) -> Response {
    let icon = egui::Atom::paint(Vec2::splat(16.0), |ui, args| {
        let p = args.rect.min;
        let point = |x, y| p + vec2(x, y);
        let stroke = Stroke::new(1.4, args.fallback_text_color);
        let painter = ui.painter();
        painter.add(egui::Shape::line(
            vec![
                point(2.0, 14.0),
                point(3.4, 10.5),
                point(9.0, 4.9),
                point(11.1, 7.0),
                point(5.5, 12.6),
                point(2.0, 14.0),
            ],
            stroke,
        ));
        painter.line_segment([point(7.6, 3.6), point(12.4, 8.4)], stroke);
        painter.add(egui::Shape::line(
            vec![
                point(9.1, 4.0),
                point(11.0, 2.1),
                point(12.6, 1.8),
                point(14.2, 3.4),
                point(13.9, 5.0),
                point(12.0, 6.9),
            ],
            stroke,
        ));
    });
    button(
        ui,
        Surface::Dialog,
        Action::Toggle(active),
        true,
        egui::Button::new(icon)
            .min_size(Vec2::splat(CONTROL_HEIGHT))
            .selected(active),
    )
    .accessible_name(label)
    .on_hover_text(label)
}

pub(super) fn show_native_trigger(
    ui: &mut Ui,
    id: Id,
    labels: EyedropperLabels<'_>,
) -> Option<[u8; 4]> {
    use crate::screen_picker::Outcome;
    use std::sync::mpsc::TryRecvError;
    let session_id = desktop_sample_id(ui, id);
    let unavailable_id = session_id.with("unavailable");
    let session = ui.data(|data| data.get_temp::<crate::screen_picker::Session>(session_id));
    let trigger = eyedropper_trigger(ui, labels.trigger, session.is_some());
    if !pick_trigger_visible(ui, &trigger) {
        return None;
    }
    if let Some(session) = session {
        if ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            ui.data_mut(|data| data.remove::<crate::screen_picker::Session>(session_id));
            trigger.request_focus();
            return None;
        }
        ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
        return match session.try_recv() {
            Err(TryRecvError::Empty) => {
                keep_pick_alive(ui, session_id, PickResource::Desktop);
                ui.ctx().request_repaint_after(Duration::from_millis(100));
                None
            }
            result => {
                ui.data_mut(|data| data.remove::<crate::screen_picker::Session>(session_id));
                match result {
                    Ok(Outcome::Sample(color)) => Some(color),
                    Ok(Outcome::Cancelled) => None,
                    Ok(Outcome::Unavailable) | Err(_) => {
                        ui.data_mut(|data| data.insert_temp(unavailable_id, true));
                        None
                    }
                }
            }
        };
    }
    if trigger.clicked() {
        if let Some(session) = crate::screen_picker::start() {
            ui.data_mut(|data| {
                data.insert_temp(session_id, session);
                data.remove::<bool>(unavailable_id);
            });
            keep_pick_alive(ui, session_id, PickResource::Desktop);
            ui.ctx().request_repaint();
            return None;
        }
        ui.data_mut(|data| data.insert_temp(unavailable_id, true));
    }
    None
}

fn desktop_sample_id(ui: &Ui, id: Id) -> Id {
    id.with(("desktop-sample", ui.ctx().viewport_id()))
}

fn pick_trigger_visible(ui: &Ui, trigger: &Response) -> bool {
    !ui.is_sizing_pass()
        && trigger.enabled()
        && trigger.interact_rect.is_positive()
        && ui.memory(|memory| memory.allows_interaction(trigger.layer_id))
}

pub(super) fn show_viewport_fallback(
    ui: &mut Ui,
    id: Id,
    labels: EyedropperLabels<'_>,
) -> Option<[u8; 4]> {
    let unavailable_id = desktop_sample_id(ui, id).with("unavailable");
    if !ui
        .data(|data| data.get_temp::<bool>(unavailable_id))
        .unwrap_or(false)
    {
        return None;
    }
    let trigger = ui
        .add(egui::Button::new(labels.viewport_fallback).wrap())
        .on_hover_text(labels.desktop_unavailable);
    show_viewport_popup(ui, id, labels, &trigger)
}

fn show_viewport_popup(
    ui: &mut Ui,
    id: Id,
    labels: EyedropperLabels<'_>,
    trigger: &Response,
) -> Option<[u8; 4]> {
    let id = id.with("eyedropper");
    let resource = id.with(ui.ctx().viewport_id());
    if !pick_trigger_visible(ui, trigger) {
        return None;
    }
    let toggled = trigger.clicked();
    if toggled && !overlay::is_open(ui.ctx(), id) {
        let image = Arc::new(OnceLock::new());
        let reply = Arc::downgrade(&image);
        let ctx = ui.ctx().clone();
        let viewport = ctx.viewport_id();
        ui.ctx().request_screenshot(move |pixels| {
            if let Some(reply) = reply.upgrade() {
                let _ = reply.set(pixels);
                ctx.request_repaint_of(viewport);
            }
        });
        let deadline = ui.input(|input| input.time) + 5.0;
        ui.data_mut(|data| {
            data.insert_temp(
                resource,
                PixelCapture {
                    image,
                    texture: None,
                    deadline,
                },
            )
        });
    }
    let result = overlay::show_toggled(ui, trigger, id, None, toggled, |ui| {
        let Some(mut capture) = ui.data(|data| data.get_temp::<PixelCapture>(resource)) else {
            overlay::close(ui, MenuCloseBehavior::CloseSelf);
            return None;
        };
        keep_pick_alive(ui, resource, PickResource::Viewport);
        let Some(image) = capture.image.get() else {
            let remaining = capture.deadline - ui.input(|input| input.time);
            if remaining <= 0.0 {
                overlay::close(ui, MenuCloseBehavior::CloseSelf);
                return None;
            }
            ui.ctx()
                .request_repaint_after(Duration::from_secs_f64(remaining));
            ui.label(labels.loading);
            return None;
        };
        let max_side = ui.input(|input| input.max_texture_side);
        if !valid_screenshot(image, max_side) {
            overlay::close(ui, MenuCloseBehavior::CloseSelf);
            return None;
        }
        ui.label(labels.select_pixel);
        if capture.texture.is_none() {
            capture.texture = Some(ui.ctx().load_texture(
                "color-eyedropper",
                image.clone(),
                egui::TextureOptions::NEAREST,
            ));
            ui.data_mut(|data| data.insert_temp(resource, capture.clone()));
        }
        let texture = capture.texture.as_ref()?;
        let bounds = ui.ctx().content_rect().size() * 0.68;
        let size = texture.size_vec2();
        let scale = (bounds.x / size.x).min(bounds.y / size.y).min(1.0);
        let (rect, _) = ui.allocate_exact_size(size * scale, Sense::hover());
        ui.painter().image(
            texture.id(),
            rect,
            Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)),
            Color32::WHITE,
        );
        let response = ui
            .interact(rect, id.with("pixels"), Sense::click())
            .accessible_name(labels.select_pixel)
            .on_hover_cursor(egui::CursorIcon::Crosshair);
        let at = pointer(&response).filter(|_| response.clicked())?;
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "the normalized pointer is clamped to the image"
        )]
        let point = [
            ((at.x * size.x) as usize).min(image.size[0] - 1),
            ((at.y * size.y) as usize).min(image.size[1] - 1),
        ];
        let color = image
            .pixels
            .get(point[1] * image.size[0] + point[0])?
            .to_srgba_unmultiplied();
        overlay::close(ui, MenuCloseBehavior::CloseSelf);
        Some(color)
    })
    .and_then(|response| response.inner);
    if !overlay::is_open(ui.ctx(), id) {
        ui.data_mut(|data| data.remove::<PixelCapture>(resource));
    }
    result
}

fn valid_screenshot(image: &egui::ColorImage, max_side: usize) -> bool {
    const MAX_PIXELS: usize = 16 * 1024 * 1024;
    let [width, height] = image.size;
    width > 0
        && height > 0
        && width <= max_side
        && height <= max_side
        && image.pixels.len() <= MAX_PIXELS
        && width.checked_mul(height) == Some(image.pixels.len())
}

#[cfg(test)]
#[test]
fn eyedropper_samples_a_captured_viewport_pixel() {
    use orange_testkit::ui::click;
    let ctx = egui::Context::default();
    let id = Id::unique("pixel-capture-test");
    let expected = [41, 131, 229, 255];
    let trigger = std::cell::Cell::new(Pos2::ZERO);
    let frame = |events| {
        let mut picked = None;
        let output = ctx.run_ui(
            egui::RawInput {
                events,
                ..Default::default()
            },
            |ui| {
                let button = eyedropper_trigger(ui, "Sample viewport", false);
                trigger.set(button.rect.center());
                picked = show_viewport_popup(
                    ui,
                    id,
                    EyedropperLabels {
                        trigger: "Sample viewport",
                        loading: "Capturing",
                        select_pixel: "Choose pixel",
                        desktop_unavailable: "Desktop sampling unavailable",
                        viewport_fallback: "Sample viewport",
                    },
                    &button,
                );
            },
        );
        for viewport in output.viewport_output.values() {
            for command in &viewport.commands {
                if let egui::ViewportCommand::Screenshot(callback) = command {
                    let pixels = egui::ColorImage::filled(
                        [100, 60],
                        Color32::from_rgba_unmultiplied(
                            expected[0],
                            expected[1],
                            expected[2],
                            expected[3],
                        ),
                    );
                    callback.clone().complete(Arc::new(pixels));
                }
            }
        }
        let shapes = output.shapes.clone();
        output.drop_without_applying_deltas();
        (shapes, picked)
    };
    frame(vec![]);
    click(trigger.get(), egui::PointerButton::Primary, |events| {
        frame(events);
    });
    frame(vec![]);
    let center = ctx
        .read_response(id.with("eyedropper").with("pixels"))
        .expect("viewport sample image")
        .rect
        .center();
    let mut picked = None;
    click(center, egui::PointerButton::Primary, |events| {
        picked = frame(events).1.or(picked);
    });
    assert_eq!(picked, Some(expected));
    assert!(!overlay::is_open(&ctx, id.with("eyedropper")));
}

#[cfg(test)]
#[test]
fn removing_the_picker_releases_its_capture_even_without_another_picker() {
    let ctx = egui::Context::default();
    let id = Id::unique("unmounted-pixel-capture");
    let capture = Arc::new(OnceLock::new());
    let late_reply = Arc::downgrade(&capture);
    ctx.run_ui(Default::default(), |ui| {
        ui.data_mut(|data| {
            data.insert_temp(
                id,
                PixelCapture {
                    image: capture.clone(),
                    texture: None,
                    deadline: 5.0,
                },
            )
        });
        keep_pick_alive(ui, id, PickResource::Viewport);
    })
    .drop_without_applying_deltas();
    drop(capture);
    assert!(late_reply.upgrade().is_some());
    ctx.run_ui(Default::default(), |_| {})
        .drop_without_applying_deltas();
    assert!(late_reply.upgrade().is_none());
}

#[cfg(test)]
#[test]
fn viewport_capture_rejects_malformed_and_oversized_images() {
    let mut image = egui::ColorImage::filled([4, 2], Color32::WHITE);
    assert!(valid_screenshot(&image, 4));
    assert!(!valid_screenshot(&image, 3));
    image.size = [usize::MAX, usize::MAX];
    assert!(!valid_screenshot(&image, usize::MAX));
    image.size = [5, 2];
    assert!(!valid_screenshot(&image, 5));
}
