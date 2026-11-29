//! Spacing items shared by the command toolbar and the dock icon rails.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Spacing {
    Fixed,
    Flexible,
    Divider,
}

impl Spacing {
    pub(super) const ALL: [Self; 3] = [Self::Fixed, Self::Flexible, Self::Divider];

    pub(super) fn key(self) -> &'static str {
        match self {
            Self::Fixed => "toolbar-fixed-spacer",
            Self::Flexible => "toolbar-flex-spacer",
            Self::Divider => "toolbar-divider",
        }
    }

    pub(super) fn add_key(self) -> &'static str {
        match self {
            Self::Fixed => "bar-add-fixed-spacer",
            Self::Flexible => "bar-add-flexible-spacer",
            Self::Divider => "bar-add-separator",
        }
    }

    pub(super) fn read(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.key() == key)
    }

    pub(super) fn extent(self, flexible: f32) -> f32 {
        match self {
            Self::Fixed => 16.0,
            Self::Flexible => flexible,
            Self::Divider => 12.0,
        }
    }

    pub(super) fn paint(self, ui: &egui::Ui, rect: egui::Rect, horizontal_bar: bool) {
        use orange_ui_controls::navigation::Grip;

        let (along, cross) = if horizontal_bar {
            (Grip::Horizontal, Grip::Vertical)
        } else {
            (Grip::Vertical, Grip::Horizontal)
        };
        let direction = if horizontal_bar {
            egui::Vec2::X
        } else {
            egui::Vec2::Y
        };
        let painter = ui.painter_at(rect);
        let center = rect.center();
        let ink = ui.visuals().weak_text_color();
        match self {
            Self::Divider => {
                let size = egui::Vec2::splat(14.0) - direction * 11.0;
                cross.paint(
                    &painter,
                    egui::Rect::from_center_size(center, size),
                    egui::Stroke::new(1.5, ink.gamma_multiply(0.58)),
                );
            }
            Self::Fixed => {
                let size = egui::Vec2::splat(3.0) + direction * 4.0;
                along.paint(
                    &painter,
                    egui::Rect::from_center_size(center, size),
                    egui::Stroke::new(2.0, ink.gamma_multiply(0.48)),
                );
            }
            Self::Flexible if direction.dot(rect.size()) >= 9.0 => {
                for offset in [-3.0, 0.0, 3.0] {
                    painter.circle_filled(
                        center + direction * offset,
                        0.9,
                        ink.gamma_multiply(0.48),
                    );
                }
            }
            Self::Flexible => {}
        }
    }
}
