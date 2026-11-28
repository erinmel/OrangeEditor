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
        let center = rect.center();
        let half = if horizontal_bar {
            egui::vec2(0.0, 6.0)
        } else {
            egui::vec2(6.0, 0.0)
        };
        let along = if horizontal_bar {
            egui::Vec2::X
        } else {
            egui::Vec2::Y
        };
        let cross = if horizontal_bar {
            rect.width()
        } else {
            rect.height()
        };
        let strength = if self == Self::Divider { 0.5 } else { 0.22 };
        let color = ui.visuals().weak_text_color().gamma_multiply(strength);
        if self == Self::Divider {
            ui.painter().line_segment(
                [center - half, center + half],
                egui::Stroke::new(1.0, color),
            );
        } else if cross >= 5.0 {
            let length = if self == Self::Flexible { 3.0 } else { 2.0 };
            ui.painter().line_segment(
                [center - along * length, center + along * length],
                egui::Stroke::new(1.0, color),
            );
        }
    }
}
