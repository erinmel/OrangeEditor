//! Host-owned identity presentation and profile controls.
use egui::{InnerResponse, Rect, Response, Sense, Ui, load::SizedTexture, pos2, vec2};

use crate::{Surface, UiTokens, overlay};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum AvatarShape {
    #[default]
    Circle,
    RoundedSquare,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PresenceKind {
    Available,
    Away,
    Busy,
    Offline,
}

#[derive(Clone, Copy, Debug)]
pub struct Presence<'a> {
    pub kind: PresenceKind,
    pub label: &'a str,
}

/// Presents an already-loaded image, a host-supplied monogram, or a generic person icon.
#[derive(Clone, Copy, Debug)]
pub struct Avatar<'a> {
    pub name: &'a str,
    pub initials: &'a str,
    pub image: Option<SizedTexture>,
    pub shape: AvatarShape,
    pub presence: Option<Presence<'a>>,
    /// Optional count and localized accessible description.
    pub count: Option<(u16, &'a str)>,
    /// A loading placeholder with a localized status.
    pub loading: Option<&'a str>,
}

impl<'a> Avatar<'a> {
    pub const fn new(name: &'a str, initials: &'a str) -> Self {
        Self {
            name,
            initials,
            image: None,
            shape: AvatarShape::Circle,
            presence: None,
            count: None,
            loading: None,
        }
    }

    /// A static avatar. It can be inspected with the pointer without adding a tab stop.
    pub fn show(self, ui: &mut Ui, tokens: UiTokens, size: f32) -> Response {
        let size = size.min(ui.available_width()).max(0.0);
        let (rect, response) = ui.allocate_exact_size(egui::Vec2::splat(size), Sense::hover());
        self.paint(ui, rect, tokens);
        let label = self.description();
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::Image, response.enabled(), &label)
        });
        response.on_hover_text(label)
    }

    fn description(self) -> String {
        let mut label = self.name.to_owned();
        for detail in [
            self.presence.map(|state| state.label),
            self.loading,
            self.count.map(|(_, label)| label),
        ]
        .into_iter()
        .flatten()
        {
            label.push_str(" / ");
            label.push_str(detail);
        }
        label
    }

    fn paint(self, ui: &Ui, rect: Rect, tokens: UiTokens) {
        if !rect.is_positive() || !ui.is_rect_visible(rect) {
            return;
        }
        let theme = tokens.theme;
        let size = rect.width();
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "radius is bounded to a valid egui corner radius"
        )]
        let radius = match self.shape {
            AvatarShape::Circle => (size * 0.5).round().clamp(0.0, 255.0) as u8,
            AvatarShape::RoundedSquare => theme.radii().radius_md,
        };
        let painter = ui.painter_at(rect);
        let colors = [
            theme.primary,
            theme.info,
            theme.success(),
            theme.warning,
            theme.danger,
        ];
        let index = self.name.bytes().fold(0_usize, |hash, byte| {
            hash.wrapping_mul(31).wrapping_add(usize::from(byte))
        }) % colors.len();
        let fill = theme.nested_surface(2).lerp_to_gamma(colors[index], 0.23);
        let ink = crate::theme::ensure_contrast(theme.text, fill, crate::theme::TEXT_CONTRAST);
        painter.rect_filled(rect, radius, fill);
        if self.loading.is_some() {
            for offset in [-0.17, 0.0, 0.17] {
                painter.circle_filled(rect.center() + vec2(size * offset, 0.0), size * 0.047, ink);
            }
        } else if let Some(image) = self.image
            && let Some(uv) = square_crop(image.size)
        {
            egui::Image::new(image)
                .uv(uv)
                .corner_radius(radius)
                .paint_at(ui, rect);
        } else if !self.initials.trim().is_empty() {
            let font = egui::FontId::proportional(size * 0.36);
            let mut job =
                egui::text::LayoutJob::simple(self.initials.to_owned(), font, ink, size * 0.8);
            job.wrap.max_rows = 1;
            job.wrap.break_anywhere = true;
            let galley = ui.fonts_mut(|fonts| fonts.layout_job(job));
            painter.galley(rect.center() - galley.size() * 0.5, galley, ink);
        } else {
            let center = rect.center();
            painter.circle_filled(center - vec2(0.0, size * 0.13), size * 0.12, ink);
            painter.rect_filled(
                Rect::from_center_size(
                    center + vec2(0.0, size * 0.15),
                    vec2(size * 0.45, size * 0.20),
                ),
                theme.radii().radius_pill,
                ink,
            );
        }
        if let Some((count, _)) = self.count.filter(|(count, _)| *count > 0) {
            let value = if count > 99 {
                "99+".to_owned()
            } else {
                count.to_string()
            };
            let font = egui::FontId::proportional((size * 0.32).clamp(8.0, 12.0));
            let ink = crate::theme::ensure_contrast(
                theme.on_primary,
                theme.primary,
                crate::theme::TEXT_CONTRAST,
            );
            let galley = painter.layout_no_wrap(value, font, ink);
            let badge = Rect::from_min_size(
                rect.right_top() - vec2((galley.size().x + 6.0).min(size), 0.0),
                vec2((galley.size().x + 6.0).min(size), galley.size().y + 2.0),
            );
            painter.rect_filled(badge, theme.radii().radius_pill, theme.primary);
            painter.galley(badge.center() - galley.size() * 0.5, galley, ink);
        }
        if let Some(state) = self.presence {
            let color = match state.kind {
                PresenceKind::Available => theme.success(),
                PresenceKind::Away => theme.warning,
                PresenceKind::Busy => theme.danger,
                PresenceKind::Offline => theme.text_muted,
            };
            let center = rect.right_bottom() - egui::Vec2::splat(size * 0.18);
            let radius = size * 0.15;
            let background = theme.bg_input();
            let color = crate::theme::ensure_contrast(color, background, crate::theme::UI_CONTRAST);
            painter.circle_filled(center, radius + 1.0, background);
            painter.circle_filled(center, radius, color);
        }
    }
}

fn square_crop(size: egui::Vec2) -> Option<Rect> {
    if !size.is_finite() || size.x <= 0.0 || size.y <= 0.0 {
        return None;
    }
    Some(Rect::from_center_size(
        pos2(0.5, 0.5),
        egui::Vec2::splat(size.x.min(size.y)) / size,
    ))
}

/// A name and optional supporting text beside an avatar.
#[derive(Clone, Copy, Debug)]
pub struct Persona<'a> {
    pub avatar: Avatar<'a>,
    pub detail: Option<&'a str>,
}

impl Persona<'_> {
    pub fn show(self, ui: &mut Ui, tokens: UiTokens) -> Response {
        ui.horizontal(|ui| {
            self.avatar.show(ui, tokens, tokens.density.row_height());
            ui.vertical(|ui| {
                ui.strong(self.avatar.name);
                if let Some(detail) = self.detail {
                    ui.weak(detail);
                }
                if let Some(state) = self.avatar.presence {
                    ui.weak(state.label);
                }
            });
        })
        .response
    }

    /// A full-width keyboard-focusable profile choice with exposed selection state.
    pub fn selectable(self, ui: &mut Ui, tokens: UiTokens, selected: bool) -> Response {
        let size = tokens.density.row_height();
        let avatar = self.avatar;
        let icon = egui::Atom::paint(egui::Vec2::splat(size), move |ui, args| {
            avatar.paint(ui, args.rect, tokens);
        });
        let title = self.detail.map_or_else(
            || avatar.name.to_owned(),
            |detail| format!("{} · {detail}", avatar.name),
        );
        let response = crate::button(
            ui,
            Surface::Dialog,
            crate::Action::Toggle(selected),
            true,
            egui::Button::new((icon, title.as_str(), egui::Atom::grow()))
                .truncate()
                .min_size(vec2(ui.available_width(), size)),
        );
        let description = avatar.presence.map_or_else(
            || title.clone(),
            |state| format!("{title} · {}", state.label),
        );
        response.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::Role::RadioButton,
                response.enabled(),
                selected,
                &description,
            )
        });
        response.on_hover_text(description)
    }
}

/// Opens a profile menu from an avatar. The host supplies menu content and actions.
pub fn profile_menu<R>(
    ui: &mut Ui,
    tokens: UiTokens,
    avatar: Avatar<'_>,
    label: &str,
    contents: impl FnOnce(&mut Ui) -> R,
) -> InnerResponse<Option<R>> {
    let trigger = crate::icon_button(
        ui,
        tokens.density.row_height(),
        None,
        None,
        |ui, rect, _| {
            avatar.paint(ui, rect.shrink(2.0), tokens);
        },
    )
    .accessible_name(label)
    .on_hover_text(label);
    let id = trigger.id.with("profile-menu");
    let mut opened = false;
    let inner = overlay::show(ui, &trigger, id, None, |ui| {
        opened = true;
        contents(ui)
    })
    .map(|result| result.inner);
    ui.ctx()
        .accesskit_node_builder(trigger.id, |node| node.set_expanded(opened));
    InnerResponse::new(inner, trigger)
}

/// Displays a row of avatars, reserving one slot for a popup of anyone who does not fit.
pub fn group(
    ui: &mut Ui,
    tokens: UiTokens,
    people: &[Persona<'_>],
    overflow_label: impl FnOnce(usize) -> String,
) {
    let size = tokens.density.row_height();
    let gap = tokens.density.spacing().xs;
    let width = ui.available_width();
    let visible = visible_avatars(people.len(), width, size, gap);
    if people.is_empty() {
        return;
    }
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        for person in &people[..visible] {
            person.avatar.show(ui, tokens, size);
        }
        let hidden = &people[visible..];
        if !hidden.is_empty() {
            let label = overflow_label(hidden.len());
            let count = format!("+{}", hidden.len());
            let trigger = crate::icon_button(
                ui,
                size.min(width).max(0.0),
                None,
                Some(tokens.theme.bg_input()),
                |ui, rect, ink| {
                    ui.painter_at(rect).text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        count,
                        egui::FontId::proportional(size * 0.42),
                        ink,
                    );
                },
            )
            .accessible_name(&label)
            .on_hover_text(label);
            overlay::show(
                ui,
                &trigger,
                trigger.id.with("avatars"),
                Some(230.0),
                |ui| {
                    egui::ScrollArea::vertical()
                        .max_height(220.0)
                        .show(ui, |ui| {
                            for person in hidden {
                                person.show(ui, tokens);
                            }
                        });
                },
            );
        }
    });
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "nonnegative viewport width converted to slot count"
)]
fn visible_avatars(count: usize, width: f32, size: f32, gap: f32) -> usize {
    let slots = ((width + gap) / (size + gap)).max(0.0) as usize;
    if count <= slots {
        count
    } else {
        slots.saturating_sub(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn image_cover_crops_the_long_axis_and_rejects_invalid_sizes() {
        assert_eq!(
            square_crop(vec2(200.0, 100.0)),
            Some(Rect::from_min_max(pos2(0.25, 0.0), pos2(0.75, 1.0)))
        );
        assert_eq!(
            square_crop(vec2(100.0, 200.0)),
            Some(Rect::from_min_max(pos2(0.0, 0.25), pos2(1.0, 0.75)))
        );
        assert_eq!(square_crop(vec2(0.0, 100.0)), None);
    }

    #[test]
    fn avatar_groups_reserve_overflow_only_when_needed() {
        assert_eq!(visible_avatars(3, 80.0, 24.0, 4.0), 3);
        assert_eq!(visible_avatars(4, 80.0, 24.0, 4.0), 2);
        assert_eq!(visible_avatars(4, 24.0, 24.0, 4.0), 0);
    }
}
