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

/// Scrolls a dock or settings list with a fixed gutter and a thumb that reveals on hover.
pub(crate) fn scroll_list<R>(
    ui: &mut egui::Ui,
    id: &'static str,
    contents: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    use orange_ui_controls::scroll_view::{Layout, ScrollView, ScrollViewOptions, Visibility};

    ScrollView {
        layout: Layout::ReservedGutter,
        ..Default::default()
    }
    .show_with_options(
        ui,
        orange_ui_controls::UiTokens::resolve(ui.ctx()),
        egui::ScrollArea::vertical().id_salt(id),
        ScrollViewOptions {
            visibility: Visibility::OnHover,
            middle_autoscroll: false,
        },
        contents,
    )
    .inner
}
