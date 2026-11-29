//! Service status display. Hosts own the connection state, labels and actions.
use egui::{Atom, Button, Id, Response, Ui, Vec2};

use crate::{
    ButtonGeometry, ButtonSpec, ButtonStyle, ButtonTone, Surface, UiTokens, button_with, overlay,
};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Status {
    Connected,
    Degraded,
    Disconnected,
    #[default]
    Idle,
}

impl Status {
    fn ink(self, tokens: UiTokens) -> egui::Color32 {
        let theme = tokens.theme;
        match self {
            Self::Connected => theme.success(),
            Self::Degraded => theme.warning,
            Self::Disconnected => theme.danger,
            Self::Idle => theme.text_muted,
        }
    }

    fn dot(self, tokens: UiTokens) -> Atom<'static> {
        let ink = self.ink(tokens);
        Atom::paint(Vec2::splat(13.0), move |ui, args| {
            let at = args.rect.center();
            ui.painter()
                .circle_filled(at, 5.5, ink.gamma_multiply(0.24));
            ui.painter().circle_filled(at, 3.2, ink);
        })
    }
}

#[derive(Debug)]
pub struct ServiceRow<'a> {
    pub name: &'a str,
    pub detail: &'a str,
    pub status: Status,
}

pub fn dropdown(
    ui: &mut Ui,
    id: Id,
    label: &str,
    summary: Status,
    services: &[ServiceRow<'_>],
    actions_label: &str,
    mut actions: impl FnMut(&mut Ui, usize),
) -> Response {
    dropdown_with_actions(ui, id, label, summary, services, |ui, index| {
        let trigger = ui.button(actions_label);
        overlay::show(
            ui,
            &trigger,
            id.with(("service-actions", index)),
            Some(132.0),
            |ui| {
                actions(ui, index);
            },
        );
    })
}

/// Connected-service summary with a caller-supplied inline action row for each service.
pub fn dropdown_with_actions(
    ui: &mut Ui,
    id: Id,
    label: &str,
    summary: Status,
    services: &[ServiceRow<'_>],
    mut actions: impl FnMut(&mut Ui, usize),
) -> Response {
    let tokens = UiTokens::for_surface(ui, Surface::Panel);
    ui.push_id(id, |ui| {
        let response = button_with(
            ui,
            Surface::Panel,
            ButtonSpec::new(ButtonStyle::Tonal, ButtonTone::Secondary)
                .geometry(ButtonGeometry::PILL),
            Button::new((summary.dot(tokens), format!("{label}  ▾"))),
        );
        let width = (ui.ctx().content_rect().width() - 32.0).clamp(1.0, 296.0);
        overlay::show(ui, &response, id.with("services"), Some(width), |ui| {
            ui.set_width(width);
            let tokens = UiTokens::for_surface(ui, Surface::Dialog);
            for (index, service) in services.iter().enumerate() {
                ui.push_id(index, |ui| {
                    let theme = tokens.theme;
                    let fill = theme.nested_surface(2);
                    egui::Frame::new()
                        .fill(fill)
                        .stroke(theme.container_border())
                        .corner_radius(theme.radii().radius_md)
                        .inner_margin(tokens.density.spacing().sm)
                        .show(ui, |ui| {
                            ui.set_min_width(ui.available_width());
                            ui.horizontal(|ui| {
                                let (dot, _) =
                                    ui.allocate_exact_size(Vec2::splat(13.0), egui::Sense::hover());
                                let ink = crate::theme::ensure_contrast(
                                    service.status.ink(tokens),
                                    fill,
                                    3.0,
                                );
                                ui.painter().circle_filled(dot.center(), 3.2, ink);
                                ui.strong(service.name);
                            });
                            ui.horizontal_wrapped(|ui| {
                                ui.weak(service.detail);
                                actions(ui, index);
                            });
                        });
                });
            }
        });
        response
    })
    .inner
}
