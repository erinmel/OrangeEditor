//! A compact, animated tab strip. The host owns the tabs and active identity.
use egui::{Atom, Button, Id, Rect, Response, Stroke, StrokeKind, Ui, vec2};

use crate::{AnimationConfig, Motion, SurfaceLayer, UiTokens};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum TabStyle {
    #[default]
    TonalPill,
    SoftBordered,
    UnderlineTabs,
    EnclosedTabs,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TabEvent<T> {
    Select(T),
    Close(T),
}

#[derive(Debug)]
pub struct Tab<'a, T> {
    pub id: T,
    pub label: &'a str,
    pub badge: Option<&'a str>,
    pub icon: Option<Atom<'a>>,
    pub close_label: Option<&'a str>,
}

impl TabStyle {
    pub fn show<'a, T: Copy + Eq + std::hash::Hash + std::fmt::Debug>(
        self,
        ui: &mut Ui,
        id: Id,
        tokens: UiTokens,
        current: T,
        tabs: impl IntoIterator<Item = Tab<'a, T>>,
    ) -> Option<TabEvent<T>> {
        let tabs = tabs.into_iter().collect::<Vec<_>>();
        let entry = tabs.iter().position(|tab| tab.id == current).unwrap_or(0);
        let theme = tokens.theme;
        let spacing = tokens.density.spacing();
        let radii = theme.radii();
        let control = theme.layer(SurfaceLayer::Control);
        let elevated = theme.layer(SurfaceLayer::Elevated);
        let enclosed = elevated.lerp_to_gamma(theme.primary, 0.12);
        let enclosed_corners = egui::CornerRadius {
            nw: radii.radius_md,
            ne: radii.radius_md,
            sw: 0,
            se: 0,
        };
        let subtle = if theme.control_outline().is_empty() {
            theme.border_subtle()
        } else {
            theme.control_outline()
        };
        let (fill, border, radius) = match self {
            Self::TonalPill => (control, theme.control_outline(), radii.radius_pill),
            Self::SoftBordered => (egui::Color32::TRANSPARENT, subtle, radii.radius_lg),
            Self::UnderlineTabs => (egui::Color32::TRANSPARENT, Stroke::NONE, 0),
            Self::EnclosedTabs => (control, theme.control_outline(), radii.radius_md),
        };
        ui.push_id(id, |ui| {
            egui::Frame::new()
                .fill(fill)
                .stroke(border)
                .corner_radius(radius)
                .inner_margin(match self {
                    Self::UnderlineTabs => egui::Margin::ZERO,
                    Self::EnclosedTabs => egui::Margin {
                        left: spacing.sm as i8,
                        right: spacing.sm as i8,
                        top: spacing.sm as i8,
                        bottom: 0,
                    },
                    _ => egui::Margin::same(spacing.sm as i8),
                })
                .show(ui, |ui| {
                    egui::ScrollArea::horizontal()
                        .auto_shrink([true; 2])
                        .show(ui, |ui| {
                            let height = tokens.density.row_height() + 2.0 * spacing.xs;
                            ui.spacing_mut().interact_size.y = height;
                            ui.horizontal(|ui| {
                                let origin = ui.next_widget_position().x;
                                ui.spacing_mut().item_spacing.x = spacing.xs;
                                ui.spacing_mut().button_padding.x = spacing.lg;
                                let baseline = ui.painter().add(egui::Shape::Noop);
                                let indicator = ui.painter().add(egui::Shape::Noop);
                                let mut active = None;
                                let mut event = None;
                                let mut buttons = Vec::new();
                                let mut identities = Vec::new();
                                for (index, tab) in tabs.into_iter().enumerate() {
                                    let group = ui
                                        .push_id(tab.id, |ui| {
                                            ui.horizontal(|ui| {
                                                ui.spacing_mut().item_spacing.x = 0.0;
                                                let text = egui::RichText::new(tab.label).color(
                                                    if tab.id == current {
                                                        theme.text
                                                    } else {
                                                        theme.text_muted
                                                    },
                                                );
                                                let mut atoms = egui::Atoms::new(text);
                                                if let Some(icon) = tab.icon {
                                                    atoms.push_left(icon);
                                                }
                                                if let Some(badge) = tab.badge {
                                                    atoms.push_right(
                                                        egui::RichText::new(badge).small().weak(),
                                                    );
                                                }
                                                let background =
                                                    ui.painter().add(egui::Shape::Noop);
                                                let tab_button = ui.add(
                                                    Button::new(atoms)
                                                        .sense(if index == entry {
                                                            egui::Sense::click()
                                                        } else {
                                                            egui::Sense::CLICK
                                                        })
                                                        .fill(egui::Color32::TRANSPARENT)
                                                        .stroke(Stroke::NONE)
                                                        .min_size(vec2(0.0, height)),
                                                );
                                                if tab_button.gained_focus() || tab_button.clicked()
                                                {
                                                    tab_button.scroll_to_me(None);
                                                }
                                                let tab_button = tab_button
                                                    .on_hover_text(tab.label)
                                                    .on_hover_cursor(
                                                        egui::CursorIcon::PointingHand,
                                                    );
                                                tab_button.widget_info(|| {
                                                    egui::WidgetInfo::selected(
                                                        egui::Role::Tab,
                                                        tab_button.enabled(),
                                                        tab.id == current,
                                                        tab.label,
                                                    )
                                                });
                                                let (hover, press) =
                                                    crate::pointer_state(&tab_button);
                                                if hover > 0.0 {
                                                    // Only the moving indicator paints selection.
                                                    let tint = theme
                                                        .text
                                                        .gamma_multiply(0.08 + press * 0.06);
                                                    let edge = if theme.control_outline().is_empty()
                                                    {
                                                        Stroke::NONE
                                                    } else {
                                                        subtle
                                                    };
                                                    ui.painter().set(
                                                        background,
                                                        egui::epaint::RectShape::new(
                                                            tab_button.rect,
                                                            match self {
                                                                Self::TonalPill => {
                                                                    radii.radius_pill.into()
                                                                }
                                                                Self::EnclosedTabs => {
                                                                    enclosed_corners
                                                                }
                                                                Self::SoftBordered => {
                                                                    radii.radius_md.into()
                                                                }
                                                                Self::UnderlineTabs => {
                                                                    radii.radius_sm.into()
                                                                }
                                                            },
                                                            tint,
                                                            edge,
                                                            StrokeKind::Inside,
                                                        ),
                                                    );
                                                }
                                                if crate::visible_focus(ui, &tab_button) {
                                                    theme.focus(ui, &tab_button);
                                                }
                                                buttons.push(tab_button.clone());
                                                identities.push(tab.id);
                                                if tab_button.clicked() {
                                                    tab_button.request_focus();
                                                    event = Some(TabEvent::Select(tab.id));
                                                }
                                                if let Some(label) = tab.close_label {
                                                    let response = close_button(ui, tokens, label);
                                                    if response.clicked()
                                                        || (tab_button.has_focus()
                                                            && crate::consume_plain_keys(
                                                                ui,
                                                                [egui::Key::Delete],
                                                            )[0])
                                                    {
                                                        event = Some(TabEvent::Close(tab.id));
                                                    }
                                                }
                                            });
                                        })
                                        .response;
                                    if tab.id == current {
                                        active = Some(group.rect);
                                    }
                                }
                                if let Some(TabEvent::Close(closed)) = event {
                                    if let Some(index) =
                                        identities.iter().position(|&tab| tab == closed)
                                        && let Some(next) = buttons.get(index + 1).or_else(|| {
                                            index
                                                .checked_sub(1)
                                                .and_then(|previous| buttons.get(previous))
                                        })
                                    {
                                        next.request_focus();
                                    }
                                } else if let Some(index) =
                                    crate::layout::move_group_focus(ui, &buttons, false)
                                {
                                    event = Some(TabEvent::Select(identities[index]));
                                }
                                if self == Self::UnderlineTabs && ui.min_rect().is_positive() {
                                    let row = ui.min_rect();
                                    ui.painter().set(
                                        baseline,
                                        egui::Shape::line_segment(
                                            [row.left_bottom(), row.right_bottom()],
                                            subtle,
                                        ),
                                    );
                                }
                                if let Some(target) = active {
                                    let config = AnimationConfig::from_ui(ui);
                                    let anchor = origin;
                                    let left = anchor
                                        + config.animate(
                                            ui,
                                            id.with("left"),
                                            target.left() - anchor,
                                            Motion::Selection,
                                        );
                                    let right = anchor
                                        + config.animate(
                                            ui,
                                            id.with("right"),
                                            target.right() - anchor,
                                            Motion::Selection,
                                        );
                                    let rect = Rect::from_min_max(
                                        egui::pos2(left, target.top()),
                                        egui::pos2(right, target.bottom()),
                                    );
                                    let shape = match self {
                                        Self::UnderlineTabs => egui::Shape::rect_filled(
                                            Rect::from_min_max(
                                                egui::pos2(left + 2.0, rect.bottom() - 2.0),
                                                egui::pos2(right - 2.0, rect.bottom()),
                                            ),
                                            2,
                                            theme.primary,
                                        ),
                                        Self::TonalPill => {
                                            egui::Shape::Rect(egui::epaint::RectShape::new(
                                                rect,
                                                radii.radius_pill,
                                                elevated.lerp_to_gamma(theme.primary, 0.24),
                                                theme.control_outline(),
                                                StrokeKind::Inside,
                                            ))
                                        }
                                        Self::SoftBordered => {
                                            egui::Shape::Rect(egui::epaint::RectShape::new(
                                                rect,
                                                radii.radius_md,
                                                elevated,
                                                subtle,
                                                StrokeKind::Inside,
                                            ))
                                        }
                                        Self::EnclosedTabs => {
                                            egui::Shape::Rect(egui::epaint::RectShape::new(
                                                rect,
                                                enclosed_corners,
                                                enclosed,
                                                theme.control_outline(),
                                                StrokeKind::Inside,
                                            ))
                                        }
                                    };
                                    ui.painter().set(indicator, shape);
                                }
                                event
                            })
                            .inner
                        })
                        .inner
                })
                .inner
        })
        .inner
    }
}

fn close_button(ui: &mut Ui, tokens: UiTokens, label: &str) -> Response {
    crate::icon_button_with_sense(
        ui,
        tokens.density.row_height().min(22.0),
        None,
        None,
        egui::Sense::CLICK,
        |ui, rect, ink| {
            #[cfg(feature = "icons")]
            if crate::icons::ControlIcon::Close.draw_override(ui, rect, ink) {
                return;
            }
            for sign in [-1.0, 1.0] {
                let delta = vec2(3.0, 3.0 * sign);
                ui.painter().line_segment(
                    [rect.center() - delta, rect.center() + delta],
                    Stroke::new(1.25, ink),
                );
            }
        },
    )
    .accessible_name(label)
    .on_hover_text(label)
}

#[cfg(test)]
#[test]
fn hovering_the_destination_does_not_paint_a_second_selected_tab() {
    let ctx = egui::Context::default();
    let theme = crate::theme::Theme::DARK;
    let tokens = UiTokens {
        theme,
        density: crate::Density::Compact,
    };
    let frame = |active, time, pointer: Option<egui::Pos2>| {
        let output = ctx.run_ui(
            egui::RawInput {
                time: Some(time),
                events: pointer.into_iter().map(egui::Event::PointerMoved).collect(),
                ..Default::default()
            },
            |ui| {
                TabStyle::TonalPill.show(
                    ui,
                    Id::unique("moving-tab"),
                    tokens,
                    active,
                    ["First", "Destination"]
                        .into_iter()
                        .enumerate()
                        .map(|(id, label)| Tab {
                            id,
                            label,
                            badge: None,
                            icon: None,
                            close_label: None,
                        }),
                );
            },
        );
        let shapes = output.shapes.clone();
        output.drop_without_applying_deltas();
        shapes
    };
    let initial = frame(0, 0.0, None::<egui::Pos2>);
    let destination = orange_testkit::ui::text_center(&initial, "Destination").unwrap();
    let selection = theme
        .layer(SurfaceLayer::Elevated)
        .lerp_to_gamma(theme.primary, 0.24);
    let transition = frame(1, 0.01, Some(destination));
    assert!(
        transition
            .iter()
            .any(|shape| matches!(&shape.shape, egui::Shape::Rect(rect)
        if rect.fill == selection && !rect.rect.contains(destination)))
    );
    assert!(!transition.iter().any(|shape| matches!(&shape.shape, egui::Shape::Rect(rect)
        if rect.fill.is_opaque() && rect.rect.contains(destination) && rect.rect.width() < destination.x)));
}

#[cfg(test)]
#[test]
fn tab_styles_keep_their_own_active_shape() {
    for style in [
        TabStyle::TonalPill,
        TabStyle::SoftBordered,
        TabStyle::UnderlineTabs,
        TabStyle::EnclosedTabs,
    ] {
        let ctx = egui::Context::default();
        let mut active = None;
        let output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let tokens = UiTokens::for_surface(ui, crate::Surface::Panel);
            let theme = tokens.theme;
            let radii = theme.radii();
            let elevated = theme.layer(SurfaceLayer::Elevated);
            active = Some(match style {
                TabStyle::TonalPill => (
                    elevated.lerp_to_gamma(theme.primary, 0.24),
                    egui::CornerRadius::same(radii.radius_pill),
                    false,
                ),
                TabStyle::SoftBordered => {
                    (elevated, egui::CornerRadius::same(radii.radius_md), true)
                }
                TabStyle::UnderlineTabs => (theme.primary, egui::CornerRadius::same(2), false),
                TabStyle::EnclosedTabs => (
                    elevated.lerp_to_gamma(theme.primary, 0.12),
                    egui::CornerRadius {
                        nw: radii.radius_md,
                        ne: radii.radius_md,
                        sw: 0,
                        se: 0,
                    },
                    false,
                ),
            });
            style.show(
                ui,
                Id::unique("style"),
                tokens,
                0,
                [Tab {
                    id: 0,
                    label: "Tracks",
                    badge: None,
                    icon: None,
                    close_label: None,
                }],
            );
        });
        let (fill, radius, bordered) = active.unwrap();
        assert!(
            output.shapes.iter().any(|shape| {
                matches!(&shape.shape, egui::Shape::Rect(rect)
                    if rect.fill == fill
                        && rect.corner_radius == radius
                        && rect.stroke.is_empty() != bordered)
            }),
            "{style:?}"
        );
        output.drop_without_applying_deltas();
    }
}

#[cfg(test)]
#[test]
fn tab_labels_share_a_baseline_and_extra_tabs_keep_the_same_height() {
    for style in [
        TabStyle::TonalPill,
        TabStyle::SoftBordered,
        TabStyle::UnderlineTabs,
        TabStyle::EnclosedTabs,
    ] {
        for density in [crate::Density::Compact, crate::Density::Comfy] {
            let draw = |count| {
                let ctx = egui::Context::default();
                let mut height = 0.0;
                let output = ctx.run_ui(egui::RawInput::default(), |ui| {
                    let tokens = UiTokens {
                        theme: crate::theme::Theme::DARK,
                        density,
                    };
                    let top = ui.next_widget_position().y;
                    style.show(
                        ui,
                        Id::unique("baseline"),
                        tokens,
                        0,
                        ["Mix", "Takes", "Inspector"]
                            .into_iter()
                            .take(count)
                            .enumerate()
                            .map(|(id, label)| Tab {
                                id,
                                label,
                                badge: (id == 1).then_some("4"),
                                icon: (id == 0).then(|| Atom::paint(vec2(14.0, 14.0), |_, _| {})),
                                close_label: (id == 2).then_some("Close Inspector"),
                            }),
                    );
                    height = ui.next_widget_position().y - top;
                });
                let labels: Vec<_> = output
                    .shapes
                    .iter()
                    .filter_map(|shape| match &shape.shape {
                        egui::Shape::Text(text)
                            if ["Mix", "Takes", "Inspector"].contains(&text.galley.text()) =>
                        {
                            Some(text.pos.y)
                        }
                        _ => None,
                    })
                    .collect();
                output.drop_without_applying_deltas();
                (height, labels)
            };
            let (one, _) = draw(1);
            let (many, labels) = draw(3);
            assert_eq!(labels.len(), 3);
            assert!(
                (one - many).abs() < 1.0,
                "{style:?} {density:?}: {one} vs {many}"
            );
            assert!(
                labels.iter().all(|y| (y - labels[0]).abs() < 1.0),
                "{style:?} {density:?}: {labels:?}"
            );
        }
    }
}
