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
pub fn switch(ui: &mut Ui, tokens: UiTokens, value: &mut bool, label: &str) -> Response {
    switch_with_thumb(ui, tokens, value, label, |_, _, _, _| {})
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

/// Draws an animated switch with a host-provided icon inside its thumb.
pub fn switch_with_thumb(
    ui: &mut Ui,
    tokens: UiTokens,
    value: &mut bool,
    label: &str,
    draw: impl FnOnce(&Ui, Rect, Color32, bool),
) -> Response {
    switch_styled(ui, tokens, value, label, SwitchLabel::After, draw)
}

/// An animated switch with an optional leading caption and custom thumb icon.
pub fn switch_styled(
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
    let track_height = if inside.is_some() {
        height * 0.82
    } else {
        height * 0.60
    };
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
    painter.rect(
        track,
        theme.radii().radius_pill,
        fill,
        border,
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
    theme.focus(ui, &response);
    truncated_tooltip(ui, response, label, track_width + s.sm)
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

#[derive(Clone, Copy, Debug)]
pub struct PasswordLabels<'a> {
    pub field: &'a str,
    pub reveal: &'a str,
    pub hide: &'a str,
}

/// Single framed field with an independently focusable reveal control.
pub fn password(
    ui: &mut Ui,
    tokens: UiTokens,
    value: &mut String,
    revealed: &mut bool,
    labels: PasswordLabels<'_>,
    error: Option<&str>,
) -> Response {
    password_with_reveal(ui, tokens, value, Some(revealed), labels, error)
}

/// Passing no reveal state keeps the field masked and omits the reveal button.
pub fn password_with_reveal(
    ui: &mut Ui,
    tokens: UiTokens,
    value: &mut String,
    revealed: Option<&mut bool>,
    labels: PasswordLabels<'_>,
    error: Option<&str>,
) -> Response {
    let theme = tokens.theme;
    let spacing = tokens.density.spacing();
    let row = tokens.density.row_height();
    let outline = ui.painter().add(egui::Shape::Noop);
    let content = ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        let width = ui.available_width();
        let eye = if revealed.is_some() {
            row.min(width)
        } else {
            0.0
        };
        let inset = (2.0 * spacing.sm).min((width - eye).max(0.0));
        ui.add_space(inset);
        let field = ui
            .add(
                egui::TextEdit::singleline(value)
                    .password(!revealed.as_deref().copied().unwrap_or(false))
                    .align(egui::Align2::LEFT_CENTER)
                    .frame(Frame::NONE)
                    .margin(Margin::ZERO)
                    .desired_width((width - eye - inset).max(0.0))
                    .min_size(vec2(0.0, row)),
            )
            .accessible_name(labels.field);
        let Some(revealed) = revealed else {
            return field;
        };
        let (rect, reveal) = ui.allocate_exact_size(vec2(eye, row), Sense::click());
        if reveal.clicked() {
            *revealed = !*revealed;
        }
        let label = if *revealed {
            labels.hide
        } else {
            labels.reveal
        };
        reveal.widget_info(|| {
            WidgetInfo::selected(Role::CheckBox, reveal.enabled(), *revealed, label)
        });
        let painter = ui.painter_at(rect);
        if reveal.hovered() {
            painter.rect_stroke(
                rect,
                theme.radii().radius_lg,
                theme.border_strong,
                StrokeKind::Inside,
            );
        }
        #[cfg(feature = "icons")]
        crate::icons::draw_centered_icon(
            ui,
            rect,
            crate::icons::UiIcon::Lucide(if *revealed {
                crate::icons::Lucide::Eye
            } else {
                crate::icons::Lucide::EyeOff
            }),
            theme.text_primary(),
        );
        #[cfg(not(feature = "icons"))]
        {
            let center = rect.center();
            let stroke = Stroke::new(1.5, theme.text);
            let left = center - vec2(7.0, 0.0);
            let right = center + vec2(7.0, 0.0);
            painter.add(egui::Shape::closed_line(
                vec![
                    left,
                    center - vec2(0.0, 4.0),
                    right,
                    center + vec2(0.0, 4.0),
                ],
                stroke,
            ));
            painter.circle_filled(center, 2.0, theme.text);
            if !*revealed {
                painter.line_segment([center - vec2(6.0, 6.0), center + vec2(6.0, 6.0)], stroke);
            }
        }
        theme.focus(ui, &reveal);
        reveal.on_hover_text(label);
        field
    });
    ui.painter().set(
        outline,
        egui::epaint::RectShape::new(
            content.response.rect,
            theme.radii().radius_lg,
            theme.bg_input(),
            if content.inner.has_focus() {
                theme.focus_ring
            } else if error.is_some() {
                Stroke::new(1.0, theme.danger)
            } else {
                theme.control_outline()
            },
            StrokeKind::Inside,
        ),
    );
    if let Some(error) = error {
        validation_error(ui, tokens, &content.inner, error);
    }
    content.inner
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
    let theme = crate::Theme::of(ui);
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

#[derive(Clone, Copy, Debug)]
pub struct MenuItem<'a, T> {
    pub id: T,
    pub label: &'a str,
    pub icon: Option<&'a str>,
    pub shortcut: Option<&'a str>,
    pub enabled: bool,
}

#[derive(Clone, Copy, Debug)]
pub enum MenuTrigger {
    Button,
    Context,
}

#[derive(Clone, Copy, Debug, Default)]
pub enum MenuLayout {
    #[default]
    List,
    Wrap,
}

/// The caller can edit the item list between frames. Returns the selected ID.
pub fn menu<T: Copy + std::hash::Hash + std::fmt::Debug>(
    ui: &Ui,
    tokens: UiTokens,
    trigger: &Response,
    kind: MenuTrigger,
    layout: MenuLayout,
    items: &[MenuItem<'_, T>],
) -> Option<T> {
    let has_icons = items.iter().any(|item| item.icon.is_some());
    menu_layout(
        ui,
        tokens,
        trigger,
        (kind, layout, has_icons),
        items,
        |ui, tokens, item| match layout {
            MenuLayout::List => menu_text_row(
                ui,
                tokens,
                item.label,
                item.icon,
                item.shortcut,
                false,
                has_icons,
            ),
            MenuLayout::Wrap => {
                let text = [item.icon, Some(item.label), item.shortcut]
                    .into_iter()
                    .flatten()
                    .collect::<Vec<_>>()
                    .join("  ");
                ui.add(Button::new(text).frame(false))
            }
        },
    )
}

/// Vertical menu using a host painter for the fixed icon column.
pub fn menu_with_icons<T: Copy + std::hash::Hash + std::fmt::Debug>(
    ui: &Ui,
    tokens: UiTokens,
    trigger: &Response,
    kind: MenuTrigger,
    items: &[MenuItem<'_, T>],
    draw: impl Fn(T, &Ui, Rect, Color32),
) -> Option<T> {
    menu_layout(
        ui,
        tokens,
        trigger,
        (kind, MenuLayout::List, true),
        items,
        |ui, tokens, item| {
            menu_row_with_icon(
                ui,
                tokens,
                item.label,
                item.shortcut,
                false,
                |ui, rect, ink| draw(item.id, ui, rect, ink),
            )
        },
    )
}

fn menu_layout<T: Copy + std::hash::Hash + std::fmt::Debug>(
    ui: &Ui,
    tokens: UiTokens,
    trigger: &Response,
    (kind, layout, has_icons): (MenuTrigger, MenuLayout, bool),
    items: &[MenuItem<'_, T>],
    render: impl Fn(&mut Ui, UiTokens, &MenuItem<'_, T>) -> Response,
) -> Option<T> {
    let keyboard_open = trigger.clicked() && !trigger.clicked_by(egui::PointerButton::Primary)
        || (trigger.has_focus()
            && ui.input(|input| {
                input.key_pressed(egui::Key::Menu)
                    || (input.modifiers.shift && input.key_pressed(egui::Key::F10))
            }));
    let popup_id = egui::Popup::default_response_id(trigger);
    let width = menu_width(ui, tokens, items, has_icons, layout);
    let open = menu_content_with_width(ui, trigger, kind, popup_id, Some(width), |ui| {
        let tokens = UiTokens::for_surface(ui, crate::Surface::Dialog);
        ui.set_width(width);
        let mut choices = Vec::with_capacity(items.len());
        let mut selected = None;
        let rows = |ui: &mut Ui| {
            for item in items {
                ui.push_id(item.id, |ui| {
                    ui.add_enabled_ui(item.enabled, |ui| {
                        let response = render(ui, tokens, item);
                        response.widget_info(|| {
                            WidgetInfo::labeled(Role::MenuItem, response.enabled(), item.label)
                        });
                        if let Some(shortcut) = item.shortcut {
                            ui.ctx().accesskit_node_builder(response.id, |node| {
                                node.set_keyboard_shortcut(shortcut)
                            });
                        }
                        if response.clicked() {
                            selected = Some(item.id);
                        }
                        if response.enabled() {
                            choices.push(response);
                        }
                    });
                });
            }
        };
        match layout {
            MenuLayout::List => {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.vertical(rows);
            }
            MenuLayout::Wrap => {
                ui.horizontal_wrapped(rows);
            }
        }
        let [up, down, left, right] = crate::consume_plain_keys(
            ui,
            [
                egui::Key::ArrowUp,
                egui::Key::ArrowDown,
                egui::Key::ArrowLeft,
                egui::Key::ArrowRight,
            ],
        );
        let (back, forward) = (up || left, down || right);
        if !choices.is_empty() && (back || forward) {
            let current = choices.iter().position(Response::has_focus);
            let next = match (current, back) {
                (Some(i), false) => (i + 1) % choices.len(),
                (Some(i), true) => (i + choices.len() - 1) % choices.len(),
                (None, true) => choices.len() - 1,
                (None, false) => 0,
            };
            choices[next].request_focus();
        } else if keyboard_open && let Some(first) = choices.first() {
            first.request_focus();
        }
        if selected.is_some() {
            crate::overlay::close(ui, crate::overlay::MenuCloseBehavior::CloseSelf);
            trigger.request_focus();
        }
        selected
    });
    let is_open = crate::overlay::is_open(ui.ctx(), popup_id);
    ui.ctx()
        .accesskit_node_builder(trigger.id, |node| node.set_expanded(is_open));
    open.and_then(|response| response.inner)
}

fn menu_width<T>(
    ui: &Ui,
    tokens: UiTokens,
    items: &[MenuItem<'_, T>],
    has_icons: bool,
    layout: MenuLayout,
) -> f32 {
    let font = egui::TextStyle::Body.resolve(ui.style());
    let measure = |label: &str| {
        ui.painter()
            .layout_no_wrap(label.to_owned(), font.clone(), tokens.theme.text_primary())
            .size()
            .x
    };
    let labels = items
        .iter()
        .map(|item| measure(item.label))
        .fold(0.0, f32::max);
    let shortcuts = items
        .iter()
        .filter_map(|item| item.shortcut)
        .map(measure)
        .fold(0.0, f32::max);
    let padding = 2.0 * tokens.density.spacing().sm;
    let icon = if has_icons { 22.0 } else { 0.0 };
    let shortcut_gap = if shortcuts > 0.0 { padding } else { 0.0 };
    let preferred = match layout {
        MenuLayout::List => (labels + shortcuts + shortcut_gap + icon + padding).clamp(92.0, 280.0),
        MenuLayout::Wrap => 216.0,
    };
    preferred.min((ui.ctx().content_rect().width() - 24.0).max(1.0))
}

#[cfg(test)]
#[test]
fn narrow_context_menus_grow_only_for_content() {
    egui::Context::default()
        .run_ui(egui::RawInput::default(), |ui| {
            let tokens = UiTokens::resolve(ui.ctx());
            let short = MenuItem {
                id: 0,
                label: "Copy",
                icon: None,
                shortcut: None,
                enabled: true,
            };
            let wide = MenuItem {
                label: "Copy project name",
                shortcut: Some("Ctrl+Shift+C"),
                ..short
            };
            let compact = menu_width(ui, tokens, &[short], false, MenuLayout::List);
            assert!(compact < 140.0);
            assert!(menu_width(ui, tokens, &[wide], true, MenuLayout::List) > compact);
        })
        .drop_without_applying_deltas();
}

/// Opens an owned menu with caller-provided widgets and explicit action semantics.
pub fn menu_content<R>(
    ui: &Ui,
    trigger: &Response,
    kind: MenuTrigger,
    id: egui::Id,
    contents: impl FnOnce(&mut Ui) -> R,
) -> Option<egui::InnerResponse<R>> {
    menu_content_with_width(ui, trigger, kind, id, None, contents)
}

/// Opens an owned menu with a caller-selected preferred width.
pub fn menu_content_with_width<R>(
    ui: &Ui,
    trigger: &Response,
    kind: MenuTrigger,
    id: egui::Id,
    width: Option<f32>,
    contents: impl FnOnce(&mut Ui) -> R,
) -> Option<egui::InnerResponse<R>> {
    match kind {
        MenuTrigger::Button => crate::overlay::show(ui, trigger, id, width, contents),
        MenuTrigger::Context => {
            crate::overlay::context_menu_with_width(ui, trigger, id, width, contents)
        }
    }
}

/// A borderless row for floating menus. The caller owns submenu and command state.
pub fn menu_row(
    ui: &mut Ui,
    tokens: UiTokens,
    label: &str,
    icon: Option<&str>,
    shortcut: Option<&str>,
    submenu: bool,
) -> Response {
    menu_text_row(ui, tokens, label, icon, shortcut, submenu, icon.is_some())
}

fn menu_text_row(
    ui: &mut Ui,
    tokens: UiTokens,
    label: &str,
    icon: Option<&str>,
    shortcut: Option<&str>,
    submenu: bool,
    has_icons: bool,
) -> Response {
    menu_row_inner(
        ui,
        tokens,
        label,
        shortcut,
        (submenu, has_icons),
        |ui, rect, ink| {
            if let Some(icon) = icon {
                ui.painter_at(rect).text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    icon,
                    egui::TextStyle::Body.resolve(ui.style()),
                    ink,
                );
            }
        },
    )
}

/// Borderless menu row with a fixed icon slot for a centered vector or glyph.
pub fn menu_row_with_icon(
    ui: &mut Ui,
    tokens: UiTokens,
    label: &str,
    shortcut: Option<&str>,
    submenu: bool,
    draw: impl FnOnce(&Ui, Rect, Color32),
) -> Response {
    menu_row_inner(ui, tokens, label, shortcut, (submenu, true), draw)
}

fn menu_row_inner(
    ui: &mut Ui,
    tokens: UiTokens,
    label: &str,
    shortcut: Option<&str>,
    (submenu, has_icons): (bool, bool),
    draw: impl FnOnce(&Ui, Rect, Color32),
) -> Response {
    use egui::pos2;
    let theme = tokens.theme;
    let (rect, response) = ui.allocate_exact_size(
        vec2(ui.available_width().max(1.0), tokens.density.row_height()),
        Sense::click(),
    );
    let painter = ui.painter_at(rect);
    if response.hovered() || response.has_focus() {
        painter.rect_filled(
            rect.shrink(1.0),
            theme.radii().radius_sm,
            theme
                .bg_elevated()
                .lerp_to_gamma(theme.accent_primary(), 0.15),
        );
    }
    theme.focus(ui, &response);
    let pad = tokens.density.spacing().sm;
    let font = egui::TextStyle::Body.resolve(ui.style());
    let mut right = rect.right() - pad;
    if submenu {
        let y = rect.center().y;
        painter.add(egui::Shape::line(
            vec![
                pos2(right - 5.0, y - 4.0),
                pos2(right - 1.0, y),
                pos2(right - 5.0, y + 4.0),
            ],
            Stroke::new(1.25, theme.text_muted),
        ));
        right -= 12.0;
    }
    if let Some(shortcut) = shortcut {
        let galley = painter.layout_no_wrap(shortcut.to_owned(), font.clone(), theme.text_muted);
        let label_room = right - rect.left() - pad * 2.0 - if has_icons { 22.0 } else { 0.0 };
        if galley.size().x + 20.0 <= label_room {
            let size = galley.size();
            painter.galley(
                pos2(right - size.x, rect.center().y - size.y * 0.5),
                galley,
                theme.text_muted,
            );
            right -= size.x + pad;
        }
    }
    let left = rect.left() + pad + if has_icons { 22.0 } else { 0.0 };
    if has_icons {
        let icon_rect = Rect::from_center_size(
            pos2(rect.left() + pad + 9.0, rect.center().y),
            vec2(18.0, rect.height()),
        );
        draw(ui, icon_rect.intersect(rect), theme.text_muted);
    }
    let mut job =
        egui::text::LayoutJob::simple_singleline(label.to_owned(), font, theme.text_primary());
    job.wrap.max_width = (right - left).max(1.0);
    job.wrap.max_rows = 1;
    let galley = painter.layout_job(job);
    painter.galley(
        pos2(left, rect.center().y - galley.size().y * 0.5),
        galley,
        theme.text_primary(),
    );
    response.widget_info(|| WidgetInfo::labeled(Role::MenuItem, response.enabled(), label));
    if let Some(shortcut) = shortcut {
        ui.ctx()
            .accesskit_node_builder(response.id, |node| node.set_keyboard_shortcut(shortcut));
    }
    response
}

/// Inserts a single physical pixel separator between menu groups.
pub fn menu_separator(ui: &mut Ui, tokens: UiTokens) {
    let pixel = ui.ctx().pixels_per_point().recip();
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), pixel), Sense::hover());
    ui.painter().hline(
        rect.x_range(),
        rect.center().y,
        Stroke::new(pixel, tokens.theme.divider),
    );
}
/// A themed modal whose contents inherit the Comfy metrics.
pub fn modal<R>(
    ctx: &egui::Context,
    id: egui::Id,
    tokens: UiTokens,
    show: impl FnOnce(&mut Ui, UiTokens) -> R,
) -> egui::ModalResponse<R> {
    let effective = UiTokens {
        density: crate::Density::Comfy,
        ..tokens
    };
    egui::Modal::new(id)
        .backdrop_color(Color32::from_black_alpha(160))
        .frame(
            surface_frame(effective)
                .fill(tokens.theme.layer(crate::SurfaceLayer::Overlay))
                .shadow(tokens.theme.elevation),
        )
        .show(ctx, |ui| effective.scope(ui, None, show))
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
