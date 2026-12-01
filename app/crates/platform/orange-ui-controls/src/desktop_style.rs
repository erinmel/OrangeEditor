//! Optional desktop styling. Embedding hosts retain control of their own theme.
use crate::{Density, ThemeMode, UiTokens};

pub fn apply_desktop_style(ctx: &egui::Context) {
    apply_desktop_contrast(ctx, false);
}

/// Applies the desktop palette without changing the host's appearance preference.
pub fn apply_desktop_contrast(ctx: &egui::Context, high_contrast: bool) {
    let mode = match ctx.options(|options| options.theme_preference) {
        egui::ThemePreference::System => ThemeMode::System,
        egui::ThemePreference::Light => ThemeMode::Light,
        egui::ThemePreference::Dark => ThemeMode::Dark,
    };
    apply_desktop_theme(ctx, mode, high_contrast);
}

/// Installs the desktop palette and updates native egui widgets in both appearances.
pub fn apply_desktop_theme(ctx: &egui::Context, mode: ThemeMode, high_contrast: bool) {
    UiTokens::install_desktop(ctx, mode, high_contrast);
    for appearance in [egui::Theme::Dark, egui::Theme::Light] {
        // Keep both OS appearances ready, even when the current preference is fixed.
        let palette_mode = match mode {
            ThemeMode::Light | ThemeMode::Dark => ThemeMode::System,
            _ => mode,
        };
        let tokens = UiTokens::for_appearance(ctx, palette_mode, Density::Compact, appearance);
        let mut style = (*ctx.style_of(appearance)).clone();
        tokens.apply_style(&mut style);
        style.spacing.interact_size.x = 32.0;
        let scroll = &mut style.spacing.scroll;
        scroll.bar_width = tokens.density.spacing().sm + 1.0;
        scroll.floating_width = scroll.bar_width * 0.7;
        scroll.foreground_color = true;
        scroll.dormant_background_opacity = 0.0;
        scroll.active_background_opacity = 0.0;
        scroll.interact_background_opacity = 0.0;
        if tokens.theme.border_policy == crate::BorderPolicy::HighContrast {
            scroll.dormant_handle_opacity = 1.0;
            scroll.active_handle_opacity = 1.0;
            scroll.interact_handle_opacity = 1.0;
        } else {
            let native = egui::style::ScrollStyle::floating();
            scroll.dormant_handle_opacity = native.dormant_handle_opacity;
            scroll.active_handle_opacity = native.active_handle_opacity;
            scroll.interact_handle_opacity = native.interact_handle_opacity;
        }
        ctx.set_style_of(appearance, style);
    }
}

#[cfg(test)]
#[test]
fn high_contrast_updates_both_appearances_and_can_be_reverted() {
    let ctx = egui::Context::default();
    apply_desktop_style(&ctx);
    let modes = [egui::Theme::Light, egui::Theme::Dark];
    let backgrounds = modes.map(|mode| ctx.style_of(mode).visuals.panel_fill);
    apply_desktop_contrast(&ctx, true);
    for (mode, preset) in modes.into_iter().zip([
        crate::theme::Theme::high_contrast_light(),
        crate::theme::Theme::high_contrast_dark(),
    ]) {
        let style = ctx.style_of(mode);
        assert_eq!(style.visuals.panel_fill, preset.surface);
        assert_eq!(style.visuals.text_color(), preset.text);
        assert_eq!(style.visuals.window_stroke, preset.container_border());
    }
    apply_desktop_contrast(&ctx, false);
    assert_eq!(
        modes.map(|mode| ctx.style_of(mode).visuals.panel_fill),
        backgrounds
    );
}

#[cfg(test)]
#[test]
fn custom_desktop_palette_matches_native_widget_states() {
    use crate::theme::{TEXT_CONTRAST, Theme, contrast};
    let ctx = egui::Context::default();
    apply_desktop_theme(&ctx, ThemeMode::Custom(Theme::BUBBLEGUM), false);
    let style = ctx.style_of(egui::Theme::Light);
    let theme = UiTokens::resolve(&ctx).theme;
    assert_eq!(style.visuals.panel_fill, theme.bg_canvas());
    assert_eq!(style.visuals.window_stroke, theme.container_border());
    assert_eq!(style.visuals.widgets.active.bg_stroke, theme.focus_ring);
    let selection = style.visuals.selection;
    assert!(contrast(selection.stroke.color, selection.bg_fill) >= TEXT_CONTRAST);
    for widget in [
        style.visuals.widgets.inactive,
        style.visuals.widgets.hovered,
        style.visuals.widgets.active,
        style.visuals.widgets.open,
    ] {
        assert!(contrast(widget.fg_stroke.color, widget.bg_fill) >= TEXT_CONTRAST);
    }
}

#[cfg(test)]
#[test]
fn desktop_frames_respect_independent_window_and_menu_radii() {
    let ctx = egui::Context::default();
    apply_desktop_theme(&ctx, ThemeMode::Dark, false);
    ctx.style_mut_of(egui::Theme::Dark, |style| {
        style.visuals.window_corner_radius = 7.into();
        style.visuals.menu_corner_radius = 3.into();
    });
    ctx.run_ui(Default::default(), |ui| {
        assert_eq!(crate::dialog_frame(ui.ctx()).corner_radius, 7.into());
        assert_eq!(crate::popup_frame(ui).corner_radius, 3.into());
    })
    .drop_without_applying_deltas();
}
