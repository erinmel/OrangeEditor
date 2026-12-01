use egui::{Color32, Context, Id, Rect, Sense, Shadow, Stroke, ThemePreference, Ui, vec2};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Density {
    #[default]
    Compact,
    Comfy,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpacingScale {
    pub xs: f32,
    pub sm: f32,
    pub md: f32,
    pub lg: f32,
    pub xl: f32,
}

impl Density {
    pub const fn row_height(self) -> f32 {
        match self {
            Self::Compact => 24.0,
            Self::Comfy => 36.0,
        }
    }
    pub const fn spacing(self) -> SpacingScale {
        let unit = match self {
            Self::Compact => 2.0,
            Self::Comfy => 3.0,
        };
        SpacingScale {
            xs: unit,
            sm: 2.0 * unit,
            md: 4.0 * unit,
            lg: 6.0 * unit,
            xl: 8.0 * unit,
        }
    }

    pub(super) fn apply_style(self, style: &mut egui::Style) {
        let s = self.spacing();
        // Small carries field names and captions over controls, so it stays
        // readable rather than egui's 9 point default.
        let (small, body, heading) = match self {
            Self::Compact => (11.0, 13.0, 15.0),
            Self::Comfy => (12.5, 15.0, 18.0),
        };
        style.spacing.item_spacing = vec2(s.sm, s.sm);
        style.spacing.button_padding = vec2(s.md, s.xs);
        style.spacing.interact_size.y = self.row_height();
        for (key, size) in [
            (egui::TextStyle::Small, small),
            (egui::TextStyle::Body, body),
            (egui::TextStyle::Button, body),
            (egui::TextStyle::Heading, heading),
        ] {
            style
                .text_styles
                .entry(key)
                .and_modify(|font| font.size = size);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    pub border_policy: BorderPolicy,
    pub container_policy_override: Option<BorderPolicy>,
    pub control_outlines: bool,
    pub radius_override: Option<RadiusTokens>,
    pub dark: bool,
    pub primary: Color32,
    pub on_primary: Color32,
    pub surface: Color32,
    pub surface_elevated: Color32,
    pub text: Color32,
    pub text_muted: Color32,
    pub divider: Color32,
    pub border: Stroke,
    pub border_strong: Stroke,
    pub focus_ring: Stroke,
    pub info: Color32,
    pub tip: Color32,
    pub warning: Color32,
    pub danger: Color32,
    pub radius: u8,
    pub elevation: Shadow,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum BorderPolicy {
    #[default]
    TonalIslands,
    HighContrast,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SurfaceLayer {
    Base,
    Raised,
    /// The graph workspace surface, matching dock tool panels.
    Canvas,
    Panel,
    Control,
    Elevated,
    Overlay,
}

/// Shape roles shared by controls, cards, overlays and pill affordances.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RadiusTokens {
    pub radius_sm: u8,
    pub radius_md: u8,
    pub radius_lg: u8,
    pub radius_pill: u8,
}

const fn rgb(rgb: u32) -> Color32 {
    Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

const fn stroke(width: f32, color: u32) -> Stroke {
    Stroke {
        width,
        color: rgb(color),
    }
}

impl Theme {
    /// Returns the tonal fill at a nesting depth of 0 (canvas) through 3.
    /// Deeper containers reuse the last level.
    pub fn nested_surface(self, level: usize) -> Color32 {
        let level = level.min(3);
        if self.dark || self.border_policy == BorderPolicy::HighContrast {
            if level == 0 {
                self.surface
            } else {
                self.surface_elevated
                    .lerp_to_gamma(self.text, (level - 1) as f32 * 0.055)
            }
        } else {
            self.surface.lerp_to_gamma(self.text, level as f32 * 0.055)
        }
    }

    pub fn layer(self, layer: SurfaceLayer) -> Color32 {
        match layer {
            SurfaceLayer::Base => self.surface,
            SurfaceLayer::Canvas => self.surface_elevated,
            SurfaceLayer::Panel | SurfaceLayer::Raised => self.surface_elevated,
            SurfaceLayer::Control => self.bg_input(),
            SurfaceLayer::Elevated => self.bg_elevated(),
            SurfaceLayer::Overlay => self.surface_elevated.lerp_to_gamma(self.text, 0.09),
        }
    }

    pub fn radii(self) -> RadiusTokens {
        self.radius_override.unwrap_or(RadiusTokens {
            radius_sm: self.radius.saturating_sub(6),
            radius_md: self.radius.saturating_sub(4),
            radius_lg: self.radius,
            radius_pill: u8::MAX,
        })
    }

    /// Optional framing for ordinary controls. Explicit Outline uses control_border.
    pub fn control_outline(self) -> Stroke {
        if self.control_outlines || self.border_policy == BorderPolicy::HighContrast {
            self.control_border()
        } else {
            Stroke::NONE
        }
    }

    pub fn container_border(self) -> Stroke {
        match self.container_policy() {
            BorderPolicy::TonalIslands => Stroke::NONE,
            BorderPolicy::HighContrast => Stroke::new(1.75, self.border_strong.color),
        }
    }

    pub fn container_policy(self) -> BorderPolicy {
        self.container_policy_override.unwrap_or(self.border_policy)
    }

    pub const fn bg_canvas(self) -> Color32 {
        self.surface
    }
    pub const fn bg_surface(self) -> Color32 {
        self.surface_elevated
    }
    pub fn bg_elevated(self) -> Color32 {
        self.surface_elevated.lerp_to_gamma(self.text, 0.05)
    }
    pub fn bg_input(self) -> Color32 {
        self.surface_elevated.lerp_to_gamma(self.surface, 0.65)
    }

    pub fn control_border(self) -> Stroke {
        let fill = if self.dark {
            self.surface_elevated
        } else {
            self.bg_input()
        };
        Stroke::new(
            match self.border_policy {
                BorderPolicy::TonalIslands => 1.0,
                BorderPolicy::HighContrast => 1.75,
            },
            ensure_contrast(self.border_strong.color, fill, UI_CONTRAST),
        )
    }
    pub const fn border_subtle(self) -> Stroke {
        self.border
    }
    pub const fn accent_primary(self) -> Color32 {
        self.primary
    }
    pub const fn text_primary(self) -> Color32 {
        self.text
    }
    pub const fn success(self) -> Color32 {
        self.tip
    }

    /// The palette colour of a semantic tone.
    pub const fn tone(self, tone: Tone) -> Color32 {
        match tone {
            Tone::Neutral => self.text_muted,
            Tone::Info => self.info,
            Tone::Success => self.success(),
            Tone::Warning => self.warning,
            Tone::Danger => self.danger,
        }
    }

    /// Broadcast meter inks preserve the green, amber and red reading order
    /// across themes, including palettes with a non-green success accent.
    pub const fn meter_zone_inks(self) -> [Color32; 3] {
        if self.dark {
            [rgb(0x33D36F), rgb(0xF4CF41), rgb(0xFF5465)]
        } else {
            [rgb(0x148543), rgb(0xA76E00), rgb(0xC42634)]
        }
    }

    pub const DARK: Self = Self {
        border_policy: BorderPolicy::TonalIslands,
        container_policy_override: None,
        control_outlines: false,
        radius_override: None,
        dark: true,
        primary: rgb(0xFF972F),
        on_primary: rgb(0x1C1F25),
        surface: rgb(0x1C1F25),
        surface_elevated: rgb(0x282D36),
        text: rgb(0xF5F4F7),
        text_muted: rgb(0xB7BFCC),
        divider: rgb(0x525B6A),
        border: stroke(1.0, 0x525B6A),
        border_strong: stroke(1.0, 0xA6ADBA),
        focus_ring: stroke(2.0, 0xFF972F),
        info: rgb(0x9BCBFF),
        tip: rgb(0x9DE3B0),
        warning: rgb(0xFFD17D),
        danger: rgb(0xFFABAD),
        radius: 10,
        elevation: Shadow {
            offset: [0, 2],
            blur: 8,
            spread: 0,
            color: Color32::from_black_alpha(65),
        },
    };
    pub const LIGHT: Self = Self {
        dark: false,
        primary: rgb(0xE87518),
        on_primary: rgb(0x1C1F25),
        surface: rgb(0xF4F1EC),
        surface_elevated: Color32::WHITE,
        text: rgb(0x20252B),
        text_muted: rgb(0x505861),
        divider: rgb(0xD0C5BC),
        border: stroke(1.0, 0xD0C5BC),
        border_strong: stroke(1.0, 0x786A62),
        focus_ring: stroke(2.0, 0xC25000),
        info: rgb(0x175286),
        tip: rgb(0x1F6640),
        warning: rgb(0x7B4B06),
        danger: rgb(0x9C2338),
        ..Self::DARK
    };
    pub const MONOKAI: Self = Self {
        primary: rgb(0xA6E22E),
        on_primary: rgb(0x272822),
        surface: rgb(0x272822),
        surface_elevated: rgb(0x34352D),
        text: rgb(0xF8F8F2),
        text_muted: rgb(0xC7C7BA),
        divider: rgb(0x656659),
        border: stroke(1.0, 0x656659),
        focus_ring: stroke(2.0, 0xA6E22E),
        info: rgb(0x66D9EF),
        tip: rgb(0xA6E22E),
        warning: rgb(0xE6DB74),
        danger: rgb(0xFF9CB9),
        ..Self::DARK
    };
    /// Original cool-green palette using the standard dark semantic inks.
    pub const SPRUCE: Self = Self {
        primary: rgb(0x8EE1BB),
        on_primary: rgb(0x123126),
        surface: rgb(0x182923),
        surface_elevated: rgb(0x22382E),
        border_strong: stroke(1.0, 0x86AA97),
        focus_ring: stroke(2.0, 0x8EE1BB),
        ..Self::DARK
    };

    /// Original warm-paper palette using the standard light semantic inks.
    pub const PARCHMENT: Self = Self {
        primary: rgb(0x754222),
        on_primary: Color32::WHITE,
        surface: rgb(0xF5EFE3),
        surface_elevated: rgb(0xFFF9EE),
        border_strong: stroke(1.0, 0x806E58),
        focus_ring: stroke(2.0, 0x754222),
        ..Self::LIGHT
    };

    pub const BUBBLEGUM: Self = Self {
        primary: rgb(0xA02D69),
        on_primary: Color32::WHITE,
        surface: rgb(0xFCE8F3),
        surface_elevated: rgb(0xFFF6FB),
        divider: rgb(0xD8A8C1),
        text: rgb(0x361D2D),
        text_muted: rgb(0x69475D),
        border: stroke(1.0, 0xD8A8C1),
        focus_ring: stroke(2.0, 0xA02D69),
        info: rgb(0x594190),
        radius: 14,
        ..Self::LIGHT
    };

    pub const MIDNIGHT_CONTRAST: Self = Self {
        surface: rgb(0x061124),
        surface_elevated: rgb(0x152034),
        primary: rgb(0x96E8FF),
        focus_ring: stroke(2.0, 0x96E8FF),
        ..Self::high_contrast_dark()
    };

    /// Cool slate surfaces with a blue selection accent.
    pub const HARBOR: Self = Self {
        primary: rgb(0xA0CDFF),
        on_primary: rgb(0x102844),
        surface: rgb(0x182534),
        surface_elevated: rgb(0x24364B),
        text: rgb(0xEEF5FF),
        text_muted: rgb(0xB5C7DD),
        divider: rgb(0x52677F),
        border: stroke(1.0, 0x52677F),
        border_strong: stroke(1.0, 0x8BA4C0),
        focus_ring: stroke(2.0, 0xA0CDFF),
        ..Self::DARK
    };

    /// A cool light canvas with a teal selection accent.
    pub const PORCELAIN: Self = Self {
        primary: rgb(0x165F63),
        on_primary: Color32::WHITE,
        surface: rgb(0xEDF5F4),
        surface_elevated: rgb(0xFAFFFE),
        text: rgb(0x182B2D),
        text_muted: rgb(0x455D60),
        divider: rgb(0xB7CCCD),
        border: stroke(1.0, 0xB7CCCD),
        border_strong: stroke(1.0, 0x597477),
        focus_ring: stroke(2.0, 0x165F63),
        ..Self::LIGHT
    };

    pub const fn high_contrast_dark() -> Self {
        Self {
            border_policy: BorderPolicy::HighContrast,
            primary: rgb(0xFFDF62),
            on_primary: Color32::BLACK,
            surface: Color32::BLACK,
            surface_elevated: rgb(0x151515),
            text: Color32::WHITE,
            text_muted: rgb(0xCACACA),
            divider: Color32::WHITE,
            border: stroke(1.0, 0xFFFFFF),
            border_strong: stroke(1.0, 0xFFFFFF),
            focus_ring: stroke(2.0, 0xFFDF62),
            info: rgb(0x8FDCFF),
            tip: rgb(0xA0FFAA),
            warning: rgb(0xFFDF62),
            danger: rgb(0xFFB2BD),
            elevation: Shadow::NONE,
            ..Self::DARK
        }
    }

    pub const fn high_contrast_light() -> Self {
        Self {
            border_policy: BorderPolicy::HighContrast,
            primary: rgb(0x182060),
            on_primary: Color32::WHITE,
            surface: Color32::WHITE,
            surface_elevated: rgb(0xF0F0F0),
            text: Color32::BLACK,
            text_muted: rgb(0x424242),
            divider: Color32::BLACK,
            border: stroke(1.0, 0x000000),
            border_strong: stroke(1.0, 0x000000),
            focus_ring: stroke(2.0, 0x242278),
            info: rgb(0x16405C),
            tip: rgb(0x16472C),
            warning: rgb(0x4D3500),
            danger: rgb(0x710D25),
            elevation: Shadow::NONE,
            ..Self::LIGHT
        }
    }

    pub(crate) fn focus(self, ui: &Ui, response: &egui::Response) {
        if response.has_focus() {
            ui.painter().rect_stroke(
                response.rect,
                self.radii().radius_md,
                self.focus_ring,
                egui::StrokeKind::Inside,
            );
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum ThemeMode {
    #[default]
    System,
    Light,
    Dark,
    HighContrastLight,
    HighContrastDark,
    Custom(Theme),
}

/// A shipped palette with a stable key suitable for host preferences.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThemePreset {
    key: &'static str,
    name: &'static str,
    theme: Theme,
}

impl ThemePreset {
    pub const ALL: [Self; 11] = [
        Self::new("light", "Light", Theme::LIGHT),
        Self::new("dark", "Dark", Theme::DARK),
        Self::new(
            "high-contrast-light",
            "High Contrast Light",
            Theme::high_contrast_light(),
        ),
        Self::new(
            "high-contrast-dark",
            "High Contrast Dark",
            Theme::high_contrast_dark(),
        ),
        Self::new("monokai", "Monokai", Theme::MONOKAI),
        Self::new("spruce", "Spruce", Theme::SPRUCE),
        Self::new("parchment", "Parchment", Theme::PARCHMENT),
        Self::new("bubblegum", "Bubblegum", Theme::BUBBLEGUM),
        Self::new(
            "midnight-contrast",
            "Midnight Contrast",
            Theme::MIDNIGHT_CONTRAST,
        ),
        Self::new("harbor", "Harbor", Theme::HARBOR),
        Self::new("porcelain", "Porcelain", Theme::PORCELAIN),
    ];

    const fn new(key: &'static str, name: &'static str, theme: Theme) -> Self {
        Self { key, name, theme }
    }

    pub const fn key(self) -> &'static str {
        self.key
    }

    /// The palette's display name. Hosts can localize fixed UI labels around it.
    pub const fn name(self) -> &'static str {
        self.name
    }

    pub const fn theme(self) -> Theme {
        self.theme
    }

    pub fn by_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|preset| preset.key() == key)
    }

    /// Presets beyond the default light, dark and high-contrast appearances.
    pub fn named() -> impl Iterator<Item = Self> {
        Self::ALL.into_iter().filter(|preset| {
            !matches!(
                preset.key(),
                "light" | "dark" | "high-contrast-light" | "high-contrast-dark"
            )
        })
    }
}

#[derive(Clone, Copy, Debug)]
pub struct UiTokens {
    pub theme: Theme,
    pub density: Density,
}

impl UiTokens {
    pub(crate) fn configured(ctx: &Context) -> bool {
        ctx.data(|data| data.get_temp::<(ThemeMode, Density)>(Self::id()))
            .is_some()
    }

    /// Uses the installed palette, or derives tokens from the current host surface.
    pub fn for_surface(ui: &Ui, surface: crate::Surface) -> Self {
        if let Some(tokens) = Self::installed(ui.ctx()) {
            return tokens;
        }
        let existing = crate::ControlColors::of(ui);
        let base = if ui.visuals().dark_mode {
            Theme::DARK
        } else {
            Theme::LIGHT
        };
        Self {
            theme: Theme {
                surface: existing.background(surface),
                surface_elevated: existing.inset,
                primary: existing.primary,
                on_primary: existing.on_primary,
                text: existing.text,
                text_muted: existing.muted_text,
                border: Stroke::new(1.0, existing.border),
                border_strong: Stroke::new(1.0, existing.border),
                focus_ring: Stroke::new(2.0, existing.focus),
                ..base
            },
            density: if ui.spacing().interact_size.y >= Density::Comfy.row_height() {
                Density::Comfy
            } else {
                Density::Compact
            },
        }
    }
    pub fn install(ctx: &Context, mode: ThemeMode, density: Density) {
        Self::set_mode(ctx, mode, density, None);
    }

    pub(super) fn install_desktop(ctx: &Context, mode: ThemeMode, high_contrast: bool) {
        Self::set_mode(ctx, mode, Density::Compact, Some(high_contrast));
    }

    pub(super) fn desktop_active(ctx: &Context) -> bool {
        ctx.data(|data| data.get_temp::<bool>(Self::contrast_id()).is_some())
    }

    fn contrast_id() -> Id {
        Self::id().with("desktop-high-contrast")
    }

    fn set_mode(ctx: &Context, mode: ThemeMode, density: Density, high_contrast: Option<bool>) {
        let preference = match mode {
            ThemeMode::System => ThemePreference::System,
            ThemeMode::Light | ThemeMode::HighContrastLight => ThemePreference::Light,
            ThemeMode::Dark | ThemeMode::HighContrastDark => ThemePreference::Dark,
            ThemeMode::Custom(theme) if theme.dark => ThemePreference::Dark,
            ThemeMode::Custom(_) => ThemePreference::Light,
        };
        if ctx.data(|data| data.get_temp::<(ThemeMode, Density)>(Self::id()))
            == Some((mode, density))
            && ctx.data(|data| data.get_temp(Self::contrast_id())) == high_contrast
            && ctx.options(|options| options.theme_preference) == preference
        {
            return;
        }
        ctx.set_theme(preference);
        ctx.data_mut(|data| {
            data.insert_temp(Self::id(), (mode, density));
            if let Some(high_contrast) = high_contrast {
                data.insert_temp(Self::contrast_id(), high_contrast);
            } else {
                data.remove::<bool>(Self::contrast_id());
            }
        });
        ctx.request_repaint();
    }

    pub fn resolve(ctx: &Context) -> Self {
        let (mode, density) = ctx
            .data(|data| data.get_temp(Self::id()))
            .unwrap_or_default();
        Self::from_mode(ctx, mode, density)
    }

    pub(crate) fn installed(ctx: &Context) -> Option<Self> {
        let (mode, density) = ctx.data(|data| data.get_temp::<(ThemeMode, Density)>(Self::id()))?;
        Some(Self::from_mode(ctx, mode, density))
    }

    fn from_mode(ctx: &Context, mode: ThemeMode, density: Density) -> Self {
        Self::for_appearance(
            ctx,
            mode,
            density,
            ctx.system_theme()
                .unwrap_or_else(|| ctx.options(|options| options.fallback_theme)),
        )
    }

    pub(super) fn for_appearance(
        ctx: &Context,
        mode: ThemeMode,
        density: Density,
        appearance: egui::Theme,
    ) -> Self {
        let mut theme = match mode {
            ThemeMode::System if appearance == egui::Theme::Light => Theme::LIGHT,
            ThemeMode::System | ThemeMode::Dark => Theme::DARK,
            ThemeMode::Light => Theme::LIGHT,
            ThemeMode::HighContrastLight => Theme::high_contrast_light(),
            ThemeMode::HighContrastDark => Theme::high_contrast_dark(),
            ThemeMode::Custom(theme) => theme,
        };
        if ctx.data(|data| data.get_temp(Self::contrast_id()).unwrap_or(false))
            && theme.border_policy != BorderPolicy::HighContrast
        {
            theme = if theme.dark {
                Theme::high_contrast_dark()
            } else {
                Theme::high_contrast_light()
            };
        }
        if let Some(policy) = ctx.data(|data| data.get_temp(Self::id().with("border-policy"))) {
            theme.container_policy_override = Some(policy);
        }
        if let Some(outlines) = ctx.data(|data| data.get_temp(Self::id().with("control-outlines")))
        {
            theme.control_outlines = outlines;
        }
        if let Some(radii) = ctx.data(|data| data.get_temp(Self::id().with("radii"))) {
            theme.radius_override = Some(radii);
        }
        Self { theme, density }
    }

    fn id() -> Id {
        Id::unique("orange-ui-controls/tokens")
    }

    /// Overrides container outlines independently of the selected palette.
    pub fn set_container_outlines(ctx: &Context, policy: Option<BorderPolicy>) {
        let id = Self::id().with("border-policy");
        crate::set_visual_override(ctx, id, policy);
    }

    /// High Contrast retains its stronger input boundaries with either setting.
    pub fn set_control_outlines(ctx: &Context, outlines: Option<bool>) {
        let id = Self::id().with("control-outlines");
        crate::set_visual_override(ctx, id, outlines);
    }

    pub fn set_radii(ctx: &Context, radii: Option<RadiusTokens>) {
        let id = Self::id().with("radii");
        crate::set_visual_override(ctx, id, radii);
    }

    /// Overrides the radius of the default rounded scrollbar thumb in points.
    pub fn set_scrollbar_thumb_radius(ctx: &Context, radius: Option<u8>) {
        let id = Self::id().with("scrollbar-thumb-radius");
        crate::set_visual_override(ctx, id, radius);
    }

    pub fn scrollbar_thumb_radius(self, ctx: &Context) -> u8 {
        ctx.data(|data| data.get_temp(Self::id().with("scrollbar-thumb-radius")))
            .unwrap_or_else(|| self.theme.radii().radius_pill)
    }

    pub(super) fn apply_style(self, style: &mut egui::Style) {
        self.density.apply_style(style);
        let theme = self.theme;
        let control = theme.layer(SurfaceLayer::Control);
        let state_layer = |opacity| control.lerp_to_gamma(theme.text, opacity);
        let visuals = &mut style.visuals;
        visuals.override_text_color = None;
        visuals.dark_mode = theme.dark;
        visuals.weak_text_color = Some(theme.text_muted);
        visuals.warn_fg_color = theme.warning;
        visuals.error_fg_color = theme.danger;
        visuals.faint_bg_color = theme.layer(SurfaceLayer::Panel);
        visuals.panel_fill = theme.bg_canvas();
        visuals.window_fill = theme.layer(SurfaceLayer::Overlay);
        visuals.extreme_bg_color = control;
        visuals.text_edit_bg_color = Some(control);
        visuals.indent_has_left_vline = false;
        visuals.window_stroke = theme.container_border();
        visuals.window_corner_radius = theme.radii().radius_lg.into();
        visuals.menu_corner_radius = theme.radii().radius_lg.into();
        visuals.window_shadow = theme.elevation;
        visuals.popup_shadow = theme.elevation;
        visuals.selection.bg_fill = theme.primary;
        visuals.selection.stroke = Stroke::new(
            1.0,
            ensure_contrast(theme.on_primary, theme.primary, TEXT_CONTRAST),
        );
        visuals.text_cursor.stroke = theme.focus_ring;
        let widgets = &mut visuals.widgets;
        for (state, fill, stroke) in [
            (
                &mut widgets.noninteractive,
                theme.layer(SurfaceLayer::Panel),
                theme.container_border(),
            ),
            (&mut widgets.inactive, control, theme.control_outline()),
            (
                &mut widgets.hovered,
                state_layer(0.08),
                theme.control_outline(),
            ),
            (&mut widgets.active, state_layer(0.12), theme.focus_ring),
            (&mut widgets.open, state_layer(0.12), theme.focus_ring),
        ] {
            state.fg_stroke.color = ensure_contrast(theme.text, fill, TEXT_CONTRAST);
            state.bg_fill = fill;
            state.weak_bg_fill = fill;
            state.bg_stroke = stroke;
            state.expansion = 0.0;
            state.corner_radius = theme.radii().radius_md.into();
        }
    }

    pub fn scope<R>(
        self,
        ui: &mut Ui,
        density: Option<Density>,
        show: impl FnOnce(&mut Ui, Self) -> R,
    ) -> R {
        let tokens = Self {
            density: density.unwrap_or(self.density),
            ..self
        };
        ui.scope(|ui| {
            tokens.apply_style(ui.style_mut());
            show(ui, tokens)
        })
        .inner
    }
}

/// Resolves the nearest painted frame over the host's panel fill.
pub(crate) fn surrounding_fill(ui: &Ui) -> Color32 {
    ui.visuals().panel_fill.blend(ui.stack().bg_color())
}

pub(crate) fn contrast(a: Color32, b: Color32) -> f32 {
    let luma = |color| {
        let [r, g, b, _] = egui::Rgba::from(color).to_array();
        r.mul_add(0.2126, g.mul_add(0.7152, b * 0.0722))
    };
    let (a, b) = (luma(a), luma(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// WCAG 2 AA minimum contrast for text against its background.
pub const TEXT_CONTRAST: f32 = 4.5;
/// WCAG 2 AA minimum contrast for borders, icons and other parts of a control.
pub const UI_CONTRAST: f32 = 3.0;
/// Text on a selected toggle, held above [`TEXT_CONTRAST`].
pub(crate) const SELECTED_TEXT_CONTRAST: f32 = 5.3;

/// Adjusts foreground ink against an opaque background. If the requested
/// ratio cannot be reached, returns whichever of black or white contrasts more.
pub fn ensure_contrast(ink: Color32, background: Color32, minimum: f32) -> Color32 {
    if contrast(ink, background) >= minimum {
        return ink;
    }
    let target = if contrast(Color32::BLACK, background) > contrast(Color32::WHITE, background) {
        Color32::BLACK
    } else {
        Color32::WHITE
    };
    (1..=16u8)
        .map(|step| ink.lerp_to_gamma(target, f32::from(step) / 16.0))
        .find(|&ink| contrast(ink, background) >= minimum)
        .unwrap_or(target)
}

#[derive(Clone, Copy, Debug)]
pub enum Divider {
    Section,
    Inline { height: f32 },
}

impl Divider {
    /// Use Section in vertical layouts and Inline in horizontal layouts.
    /// The surrounding UI owns the content bounds and ordinary item spacing.
    pub fn show(self, ui: &mut Ui, tokens: UiTokens) -> Rect {
        let section_gap = tokens.density.spacing().md;
        let gap = ui.spacing().item_spacing;
        let (size, horizontal) = match self {
            Self::Section => (
                vec2(
                    ui.available_width().max(0.0),
                    1.0 + 2.0 * (section_gap - gap.y).max(0.0),
                ),
                true,
            ),
            Self::Inline { height } => (
                vec2(1.0 + 2.0 * (section_gap - gap.x).max(0.0), height.max(0.0)),
                false,
            ),
        };
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        let stroke = Stroke::new(1.0, tokens.theme.divider);
        if horizontal {
            ui.painter().hline(rect.x_range(), rect.center().y, stroke);
        } else {
            ui.painter().vline(rect.center().x, rect.y_range(), stroke);
        }
        rect
    }
}

/// The semantic tones shared by badges, notes, status dots and other feedback.
/// Domain states such as [`crate::note::NoteTone`] and
/// [`crate::service_status::Status`] map onto these.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Tone {
    Neutral,
    #[default]
    Info,
    Success,
    Warning,
    Danger,
}

impl Tone {
    pub const ALL: [Self; 5] = [
        Self::Neutral,
        Self::Info,
        Self::Success,
        Self::Warning,
        Self::Danger,
    ];

    /// The tone's colour in the installed palette.
    pub fn ink(self, tokens: UiTokens) -> Color32 {
        tokens.theme.tone(self)
    }

    /// The tone's colour moved just far enough to stay legible on `background`:
    /// 4.5:1 for `text`, 3:1 for icons, dots and borders.
    pub fn on(self, theme: Theme, background: Color32, text: bool) -> Color32 {
        let minimum = if text { TEXT_CONTRAST } else { UI_CONTRAST };
        ensure_contrast(theme.tone(self), background, minimum)
    }
}

#[cfg(test)]
#[test]
fn every_palette_keeps_every_tone_legible_on_its_surfaces() {
    for preset in ThemePreset::ALL {
        let theme = preset.theme();
        for surface in [theme.surface, theme.surface_elevated] {
            assert!(
                contrast(theme.text, surface) >= TEXT_CONTRAST,
                "{}",
                preset.name()
            );
            assert!(
                contrast(theme.text_muted, surface) >= TEXT_CONTRAST,
                "{}",
                preset.name()
            );
        }
        assert!(
            contrast(theme.on_primary, theme.primary) >= TEXT_CONTRAST,
            "{}",
            preset.name()
        );
        for tone in Tone::ALL {
            for background in [theme.bg_surface(), theme.surface_elevated] {
                let fill = background.lerp_to_gamma(theme.tone(tone), 0.12);
                assert!(contrast(tone.on(theme, fill, true), fill) >= TEXT_CONTRAST);
                assert!(contrast(tone.on(theme, background, false), background) >= UI_CONTRAST);
            }
        }
    }
}

#[cfg(test)]
#[test]
fn built_in_palettes_keep_nested_tones_distinct_and_legible() {
    for theme in [
        Theme::LIGHT,
        Theme::DARK,
        Theme::MONOKAI,
        Theme::SPRUCE,
        Theme::PARCHMENT,
        Theme::BUBBLEGUM,
        Theme::MIDNIGHT_CONTRAST,
        Theme::high_contrast_light(),
        Theme::high_contrast_dark(),
    ] {
        let fills = [0, 1, 2, 3].map(|level| theme.nested_surface(level));
        for pair in fills.windows(2) {
            assert!(contrast(pair[0], pair[1]) >= 1.10, "{theme:?}: {pair:?}");
        }
        for fill in fills {
            for ink in [theme.text, theme.text_muted] {
                assert!(
                    contrast(ink, fill) >= TEXT_CONTRAST,
                    "{theme:?}: {fill:?} / {ink:?}"
                );
            }
            for ink in [
                theme.focus_ring.color,
                ensure_contrast(theme.primary, fill, UI_CONTRAST),
            ] {
                assert!(
                    contrast(ink, fill) >= UI_CONTRAST,
                    "{theme:?}: {fill:?} / {ink:?}"
                );
            }
        }
        assert_eq!(theme.nested_surface(4), fills[3]);
    }
}

#[cfg(test)]
#[test]
fn canvas_surface_matches_panels_and_differs_from_base_chrome() {
    for preset in ThemePreset::ALL {
        let theme = preset.theme();
        let canvas = theme.layer(SurfaceLayer::Canvas);
        assert_eq!(
            canvas,
            theme.layer(SurfaceLayer::Panel),
            "{}",
            preset.name()
        );
        assert_ne!(canvas, theme.layer(SurfaceLayer::Base), "{}", preset.name());
    }
}

#[cfg(test)]
#[test]
fn shared_selected_control_colors_keep_text_and_icons_contrasted() {
    for theme in [
        Theme::LIGHT,
        Theme::DARK,
        Theme::high_contrast_light(),
        Theme::high_contrast_dark(),
    ] {
        let colors = crate::ControlColors::from_palette(theme);
        let fill = colors.accent_state_fill(theme.bg_canvas());
        assert!(contrast(theme.text, fill) >= TEXT_CONTRAST, "{theme:?}");
        assert!(
            contrast(colors.accent_state_ink(fill), fill) >= UI_CONTRAST,
            "{theme:?}"
        );
    }
}

#[cfg(test)]
#[test]
fn container_outlines_can_change_without_affecting_contrast_inputs() {
    let ctx = Context::default();
    for (mode, preset) in [
        (ThemeMode::Dark, BorderPolicy::TonalIslands),
        (ThemeMode::HighContrastLight, BorderPolicy::HighContrast),
        (
            ThemeMode::Custom(Theme::MIDNIGHT_CONTRAST),
            BorderPolicy::HighContrast,
        ),
    ] {
        UiTokens::install(&ctx, mode, Density::Compact);
        let initial = UiTokens::resolve(&ctx).theme;
        assert_eq!(initial.container_policy(), preset);
        for policy in [BorderPolicy::TonalIslands, BorderPolicy::HighContrast] {
            UiTokens::set_container_outlines(&ctx, Some(policy));
            let theme = UiTokens::resolve(&ctx).theme;
            assert_eq!(theme.container_policy(), policy);
            assert_eq!(theme.control_border(), initial.control_border());
        }
        UiTokens::set_container_outlines(&ctx, None);
        assert_eq!(UiTokens::resolve(&ctx).theme.container_policy(), preset);
    }
}
