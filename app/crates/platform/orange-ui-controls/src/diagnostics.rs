//! Scrollable diagnostic text and problem rows with host-owned filtering.
use std::ops::Range;

use egui::{Id, Response, Ui};

/// Scrollable, selectable text with optional coloured spans. Spans must be ordered,
/// non-overlapping UTF-8 byte ranges into the supplied text.
pub fn log<T>(
    ui: &mut Ui,
    salt: impl egui::AsIdSalt,
    id: Id,
    mut text: &str,
    spans: &[(Range<usize>, T)],
    color: impl Fn(&Ui, &T) -> egui::Color32,
) -> Response {
    egui::ScrollArea::vertical()
        .id_salt(salt)
        .stick_to_bottom(true)
        .show(ui, |ui| {
            let mut layout = |ui: &Ui, buffer: &dyn egui::TextBuffer, width: f32| {
                let mut job = egui::text::LayoutJob::default();
                job.wrap.max_width = width;
                let format = |color| egui::TextFormat {
                    font_id: egui::TextStyle::Monospace.resolve(ui.style()),
                    color,
                    ..Default::default()
                };
                let normal = format(ui.visuals().text_color());
                let text = buffer.as_str();
                let mut end = 0;
                for (range, tone) in spans {
                    if range.start >= end
                        && let (Some(before), Some(marked)) =
                            (text.get(end..range.start), text.get(range.clone()))
                    {
                        job.append(before, 0.0, normal.clone());
                        job.append(marked, 0.0, format(color(ui, tone)));
                        end = range.end;
                    }
                }
                job.append(&text[end..], 0.0, normal);
                ui.fonts_mut(|fonts| fonts.layout_job(job))
            };
            ui.add(
                egui::TextEdit::multiline(&mut text)
                    .id(id)
                    .layouter(&mut layout)
                    .desired_rows(1)
                    .desired_width(f32::INFINITY)
                    .frame(egui::Frame::NONE),
            )
        })
        .inner
}

/// Shows a scrollable problem list or the caller-localized empty state.
pub fn problems<T>(
    ui: &mut Ui,
    salt: impl egui::AsIdSalt,
    rows: impl IntoIterator<Item = T>,
    empty: &str,
    mut show: impl FnMut(&mut Ui, T),
) {
    egui::ScrollArea::vertical().id_salt(salt).show(ui, |ui| {
        let mut rows = rows.into_iter().peekable();
        if rows.peek().is_none() {
            ui.weak(empty);
        }
        for row in rows {
            ui.horizontal(|ui| show(ui, row));
        }
    });
}
