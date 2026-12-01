use egui::{Frame, Label, Response, RichText, Sense, Stroke, StrokeKind, Ui, WidgetInfo, vec2};

use crate::{UiTokens, components};

/// An intrinsic-height card with independent header, body and footer slots.
pub fn structured_card<R>(
    ui: &mut Ui,
    tokens: UiTokens,
    header: impl FnOnce(&mut Ui),
    body: impl FnOnce(&mut Ui),
    footer: impl FnOnce(&mut Ui) -> R,
) -> egui::InnerResponse<R> {
    components::card(ui, tokens, |ui| {
        ui.set_min_width(ui.available_width());
        header(ui);
        crate::Divider::Section.show(ui, tokens);
        body(ui);
        crate::Divider::Section.show(ui, tokens);
        ui.allocate_ui_with_layout(
            vec2(ui.available_width(), tokens.density.row_height()),
            egui::Layout::right_to_left(egui::Align::Center),
            footer,
        )
        .inner
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckState {
    Off,
    Mixed,
    On,
}

/// The host computes parent state and applies toggles to its descendants.
pub fn tri_checkbox(
    ui: &mut Ui,
    tokens: UiTokens,
    label: &str,
    state: &mut CheckState,
) -> Response {
    tri_checkbox_impl(ui, tokens, label, state, false)
}

/// A full-width three-state checkbox row for lists with independent values.
pub fn tri_checkbox_row(
    ui: &mut Ui,
    tokens: UiTokens,
    label: &str,
    state: &mut CheckState,
) -> Response {
    tri_checkbox_impl(ui, tokens, label, state, true)
}

fn tri_checkbox_impl(
    ui: &mut Ui,
    tokens: UiTokens,
    label: &str,
    state: &mut CheckState,
    full_width: bool,
) -> Response {
    let active = *state == CheckState::On;
    let theme = tokens.theme;
    let size = tokens.density.row_height() * 0.64;
    let mut marker = egui::Rect::NOTHING;
    let mut response = ui
        .horizontal(|ui| {
            if full_width {
                ui.set_min_width(ui.available_width());
                ui.set_min_height(tokens.density.row_height());
            }
            marker = ui.allocate_exact_size(vec2(size, size), Sense::hover()).0;
            let label = Label::new(label).selectable(false);
            ui.add(if full_width {
                label.truncate()
            } else {
                label.wrap()
            });
        })
        .response
        .interact(Sense::click());
    if response.clicked() {
        *state = if active {
            CheckState::Off
        } else {
            CheckState::On
        };
        response.mark_changed();
    }
    let (fill, ink) = if *state == CheckState::Off {
        (theme.bg_elevated(), theme.text)
    } else {
        (theme.accent_primary(), theme.on_primary)
    };
    let (fill, feedback) = crate::interaction_face(ui, &response, fill, ink);
    ui.painter().rect(
        marker,
        theme.radii().radius_sm,
        fill,
        if feedback.is_empty() {
            theme.control_outline()
        } else {
            feedback
        },
        StrokeKind::Inside,
    );
    match *state {
        CheckState::Off => {}
        CheckState::On => check_mark(ui, marker, ink),
        CheckState::Mixed => {
            ui.painter().hline(
                marker.center().x - size * 0.24..=marker.center().x + size * 0.24,
                marker.center().y,
                Stroke::new(2.0, ink),
            );
        }
    }
    response.widget_info(|| {
        WidgetInfo::selected(
            egui::Role::CheckBox,
            response.enabled(),
            *state == CheckState::On,
            label,
        )
    });
    if *state == CheckState::Mixed {
        ui.ctx().accesskit_node_builder(response.id, |node| {
            node.set_toggled(egui::accesskit::Toggled::Mixed)
        });
    }
    if crate::visible_focus(ui, &response) {
        theme.focus(ui, &response);
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub(crate) fn check_mark(ui: &Ui, rect: egui::Rect, color: egui::Color32) {
    #[cfg(feature = "icons")]
    if crate::icons::ControlIcon::Check.draw_override(ui, rect, color) {
        return;
    }
    let center = rect.center();
    let size = rect.width().min(rect.height());
    let points = [
        center + vec2(-0.26, -0.01) * size,
        center + vec2(-0.08, 0.18) * size,
        center + vec2(0.28, -0.22) * size,
    ];
    let width = (size * 0.13).clamp(1.2, 2.8);
    ui.painter().add(egui::Shape::line(
        points.to_vec(),
        Stroke::new(width, color),
    ));
    for point in points {
        ui.painter().circle_filled(point, width / 2.0, color);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OptionStyle {
    Inline,
    Description,
    Card,
    Chip,
}

/// An option row. The host chooses radio or checkbox semantics and owns the
/// selection. The leading slot accepts any widget, including a bundled icon.
#[derive(Debug)]
pub struct OptionRow<'a> {
    pub title: &'a str,
    pub description: Option<&'a str>,
    pub shortcut: Option<&'a str>,
    pub style: OptionStyle,
    pub exclusive: bool,
}

impl OptionRow<'_> {
    pub fn show(
        &self,
        ui: &mut Ui,
        tokens: UiTokens,
        selected: bool,
        leading: impl FnOnce(&mut Ui),
    ) -> Response {
        let theme = tokens.theme;
        let framed = matches!(self.style, OptionStyle::Card | OptionStyle::Chip);
        let fill = if selected {
            theme
                .bg_elevated()
                .lerp_to_gamma(theme.accent_primary(), 0.15)
        } else {
            theme.bg_surface()
        };
        let text = crate::theme::ensure_contrast(theme.text, fill, crate::theme::TEXT_CONTRAST);
        let muted =
            crate::theme::ensure_contrast(theme.text_muted, fill, crate::theme::TEXT_CONTRAST);
        let radius = match self.style {
            OptionStyle::Chip => theme.radii().radius_pill,
            OptionStyle::Card => theme.radii().radius_lg,
            _ => theme.radii().radius_md,
        };
        let mut frame = Frame::new()
            .corner_radius(radius)
            .inner_margin(egui::Margin::same(tokens.density.spacing().sm as i8));
        if framed {
            frame = frame.fill(fill).stroke(theme.container_border());
        }
        let marker = tokens.density.row_height() * 0.6;
        let mut mark = egui::Rect::NOTHING;
        let mut body = frame.begin(ui);
        {
            let ui = &mut body.content_ui;
            ui.horizontal_top(|ui| {
                if self.style == OptionStyle::Card && !self.exclusive {
                    leading(ui);
                }
                let (rect, _) = ui.allocate_exact_size(vec2(marker, marker), Sense::hover());
                mark = rect;
                ui.vertical(|ui| {
                    ui.add(
                        Label::new(RichText::new(self.title).strong().color(text))
                            .wrap()
                            .selectable(false),
                    );
                    if let Some(description) = self.description {
                        ui.add(
                            Label::new(RichText::new(description).color(muted))
                                .wrap()
                                .selectable(false),
                        );
                    }
                    if let Some(shortcut) = self.shortcut {
                        ui.add(
                            Label::new(RichText::new(shortcut).monospace().color(muted))
                                .wrap()
                                .selectable(false),
                        );
                    }
                });
            });
        }
        let response = body.allocate_space(ui).interact(Sense::click());
        let role = if self.exclusive {
            egui::Role::RadioButton
        } else {
            egui::Role::CheckBox
        };
        response
            .widget_info(|| WidgetInfo::selected(role, response.enabled(), selected, self.title));
        let (tint, feedback) = crate::interaction_face(ui, &response, fill, text);
        if tint != fill {
            body.frame.fill = tint;
        }
        body.paint(ui);
        if !feedback.is_empty() {
            let inset = if response.has_focus() {
                theme.focus_ring.width
            } else {
                0.0
            };
            ui.painter().rect_stroke(
                response.rect.shrink(inset),
                radius,
                feedback,
                StrokeKind::Inside,
            );
        }
        if self.exclusive {
            ui.painter()
                .circle_stroke(mark.center(), mark.width() * 0.42, theme.border_strong);
            let active = crate::AnimationConfig::from_ui(ui).animate(
                ui,
                response.id,
                f32::from(selected),
                crate::Motion::Selection,
            );
            if active > 0.0 {
                ui.painter().circle_filled(
                    mark.center(),
                    mark.width() * 0.26 * active,
                    theme.accent_primary(),
                );
            }
        } else {
            ui.painter().rect(
                mark.shrink(1.0),
                theme.radii().radius_sm,
                if selected {
                    theme.accent_primary()
                } else {
                    theme.bg_elevated()
                },
                theme.control_outline(),
                StrokeKind::Inside,
            );
            if selected {
                check_mark(ui, mark, theme.on_primary);
            }
        }
        if crate::visible_focus(ui, &response) {
            theme.focus(ui, &response);
        }
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    }
}

pub use crate::theme::Tone;

pub fn badge(ui: &mut Ui, tokens: UiTokens, tone: Tone, label: &str) -> Response {
    let fill = tokens
        .theme
        .bg_surface()
        .lerp_to_gamma(tone.ink(tokens), 0.12);
    let ink = tone.on(tokens.theme, fill, true);
    Frame::new()
        .fill(fill)
        .corner_radius(tokens.theme.radii().radius_pill)
        .inner_margin(egui::Margin::symmetric(7, 2))
        .show(ui, |ui| {
            ui.add(Label::new(RichText::new(label).color(ink)).wrap())
        })
        .response
}

pub fn progress(ui: &mut Ui, tokens: UiTokens, value: Option<f32>, label: &str) -> Response {
    progress_track(ui, tokens, value, label, tokens.density.spacing().md)
}

fn progress_track(
    ui: &mut Ui,
    tokens: UiTokens,
    value: Option<f32>,
    label: &str,
    thickness: f32,
) -> Response {
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), thickness), Sense::hover());
    let theme = tokens.theme;
    response.widget_info(|| {
        WidgetInfo::labeled(egui::Role::ProgressIndicator, response.enabled(), label)
    });
    if ui.is_rect_visible(rect) {
        let range = if let Some(value) = value {
            0.0..=value.clamp(0.0, 1.0)
        } else if crate::AnimationConfig::is_disabled(ui) {
            0.35..=0.65
        } else {
            let t = ui.input(|input| input.time).rem_euclid(1.5) as f32 / 1.5;
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(32));
            let start = t * 1.3 - 0.3;
            start.max(0.0)..=(start + 0.3).min(1.0)
        };
        ui.painter().rect_filled(rect, 255, theme.bg_elevated());
        let start = egui::lerp(rect.x_range(), *range.start());
        let end = egui::lerp(rect.x_range(), *range.end());
        if end > start {
            ui.painter().rect_filled(
                egui::Rect::from_x_y_ranges(start..=end, rect.y_range()),
                255,
                theme.accent_primary(),
            );
        }
    }
    response
}

pub fn skeleton(ui: &mut Ui, tokens: UiTokens, rows: &[f32]) {
    for &fraction in rows {
        let size = vec2(
            ui.available_width() * fraction.clamp(0.0, 1.0),
            tokens.density.spacing().md,
        );
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        ui.painter().rect_filled(
            rect,
            4,
            tokens
                .theme
                .bg_elevated()
                .lerp_to_gamma(tokens.theme.text_muted, 0.13),
        );
    }
}

pub fn empty_state(ui: &mut Ui, tokens: UiTokens, title: &str, description: &str) {
    components::card(ui, tokens, |ui| {
        ui.strong(title);
        ui.weak(description);
    });
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastAction {
    None,
    Dismiss,
    Undo,
}

#[derive(Debug)]
pub struct Toast<'a> {
    pub tone: Tone,
    pub message: &'a str,
    pub remaining: Option<(f32, &'a str)>,
    pub dismiss_label: &'a str,
    pub undo_label: Option<&'a str>,
}

/// A notification card. The host chooses stack placement, timing and actions.
pub fn toast(ui: &mut Ui, tokens: UiTokens, spec: Toast<'_>) -> ToastAction {
    toast_with_body(ui, tokens, spec, None)
}

/// Shows a named, keyboard-focusable help trigger with host-supplied content.
pub fn help_popover<R>(
    ui: &mut Ui,
    label: &str,
    contents: impl FnOnce(&mut Ui) -> R,
) -> egui::InnerResponse<Option<R>> {
    let trigger = crate::button(
        ui,
        crate::Surface::Panel,
        crate::Action::Secondary,
        true,
        egui::Button::new("?"),
    )
    .accessible_name(label)
    .on_hover_text(label);
    let popup = crate::overlay::show(ui, &trigger, trigger.id.with("help"), Some(260.0), contents);
    ui.ctx()
        .accesskit_node_builder(trigger.id, |node| node.set_expanded(popup.is_some()));
    egui::InnerResponse::new(popup.map(|response| response.inner), trigger)
}

/// An applied filter with a visible remove mark and a host-supplied action name.
pub fn filter_chip(ui: &mut Ui, text: &str, remove_label: &str) -> Response {
    removable_chip(ui, text, remove_label, crate::ButtonTone::Primary)
}

pub(crate) fn removable_chip(
    ui: &mut Ui,
    text: &str,
    remove_label: &str,
    tone: crate::ButtonTone,
) -> Response {
    let close = egui::Atom::paint(egui::Vec2::splat(12.0), |ui, args| {
        crate::paint_clear_icon(ui, args.rect, args.fallback_text_color);
    });
    crate::button_with(
        ui,
        crate::Surface::Card,
        crate::ButtonSpec::new(crate::ButtonStyle::Tonal, tone)
            .geometry(crate::ButtonGeometry::PILL),
        egui::Button::new((text, close)).truncate(),
    )
    .accessible_name(remove_label)
    .on_hover_text(remove_label)
}

/// Host-selected timing. Timed notices accept 2 through 120 seconds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ToastLifetime(Option<std::time::Duration>);
impl ToastLifetime {
    pub const PERSISTENT: Self = Self(None);
    pub fn timed(duration: std::time::Duration) -> Self {
        Self(Some(duration.clamp(
            std::time::Duration::from_secs(2),
            std::time::Duration::from_secs(120),
        )))
    }
    pub fn remaining(self, elapsed: std::time::Duration) -> Option<f32> {
        self.0
            .map(|duration| (1.0 - elapsed.as_secs_f32() / duration.as_secs_f32()).clamp(0.0, 1.0))
    }
}

pub fn toast_with_body(
    ui: &mut Ui,
    tokens: UiTokens,
    spec: Toast<'_>,
    body: Option<&str>,
) -> ToastAction {
    let theme = tokens.theme;
    let accent = spec.tone.ink(tokens);
    let fill = theme.nested_surface(3).lerp_to_gamma(accent, 0.12);
    let ink =
        crate::theme::ensure_contrast(theme.text_primary(), fill, crate::theme::TEXT_CONTRAST);
    let indicator = crate::theme::ensure_contrast(accent, fill, 3.0);
    let border = theme.container_border();
    Frame::new()
        .fill(fill)
        .stroke(if border.is_empty() {
            Stroke::new(1.0, fill.lerp_to_gamma(indicator, 0.34))
        } else {
            border
        })
        .shadow(theme.elevation)
        .corner_radius(theme.radii().radius_lg)
        .inner_margin(tokens.density.spacing().md)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let (dot, _) =
                    ui.allocate_exact_size(vec2(9.0, tokens.density.row_height()), Sense::hover());
                ui.painter().circle_filled(dot.center(), 3.5, indicator);
                let message =
                    ui.add(Label::new(RichText::new(spec.message).strong().color(ink)).wrap());
                ui.ctx().accesskit_node_builder(message.id, |node| {
                    node.set_live(egui::accesskit::Live::Polite);
                    node.set_live_atomic();
                    if let Some(body) = body {
                        node.set_description(body);
                    }
                });
            });
            if let Some(body) = body {
                ui.add(Label::new(RichText::new(body).color(ink)).wrap());
            }
            let action = ui
                .horizontal_wrapped(|ui| {
                    let undo = spec
                        .undo_label
                        .is_some_and(|label| ui.button(label).clicked());
                    let dismiss = crate::button_with(
                        ui,
                        crate::Surface::Dialog,
                        crate::ButtonSpec::new(crate::ButtonStyle::Solid, spec.tone.into())
                            .geometry(crate::ButtonGeometry::PILL),
                        egui::Button::new(spec.dismiss_label),
                    )
                    .clicked();
                    if undo {
                        ToastAction::Undo
                    } else if dismiss {
                        ToastAction::Dismiss
                    } else {
                        ToastAction::None
                    }
                })
                .inner;
            if let Some((remaining, time_label)) = spec.remaining {
                let (track, response) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 2.0), Sense::hover());
                response.accessible_name(time_label);
                let progress = egui::Rect::from_min_size(
                    track.min,
                    vec2(track.width() * remaining.clamp(0.0, 1.0), track.height()),
                );
                ui.painter()
                    .rect_filled(track, 1, fill.lerp_to_gamma(ink, 0.20));
                ui.painter().rect_filled(progress, 1, indicator);
            }
            action
        })
        .inner
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum DialogSize {
    Compact,
    #[default]
    Standard,
    Wide,
}

impl DialogSize {
    fn width(self) -> f32 {
        match self {
            Self::Compact => 340.0,
            Self::Standard => 480.0,
            Self::Wide => 720.0,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum DialogDismissal {
    #[default]
    EscapeOrBackdrop,
    Escape,
    Explicit,
}

#[derive(Clone, Copy, Debug)]
pub struct DialogOptions<'a> {
    pub title: &'a str,
    pub close_label: Option<&'a str>,
    pub size: DialogSize,
    pub dismissal: DialogDismissal,
}

impl<'a> DialogOptions<'a> {
    pub const fn new(title: &'a str) -> Self {
        Self {
            title,
            close_label: None,
            size: DialogSize::Standard,
            dismissal: DialogDismissal::EscapeOrBackdrop,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DialogClose {
    Header,
    Content,
    Backdrop,
    Escape,
}

#[derive(Debug)]
pub struct DialogResponse<A> {
    pub action: A,
    pub close: Option<DialogClose>,
    pub response: Response,
}

/// A titled modal with independent body and footer slots. The host owns open state and
/// focus restoration; [`DialogResponse::close`] says how the person dismissed it.
pub fn dialog<R, A>(
    ctx: &egui::Context,
    id: egui::Id,
    tokens: UiTokens,
    options: DialogOptions<'_>,
    body: impl FnOnce(&mut Ui) -> R,
    footer: impl FnOnce(&mut Ui, &R) -> A,
) -> DialogResponse<A> {
    let result = render_dialog(ctx, id, tokens, options, body, footer);
    let (action, header) = result.inner;
    let close = if header {
        Some(DialogClose::Header)
    } else if result.response.should_close() {
        Some(DialogClose::Content)
    } else if result.is_top_modal
        && options.dismissal == DialogDismissal::EscapeOrBackdrop
        && result.backdrop_response.clicked()
    {
        Some(DialogClose::Backdrop)
    } else if result.is_top_modal
        && !result.any_popup_open
        && options.dismissal != DialogDismissal::Explicit
        && ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
    {
        Some(DialogClose::Escape)
    } else {
        None
    };
    DialogResponse {
        action,
        close,
        response: result.response,
    }
}

fn render_dialog<R, A>(
    ctx: &egui::Context,
    id: egui::Id,
    tokens: UiTokens,
    options: DialogOptions<'_>,
    body: impl FnOnce(&mut Ui) -> R,
    footer: impl FnOnce(&mut Ui, &R) -> A,
) -> egui::ModalResponse<(A, bool)> {
    crate::modal(ctx, id)
        .frame(
            crate::dialog_frame(ctx)
                .inner_margin(egui::Margin::same(tokens.density.spacing().xl as i8)),
        )
        .show(ctx, |ui| {
            tokens.scope(ui, None, |ui, tokens| {
                ui.set_width((ctx.content_rect().width() - 48.0).clamp(1.0, options.size.width()));
                let close = ui
                    .allocate_ui_with_layout(
                        vec2(ui.available_width(), tokens.density.row_height()),
                        egui::Layout::right_to_left(egui::Align::Center),
                        |ui| {
                            let close = options.close_label.is_some_and(|label| {
                                let side = tokens.density.row_height();
                                let response = ui
                                    .add_sized([side, side], egui::Button::new("×"))
                                    .accessible_name(label)
                                    .on_hover_text(label);
                                if response.clicked() {
                                    ui.close();
                                }
                                response.clicked()
                            });
                            ui.with_layout(
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| {
                                    ui.add(
                                        Label::new(RichText::new(options.title).heading()).wrap(),
                                    );
                                },
                            );
                            close
                        },
                    )
                    .inner;
                ui.add_space(tokens.density.spacing().lg);
                let result = egui::ScrollArea::vertical()
                    .max_height(ctx.content_rect().height() * 0.55)
                    .show(ui, body)
                    .inner;
                ui.add_space(tokens.density.spacing().lg);
                let action = footer(ui, &result);
                (action, close)
            })
        })
}

#[cfg(test)]
#[test]
fn toast_duration_clamps_and_persistent_notices_never_expire() {
    use std::time::Duration as D;
    assert_eq!(ToastLifetime::PERSISTENT.remaining(D::MAX), None);
    assert_eq!(
        ToastLifetime::timed(D::ZERO).remaining(D::from_secs(1)),
        Some(0.5)
    );
    assert_eq!(
        ToastLifetime::timed(D::MAX).remaining(D::from_secs(120)),
        Some(0.0)
    );
}

#[cfg(test)]
#[test]
fn dialog_dismissal_keeps_explicit_confirmations_open_on_escape() {
    let ctx = egui::Context::default();
    let render = |dismissal, events| {
        let close = std::cell::Cell::new(None);
        ctx.run_ui(
            egui::RawInput {
                events,
                ..Default::default()
            },
            |ui| {
                let result = dialog(
                    ui.ctx(),
                    egui::Id::unique("dismissal-policy"),
                    UiTokens::resolve(ui.ctx()),
                    DialogOptions {
                        dismissal,
                        ..DialogOptions::new("Confirm changes")
                    },
                    |_| (),
                    |_, _| (),
                );
                close.set(result.close);
            },
        )
        .drop_without_applying_deltas();
        close.get()
    };
    let escape = |pressed| egui::Event::Key {
        key: egui::Key::Escape,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    };
    render(DialogDismissal::Explicit, vec![]);
    assert_eq!(render(DialogDismissal::Explicit, vec![escape(true)]), None);
    render(DialogDismissal::Escape, vec![escape(false)]);
    assert_eq!(
        render(DialogDismissal::Escape, vec![escape(true)]),
        Some(DialogClose::Escape)
    );
}

#[cfg(test)]
#[test]
fn compact_dialog_wraps_its_footer_in_cancel_first_order() {
    let ctx = egui::Context::default();
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(154.0, 340.0));
    for pass in 0..3 {
        ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            },
            |ui| {
                let dialog = dialog(
                    ui.ctx(),
                    egui::Id::unique("compact-form-footer"),
                    UiTokens::resolve(ui.ctx()),
                    DialogOptions {
                        size: DialogSize::Compact,
                        ..DialogOptions::new("Project")
                    },
                    |ui| ui.label("Enter a project name."),
                    |ui, _| {
                        crate::dialog_actions(
                            ui,
                            "Cancel",
                            egui::Button::new("Save project"),
                            crate::Action::Primary,
                            false,
                        )
                    },
                );
                if pass > 0 {
                    let (cancel, save) = dialog.action;
                    assert!(screen.contains_rect(cancel.rect));
                    assert!(screen.contains_rect(save.rect));
                    assert!(cancel.rect.bottom() <= save.rect.top());
                    assert!(cancel.enabled() && !save.enabled());
                }
            },
        )
        .drop_without_applying_deltas();
    }
}

#[cfg(test)]
#[test]
fn clicking_modal_close_reports_cancellation() {
    let ctx = egui::Context::default();
    let mut closed = false;
    let mut frame = |events| {
        let output = ctx.run_ui(
            egui::RawInput {
                events,
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    vec2(800.0, 600.0),
                )),
                ..Default::default()
            },
            |ui| {
                let modal = dialog(
                    ui.ctx(),
                    egui::Id::unique("close-test"),
                    UiTokens::resolve(ui.ctx()),
                    DialogOptions {
                        close_label: Some("Close dialog"),
                        ..DialogOptions::new("Session")
                    },
                    |ui| ui.label("Body"),
                    |ui, _| ui.button("Done").clicked(),
                );
                closed |= modal.close == Some(DialogClose::Header);
            },
        );
        let point = output.shapes.iter().find_map(|s| match &s.shape {
            egui::Shape::Text(t) if t.galley.text() == "×" => Some(t.pos + t.galley.size() * 0.5),
            _ => None,
        });
        output.drop_without_applying_deltas();
        point
    };
    frame(vec![]);
    let pos = frame(vec![]).expect("close button appears in modal header");
    frame(vec![egui::Event::PointerMoved(pos)]);
    for pressed in [true, false] {
        frame(vec![egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        }]);
    }
    assert!(closed);
}
