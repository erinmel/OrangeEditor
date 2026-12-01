//! Portless, editor-only canvas comments.
use super::*;
use orange_host::CanvasComment;
use orange_ui_controls::overlay;

pub(super) const DEFINITION: &str = "editor/comment";

pub(super) fn matches(search: &str) -> bool {
    i18n::message_relevance(
        &orange_host::SearchQuery::new(search),
        &[
            "canvas-comment",
            "canvas-comment-aliases",
            "canvas-comment-help",
        ],
        &[DEFINITION],
    )
    .is_some()
}

#[derive(Debug, Clone, PartialEq)]
pub(super) enum Action {
    Select(String),
    Edit(CanvasComment),
    Move(CanvasComment),
    Save(CanvasComment),
    Rename(String, Option<String>),
    SetIcon(String, String),
    SetColor(String, String),
    AssignGroup(String, Option<String>),
    Duplicate(CanvasComment),
    Cancel(String),
    Delete(String),
}

const ICONS: [(&str, char, &str); 30] = [
    ("note", '\u{f040}', "canvas-comment-icon-note"),
    ("info", '\u{e88e}', "canvas-comment-icon-info"),
    ("warning", '\u{f083}', "canvas-comment-icon-warning"),
    ("error", '\u{f8b6}', "canvas-comment-icon-error"),
    ("globe", '\u{e80b}', "canvas-comment-icon-globe"),
    ("code", '\u{e86f}', "canvas-comment-icon-code"),
    ("pen", '\u{f097}', "canvas-comment-icon-pen"),
    ("idea", '\u{e90f}', "canvas-comment-icon-idea"),
    ("help", '\u{e8fd}', "canvas-comment-icon-help"),
    ("task", '\u{e2e6}', "canvas-comment-icon-task"),
    ("check", '\u{f0be}', "canvas-comment-icon-check"),
    ("bug", '\u{e868}', "canvas-comment-icon-bug"),
    ("link", '\u{e250}', "canvas-comment-icon-link"),
    ("web", '\u{e66a}', "canvas-comment-icon-web"),
    ("language", '\u{ea07}', "canvas-comment-icon-language"),
    ("security", '\u{e32a}', "canvas-comment-icon-security"),
    ("star", '\u{f09a}', "canvas-comment-icon-star"),
    ("bookmark", '\u{e8e7}', "canvas-comment-icon-bookmark"),
    ("flag", '\u{f0c6}', "canvas-comment-icon-flag"),
    ("pin", '\u{f10d}', "canvas-comment-icon-pin"),
    ("build", '\u{f8cd}', "canvas-comment-icon-build"),
    ("document", '\u{e873}', "canvas-comment-icon-document"),
    ("terminal", '\u{eb8e}', "canvas-comment-icon-terminal"),
    ("image", '\u{e3f4}', "canvas-comment-icon-image"),
    ("audio", '\u{eb82}', "canvas-comment-icon-audio"),
    ("clock", '\u{efd6}', "canvas-comment-icon-clock"),
    ("tips", '\u{e79a}', "canvas-comment-icon-tips"),
    ("science", '\u{ea4b}', "canvas-comment-icon-science"),
    ("rocket", '\u{eb9b}', "canvas-comment-icon-rocket"),
    ("announce", '\u{ef49}', "canvas-comment-icon-announce"),
];

fn icon(key: &str) -> char {
    ICONS
        .iter()
        .find_map(|(name, glyph, _)| (*name == key).then_some(*glyph))
        .unwrap_or(ICONS[0].1)
}

const NOTE_TONES: [(&str, &str, orange_ui_controls::Tone); 5] = [
    (
        "note-info",
        "canvas-comment-color-info",
        orange_ui_controls::Tone::Info,
    ),
    (
        "note-success",
        "canvas-comment-color-success",
        orange_ui_controls::Tone::Success,
    ),
    (
        "note-warning",
        "canvas-comment-color-warning",
        orange_ui_controls::Tone::Warning,
    ),
    (
        "note-important",
        "canvas-comment-color-important",
        orange_ui_controls::Tone::Danger,
    ),
    (
        "note-neutral",
        "canvas-comment-color-neutral",
        orange_ui_controls::Tone::Neutral,
    ),
];

fn note_accent(ui: &egui::Ui, value: &str) -> egui::Color32 {
    if let Some(color) = orange_host::parse_rgba_hex(value) {
        return egui::Color32::from_rgba_unmultiplied(color[0], color[1], color[2], color[3]);
    }
    if let Some((_, _, tone)) = NOTE_TONES.iter().find(|(key, _, _)| *key == value) {
        return tone.ink(orange_ui_controls::UiTokens::resolve(ui.ctx()));
    }
    let index = value
        .strip_prefix("theme-")
        .and_then(|index| index.parse::<usize>().ok())
        .filter(|index| *index < 10)
        .unwrap_or(0);
    theme_palette(ui)[index]
}

fn parse_color(value: &str) -> Option<[u8; 4]> {
    orange_host::parse_rgba_hex(value)
}

fn color_token(color: [u8; 4]) -> String {
    format!("#{0:02x}{1:02x}{2:02x}", color[0], color[1], color[2])
}

fn theme_palette(ui: &egui::Ui) -> [egui::Color32; 10] {
    let visuals = ui.visuals();
    [
        visuals.selection.stroke.color,
        visuals.warn_fg_color,
        visuals.error_fg_color,
        visuals.hyperlink_color,
        visuals.widgets.active.fg_stroke.color,
        visuals.widgets.hovered.fg_stroke.color,
        visuals.widgets.inactive.fg_stroke.color,
        visuals.strong_text_color(),
        visuals.weak_text_color(),
        visuals.faint_bg_color,
    ]
}

#[derive(Default)]
pub(super) struct CardContext<'a> {
    pub editing: Option<&'a mut CanvasComment>,
    pub focus: bool,
    pub selected: bool,
    pub groups: &'a [orange_host::Group],
    pub recent_colors: &'a [String],
}

pub(super) fn card(
    ui: &mut egui::Ui,
    painter: &egui::Painter,
    comment: &CanvasComment,
    rect: egui::Rect,
    zoom: f32,
    context: CardContext<'_>,
) -> Option<Action> {
    let CardContext {
        editing: editing_comment,
        focus,
        groups,
        recent_colors,
        selected,
    } = context;
    let id = ui.scope_id().with(("canvas-comment", &comment.id));
    let editing_comment = editing_comment.filter(|editing| editing.id == comment.id);
    let current = editing_comment.as_deref().cloned();
    let current = current.as_ref().unwrap_or(comment);
    let response = ui.interact(
        rect.intersect(painter.clip_rect()),
        id,
        egui::Sense::click_and_drag(),
    );
    let response = response.accessible_name(t("canvas-comment"));
    let drag_id = id.with("drag");
    let move_delta = if let Some(delta) = response.total_drag_delta() {
        ui.ctx().data_mut(|data| data.insert_temp(drag_id, delta));
        delta
    } else if response.drag_stopped() {
        ui.ctx()
            .data_mut(|data| data.remove_temp::<egui::Vec2>(drag_id))
            .unwrap_or_default()
    } else {
        egui::Vec2::ZERO
    };
    let resize_id = id.with("resize");
    let handle_size = 21.0;
    let resize_rect = egui::Rect::from_min_size(
        rect.right_bottom() - egui::vec2(handle_size, handle_size),
        egui::vec2(handle_size, handle_size),
    );
    let resize = ui
        .interact(resize_rect, resize_id, egui::Sense::drag())
        .on_hover_and_drag_cursor(egui::CursorIcon::ResizeNwSe)
        .on_hover_text(t("canvas-comment-resize"));
    let resize_delta = if let Some(delta) = resize.total_drag_delta() {
        ui.ctx()
            .data_mut(|data| data.insert_temp(resize_id.with("delta"), delta));
        delta
    } else if resize.drag_stopped() {
        ui.ctx()
            .data_mut(|data| data.remove_temp::<egui::Vec2>(resize_id.with("delta")))
            .unwrap_or_default()
    } else {
        egui::Vec2::ZERO
    };
    let resizing = resize.dragged() || resize.drag_stopped();
    let rect = egui::Rect::from_min_size(
        rect.min
            + if resizing {
                egui::Vec2::ZERO
            } else {
                move_delta
            },
        egui::vec2(
            (current.size[0] + resize_delta.x / zoom)
                .clamp(CanvasComment::MIN_SIZE[0], CanvasComment::MAX_SIZE[0]),
            (current.size[1] + resize_delta.y / zoom)
                .clamp(CanvasComment::MIN_SIZE[1], CanvasComment::MAX_SIZE[1]),
        ) * zoom,
    );
    let accent = note_accent(ui, &current.color);
    // Keep the note surface close to the editor panel. The accent remains a
    // clear identifier without washing the entire card in a bright color.
    let fill = ui.visuals().panel_fill.lerp_to_gamma(accent, 0.11);
    let ink = orange_ui_controls::theme::ensure_contrast(ui.visuals().text_color(), fill, 4.5);
    let accent_ink = orange_ui_controls::theme::ensure_contrast(accent, fill, 4.5);
    let rounding = crate::canvas::card_rounding(zoom);
    painter.rect_filled(rect, rounding, fill);
    painter.rect_stroke(
        rect,
        rounding,
        if selected {
            egui::Stroke::new(
                2.0,
                orange_ui_controls::theme::ensure_contrast(
                    orange_ui_controls::UiTokens::resolve(ui.ctx())
                        .theme
                        .primary,
                    fill,
                    orange_ui_controls::theme::UI_CONTRAST,
                ),
            )
        } else {
            egui::Stroke::new(
                1.0,
                orange_ui_controls::theme::ensure_contrast(accent, fill, 3.0),
            )
        },
        egui::StrokeKind::Inside,
    );
    let inset = rect.shrink(9.0 * zoom);
    let grip_painter = painter;
    let painter = painter.with_clip_rect(inset);
    icons::paint_centered(
        &painter,
        inset.min + egui::vec2(7.0, 9.0) * zoom,
        icon(&current.icon),
        15.0 * zoom,
        accent_ink,
    );
    let title = current
        .title
        .as_deref()
        .filter(|title| !title.trim().is_empty())
        .unwrap_or(t("canvas-comment"));
    painter.text(
        inset.min + egui::vec2(20.0, 0.0) * zoom,
        egui::Align2::LEFT_TOP,
        title,
        egui::FontId::proportional(14.0 * zoom),
        ink,
    );
    let body_rect = egui::Rect::from_min_max(
        inset.min + egui::vec2(0.0, 23.0 * zoom),
        inset.max - egui::vec2(0.0, 13.0 * zoom),
    );
    let mut result = response.clicked().then(|| {
        response.surrender_focus();
        Action::Select(current.id.clone())
    });
    let mut menu_anchor = response.clone();
    if let Some(editing) = editing_comment {
        let field_id = id.with("text");
        let (save, cancel) = ui.input_mut(|input| {
            (
                input.consume_key(egui::Modifiers::COMMAND, egui::Key::Enter),
                input.consume_key(egui::Modifiers::NONE, egui::Key::Escape),
            )
        });
        let mut body = ui.new_child(
            egui::UiBuilder::new()
                .id_salt(id.with("edit-body"))
                .max_rect(body_rect)
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        body.set_clip_rect(painter.clip_rect().intersect(body_rect));
        let field = egui::ScrollArea::vertical()
            .max_height(body_rect.height())
            .auto_shrink([false, false])
            .show(&mut body, |ui| {
                ui.add(
                    egui::TextEdit::multiline(&mut editing.text)
                        .id(field_id)
                        .font(egui::FontId::proportional(13.0 * zoom))
                        .text_color(ink)
                        .desired_width(f32::INFINITY)
                        .desired_rows(1)
                        .min_size(egui::vec2(0.0, body_rect.height()))
                        .char_limit(4096)
                        .frame(egui::Frame::NONE)
                        .margin(egui::Margin::ZERO)
                        .hint_text(t("canvas-comment-help")),
                )
            })
            .inner;
        if focus {
            field.request_focus();
        }
        if cancel {
            field.surrender_focus();
            result = Some(Action::Cancel(editing.id.clone()));
        } else if save || field.lost_focus() {
            field.surrender_focus();
            result = Some(Action::Save(editing.clone()));
        }
    } else {
        let text = if current.text.is_empty() {
            t("canvas-comment-edit-hint")
        } else {
            &current.text
        };
        let color = if current.text.is_empty() {
            ui.visuals().weak_text_color()
        } else {
            ink
        };
        let body = painter.layout(
            text.to_owned(),
            egui::FontId::proportional(13.0 * zoom),
            color,
            body_rect.width(),
        );
        painter
            .with_clip_rect(body_rect)
            .galley(body_rect.min, body, color);
        let body = ui.interact(body_rect, id.with("edit"), egui::Sense::click());
        if body.double_clicked() {
            result = Some(Action::Edit(current.clone()));
        } else if body.clicked() {
            body.surrender_focus();
            result = Some(Action::Select(current.id.clone()));
        }
        menu_anchor |= body;
    }

    let grip_ink = if resize.hovered() || resize.dragged() {
        ui.visuals().selection.stroke.color
    } else {
        ui.visuals().weak_text_color()
    };
    orange_ui_controls::navigation::Grip::Corner {
        radius: rounding.se.saturating_sub(5),
    }
    .paint(
        grip_painter,
        egui::Rect::from_min_max(
            rect.right_bottom() - egui::Vec2::splat(18.0),
            rect.right_bottom() - egui::Vec2::splat(5.0),
        ),
        egui::Stroke::new(1.25, grip_ink),
    );

    if resize.drag_stopped() && resize_delta != egui::Vec2::ZERO {
        let mut resized = current.clone();
        resized.size = [
            (current.size[0] + resize_delta.x / zoom)
                .clamp(CanvasComment::MIN_SIZE[0], CanvasComment::MAX_SIZE[0]),
            (current.size[1] + resize_delta.y / zoom)
                .clamp(CanvasComment::MIN_SIZE[1], CanvasComment::MAX_SIZE[1]),
        ];
        result = Some(Action::Move(resized));
    } else if response.drag_stopped() && move_delta != egui::Vec2::ZERO && !resizing {
        let mut moved = current.clone();
        moved.at[0] += move_delta.x / zoom;
        moved.at[1] += move_delta.y / zoom;
        result = Some(Action::Move(moved));
    }
    let menu_id = response.id.with("comment-menu");
    overlay::context_menu(ui, &menu_anchor, menu_id, |ui| {
        ui.set_width(ui.available_width().min(240.0));
        ui.spacing_mut().item_spacing.y = 0.0;
        if comment_command(ui, icons::EDIT, t("canvas-comment-edit")).clicked() {
            result = Some(Action::Edit(current.clone()));
            overlay::close(ui, overlay::MenuCloseBehavior::CloseAll);
        }
        if let Some(rename) = comment_rename(ui, current) {
            result = Some(rename);
        }
        if comment_command(ui, icons::COPY, t("canvas-comment-copy-text")).clicked() {
            ui.ctx().copy_text(current.text.clone());
            overlay::close(ui, overlay::MenuCloseBehavior::CloseAll);
        }
        if comment_command(ui, icons::DUPLICATE, t("duplicate")).clicked() {
            result = Some(Action::Duplicate(current.clone()));
            overlay::close(ui, overlay::MenuCloseBehavior::CloseAll);
        }
        comment_submenu(ui, t("canvas-comment-icon"), |ui| {
            ui.horizontal_wrapped(|ui| {
                for (key, glyph, label) in ICONS {
                    let button = ui
                        .add(
                            egui::Button::new(icons::centered(glyph))
                                .selected(current.icon == key)
                                .min_size(egui::vec2(28.0, 28.0)),
                        )
                        .accessible_name(t(label))
                        .on_hover_text(t(label));
                    if button.clicked() {
                        result = Some(Action::SetIcon(current.id.clone(), key.to_owned()));
                        overlay::close(ui, overlay::MenuCloseBehavior::CloseAll);
                    }
                }
            });
        });
        comment_submenu(ui, t("canvas-comment-color"), |ui| {
            ui.horizontal_wrapped(|ui| {
                for (key, label, _) in NOTE_TONES {
                    let color = note_accent(ui, key);
                    let chip = egui::RichText::new(t(label)).color(color);
                    if ui
                        .add(egui::Button::new(chip).selected(current.color == key))
                        .clicked()
                    {
                        result = Some(Action::SetColor(current.id.clone(), key.into()));
                        overlay::close(ui, overlay::MenuCloseBehavior::CloseAll);
                    }
                }
            });
            ui.horizontal_wrapped(|ui| {
                for (index, color) in theme_palette(ui).into_iter().enumerate() {
                    let key = format!("theme-{index}");
                    if note_swatch(ui, color.to_srgba_unmultiplied(), current.color == key) {
                        result = Some(Action::SetColor(current.id.clone(), key));
                        overlay::close(ui, overlay::MenuCloseBehavior::CloseAll);
                    }
                }
            });
            if !recent_colors.is_empty() {
                ui.separator();
                ui.label(t("canvas-comment-recent-colors"));
                ui.horizontal_wrapped(|ui| {
                    for color in recent_colors {
                        if let Some(rgba) = parse_color(color)
                            && note_swatch(ui, rgba, current.color == *color)
                        {
                            result = Some(Action::SetColor(current.id.clone(), color.clone()));
                            overlay::close(ui, overlay::MenuCloseBehavior::CloseAll);
                        }
                    }
                });
            }
            comment_submenu(ui, t("canvas-comment-custom-color"), |ui| {
                let id = ui
                    .scope_id()
                    .with(("comment-color-picker", current.id.as_str()));
                let rgba = accent.to_srgba_unmultiplied();
                if let Some(color) = orange_ui_controls::color_picker::inline(
                    ui,
                    id,
                    rgba,
                    false,
                    properties::color_picker_labels(),
                ) {
                    result = Some(Action::SetColor(current.id.clone(), color_token(color)));
                    overlay::close(ui, overlay::MenuCloseBehavior::CloseAll);
                }
            });
        });
        if !groups.is_empty() {
            comment_submenu(ui, t("canvas-comment-group"), |ui| {
                let current_group = groups
                    .iter()
                    .find(|group| group.comments.contains(&current.id));
                if current_group.is_some()
                    && comment_command(ui, icons::UNGROUP, t("canvas-comment-ungroup")).clicked()
                {
                    result = Some(Action::AssignGroup(current.id.clone(), None));
                    overlay::close(ui, overlay::MenuCloseBehavior::CloseAll);
                }
                for group in groups {
                    if current_group.is_some_and(|current| current.id == group.id) {
                        continue;
                    }
                    if comment_command(ui, icons::GROUP, &group.name).clicked() {
                        result = Some(Action::AssignGroup(
                            current.id.clone(),
                            Some(group.id.clone()),
                        ));
                        overlay::close(ui, overlay::MenuCloseBehavior::CloseAll);
                    }
                }
            });
        }
        if comment_command(ui, icons::DELETE, t("delete")).clicked() {
            result = Some(Action::Delete(current.id.clone()));
            overlay::close(ui, overlay::MenuCloseBehavior::CloseAll);
        }
    });
    result
}

pub(super) fn preview(ui: &egui::Ui, painter: &egui::Painter, rect: egui::Rect) {
    let ink = ui.visuals().text_color();
    let color = note_accent(ui, CanvasComment::DEFAULT_COLOR);
    let background = ui.visuals().panel_fill.lerp_to_gamma(color, 0.11);
    painter.rect_filled(rect, 5.0, background);
    painter.rect_stroke(
        rect,
        5.0,
        egui::Stroke::new(1.5, color),
        egui::StrokeKind::Inside,
    );
    let inset = rect.shrink(10.0);
    icons::paint_centered(
        painter,
        inset.min + egui::vec2(8.0, 8.0),
        ICONS[0].1,
        16.0,
        color,
    );
    painter.text(
        inset.min + egui::vec2(21.0, 0.0),
        egui::Align2::LEFT_TOP,
        t("canvas-comment"),
        egui::TextStyle::Button.resolve(ui.style()),
        color,
    );
    let help = painter.layout(
        t("canvas-comment-help").to_owned(),
        egui::TextStyle::Body.resolve(ui.style()),
        ink,
        inset.width().max(1.0),
    );
    painter
        .with_clip_rect(inset)
        .galley(inset.min + egui::vec2(0.0, 24.0), help, ink);
}

impl Editor {
    pub(super) fn add_canvas_comment(&mut self, at: [f32; 2]) -> bool {
        let Some(document) = &mut self.document else {
            return false;
        };
        match document.draft.add_comment(at, "") {
            Ok(id) => {
                document.unsaved = true;
                self.comment_focus = true;
                self.comment_edit = Some(CanvasComment {
                    id,
                    at,
                    size: CanvasComment::DEFAULT_SIZE,
                    title: None,
                    icon: "note".to_owned(),
                    color: CanvasComment::DEFAULT_COLOR.to_owned(),
                    text: String::new(),
                });
                true
            }
            Err(error) => {
                self.say(error.to_string());
                false
            }
        }
    }

    pub(super) fn apply_comment_action(&mut self, action: Action) {
        let Some(document) = &mut self.document else {
            return;
        };
        let mut recent_color = None;
        let result = match action {
            Action::Select(id) => {
                self.canvas.select_comment(id);
                return;
            }
            Action::Edit(comment) => {
                self.canvas.select_comment(comment.id.clone());
                self.comment_edit = Some(comment);
                self.comment_focus = true;
                return;
            }
            Action::Move(comment) | Action::Save(comment) => {
                if self
                    .comment_edit
                    .as_ref()
                    .is_some_and(|editing| editing.id == comment.id)
                {
                    self.comment_edit = None;
                }
                document.draft.update_comment(&comment)
            }
            Action::Rename(id, title) => {
                let Some(mut comment) = document.draft.comments().find(|comment| comment.id == id)
                else {
                    return;
                };
                comment.title = title;
                document.draft.update_comment(&comment)
            }
            Action::SetIcon(id, icon) => {
                let Some(mut comment) = document.draft.comments().find(|comment| comment.id == id)
                else {
                    return;
                };
                comment.icon = icon;
                document.draft.update_comment(&comment)
            }
            Action::SetColor(id, color) => {
                let Some(mut comment) = document.draft.comments().find(|comment| comment.id == id)
                else {
                    return;
                };
                comment.color.clone_from(&color);
                if color.starts_with('#') {
                    recent_color = Some(color);
                }
                document.draft.update_comment(&comment)
            }
            Action::AssignGroup(comment_id, group_id) => {
                let groups = document.draft.groups();
                let mut group = groups
                    .iter()
                    .find(|group| group_id.as_deref() == Some(&group.id))
                    .cloned()
                    .or_else(|| {
                        groups
                            .iter()
                            .find(|group| group.comments.contains(&comment_id))
                            .cloned()
                    });
                if let Some(group) = &mut group {
                    group.comments.retain(|comment| comment != &comment_id);
                    if group_id.as_deref() == Some(&group.id) {
                        group.comments.push(comment_id);
                    }
                    document.draft.set_group(group)
                } else {
                    Ok(false)
                }
            }
            Action::Duplicate(comment) => document
                .draft
                .duplicate_comment(&comment, [comment.at[0] + 24.0, comment.at[1] + 24.0])
                .map(|_| true),
            Action::Cancel(id) => {
                if self
                    .comment_edit
                    .as_ref()
                    .is_some_and(|editing| editing.id == id)
                {
                    self.comment_edit = None;
                }
                return;
            }
            Action::Delete(id) => document.draft.remove_comment(&id),
        };
        if result.is_ok()
            && let Some(color) = recent_color
        {
            self.recent_comment_colors
                .retain(|recent| !recent.eq_ignore_ascii_case(&color));
            self.recent_comment_colors.insert(0, color);
            self.recent_comment_colors.truncate(10);
        }
        match result {
            Ok(changed) => document.unsaved |= changed,
            Err(error) => self.say(error.to_string()),
        }
    }
}

fn comment_command(ui: &mut egui::Ui, icon: char, label: &str) -> egui::Response {
    crate::menu::menu_item(ui, label, Some(icon), true)
}

fn note_swatch(ui: &mut egui::Ui, color: [u8; 4], selected: bool) -> bool {
    let (rect, response) = ui.allocate_exact_size(egui::Vec2::splat(25.0), egui::Sense::click());
    let label = color_token(color);
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::Role::RadioButton,
            response.enabled(),
            selected,
            &label,
        )
    });
    orange_ui_controls::color_picker::swatch(ui, rect.shrink(4.0), color);
    if selected || response.hovered() || response.has_focus() {
        ui.painter().rect_stroke(
            rect.shrink(1.0),
            5.0,
            egui::Stroke::new(1.0, ui.visuals().text_color()),
            egui::StrokeKind::Inside,
        );
    }
    response.on_hover_text(label).clicked()
}

fn comment_rename(ui: &mut egui::Ui, comment: &CanvasComment) -> Option<Action> {
    use orange_ui_controls::{Surface, fields::TextField};
    let label = t("canvas-comment-rename");
    let tokens = orange_ui_controls::UiTokens::for_surface(ui, Surface::Dialog);
    let trigger = orange_ui_controls::menu::row(ui, tokens, label, None, None, true);
    let popup = trigger.id.with("rename");
    let field_id = popup.with("title");
    let pending = popup.with("focus");
    let original = comment.title.as_deref().unwrap_or_default();
    if trigger.clicked() && !overlay::is_open(ui.ctx(), popup) {
        ui.data_mut(|data| {
            data.insert_temp(field_id, original.to_owned());
            data.insert_temp(pending, true);
        });
    }
    overlay::show(ui, &trigger, popup, Some(210.0), |ui| {
        let mut name = ui
            .data(|data| data.get_temp::<String>(field_id))
            .unwrap_or_else(|| original.to_owned());
        let entering = !ui.is_sizing_pass()
            && ui.data_mut(|data| data.remove_temp::<bool>(pending).unwrap_or(false));
        let enter = !entering
            && ui.memory(|memory| memory.has_focus(field_id))
            && ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
        let field = TextField {
            label: Some(t("canvas-comment-name")),
            placeholder: t("canvas-comment-name"),
            surface: Some(Surface::Dialog),
            ..Default::default()
        }
        .show(ui, field_id, &mut name);
        if entering {
            orange_ui_controls::fields::focus_and_select_all(&field, &name);
        }
        let trimmed = name.trim();
        let (cancel, apply) = orange_ui_controls::confirm_cancel(
            ui,
            Surface::Dialog,
            t("apply"),
            t("cancel"),
            orange_ui_controls::ButtonTone::Primary,
            trimmed != original,
        );
        if cancel.clicked() {
            overlay::close(ui, overlay::MenuCloseBehavior::CloseSelf);
            return None;
        }
        if trimmed != original && (apply.clicked() || enter) {
            overlay::close(ui, overlay::MenuCloseBehavior::CloseAll);
            return Some(Action::Rename(
                comment.id.clone(),
                (!trimmed.is_empty()).then(|| trimmed.to_owned()),
            ));
        }
        ui.data_mut(|data| data.insert_temp(field_id, name));
        None
    })
    .and_then(|response| response.inner)
}

fn comment_submenu(ui: &mut egui::Ui, label: &str, show: impl FnOnce(&mut egui::Ui)) {
    crate::menu::submenu(ui, label, 220.0, true, show);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_comment_preview_and_document_use_the_same_info_color() {
        let (mut host, _) = Host::new(orange_host::HostOptions::default()).unwrap();
        let mut editor = Editor::new();
        editor.open_untitled(&mut host, orange_host::new_document().unwrap());
        assert!(editor.add_canvas_comment([10.0, 20.0]));
        assert_eq!(editor.comment_edit.as_ref().unwrap().color, "note-info");
        let saved = editor
            .document
            .as_ref()
            .unwrap()
            .draft
            .comments()
            .next()
            .unwrap();
        assert_eq!(saved.color, "note-info");
    }

    #[test]
    fn a_note_title_is_staged_until_enter_and_escape_discards_it() {
        use orange_testkit::ui::{click, text_center};
        let ctx = egui::Context::default();
        let comment = CanvasComment {
            id: "title-draft".into(),
            at: [0.0, 0.0],
            size: CanvasComment::DEFAULT_SIZE,
            title: Some("Original".into()),
            icon: "note".into(),
            color: "note-info".into(),
            text: String::new(),
        };
        let frame = |events| {
            let mut action = None;
            let output = ctx.run_ui(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ui| {
                    ui.set_width(240.0);
                    action = comment_rename(ui, &comment);
                },
            );
            let trigger = text_center(&output.shapes, t("canvas-comment-rename")).unwrap();
            output.drop_without_applying_deltas();
            (trigger, action)
        };
        let key = |key| egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        let trigger = frame(vec![]).0;
        for ending in [egui::Key::Escape, egui::Key::Enter] {
            click(trigger, egui::PointerButton::Primary, |events| {
                assert!(frame(events).1.is_none());
            });
            frame(vec![]);
            assert!(frame(vec![egui::Event::Text("New ".into())]).1.is_none());
            assert!(frame(vec![egui::Event::Text("title".into())]).1.is_none());
            let result = frame(vec![key(ending)]).1;
            if ending == egui::Key::Escape {
                assert!(result.is_none());
            } else {
                assert!(
                    matches!(result, Some(Action::Rename(_, Some(title))) if title == "New title")
                );
            }
        }
    }

    #[test]
    fn note_aliases_work_across_languages_with_the_shared_search_rules() {
        let previous = i18n::language();
        for locale in ["en-US", "es-MX", "ja-JP"] {
            i18n::set_language(locale);
            for query in [
                "STICKY-note",
                "stikcy_note",
                "nota–adhesiva",
                "anotacion",
                "付箋",
                "ﾒﾓ",
            ] {
                assert!(matches(query), "{locale}: {query}");
            }
            assert!(!matches("sticky\u{0}note"));
            assert!(!matches("unrelated microphone"));
        }
        i18n::set_language(&previous);
    }

    #[test]
    fn comment_grouping_is_in_the_root_menu_and_uses_canvas_rounding() {
        use orange_testkit::ui::{click, text_center};

        let ctx = egui::Context::default();
        let comment = CanvasComment {
            id: "comment".into(),
            at: [0.0, 0.0],
            size: CanvasComment::DEFAULT_SIZE,
            title: None,
            icon: "note".into(),
            color: "#b82222ff".into(),
            text: "Note".into(),
        };
        let groups = [orange_host::Group {
            id: "group".into(),
            name: "Pipeline".into(),
            color: [180, 65, 65],
            nodes: Vec::new(),
            comments: Vec::new(),
            collapsed: false,
        }];
        let pos = egui::pos2(50.0, 38.0);
        let rect = egui::Rect::from_min_size(pos, egui::Vec2::from(comment.size));
        let frame = |events| {
            let mut action = None;
            let output = ctx.run_ui(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ui| {
                    ui.visuals_mut().widgets.inactive.corner_radius = 1.into();
                    let painter = ui.painter().clone();
                    action = card(
                        ui,
                        &painter,
                        &comment,
                        rect,
                        1.0,
                        CardContext {
                            groups: &groups,
                            ..Default::default()
                        },
                    );
                },
            );
            assert!(output.shapes.iter().any(|shape| matches!(&shape.shape,
                egui::Shape::Rect(shape) if shape.rect == rect && shape.corner_radius == crate::canvas::card_rounding(1.0)
            )));
            let menu = text_center(&output.shapes, t("canvas-comment-group"));
            let target = text_center(&output.shapes, "Pipeline");
            output.drop_without_applying_deltas();
            (menu, target, action)
        };
        frame(vec![]);
        click(rect.center(), egui::PointerButton::Secondary, |events| {
            frame(events);
        });
        let (menu, _, _) = frame(vec![]);
        click(
            menu.expect("Group is visible in the root menu"),
            egui::PointerButton::Primary,
            |events| {
                frame(events);
            },
        );
        let target = frame(vec![]).1.expect("the destination group is visible");
        let mut action = None;
        click(target, egui::PointerButton::Primary, |events| {
            action = frame(events).2.or(action.take());
        });
        assert!(
            matches!(action, Some(Action::AssignGroup(comment, Some(group))) if comment == "comment" && group == "group")
        );
    }

    #[test]
    fn note_presets_follow_the_active_palette_and_keep_legacy_swatches() {
        let ctx = egui::Context::default();
        for mode in [
            orange_ui_controls::ThemeMode::Light,
            orange_ui_controls::ThemeMode::Dark,
        ] {
            orange_ui_controls::UiTokens::install(&ctx, mode, orange_ui_controls::Density::Compact);
            ctx.run_ui(egui::RawInput::default(), |ui| {
                let theme = orange_ui_controls::UiTokens::resolve(ui.ctx()).theme;
                assert_eq!(note_accent(ui, "note-success"), theme.tip);
                assert_eq!(note_accent(ui, "note-important"), theme.danger);
                assert_eq!(note_accent(ui, "theme-1"), theme_palette(ui)[1]);
                assert_eq!(
                    note_accent(ui, "#123456"),
                    egui::Color32::from_rgb(18, 52, 86)
                );
            })
            .drop_without_applying_deltas();
        }
    }

    #[test]
    fn dragging_a_comment_commits_the_entire_distance_in_graph_units() {
        let ctx = egui::Context::default();
        let comment = CanvasComment {
            id: "test".into(),
            at: [10.0, 20.0],
            size: CanvasComment::DEFAULT_SIZE,
            title: None,
            icon: "note".into(),
            color: "theme-0".into(),
            text: String::new(),
        };
        let rect = egui::Rect::from_min_size(
            egui::pos2(50.0, 50.0),
            egui::vec2(
                CanvasComment::DEFAULT_SIZE[0],
                CanvasComment::DEFAULT_SIZE[1],
            ) * 0.5,
        );
        let start = rect.min + egui::vec2(10.0, 10.0);
        let end = start + egui::vec2(42.0, 19.0);
        let button = |pos, pressed| egui::Event::PointerButton {
            pos,
            pressed,
            button: egui::PointerButton::Primary,
            modifiers: egui::Modifiers::NONE,
        };
        let mut action = None;
        for events in [
            vec![],
            vec![egui::Event::PointerMoved(start)],
            vec![button(start, true)],
            vec![egui::Event::PointerMoved(start + egui::vec2(12.0, 6.0))],
            vec![egui::Event::PointerMoved(end)],
            vec![button(end, false)],
        ] {
            ctx.run_ui(
                egui::RawInput {
                    events,
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(500.0, 400.0),
                    )),
                    ..Default::default()
                },
                |ui| {
                    let painter = ui.painter().clone();
                    action = card(ui, &painter, &comment, rect, 0.5, CardContext::default());
                },
            )
            .drop_without_applying_deltas();
        }
        let Some(Action::Move(moved)) = action else {
            panic!("expected a layout move");
        };
        assert_eq!(moved.at, [94.0, 58.0]);
    }

    #[test]
    fn resizing_a_comment_commits_bounded_graph_dimensions() {
        let ctx = egui::Context::default();
        let comment = CanvasComment {
            id: "test".into(),
            at: [10.0, 20.0],
            size: CanvasComment::DEFAULT_SIZE,
            title: None,
            icon: "note".into(),
            color: "theme-0".into(),
            text: String::new(),
        };
        let rect = egui::Rect::from_min_size(
            egui::pos2(50.0, 50.0),
            egui::vec2(
                CanvasComment::DEFAULT_SIZE[0],
                CanvasComment::DEFAULT_SIZE[1],
            ),
        );
        let start = rect.right_bottom() - egui::vec2(5.0, 5.0);
        let end = start + egui::vec2(40.0, 35.0);
        let button = |pos, pressed| egui::Event::PointerButton {
            pos,
            pressed,
            button: egui::PointerButton::Primary,
            modifiers: egui::Modifiers::NONE,
        };
        let mut action = None;
        for events in [
            vec![],
            vec![egui::Event::PointerMoved(start)],
            vec![button(start, true)],
            vec![egui::Event::PointerMoved(end)],
            vec![button(end, false)],
        ] {
            ctx.run_ui(
                egui::RawInput {
                    events,
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(500.0, 400.0),
                    )),
                    ..Default::default()
                },
                |ui| {
                    let painter = ui.painter().clone();
                    action = card(ui, &painter, &comment, rect, 1.0, CardContext::default());
                },
            )
            .drop_without_applying_deltas();
        }
        let Some(Action::Move(resized)) = action else {
            panic!("expected a layout resize");
        };
        assert_eq!(resized.size, [284.0, 151.0]);
    }

    #[test]
    fn the_inline_comment_editor_clips_long_text_and_escape_discards_it() {
        let ctx = egui::Context::default();
        let comment = CanvasComment {
            id: "test".into(),
            at: [10.0, 20.0],
            size: CanvasComment::DEFAULT_SIZE,
            title: None,
            icon: "note".into(),
            color: "theme-0".into(),
            text: String::new(),
        };
        let rect = egui::Rect::from_min_size(
            egui::pos2(50.0, 50.0),
            egui::vec2(
                CanvasComment::DEFAULT_SIZE[0],
                CanvasComment::DEFAULT_SIZE[1],
            ),
        );
        let mut editing = comment.clone();
        editing.text = "line of note text\n".repeat(30);
        let mut frame = |events, focus| {
            let mut action = None;
            let output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(500.0, 400.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| {
                    let painter = ui.painter().clone();
                    action = card(
                        ui,
                        &painter,
                        &comment,
                        rect,
                        1.0,
                        CardContext {
                            editing: Some(&mut editing),
                            focus,
                            ..CardContext::default()
                        },
                    );
                },
            );
            let text_clip = output.shapes.iter().find_map(|shape| match &shape.shape {
                egui::Shape::Text(text) if text.galley.text().starts_with("line of note text") => {
                    Some(shape.clip_rect)
                }
                _ => None,
            });
            output.drop_without_applying_deltas();
            (action, text_clip)
        };
        let (_, clip) = frame(vec![], true);
        assert!(rect.shrink(8.0).contains_rect(clip.unwrap()));
        let (action, _) = frame(
            vec![egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
            false,
        );
        assert!(
            matches!(action, Some(Action::Cancel(ref id)) if id == &comment.id),
            "{action:?}"
        );
    }

    #[test]
    fn a_duplicate_preserves_presentation_and_undo_removes_it_in_one_step() {
        let (mut host, _) = Host::new(orange_host::HostOptions::default()).unwrap();
        let mut editor = Editor::new();
        editor.open_untitled(&mut host, orange_host::new_document().unwrap());
        let draft = &mut editor.document.as_mut().unwrap().draft;
        let id = draft.add_comment([12.0, 48.0], "draft note").unwrap();
        let mut original = draft.comments().next().unwrap();
        original.title = Some("Label".into());
        original.icon = "warning".into();
        original.color = "#7844aa".into();
        original.size = [280.0, 150.0];
        assert!(draft.update_comment(&original).unwrap());
        editor.apply_comment_action(Action::Duplicate(original.clone()));
        let duplicate = editor
            .document
            .as_ref()
            .unwrap()
            .draft
            .comments()
            .find(|comment| comment.id != id)
            .unwrap();
        assert_eq!(duplicate.at, [36.0, 72.0]);
        assert_eq!(duplicate.title, original.title);
        assert_eq!(duplicate.icon, original.icon);
        assert_eq!(duplicate.color, original.color);
        assert_eq!(duplicate.size, original.size);
        assert_eq!(duplicate.text, original.text);
        editor.undo(&mut host);
        assert_eq!(
            editor
                .document
                .as_ref()
                .unwrap()
                .draft
                .comments()
                .collect::<Vec<_>>(),
            [original]
        );
    }

    #[test]
    fn a_comment_can_be_selected_and_deleted_with_the_canvas_shortcut() {
        let (mut host, _) = Host::new(orange_host::HostOptions::default()).unwrap();
        let mut editor = Editor::new();
        editor.open_untitled(&mut host, orange_host::new_document().unwrap());
        let note = "A selectable graph note";
        let id = editor
            .document
            .as_mut()
            .unwrap()
            .draft
            .add_comment([12.0, 48.0], note)
            .unwrap();
        let ctx = egui::Context::default();
        let mut frame = |editor: &mut Editor, events| {
            ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1100.0, 820.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| editor.ui(ui, &mut host),
            )
        };
        frame(&mut editor, vec![]).drop_without_applying_deltas();
        let output = frame(&mut editor, vec![]);
        let pos = output.shapes.iter().find_map(|shape| match &shape.shape {
            egui::Shape::Text(text) if text.galley.text() == note => {
                Some(text.pos + text.galley.size() * 0.5)
            }
            _ => None,
        });
        output.drop_without_applying_deltas();
        orange_testkit::ui::click(pos.unwrap(), egui::PointerButton::Primary, |events| {
            frame(&mut editor, events).drop_without_applying_deltas();
        });
        assert_eq!(editor.canvas.selected_comment(), Some(id.as_str()));
        frame(
            &mut editor,
            vec![egui::Event::Key {
                key: egui::Key::Delete,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
        )
        .drop_without_applying_deltas();
        assert!(
            editor
                .document
                .as_ref()
                .unwrap()
                .draft
                .comments()
                .next()
                .is_none()
        );
    }

    #[test]
    fn comments_can_be_found_shared_and_undone_without_adding_graph_nodes() {
        let (mut host, _) = Host::new(orange_host::HostOptions::default()).unwrap();
        let mut editor = Editor::new();
        editor.open_untitled(&mut host, orange_host::new_document().unwrap());
        editor.open_quick_add(None, [12.0, 48.0], egui::Pos2::ZERO);
        let choice = editor
            .quick_choices(&host, "notes")
            .into_iter()
            .find(|choice| choice.definition == DEFINITION)
            .unwrap();
        assert!(editor.pick_quick(&mut host, &choice).is_none());
        assert!(!editor.is_quick_add_open());
        let mut comment = editor.comment_edit.take().unwrap();
        comment.text = "This section publishes the result.".into();
        editor.comment_edit = Some(comment.clone());
        editor.apply_comment_action(Action::Save(comment.clone()));
        assert!(editor.comment_edit.is_none());
        assert!(editor.is_unsaved());
        assert!(editor.graph().unwrap().nodes.is_empty());

        editor.share_with_packages(&host);
        let Some(FileRequest::ExportBundle { name, bundle }) = editor.take_request() else {
            panic!("expected a bundle export");
        };
        let mut imported = Editor::new();
        imported.review_bundle(&host, name, &bundle).unwrap();
        let pending = imported.pending_bundle.take().unwrap();
        imported.install_bundle(&mut host, pending);
        let draft = &imported.document.as_ref().unwrap().draft;
        assert_eq!(draft.comments().collect::<Vec<_>>(), [comment.clone()]);
        assert!(draft.document().root().nodes.is_empty());

        editor.apply_comment_action(Action::Delete(comment.id.clone()));
        assert_eq!(
            editor.document.as_ref().unwrap().draft.comments().count(),
            0
        );
        editor.undo(&mut host);
        assert_eq!(
            editor
                .document
                .as_ref()
                .unwrap()
                .draft
                .comments()
                .collect::<Vec<_>>(),
            [comment]
        );
    }
}
