//! File selection without imposing an OS dialog or filesystem policy on hosts.
use std::path::{Path, PathBuf};

use egui::{Button, Response, Ui};

use crate::{Action, Surface, UiTokens, button, components};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum SelectionKind {
    #[default]
    SingleFile,
    SingleFolder,
    MultiFile,
    MultiFolder,
    MixedFilesAndFolders,
}

impl SelectionKind {
    fn single(self) -> bool {
        matches!(self, Self::SingleFile | Self::SingleFolder)
    }

    pub fn accepts(self, folder: bool) -> bool {
        match self {
            Self::SingleFile | Self::MultiFile => !folder,
            Self::SingleFolder | Self::MultiFolder => folder,
            Self::MixedFilesAndFolders => true,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Presentation {
    #[default]
    CompactButton,
    PathBar,
    DropZone,
}

#[derive(Clone, Copy, Debug)]
pub struct FilePickerLabels<'a> {
    pub empty: &'a str,
    pub browse: &'a str,
    pub copy: &'a str,
    pub reveal: &'a str,
    pub drop_prompt: &'a str,
    pub clear: &'a str,
    pub remove: &'a str,
}

#[derive(Clone, Copy, Debug)]
pub struct DropZoneSize {
    pub width: Option<f32>,
    pub min_height: f32,
}

impl Default for DropZoneSize {
    fn default() -> Self {
        Self {
            width: None,
            min_height: 132.0,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct FilePicker {
    pub selection_kind: SelectionKind,
    pub presentation: Presentation,
    pub drop_zone: DropZoneSize,
}

impl FilePicker {
    /// The browse and classify hooks decide which paths are selectable. The reveal
    /// hook runs only on an explicit action by the user.
    #[expect(
        clippy::too_many_arguments,
        reason = "the host supplies labels and platform hooks"
    )]
    pub fn show(
        self,
        ui: &mut Ui,
        tokens: UiTokens,
        paths: &mut Vec<PathBuf>,
        labels: FilePickerLabels<'_>,
        browse: impl FnOnce(SelectionKind) -> Option<Vec<PathBuf>>,
        classify: impl Fn(&Path) -> Option<bool>,
        reveal: impl FnOnce(&Path),
    ) -> Response {
        let picker = |ui: &mut Ui| {
            let widget = if self.presentation == Presentation::DropZone {
                Button::new(labels.browse).truncate()
            } else {
                Button::new((path_icon(self.selection_kind), labels.browse))
            };
            button(ui, Surface::Panel, Action::Secondary, true, widget).on_hover_text(labels.browse)
        };
        let (mut response, browse_click) = match self.presentation {
            Presentation::CompactButton => {
                let inner = ui
                    .horizontal_wrapped(|ui| {
                        let response = picker(ui);
                        if let Some(path) = paths.first().filter(|_| self.selection_kind.single()) {
                            ui.label(
                                path.file_name()
                                    .unwrap_or(path.as_os_str())
                                    .to_string_lossy(),
                            )
                            .on_hover_text(path.to_string_lossy());
                        } else if !paths.is_empty() {
                            ui.weak(paths.len().to_string());
                        }
                        response
                    })
                    .inner;
                let clicked = inner.clicked();
                (inner, clicked)
            }
            Presentation::PathBar => {
                let leading = paths.first();
                let text = leading.map_or_else(
                    || labels.empty.to_owned(),
                    |path| path.to_string_lossy().into_owned(),
                );
                let bar = crate::input_frame(ui, Surface::Panel, tokens.theme.radii().radius_md)
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let width = ui.available_width();
                            let side = tokens.density.row_height().min(width * 0.25);
                            let gap = ui.spacing().item_spacing.x;
                            let has_actions = leading.is_some();
                            let trailing = (side + gap) * (1.0 + f32::from(has_actions));
                            let path = ui
                                .add_sized(
                                    [(width - trailing).max(1.0), side],
                                    Button::new((
                                        path_icon(self.selection_kind),
                                        text.as_str(),
                                        egui::Atom::grow(),
                                    ))
                                    .frame(false)
                                    .truncate(),
                                )
                                .accessible_name(labels.browse)
                                .on_hover_text(&text);
                            if let Some(selected) = leading {
                                let actions =
                                    crate::icon_button(ui, side, None, None, |ui, rect, ink| {
                                        for x in [-4.0, 0.0, 4.0] {
                                            ui.painter().circle_filled(
                                                rect.center() + egui::vec2(x, 0.0),
                                                1.2,
                                                ink,
                                            );
                                        }
                                    })
                                    .accessible_name(format!(
                                        "{} / {}",
                                        labels.copy, labels.reveal
                                    ));
                                crate::overlay::show(
                                    ui,
                                    &actions,
                                    path.id.with("path-actions"),
                                    None,
                                    |ui| {
                                        if ui.button(labels.copy).clicked() {
                                            ui.ctx()
                                                .copy_text(selected.to_string_lossy().into_owned());
                                            ui.close();
                                        }
                                        if ui.button(labels.reveal).clicked() {
                                            reveal(selected);
                                            ui.close();
                                        }
                                    },
                                );
                            }
                            let browse =
                                crate::icon_button(ui, side, None, None, |ui, rect, ink| {
                                    paint_path_icon(
                                        ui,
                                        rect.shrink(4.0),
                                        SelectionKind::SingleFolder,
                                        ink,
                                    );
                                })
                                .accessible_name(labels.browse)
                                .on_hover_text(labels.browse);
                            path.clicked() || browse.clicked()
                        })
                        .inner
                    });
                (bar.response, bar.inner)
            }
            Presentation::DropZone => {
                let hover = ui.input(|input| !input.raw.hovered_files.is_empty());
                let target = egui::Rect::from_min_size(
                    ui.next_widget_position(),
                    egui::vec2(
                        self.drop_zone
                            .width
                            .unwrap_or(ui.available_width())
                            .clamp(1.0, ui.available_width().max(1.0)),
                        self.drop_zone.min_height.max(0.0),
                    ),
                );
                let hot = hover && ui.rect_contains_pointer(target);
                let frame = components::surface_frame(tokens)
                    .fill(if hot {
                        tokens
                            .theme
                            .bg_elevated()
                            .lerp_to_gamma(tokens.theme.primary, 0.20)
                    } else {
                        tokens.theme.bg_input()
                    })
                    .stroke(if hot {
                        tokens.theme.focus_ring
                    } else {
                        tokens.theme.control_outline()
                    });
                let area = frame.show(ui, |ui| {
                    let margin = frame.total_margin().sum();
                    let width = (target.width() - margin.x).max(1.0);
                    let height = (target.height() - margin.y).max(0.0);
                    ui.set_width(width);
                    ui.set_min_height(height);
                    ui.vertical_centered(|ui| {
                        let font = egui::TextStyle::Body.resolve(ui.style());
                        let mut job = egui::text::LayoutJob::simple(
                            labels.drop_prompt.to_owned(),
                            font,
                            tokens.theme.text,
                            width,
                        );
                        job.halign = egui::Align::Center;
                        let prompt = ui.fonts_mut(|fonts| fonts.layout_job(job));
                        let icon_size = 28.0_f32.min(width);
                        let content_height = icon_size
                            + prompt.size().y
                            + ui.spacing().interact_size.y
                            + 2.0 * ui.spacing().item_spacing.y;
                        ui.add_space(((height - content_height) / 2.0).max(0.0));
                        let (icon_rect, _) = ui.allocate_exact_size(
                            egui::Vec2::splat(icon_size),
                            egui::Sense::hover(),
                        );
                        paint_path_icon(ui, icon_rect, self.selection_kind, tokens.theme.text);
                        ui.label(prompt);
                        picker(ui).clicked()
                    })
                    .inner
                });
                (area.response, area.inner)
            }
        };
        let from_dialog = if browse_click {
            browse(self.selection_kind)
        } else {
            None
        };
        let mut selected = from_dialog.unwrap_or_default();
        if self.presentation == Presentation::DropZone && ui.rect_contains_pointer(response.rect) {
            ui.input(|input| {
                selected.extend(
                    input
                        .raw
                        .dropped_files
                        .iter()
                        .map(|file| file.path())
                        .filter(|path| !path.as_os_str().is_empty())
                        .map(Path::to_path_buf),
                );
            });
        }
        for path in selected {
            if paths.contains(&path)
                || !classify(&path).is_some_and(|folder| self.selection_kind.accepts(folder))
            {
                continue;
            }
            if self.selection_kind.single() {
                paths.clear();
            }
            paths.push(path);
            response.mark_changed();
            if self.selection_kind.single() {
                break;
            }
        }
        if !paths.is_empty()
            && (self.presentation == Presentation::DropZone || !self.selection_kind.single())
        {
            if paths.len() > 1 && ui.button(labels.clear).clicked() {
                paths.clear();
                response.mark_changed();
            }
            paths.retain(|path| {
                let display = path
                    .file_name()
                    .unwrap_or(path.as_os_str())
                    .to_string_lossy();
                let remove = ui
                    .horizontal_wrapped(|ui| {
                        ui.label(display.as_ref())
                            .on_hover_text(path.to_string_lossy());
                        crate::icon_button(
                            ui,
                            ui.spacing().interact_size.y,
                            None,
                            None,
                            |ui, rect, ink| {
                                for scale in [1.0, -1.0] {
                                    let d = egui::vec2(3.5, scale * 3.5);
                                    ui.painter().line_segment(
                                        [rect.center() - d, rect.center() + d],
                                        egui::Stroke::new(1.4, ink),
                                    );
                                }
                            },
                        )
                        .accessible_name(format!("{} {display}", labels.remove))
                        .on_hover_text(labels.remove)
                        .clicked()
                    })
                    .inner;
                if remove {
                    response.mark_changed();
                }
                !remove
            });
        } else if !paths.is_empty()
            && button(
                ui,
                Surface::Panel,
                Action::Tertiary,
                true,
                Button::new(labels.remove),
            )
            .clicked()
        {
            paths.clear();
            response.mark_changed();
        }
        response
    }
}

fn path_icon(kind: SelectionKind) -> egui::Atom<'static> {
    egui::Atom::paint(egui::Vec2::splat(16.0), move |ui, args| {
        paint_path_icon(ui, args.rect, kind, args.fallback_text_color);
    })
}

#[cfg(feature = "icons")]
fn paint_path_icon(ui: &Ui, rect: egui::Rect, kind: SelectionKind, ink: egui::Color32) {
    use crate::icons::Lucide;
    let glyph = match kind {
        SelectionKind::SingleFolder | SelectionKind::MultiFolder => Lucide::Folder,
        SelectionKind::SingleFile => Lucide::File,
        SelectionKind::MultiFile | SelectionKind::MixedFilesAndFolders => Lucide::Files,
    };
    crate::icons::paint_svg(ui, rect, glyph, ink);
}

#[cfg(test)]
#[test]
fn drop_zone_centers_a_wrapped_prompt_inside_its_configured_bounds() {
    let ctx = egui::Context::default();
    let labels = FilePickerLabels {
        empty: "No selection",
        browse: "Browse folders",
        copy: "Copy path",
        reveal: "Reveal folder",
        drop_prompt: "Drop a project folder from your computer here",
        clear: "Clear all",
        remove: "Remove",
    };
    let mut bounds = egui::Rect::NOTHING;
    let output = ctx.run_ui(Default::default(), |ui| {
        bounds = FilePicker {
            selection_kind: SelectionKind::SingleFolder,
            presentation: Presentation::DropZone,
            drop_zone: DropZoneSize {
                width: Some(168.0),
                min_height: 156.0,
            },
        }
        .show(
            ui,
            UiTokens::resolve(&ctx),
            &mut Vec::new(),
            labels,
            |_| None,
            |_| None,
            |_| (),
        )
        .rect;
    });
    assert!((bounds.width() - 168.0).abs() <= 1.0, "{bounds:?}");
    assert!((bounds.height() - 156.0).abs() <= 1.0, "{bounds:?}");
    let prompt = output
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Text(text) if text.galley.job.text == labels.drop_prompt => Some(text),
            _ => None,
        })
        .expect("the drop prompt should be visible");
    assert!(prompt.galley.rows.len() > 1);
    let ink = prompt.galley.mesh_bounds.translate(prompt.pos.to_vec2());
    assert!(bounds.contains_rect(ink));
    assert!((ink.center().x - bounds.center().x).abs() <= 2.0);
    output.drop_without_applying_deltas();
}

#[cfg(not(feature = "icons"))]
fn paint_path_icon(ui: &Ui, rect: egui::Rect, kind: SelectionKind, ink: egui::Color32) {
    let center = rect.center();
    let scale = rect.width().min(rect.height()) / 16.0;
    let points = match kind {
        SelectionKind::SingleFolder | SelectionKind::MultiFolder => [
            (-6.0, 4.0),
            (-6.0, -4.0),
            (-1.0, -4.0),
            (1.0, -2.0),
            (6.0, -2.0),
            (6.0, 4.0),
            (-6.0, 4.0),
        ],
        _ => [
            (-4.0, 5.0),
            (-4.0, -5.0),
            (1.0, -5.0),
            (4.0, -2.0),
            (4.0, 5.0),
            (-4.0, 5.0),
            (-4.0, 5.0),
        ],
    };
    ui.painter().add(egui::Shape::line(
        points
            .map(|(x, y)| center + scale * egui::vec2(x, y))
            .to_vec(),
        egui::Stroke::new(1.2 * scale, ink),
    ));
}

#[cfg(all(test, not(target_arch = "wasm32")))]
#[test]
fn drops_replace_single_paths_and_append_distinct_multi_paths() {
    #[derive(Debug)]
    struct TestFile(PathBuf);

    impl egui::DroppedFile for TestFile {
        fn path(&self) -> &Path {
            &self.0
        }

        fn bytes(&self) -> Result<Vec<u8>, String> {
            unreachable!("the picker only reads paths")
        }
    }

    let labels = FilePickerLabels {
        empty: "No selection",
        browse: "Browse",
        copy: "Copy path",
        reveal: "Reveal folder",
        drop_prompt: "Drop here",
        clear: "Clear all",
        remove: "Remove",
    };
    for (kind, expected) in [
        (SelectionKind::SingleFile, vec!["new.wav"]),
        (SelectionKind::SingleFolder, vec!["new-folder"]),
        (
            SelectionKind::MultiFile,
            vec!["old.wav", "new.wav", "next.wav"],
        ),
        (
            SelectionKind::MultiFolder,
            vec!["old-folder", "new-folder", "next-folder"],
        ),
    ] {
        let ctx = egui::Context::default();
        let old = if kind.accepts(true) {
            "old-folder"
        } else {
            "old.wav"
        };
        let mut paths = vec![PathBuf::from(old)];
        let mut draw = |input| {
            let mut result = None;
            ctx.run_ui(input, |ui| {
                result = Some(
                    FilePicker {
                        selection_kind: kind,
                        presentation: Presentation::DropZone,
                        ..Default::default()
                    }
                    .show(
                        ui,
                        UiTokens::resolve(&ctx),
                        &mut paths,
                        labels,
                        |_| None,
                        |path| Some(path.extension().is_none()),
                        |_| (),
                    ),
                );
            })
            .drop_without_applying_deltas();
            result.unwrap()
        };
        let anchor = draw(egui::RawInput::default()).rect.center();
        let dropped_files = [
            "new.wav",
            "new-folder",
            "next.wav",
            "next-folder",
            "new.wav",
        ]
        .map(|path| std::sync::Arc::new(TestFile(PathBuf::from(path))) as egui::DroppedFileHandle)
        .to_vec();
        let response = draw(egui::RawInput {
            events: vec![egui::Event::PointerMoved(anchor)],
            dropped_files,
            ..Default::default()
        });
        assert!(response.changed());
        assert_eq!(
            paths,
            expected.into_iter().map(PathBuf::from).collect::<Vec<_>>()
        );
    }
}
