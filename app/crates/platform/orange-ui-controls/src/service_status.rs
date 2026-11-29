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
            Self::Connected => theme.tip,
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
    let tokens = UiTokens::for_surface(ui, Surface::Panel);
    ui.push_id(id, |ui| {
        let response = button_with(
            ui,
            Surface::Panel,
            ButtonSpec::new(ButtonStyle::Tonal, ButtonTone::Secondary)
                .geometry(ButtonGeometry::PILL),
            Button::new((summary.dot(tokens), label)),
        );
        overlay::show(ui, &response, id.with("services"), Some(212.0), |ui| {
            ui.set_width(212.0);
            for (index, service) in services.iter().enumerate() {
                ui.push_id(index, |ui| {
                    ui.horizontal(|ui| {
                        let (dot, _) =
                            ui.allocate_exact_size(Vec2::splat(13.0), egui::Sense::hover());
                        ui.painter()
                            .circle_filled(dot.center(), 3.2, service.status.ink(tokens));
                        ui.vertical(|ui| {
                            ui.strong(service.name);
                            ui.weak(service.detail);
                        });
                        let trigger = ui
                            .button("…")
                            .accessible_name(actions_label)
                            .on_hover_text(actions_label);
                        overlay::show(
                            ui,
                            &trigger,
                            id.with(("service-actions", index)),
                            Some(130.0),
                            |ui| actions(ui, index),
                        );
                    });
                });
            }
        });
        response
    })
    .inner
}
