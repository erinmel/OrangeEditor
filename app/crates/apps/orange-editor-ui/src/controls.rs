//! Editor defaults for the reusable egui controls.
use crate::i18n::t;
use orange_ui_controls::icons::ControlIcon;

pub use orange_ui_controls::{
    Action, ButtonGeometry, ButtonSpec, ButtonStyle, ButtonTone, ControlState, Dropdown, Surface,
    button, consume_plain_keys, outline_button,
};

pub(crate) fn dialog_actions(
    ui: &mut egui::Ui,
    role: Action,
    enabled: bool,
    confirm: egui::Button<'_>,
) -> (egui::Response, egui::Response) {
    orange_ui_controls::dialog_actions(ui, t("cancel"), confirm, role, enabled)
}

/// Draws a search field with the editor's localized clear action and icon set.
/// Returns the text field response, including changes from the clear action.
pub fn search(ui: &mut egui::Ui, salt: &str, query: &mut String, hint: &str) -> egui::Response {
    orange_ui_controls::search(
        ui,
        salt,
        query,
        hint,
        ControlIcon::Search.atom(),
        t("clear-search"),
        None,
    )
}
