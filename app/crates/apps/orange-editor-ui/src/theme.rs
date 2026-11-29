//! Optional desktop styling. Embedding hosts retain control of their own theme.
pub use orange_ui_controls::apply_desktop_style as apply;

pub(crate) fn apply_preference(
    ctx: &egui::Context,
    preference: egui::ThemePreference,
    high_contrast: bool,
) {
    use orange_ui_controls::ThemeMode;

    let mode = match preference {
        egui::ThemePreference::System => ThemeMode::System,
        egui::ThemePreference::Light => ThemeMode::Light,
        egui::ThemePreference::Dark => ThemeMode::Dark,
    };
    orange_ui_controls::apply_desktop_theme(ctx, mode, high_contrast);
}
