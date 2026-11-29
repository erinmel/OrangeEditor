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
            min_height: 84.0,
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
            let icon = path_icon(self.selection_kind);
            button(
                ui,
                Surface::Panel,
                Action::Secondary,
                true,
                Button::new((icon, labels.browse)),
            )
            .on_hover_text(labels.browse)
        };
        let (mut response, browse_click) = match self.presentation {
            Presentation::CompactButton => {
                let inner = ui
                    .horizontal_wrapped(|ui| {
                        let response = picker(ui);
                        if !paths.is_empty() {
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
                let response =
                    crate::input_frame(ui, Surface::Panel, tokens.theme.radii().radius_md)
                        .show(ui, |ui| {
                            ui.add(
                                Button::new((path_icon(self.selection_kind), text.as_str()))
                                    .frame(false)
                                    .sense(egui::Sense::hover())
                                    .truncate(),
                            )
                            .on_hover_text(&text)
                        })
                        .response;
                let browse = ui
                    .horizontal_wrapped(|ui| {
                        if let Some(path) = leading {
                            if ui.button(labels.copy).clicked() {
                                ui.ctx().copy_text(path.to_string_lossy().into_owned());
                            }
                            if ui.button(labels.reveal).clicked() {
                                reveal(path);
                            }
                        }
                        picker(ui).clicked()
                    })
                    .inner;
                (response, browse)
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
                    ui.set_width((target.width() - margin.x).max(1.0));
                    ui.set_min_height((target.height() - margin.y).max(0.0));
                    ui.add(egui::Label::new(labels.drop_prompt).wrap());
                    picker(ui).clicked()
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
        if self.presentation == Presentation::DropZone && !paths.is_empty() {
            if ui.button(labels.clear).clicked() {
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
        }
        response
    }
}

#[cfg(feature = "icons")]
fn path_icon(kind: SelectionKind) -> egui::Atom<'static> {
    use crate::icons::{Lucide, UiIcon};
    UiIcon::Lucide(match kind {
        SelectionKind::SingleFolder | SelectionKind::MultiFolder => Lucide::Folder,
        SelectionKind::SingleFile => Lucide::File,
        SelectionKind::MultiFile | SelectionKind::MixedFilesAndFolders => Lucide::Files,
    })
    .atom()
}

#[cfg(not(feature = "icons"))]
fn path_icon(kind: SelectionKind) -> egui::Atom<'static> {
    egui::Atom::paint(egui::Vec2::splat(14.0), move |ui, args| {
        let center = args.rect.center();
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
            points.map(|(x, y)| center + egui::vec2(x, y)).to_vec(),
            egui::Stroke::new(1.2, args.fallback_text_color),
        ));
    })
}
