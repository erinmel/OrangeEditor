//! File selection without imposing an OS dialog or filesystem policy on hosts.
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use egui::{Button, Response, Ui};

use crate::{Action, AnimationConfig, ButtonStyle, Motion, Surface, UiTokens, button, components};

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

/// A directory entry supplied by the host for the read-only selection preview.
#[derive(Clone, Debug)]
pub struct FolderChild {
    pub path: PathBuf,
    pub folder: bool,
}

#[derive(Clone, Debug)]
pub enum FolderContents {
    Loading,
    Unavailable,
    Ready {
        children: Arc<[FolderChild]>,
        truncated: bool,
    },
}

/// Labels and a nonblocking lookup called for expanded folders in the preview.
pub struct FolderPreview<'a> {
    pub empty: &'a str,
    pub loading: &'a str,
    pub unavailable: &'a str,
    pub truncated: &'a str,
    pub children: &'a mut dyn FnMut(&Ui, &Path) -> FolderContents,
}

impl FolderPreview<'_> {
    fn show_children(&mut self, ui: &mut Ui, path: &Path) {
        let status = match (self.children)(ui, path) {
            FolderContents::Loading => self.loading,
            FolderContents::Unavailable => self.unavailable,
            FolderContents::Ready {
                children,
                truncated,
            } => {
                for child in children.iter() {
                    selection_row(ui, &child.path, Some(child.folder), None, Some(self));
                }
                if truncated {
                    self.truncated
                } else if children.is_empty() {
                    self.empty
                } else {
                    return;
                }
            }
        };
        ui.weak(status);
    }
}

impl std::fmt::Debug for FolderPreview<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FolderPreview").finish_non_exhaustive()
    }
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
    /// Classification returns `Some(false)` for an accepted file, `Some(true)` for
    /// an accepted directory, or `None` for a path rejected by the host.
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
        self.show_with_folder_preview(ui, tokens, paths, labels, browse, classify, reveal, None)
    }

    /// Shows selected paths in a tree with optional, host-supplied folder contents.
    /// Removing a row only changes `paths`. Expanded descendants are read-only.
    #[expect(
        clippy::too_many_arguments,
        reason = "the host supplies platform hooks"
    )]
    pub fn show_with_folder_preview(
        self,
        ui: &mut Ui,
        tokens: UiTokens,
        paths: &mut Vec<PathBuf>,
        labels: FilePickerLabels<'_>,
        browse: impl FnOnce(SelectionKind) -> Option<Vec<PathBuf>>,
        classify: impl Fn(&Path) -> Option<bool>,
        reveal: impl FnOnce(&Path),
        preview: Option<FolderPreview<'_>>,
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
                let inner = picker(ui);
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
                                    paint_path_icon(ui, rect.shrink(4.0), self.selection_kind, ink);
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
                let motion = AnimationConfig::from_ui(ui).animate(
                    ui,
                    ui.next_auto_id().with("file-drop-hover"),
                    f32::from(hot),
                    Motion::Micro,
                );
                let idle = tokens.theme.control_outline();
                let active = tokens.theme.focus_ring;
                let highlight = tokens
                    .theme
                    .bg_elevated()
                    .lerp_to_gamma(tokens.theme.primary, 0.20);
                let frame = components::surface_frame(tokens)
                    .fill(tokens.theme.bg_input().lerp_to_gamma(highlight, motion))
                    .stroke(egui::Stroke::new(
                        idle.width.max(active.width),
                        idle.color.lerp_to_gamma(active.color, motion),
                    ));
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
                        let icon_width =
                            path_icon_width(self.selection_kind, 40.0, icon_size).min(width);
                        let content_height = icon_size
                            + prompt.size().y
                            + ui.spacing().interact_size.y
                            + 2.0 * ui.spacing().item_spacing.y;
                        ui.add_space(((height - content_height) / 2.0).max(0.0));
                        let (icon_rect, _) = ui.allocate_exact_size(
                            egui::vec2(icon_width, icon_size),
                            egui::Sense::hover(),
                        );
                        let icon_rect = icon_rect.translate(egui::vec2(0.0, -4.0 * motion));
                        let ink = tokens.theme.text.lerp_to_gamma(active.color, motion);
                        paint_path_icon(ui, icon_rect, self.selection_kind, ink);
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
        if !paths.is_empty() {
            if paths.len() > 1
                && crate::button_styled(
                    ui,
                    Surface::Panel,
                    Action::Destructive,
                    ButtonStyle::Ghost,
                    true,
                    Button::new((remove_icon(), labels.clear)),
                )
                .clicked()
            {
                paths.clear();
                response.mark_changed();
            }
            let mut preview = preview;
            // Use the same classification policy for disambiguating mixed rows.
            let known_folder = match self.selection_kind {
                SelectionKind::SingleFolder | SelectionKind::MultiFolder => Some(true),
                SelectionKind::SingleFile | SelectionKind::MultiFile => Some(false),
                SelectionKind::MixedFilesAndFolders => None,
            };
            ui.push_id(response.id.with("selection-tree"), |ui| {
                crate::tree::keyboard(ui, |ui| {
                    paths.retain(|path| {
                        let folder = known_folder.or_else(|| classify(path));
                        let remove =
                            selection_row(ui, path, folder, Some(labels.remove), preview.as_mut())
                                .is_some_and(|action| action.clicked());
                        if remove {
                            response.mark_changed();
                        }
                        !remove
                    });
                });
            });
        }
        response
    }
}

fn selection_row(
    ui: &mut Ui,
    path: &Path,
    folder: Option<bool>,
    remove_label: Option<&str>,
    preview: Option<&mut FolderPreview<'_>>,
) -> Option<Response> {
    let name = path
        .file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy();
    let kind = match folder {
        Some(true) => SelectionKind::SingleFolder,
        Some(false) => SelectionKind::SingleFile,
        None => SelectionKind::MixedFilesAndFolders,
    };
    let surface = Surface::Panel;
    let tokens = UiTokens::for_surface(ui, surface);
    let height = tokens.density.row_height();
    ui.push_id(path, |ui| {
        let row = egui::Rect::from_min_size(
            ui.next_widget_position(),
            egui::vec2(ui.available_width(), height),
        );
        let gap = ui.spacing().item_spacing.x;
        let action = remove_label.map(|_| {
            egui::Rect::from_min_max(
                egui::pos2((row.right() - height).max(row.left()), row.top()),
                row.max,
            )
        });
        let content_right = action.map_or(row.right(), |rect| rect.left() - gap);
        let icon_width = 16.0_f32.min((content_right - row.left()).max(0.0));
        let icon = egui::Rect::from_min_size(
            row.left_center() - egui::vec2(0.0, 8.0),
            egui::vec2(icon_width, 16.0),
        );
        paint_path_icon(ui, icon, kind, tokens.theme.text);

        // A growing label or expanded folder body must not change the action column.
        let content_left = (icon.right() + gap).min(content_right.max(row.left()));
        let content = egui::Rect::from_min_max(
            egui::pos2(content_left, row.top()),
            egui::pos2(content_right.max(content_left), row.bottom()),
        );
        let mut body = ui.new_child(
            egui::UiBuilder::new()
                .id_salt("entry")
                .max_rect(content)
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        body.set_clip_rect(ui.clip_rect().intersect(egui::Rect::from_x_y_ranges(
            content.x_range(),
            ui.clip_rect().y_range(),
        )));
        if let (Some(true), Some(preview)) = (folder, preview) {
            crate::tree::branch(
                &mut body,
                surface,
                "folder",
                name.as_ref(),
                false,
                false,
                Default::default(),
                |ui| preview.show_children(ui, path),
            )
            .header_response
        } else {
            crate::tree::label_leaf(&mut body, surface, height, name.as_ref(), false)
        }
        .on_hover_text(path.to_string_lossy());
        ui.advance_cursor_after_rect(row.with_max_y(row.bottom().max(body.min_rect().bottom())));

        action.zip(remove_label).map(|(rect, label)| {
            let mut trailing = ui.new_child(
                egui::UiBuilder::new()
                    .id_salt("remove")
                    .max_rect(rect)
                    .layout(egui::Layout::centered_and_justified(
                        egui::Direction::TopDown,
                    )),
            );
            trailing.set_clip_rect(trailing.clip_rect().intersect(rect));
            trailing.spacing_mut().button_padding.x = 0.0;
            crate::button_styled(
                &mut trailing,
                surface,
                Action::Destructive,
                ButtonStyle::Ghost,
                true,
                Button::new(remove_icon()).min_size(rect.size()),
            )
            .accessible_name(format!("{label} {name}"))
            .on_hover_text(label)
        })
    })
    .inner
}

fn remove_icon() -> egui::Atom<'static> {
    #[cfg(feature = "icons")]
    {
        crate::icons::UiIcon::Lucide(crate::icons::Lucide::Trash).atom()
    }
    #[cfg(not(feature = "icons"))]
    {
        egui::Atom::paint(egui::Vec2::splat(16.0), |ui, args| {
            let center = args.rect.center();
            let stroke = egui::Stroke::new(1.2, args.fallback_text_color);
            ui.painter().rect_stroke(
                egui::Rect::from_min_size(center + egui::vec2(-4.0, -2.0), egui::vec2(8.0, 8.0)),
                1.0,
                stroke,
                egui::StrokeKind::Inside,
            );
            ui.painter()
                .hline(center.x - 5.0..=center.x + 5.0, center.y - 4.0, stroke);
            ui.painter()
                .hline(center.x - 2.0..=center.x + 2.0, center.y - 6.0, stroke);
        })
    }
}

fn path_icon(kind: SelectionKind) -> egui::Atom<'static> {
    egui::Atom::paint(
        egui::vec2(path_icon_width(kind, 34.0, 16.0), 16.0),
        move |ui, args| {
            paint_path_icon(ui, args.rect, kind, args.fallback_text_color);
        },
    )
}

fn path_icon_width(kind: SelectionKind, mixed: f32, single: f32) -> f32 {
    if kind == SelectionKind::MixedFilesAndFolders {
        mixed
    } else {
        single
    }
}

fn mixed_icon_rects(rect: egui::Rect) -> [egui::Rect; 2] {
    let side = rect.height().min(rect.width() * 0.43);
    [-0.625, 0.625].map(|offset| {
        egui::Rect::from_center_size(
            rect.center() + egui::vec2(offset * side, 0.0),
            egui::Vec2::splat(side),
        )
    })
}

fn paint_path_icon(ui: &Ui, rect: egui::Rect, kind: SelectionKind, ink: egui::Color32) {
    if kind == SelectionKind::MixedFilesAndFolders {
        let [folder, file] = mixed_icon_rects(rect);
        paint_selection_kind(ui, folder, SelectionKind::SingleFolder, ink);
        paint_selection_kind(ui, file, SelectionKind::SingleFile, ink);
    } else {
        paint_selection_kind(ui, rect, kind, ink);
    }
}

#[cfg(feature = "icons")]
fn paint_selection_kind(ui: &Ui, rect: egui::Rect, kind: SelectionKind, ink: egui::Color32) {
    use crate::icons::Lucide;
    let glyph = match kind {
        SelectionKind::SingleFolder => Lucide::Folder,
        SelectionKind::MultiFolder => Lucide::Folders,
        SelectionKind::SingleFile | SelectionKind::MixedFilesAndFolders => Lucide::File,
        SelectionKind::MultiFile => Lucide::Files,
    };
    crate::icons::paint_svg(ui, rect, glyph, ink);
}

#[cfg(test)]
#[test]
fn mixed_icons_fit_side_by_side_with_a_visible_gap() {
    for size in [
        egui::vec2(40.0, 28.0),
        egui::vec2(34.0, 16.0),
        egui::Vec2::splat(16.0),
    ] {
        let slot = egui::Rect::from_min_size(egui::pos2(4.0, 6.0), size);
        let [folder, file] = mixed_icon_rects(slot);
        assert!(slot.contains_rect(folder) && slot.contains_rect(file));
        assert!(file.left() - folder.right() > 1.0);
        assert_eq!(folder.center().y, file.center().y);
    }
}

#[cfg(test)]
#[test]
fn tree_remove_buttons_keep_one_column_as_rows_are_added_and_expanded() {
    for width in [168.0, 323.5] {
        let ctx = egui::Context::default();
        AnimationConfig::set_enabled(&ctx, false);
        let draw = |events| {
            let mut actions = Vec::new();
            let mut expanded = false;
            ctx.run_ui(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ui| {
                    ui.allocate_ui_with_layout(
                        egui::vec2(width, 0.0),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            ui.set_width(width);
                            let right = ui.next_widget_position().x + ui.available_width();
                            let mut children = |ui: &Ui, _: &Path| {
                                assert!(ui.available_width() < width);
                                expanded = true;
                                FolderContents::Ready {
                                    children: Arc::new([FolderChild {
                                        path: PathBuf::from(
                                            "project/Very long nested file name.wav",
                                        ),
                                        folder: false,
                                    }]),
                                    truncated: false,
                                }
                            };
                            let mut preview = FolderPreview {
                                empty: "Empty",
                                loading: "Loading",
                                unavailable: "Unavailable",
                                truncated: "More entries",
                                children: &mut children,
                            };
                            crate::tree::keyboard(ui, |ui| {
                                for (path, folder) in [
                                    ("a.txt", false),
                                    (
                                        "A very long file name that needs to be truncated.wav",
                                        false,
                                    ),
                                    ("project", true),
                                    ("b.txt", false),
                                ] {
                                    let action = selection_row(
                                        ui,
                                        Path::new(path),
                                        Some(folder),
                                        Some("Remove"),
                                        Some(&mut preview),
                                    )
                                    .expect("selected root has a remove button");
                                    assert!(
                                        (action.rect.right() - right).abs() < 0.5,
                                        "{path}: {:?}",
                                        action.rect
                                    );
                                    actions.push(action.rect);
                                }
                            });
                        },
                    );
                },
            )
            .drop_without_applying_deltas();
            for rows in actions.windows(2) {
                assert_eq!(rows[0].x_range(), rows[1].x_range());
                assert!(rows[1].top() >= rows[0].bottom());
            }
            (actions, expanded)
        };
        let (closed, expanded) = draw(vec![]);
        assert!(!expanded);
        let folder = egui::pos2(closed[2].right() - width + 60.0, closed[2].center().y);
        let button = |pressed| egui::Event::PointerButton {
            pos: folder,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let (opened, expanded) = draw(vec![
            egui::Event::PointerMoved(folder),
            button(true),
            button(false),
        ]);
        assert!(expanded);
        assert!(opened[3].top() > closed[3].top());
        assert_eq!(closed[3].x_range(), opened[3].x_range());
    }
}

#[cfg(test)]
#[test]
fn drop_highlight_animates_and_respects_reduced_motion() {
    let ctx = egui::Context::default();
    let draw = |time, pointer: Option<egui::Pos2>| {
        let mut bounds = egui::Rect::NOTHING;
        let output = ctx.run_ui(
            egui::RawInput {
                time: Some(time),
                events: pointer.map(egui::Event::PointerMoved).into_iter().collect(),
                hovered_files: pointer
                    .map(|_| egui::HoveredFile::default())
                    .into_iter()
                    .collect(),
                ..Default::default()
            },
            |ui| {
                bounds = FilePicker {
                    presentation: Presentation::DropZone,
                    ..Default::default()
                }
                .show(
                    ui,
                    UiTokens::resolve(&ctx),
                    &mut Vec::new(),
                    FilePickerLabels {
                        empty: "No selection",
                        browse: "Browse",
                        copy: "Copy",
                        reveal: "Reveal",
                        drop_prompt: "Drop here",
                        clear: "Clear",
                        remove: "Remove",
                    },
                    |_| None,
                    |_| None,
                    |_| (),
                )
                .rect;
            },
        );
        let fill = output
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Rect(rect)
                    if rect.rect.width() > bounds.width() * 0.9
                        && (rect.rect.height() - bounds.height()).abs() < 4.0 =>
                {
                    Some(rect.fill)
                }
                _ => None,
            })
            .expect("drop zone frame");
        output.drop_without_applying_deltas();
        (bounds, fill)
    };
    let (zone, idle) = draw(0.0, None);
    let (started, first) = draw(0.01, Some(zone.center()));
    let (moving, middle) = draw(0.07, Some(zone.center()));
    let (settled, hot) = draw(0.2, Some(zone.center()));
    assert_eq!(first, idle);
    assert_ne!(middle, idle);
    assert_ne!(middle, hot);
    assert_eq!((started, moving, settled), (zone, zone, zone));
    AnimationConfig::set_enabled(&ctx, false);
    assert_eq!(draw(0.21, None).1, idle);
    assert_eq!(draw(0.22, Some(zone.center())).1, hot);
}

#[cfg(test)]
#[test]
fn expanding_a_selected_folder_previews_children_and_removal_only_changes_selection() {
    use std::cell::Cell;

    let ctx = egui::Context::default();
    AnimationConfig::set_enabled(&ctx, false);
    let mut paths = vec![PathBuf::from("project"), PathBuf::from("loose.wav")];
    let requested = Cell::new(false);
    let mut draw = |events| {
        let mut right = 0.0;
        let mut changed = false;
        let output = ctx.run_ui(
            egui::RawInput {
                events,
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(480.0, 300.0),
                )),
                ..Default::default()
            },
            |ui| {
                right = ui.max_rect().right();
                changed = FilePicker {
                    selection_kind: SelectionKind::MixedFilesAndFolders,
                    ..Default::default()
                }
                .show_with_folder_preview(
                    ui,
                    UiTokens::resolve(&ctx),
                    &mut paths,
                    FilePickerLabels {
                        empty: "No selection",
                        browse: "Browse",
                        copy: "Copy",
                        reveal: "Reveal",
                        drop_prompt: "Drop",
                        clear: "Clear all",
                        remove: "Remove",
                    },
                    |_| None,
                    |path| Some(path == Path::new("project")),
                    |_| (),
                    Some(FolderPreview {
                        empty: "Empty",
                        loading: "Loading",
                        unavailable: "Unavailable",
                        truncated: "More entries",
                        children: &mut |_, path| {
                            assert_eq!(path, Path::new("project"));
                            requested.set(true);
                            FolderContents::Ready {
                                children: Arc::new([FolderChild {
                                    path: path.join("nested.wav"),
                                    folder: false,
                                }]),
                                truncated: false,
                            }
                        },
                    }),
                )
                .changed();
            },
        );
        (output, right, changed)
    };
    let text_center = |output: &egui::FullOutput, label: &str| {
        output.shapes.iter().find_map(|shape| match &shape.shape {
            egui::Shape::Text(text) if text.galley.job.text == label => {
                Some(text.pos + text.galley.size() / 2.0)
            }
            _ => None,
        })
    };
    let click = |pos| {
        let button = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        vec![egui::Event::PointerMoved(pos), button(true), button(false)]
    };
    let (closed, right, _) = draw(vec![]);
    assert!(!requested.get());
    let folder = text_center(&closed, "project").expect("folder row");
    closed.drop_without_applying_deltas();
    let (opened, _, changed) = draw(click(folder));
    assert!(!changed);
    assert!(requested.get());
    assert!(text_center(&opened, "nested.wav").is_some());
    opened.drop_without_applying_deltas();
    let (removed, _, changed) = draw(click(egui::pos2(right - 12.0, folder.y)));
    assert!(changed);
    removed.drop_without_applying_deltas();
    assert_eq!(paths, [PathBuf::from("loose.wav")]);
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
fn paint_selection_kind(ui: &Ui, rect: egui::Rect, kind: SelectionKind, ink: egui::Color32) {
    let center = rect.center();
    let scale = rect.width().min(rect.height()) / 16.0;
    if !kind.single() {
        let line = [(-3.0, -6.5), (6.0, -6.5), (7.0, -5.5), (7.0, 2.0)];
        ui.painter().add(egui::Shape::line(
            line.map(|(x, y)| center + scale * egui::vec2(x, y))
                .to_vec(),
            egui::Stroke::new(1.2 * scale, ink),
        ));
    }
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
    for (kind, dropped, expected) in [
        (SelectionKind::SingleFile, vec!["new.wav"], vec!["new.wav"]),
        (
            SelectionKind::SingleFolder,
            vec!["new-folder"],
            vec!["new-folder"],
        ),
        (
            SelectionKind::SingleFile,
            vec!["new-folder"],
            vec!["old.wav"],
        ),
        (
            SelectionKind::SingleFolder,
            vec!["new.wav"],
            vec!["old-folder"],
        ),
        (
            SelectionKind::MultiFile,
            vec!["new.wav", "new-folder", "next.wav", "new.wav"],
            vec!["old.wav", "new.wav", "next.wav"],
        ),
        (
            SelectionKind::MultiFolder,
            vec!["new-folder", "new.wav", "next-folder", "new-folder"],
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
        let dropped_files: Vec<_> = dropped
            .into_iter()
            .map(|path| {
                std::sync::Arc::new(TestFile(PathBuf::from(path))) as egui::DroppedFileHandle
            })
            .collect();
        let outside = draw(egui::RawInput {
            events: vec![egui::Event::PointerGone],
            dropped_files: dropped_files.clone(),
            ..Default::default()
        });
        assert!(!outside.changed());
        let response = draw(egui::RawInput {
            events: vec![egui::Event::PointerMoved(anchor)],
            dropped_files,
            ..Default::default()
        });
        assert_eq!(response.changed(), expected != [old]);
        assert_eq!(
            paths,
            expected.into_iter().map(PathBuf::from).collect::<Vec<_>>()
        );
    }
}
