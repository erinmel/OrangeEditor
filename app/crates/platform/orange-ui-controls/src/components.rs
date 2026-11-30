//! Intrinsic desktop controls. Hosts supply localized labels and own application state.
use crate::UiTokens;
use egui::{
    Button, Color32, Frame, Label, Margin, Rect, Response, RichText, Role, Sense, Stroke,
    StrokeKind, Ui, WidgetInfo, vec2,
};

pub(crate) fn truncated_tooltip(
    ui: &Ui,
    response: Response,
    text: &str,
    reserved: f32,
) -> Response {
    let font = egui::TextStyle::Button.resolve(ui.style());
    let width = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font, Color32::WHITE)
        .size()
        .x;
    if width + reserved > response.rect.width() {
        response.on_hover_text(text).on_disabled_hover_text(text)
    } else {
        response
    }
}

/// An animated checked control with an intrinsic, single-row hit target.
/// A shorthand for [`switch_with`] with the label after the track.
pub fn switch(ui: &mut Ui, tokens: UiTokens, value: &mut bool, label: &str) -> Response {
    switch_with(
        ui,
        tokens,
        value,
        label,
        SwitchLabel::After,
        |_, _, _, _| {},
    )
}

/// Placement of the caption relative to a switch.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SwitchLabel<'a> {
    Before,
    #[default]
    After,
    /// Shows the state inside the track, on the side opposite the thumb.
    Inside {
        off: &'a str,
        on: &'a str,
    },
}

/// An animated switch with an optional leading caption and custom thumb icon.
/// `draw` paints inside the thumb, for example an icon; pass `|_, _, _, _| {}` for none.
pub fn switch_with(
    ui: &mut Ui,
    tokens: UiTokens,
    value: &mut bool,
    label: &str,
    placement: SwitchLabel<'_>,
    draw: impl FnOnce(&Ui, Rect, Color32, bool),
) -> Response {
    let theme = tokens.theme;
    let s = tokens.density.spacing();
    let height = tokens.density.row_height();
    let font = egui::TextStyle::Button.resolve(ui.style());
    let inside = match placement {
        SwitchLabel::Inside { off, on } => Some((off, on)),
        _ => None,
    };
    let mut track_width = height * 1.55;
    if let Some((off, on)) = inside {
        let measure = |text: &str| {
            ui.painter()
                .layout_no_wrap(text.to_owned(), font.clone(), theme.text)
                .size()
                .x
        };
        track_width += measure(off).max(measure(on));
    }
    let text = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font.clone(), theme.text);
    let label_width = if label.is_empty() || inside.is_some() {
        0.0
    } else {
        s.sm + text.size().x
    };
    let width = (track_width + label_width)
        .min(ui.available_width())
        .max(0.0);
    let (rect, mut response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    if response.clicked() {
        *value = !*value;
        response.mark_changed();
    }
    response
        .widget_info(|| WidgetInfo::selected(Role::CheckBox, response.enabled(), *value, label));
    let painter = ui.painter_at(rect);
    let track_width = track_width.min(width);
    let track_left = if placement == SwitchLabel::Before {
        width - track_width
    } else {
        0.0
    };
    let track_height = (if inside.is_some() {
        height * 0.82
    } else {
        height * 0.60
    })
    .min(track_width);
    let track = Rect::from_min_size(
        rect.left_center() + vec2(track_left, -track_height * 0.5),
        vec2(track_width, track_height),
    );
    let radius = track.height().min(track.width()) * 0.5;
    let progress = crate::AnimationConfig::from_ui(ui).animate(
        ui,
        response.id,
        f32::from(*value),
        crate::Motion::Selection,
    );
    let rail = theme.nested_surface(1);
    let fill = rail.lerp_to_gamma(theme.primary, progress);
    let thumb = crate::theme::ensure_contrast(
        theme.text.lerp_to_gamma(theme.on_primary, progress),
        fill,
        3.0,
    );
    let border = if theme.control_outline().is_empty() {
        Stroke::new(
            1.0,
            theme.border_subtle().color.lerp_to_gamma(fill, progress),
        )
    } else {
        theme.control_outline()
    };
    let (fill, feedback) = crate::interaction_face(ui, &response, fill, thumb);
    painter.rect(
        track,
        theme.radii().radius_pill,
        fill,
        if feedback.is_empty() {
            border
        } else {
            feedback
        },
        StrokeKind::Inside,
    );
    let travel = (track.width() - 2.0 * radius).max(0.0);
    let center = track.left_center() + vec2(radius + travel * progress, 0.0);
    let thumb_radius = (radius - 2.0).max(0.0);
    painter.circle_filled(center, thumb_radius, thumb);
    let thumb_rect = Rect::from_center_size(center, vec2(thumb_radius, thumb_radius) * 1.5);
    draw(ui, thumb_rect, fill, *value);
    let label_width = (width - track_width - s.sm).max(0.0);
    if let Some((off, on)) = inside {
        let on_side = progress >= 0.5;
        let bounds = if on_side {
            Rect::from_min_max(track.min, egui::pos2(center.x - radius, track.bottom()))
        } else {
            Rect::from_min_max(egui::pos2(center.x + radius, track.top()), track.max)
        };
        if bounds.is_positive() {
            let ink = crate::theme::ensure_contrast(theme.text, fill, 4.5);
            painter.with_clip_rect(bounds).text(
                bounds.center(),
                egui::Align2::CENTER_CENTER,
                if on_side { on } else { off },
                font,
                ink,
            );
        }
    } else if label_width > 0.0 {
        let mut job =
            egui::text::LayoutJob::simple(label.to_owned(), font, theme.text, label_width);
        job.wrap.max_rows = 1;
        job.wrap.break_anywhere = true;
        let galley = ui.fonts_mut(|fonts| fonts.layout_job(job));
        let left = if placement == SwitchLabel::Before {
            0.0
        } else {
            track_width + s.sm
        };
        painter.galley(
            rect.left_center() + vec2(left, -galley.size().y * 0.5),
            galley,
            theme.text,
        );
    }
    if crate::visible_focus(ui, &response) {
        theme.focus(ui, &response);
    }
    truncated_tooltip(
        ui,
        response.on_hover_cursor(egui::CursorIcon::PointingHand),
        label,
        track_width + s.sm,
    )
}

pub(crate) fn surface_frame(tokens: UiTokens) -> Frame {
    let theme = tokens.theme;
    Frame::new()
        .fill(theme.layer(crate::SurfaceLayer::Panel))
        .stroke(theme.container_border())
        .corner_radius(theme.radii().radius_lg)
        .inner_margin(Margin::same(tokens.density.spacing().md as i8))
}

pub fn card<R>(
    ui: &mut Ui,
    tokens: UiTokens,
    show: impl FnOnce(&mut Ui) -> R,
) -> egui::InnerResponse<R> {
    surface_frame(tokens).show(ui, show)
}

fn validation_error(ui: &mut Ui, tokens: UiTokens, response: &Response, error: &str) {
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_invalid(egui::accesskit::Invalid::True);
        node.set_description(error);
    });
    ui.add(Label::new(RichText::new(format!("! {error}")).color(tokens.theme.danger)).wrap());
}

/// A framed trigger for single-file, multi-file or folder requests. The host
/// supplies the display string and the unabbreviated path or list.
#[derive(Debug)]
pub struct PathPicker<'a> {
    pub name: &'a str,
    pub display: &'a str,
    pub full_selection: &'a str,
    pub error: Option<&'a str>,
}

impl PathPicker<'_> {
    pub fn show(&self, ui: &mut Ui, tokens: UiTokens) -> Response {
        use crate::{ButtonSpec, ButtonStyle, ButtonTone};
        let tone = if self.error.is_some() {
            ButtonTone::Danger
        } else {
            ButtonTone::Neutral
        };
        self.show_with(ui, tokens, ButtonSpec::new(ButtonStyle::Outline, tone))
    }

    /// Draws the picker trigger using the same button configuration as other actions.
    pub fn show_with(&self, ui: &mut Ui, tokens: UiTokens, spec: crate::ButtonSpec) -> Response {
        let theme = tokens.theme;
        #[cfg(feature = "icons")]
        let trigger = Button::new((
            crate::icons::UiIcon::Lucide(crate::icons::Lucide::FolderOpen).atom(),
            self.name,
        ));
        #[cfg(not(feature = "icons"))]
        let trigger = Button::new(self.name);
        let response = crate::button_with(
            ui,
            crate::Surface::Panel,
            spec,
            trigger
                .truncate()
                .min_size(vec2(0.0, tokens.density.row_height())),
        );
        if !self.display.is_empty() {
            ui.add(Label::new(RichText::new(self.display).color(theme.text_muted)).wrap());
        }
        theme.focus(ui, &response);
        let name = if self.display.is_empty() {
            self.name.to_owned()
        } else {
            format!("{}: {}", self.name, self.display)
        };
        let response = response.accessible_name(name);
        if let Some(error) = self.error {
            validation_error(ui, tokens, &response, error);
        }
        if self.full_selection.is_empty() {
            response
        } else {
            response
                .on_hover_text(self.full_selection)
                .on_disabled_hover_text(self.full_selection)
        }
    }
}

/// Labels for a file drop target and its individual remove actions.
#[derive(Clone, Copy, Debug)]
pub struct FileDropLabels<'a> {
    pub prompt: &'a str,
    pub browse: &'a str,
    pub remove: &'a str,
}

/// Displays a multi-file selection without reading the files. The caller supplies
/// browsing, validation, and an optional preview renderer for each item.
pub fn file_drop_list(
    ui: &mut Ui,
    paths: &mut Vec<std::path::PathBuf>,
    labels: FileDropLabels<'_>,
    browse: impl FnOnce() -> Option<Vec<std::path::PathBuf>>,
    mut preview: impl FnMut(&mut Ui, &std::path::Path),
) -> Response {
    let theme = crate::ControlColors::of(ui);
    let highlight = ui.painter().add(egui::Shape::Noop);
    let content = Frame::new()
        .fill(theme.inset)
        .corner_radius(crate::control_radius(ui.ctx()))
        .inner_margin(crate::SPACE_MEDIUM)
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.weak(labels.prompt);
                crate::button(
                    ui,
                    crate::Surface::Panel,
                    crate::Action::Secondary,
                    true,
                    Button::new(labels.browse),
                )
                .clicked()
            })
            .inner
        });
    let mut response = content.response;
    let over = ui.rect_contains_pointer(response.rect);
    let hovering_file = over && ui.input(|input| !input.raw.hovered_files.is_empty());
    ui.painter().set(
        highlight,
        egui::epaint::RectShape::stroke(
            response.rect.expand(1.0),
            crate::control_radius(ui.ctx()),
            Stroke::new(
                if hovering_file { 2.0 } else { 1.0 },
                if hovering_file {
                    theme.focus
                } else {
                    theme.border
                },
            ),
            StrokeKind::Outside,
        ),
    );
    if content.inner
        && let Some(chosen) = browse()
    {
        for path in chosen {
            if !paths.contains(&path) {
                paths.push(path);
                response.mark_changed();
            }
        }
    }
    if over {
        ui.input(|input| {
            for dropped in &input.raw.dropped_files {
                let path = dropped.path();
                if !path.as_os_str().is_empty() && !paths.iter().any(|entry| entry == path) {
                    paths.push(path.to_path_buf());
                    response.mark_changed();
                }
            }
        });
    }
    if !paths.is_empty() {
        egui::CollapsingHeader::new(format!("{} ({})", labels.browse, paths.len()))
            .id_salt("file-drop-selection")
            .default_open(true)
            .show(ui, |ui| {
                paths.retain(|path| {
                    let keep = ui
                        .horizontal_wrapped(|ui| {
                            let name = path
                                .file_name()
                                .unwrap_or(path.as_os_str())
                                .to_string_lossy();
                            ui.label(name.as_ref())
                                .on_hover_text(path.to_string_lossy());
                            #[cfg(feature = "icons")]
                            let remove = Button::new(
                                crate::icons::UiIcon::Lucide(crate::icons::Lucide::Trash).atom(),
                            );
                            #[cfg(not(feature = "icons"))]
                            let remove = Button::new("×");
                            !crate::button(
                                ui,
                                crate::Surface::Panel,
                                crate::Action::Tertiary,
                                true,
                                remove,
                            )
                            .accessible_name(format!("{} {name}", labels.remove))
                            .on_hover_text(labels.remove)
                            .clicked()
                        })
                        .inner;
                    if keep {
                        preview(ui, path);
                    } else {
                        response.mark_changed();
                    }
                    keep
                })
            });
    }
    response
}

/// Run the native adapter only after the picker response activates.
#[cfg(all(
    feature = "native-dialogs",
    any(target_os = "windows", target_os = "linux", target_os = "macos")
))]
#[derive(Clone, Copy, Debug)]
pub enum NativeSelection {
    File,
    Files,
    Folder,
}

#[cfg(all(
    feature = "native-dialogs",
    any(target_os = "windows", target_os = "linux", target_os = "macos")
))]
impl NativeSelection {
    pub fn pick(self, dialog: rfd::FileDialog) -> Option<Vec<std::path::PathBuf>> {
        match self {
            Self::File => dialog.pick_file().map(|path| vec![path]),
            Self::Files => dialog.pick_files(),
            Self::Folder => dialog.pick_folder().map(|path| vec![path]),
        }
    }
}

/// Shows a host-decoded video frame at its original aspect ratio, scaled to fit.
/// The host owns decoding, texture updates and repaint scheduling. Use a stable
/// texture ID across frames so pause and incidental UI paints reuse the image.
pub fn video_frame(
    ui: &mut Ui,
    texture: egui::load::SizedTexture,
    max_size: egui::Vec2,
    label: &str,
) -> Response {
    let bounds = max_size.min(ui.available_size()).max(egui::Vec2::ZERO);
    let scale = if texture.size.x > 0.0 && texture.size.y > 0.0 {
        (bounds.x / texture.size.x).min(bounds.y / texture.size.y)
    } else {
        0.0
    };
    ui.add(
        egui::Image::from_texture(texture)
            .fit_to_exact_size(texture.size * scale)
            .alt_text(label),
    )
}

#[cfg(test)]
#[test]
fn video_frame_fits_wide_and_portrait_sources_without_stretching() {
    let ctx = egui::Context::default();
    ctx.run_ui(Default::default(), |ui| {
        for (source, expected) in [
            (vec2(1920.0, 1080.0), vec2(160.0, 90.0)),
            (vec2(1080.0, 1920.0), vec2(90.0, 160.0)),
        ] {
            let texture = egui::load::SizedTexture::new(egui::TextureId::User(1), source);
            let response = video_frame(ui, texture, egui::Vec2::splat(160.0), "Video");
            assert_eq!(response.rect.size(), expected);
        }
    })
    .drop_without_applying_deltas();
}
