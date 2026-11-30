//! Optional desktop styling. Embedding hosts retain control of their own theme.
pub use orange_ui_controls::apply_desktop_style as apply;

impl crate::Editor {
    pub(crate) fn apply_appearance(&self, ctx: &egui::Context) {
        use orange_ui_controls::ThemeMode;

        let preference = self
            .preferred_theme
            .unwrap_or_else(|| ctx.options(|options| options.theme_preference));
        let mode = self.theme_preset.map_or_else(
            || match preference {
                egui::ThemePreference::System => ThemeMode::System,
                egui::ThemePreference::Light => ThemeMode::Light,
                egui::ThemePreference::Dark => ThemeMode::Dark,
            },
            |preset| ThemeMode::Custom(preset.theme()),
        );
        orange_ui_controls::apply_desktop_theme(ctx, mode, self.high_contrast);
    }
}
