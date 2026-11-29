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
        let theme = tokens.theme;
        let border = match self {
            Self::SoftBordered => theme.control_border(),
            _ => theme.container_border(),
        };
        let fill = match self {
            Self::UnderlineTabs => egui::Color32::TRANSPARENT,
            _ => theme.layer(SurfaceLayer::Control),
        };
        ui.push_id(id, |ui| {
            egui::Frame::new()
                .fill(fill)
                .stroke(border)
                .corner_radius(theme.radii().radius_lg)
                .inner_margin(3.0)
                .show(ui, |ui| {
                    egui::ScrollArea::horizontal()
                        .auto_shrink([true; 2])
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                let indicator = ui.painter().add(egui::Shape::Noop);
                                let mut active = None;
                                let mut event = None;
                                for tab in tabs {
                                    let group = ui
                                        .push_id(tab.id, |ui| {
                                            ui.horizontal(|ui| {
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
                                                let tab_button = ui.add(
                                                    Button::new(atoms).frame(false).min_size(vec2(
                                                        0.0,
                                                        tokens.density.row_height(),
                                                    )),
                                                );
                                                if tab_button.gained_focus() || tab_button.clicked()
                                                {
                                                    tab_button.scroll_to_me(None);
                                                }
                                                let tab_button =
                                                    tab_button.on_hover_text(tab.label);
                                                tab_button.widget_info(|| {
                                                    egui::WidgetInfo::selected(
                                                        egui::Role::Tab,
                                                        tab_button.enabled(),
                                                        tab.id == current,
                                                        tab.label,
                                                    )
                                                });
                                                theme.focus(ui, &tab_button);
                                                if tab_button.clicked() {
                                                    event = Some(TabEvent::Select(tab.id));
                                                }
                                                if let Some(label) = tab.close_label {
                                                    let response = close_button(ui, tokens, label);
                                                    if response.clicked() {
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
                                if let Some(target) = active {
                                    let config = AnimationConfig::from_ui(ui);
                                    let anchor = ui.min_rect().left();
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
                                        _ => egui::Shape::Rect(egui::epaint::RectShape::new(
                                            rect,
                                            if self == Self::TonalPill {
                                                theme.radii().radius_pill
                                            } else {
                                                theme.radii().radius_lg
                                            },
                                            theme
                                                .layer(SurfaceLayer::Elevated)
                                                .lerp_to_gamma(theme.primary, 0.14),
                                            if self == Self::SoftBordered {
                                                theme.control_border()
                                            } else {
                                                theme.container_border()
                                            },
                                            StrokeKind::Inside,
                                        )),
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
    crate::icon_button(
        ui,
        tokens.density.row_height().min(22.0),
        None,
        None,
        |ui, rect, ink| {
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
