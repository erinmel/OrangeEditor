//! Shared control roles. Colors follow the host theme and the surrounding surface.
use egui::{Button, ComboBox, InnerResponse, Response, Stroke, Ui};

mod animation;
pub use animation::{AnimationConfig, Easing, Motion};
pub mod audio_meter;
pub mod avatar;
pub mod catalogue;
pub mod color_picker;
pub mod command_palette;
pub mod components;
mod desktop_style;
pub mod diagnostics;
pub mod docking;
pub mod drag_feedback;
pub mod eq_plot;
pub mod fields;
pub mod file_picker;
pub mod frequency;
#[cfg(feature = "icons")]
pub mod icons;
mod screen_picker;
pub mod shortcut;
pub use desktop_style::{apply_desktop_contrast, apply_desktop_style, apply_desktop_theme};
pub mod layout;
pub mod media;
pub mod menu;
pub mod navigation;
pub mod note;
pub mod overlay;
pub mod patterns;
pub mod photo_crop;
pub mod range_slider;
pub mod scroll_view;
pub mod service_status;
pub mod settings;
pub mod table_filter;
pub mod tabs;
pub mod tree;
pub use tree::TreeStyle;
pub mod theme;
pub use theme::{
    BorderPolicy, Density, Divider, RadiusTokens, SpacingScale, SurfaceLayer, ThemeMode, Tone,
    UiTokens,
};
mod selection;
mod theme_preview;
pub use theme_preview::paint_theme_preview;
pub mod video;
pub mod visualizations;
pub mod voice;
pub mod waveform;
pub use selection::{
    BinaryChoice, ChoiceRow, DialFace, DialStyle, KnobStyle, NotchPlacement, NotchStyle,
    NotebookOrientation, NotebookPadding, NotebookWidth, SliderBehavior, SliderGuide, SliderMarks,
    SliderStyle, StepLabels, ThumbStyle, TrackStyle, continuous_marked_slider, continuous_slider,
    dial, dial_preview, guided_slider, knob, logarithmic_slider, marked_slider,
    marked_slider_preview, notebook, notebook_flex, notebook_styled, pill_segmented, rotary,
    rotary_preview, segmented, step_buttons, stepped_slider, styled_dial, styled_dial_preview,
};
pub use visualizations::{
    ChartOrientation, ChartRepresentation, LevelMeter, MeterColors, MeterOrientation,
    MeterRepresentation, MeterStop, chart, frequency_chart, line_overlay, paint_line,
    paint_line_iter, paint_vertical_meter,
};

pub const SPACE_SMALL: f32 = 4.0;
pub const SPACE_MEDIUM: f32 = 8.0;
pub const SPACE_LARGE: f32 = 12.0;
pub const CONTROL_HEIGHT: f32 = 28.0;
pub const CONTROL_RADIUS: u8 = 6;

/// Density presets shared by text, icon, and segmented controls.
#[derive(Debug, Clone, Copy, Default)]
pub enum ControlSize {
    Compact,
    #[default]
    Standard,
    Comfortable,
}

impl ControlSize {
    pub const fn height(self) -> f32 {
        match self {
            Self::Compact => 24.0,
            Self::Standard => CONTROL_HEIGHT,
            Self::Comfortable => 36.0,
        }
    }

    pub fn apply(self, spacing: &mut egui::Spacing) {
        spacing.interact_size.y = self.height();
        spacing.button_padding = match self {
            Self::Compact => egui::vec2(SPACE_SMALL, 2.0),
            Self::Standard => egui::vec2(SPACE_MEDIUM, SPACE_SMALL),
            Self::Comfortable => egui::vec2(SPACE_LARGE, 6.0),
        };
    }
}

fn single_line_height(ui: &Ui) -> f32 {
    ui.spacing()
        .interact_size
        .y
        .max(ControlSize::Compact.height())
}

/// Control roles resolved from the installed [`theme::Theme`] palette, or from egui
/// visuals when no palette is installed. A host override set with [`ControlColors::set`]
/// also applies to shared controls drawn inside popups of the same egui context.
#[derive(Debug, Clone, Copy)]
pub struct ControlColors {
    pub panel: egui::Color32,
    pub dialog: egui::Color32,
    pub inset: egui::Color32,
    pub text: egui::Color32,
    pub muted_text: egui::Color32,
    pub border: egui::Color32,
    pub primary: egui::Color32,
    pub on_primary: egui::Color32,
    pub secondary: egui::Color32,
    pub on_secondary: egui::Color32,
    pub focus: egui::Color32,
    pub danger: egui::Color32,
    pub danger_fill: egui::Color32,
    pub on_danger: egui::Color32,
}

impl ControlColors {
    /// Applies an override to this context. Pass `None` to follow egui visuals.
    pub fn set(ctx: &egui::Context, theme: Option<Self>) {
        let id = egui::Id::unique("orange-ui-controls-theme");
        ctx.data_mut(|data| match theme {
            Some(theme) => {
                data.insert_temp(id, theme);
            }
            None => data.remove::<Self>(id),
        });
        ctx.request_repaint();
    }

    pub fn of(ui: &Ui) -> Self {
        Self::resolve(ui.ctx(), ui.visuals())
    }

    fn resolve(ctx: &egui::Context, visuals: &egui::Visuals) -> Self {
        if let Some(theme) =
            ctx.data(|data| data.get_temp(egui::Id::unique("orange-ui-controls-theme")))
        {
            return theme;
        }
        if let Some(tokens) = UiTokens::installed(ctx) {
            return Self::from_palette(tokens.theme);
        }
        Self::from_visuals(visuals)
    }

    /// Resolves the shared control colors for a palette.
    pub fn from_palette(t: theme::Theme) -> Self {
        Self {
            panel: t.surface,
            dialog: t.layer(SurfaceLayer::Overlay),
            inset: t.layer(SurfaceLayer::Control),
            text: t.text,
            muted_text: t.text_muted,
            border: t.border.color,
            primary: t.primary,
            on_primary: theme::ensure_contrast(t.on_primary, t.primary, theme::TEXT_CONTRAST),
            secondary: t.surface_elevated,
            on_secondary: t.text,
            focus: t.focus_ring.color,
            danger: t.danger,
            danger_fill: t.surface_elevated,
            on_danger: theme::ensure_contrast(t.danger, t.surface_elevated, theme::TEXT_CONTRAST),
        }
    }

    /// Resolves the shared control colors from egui visuals.
    pub fn from_visuals(visuals: &egui::Visuals) -> Self {
        let text = visuals.strong_text_color();
        let primary = visuals.selection.bg_fill;
        let [r, g, b, _] = egui::Rgba::from(primary).to_array();
        let luminance = r * 0.2126 + g * 0.7152 + b * 0.0722;
        Self {
            panel: visuals.panel_fill,
            dialog: visuals.window_fill,
            inset: visuals.extreme_bg_color,
            text,
            muted_text: visuals.weak_text_color(),
            border: visuals.widgets.noninteractive.bg_stroke.color,
            primary,
            on_primary: if luminance > 0.179 {
                egui::Color32::BLACK
            } else {
                egui::Color32::WHITE
            },
            focus: visuals.selection.stroke.color,
            danger: visuals.error_fg_color,
            secondary: visuals.panel_fill.lerp_to_gamma(text, 0.055),
            on_secondary: text,
            danger_fill: visuals
                .panel_fill
                .lerp_to_gamma(visuals.error_fg_color, 0.12),
            on_danger: text,
        }
    }

    pub fn background(self, surface: Surface) -> egui::Color32 {
        match surface {
            Surface::Panel => self.panel,
            Surface::Dialog => self.dialog,
            Surface::Card => self.inset,
        }
    }

    fn slider_idle(self, surface: Surface) -> egui::Color32 {
        let background = self.background(surface);
        theme::ensure_contrast(
            background.lerp_to_gamma(self.text, 0.23),
            background,
            theme::UI_CONTRAST,
        )
    }

    fn selected_fill(self, surface: Surface) -> egui::Color32 {
        self.background(surface).lerp_to_gamma(self.primary, 0.65)
    }
}

#[derive(Debug, Clone, Copy)]
/// The surface that provides the theme colors for a control.
pub enum Surface {
    /// Editor panels and toolbars.
    Panel,
    /// Dialog and popup surfaces.
    Dialog,
    /// The inset surface of a canvas card.
    Card,
}

#[derive(Debug, Clone, Copy)]
/// A button's role, which determines its fill and outline.
pub enum Action {
    /// The main confirmation.
    Primary,
    /// An ordinary command with a neutral fill.
    Secondary,
    /// A quiet inline command.
    Tertiary,
    /// A command that removes data.
    Destructive,
    /// A persistent on/off control or filter.
    Toggle(bool),
    /// A compact menu item with hover and focus states.
    Menu,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// A button's visual treatment independent of its semantic role.
pub enum ButtonStyle {
    /// A contrasting filled action.
    Solid,
    /// A bordered action with the surrounding surface fill.
    Outline,
    /// A quiet action with no persistent border.
    Ghost,
    /// A semantic tint over the control surface.
    Tonal,
    /// An inline action with feedback in its text.
    Link,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// Semantic emphasis for a button without coupling meaning to visual filling.
pub enum ButtonTone {
    Neutral,
    Secondary,
    Tertiary,
    Cancel,
    Menu,
    Primary,
    Info,
    Success,
    Warning,
    Danger,
}
impl From<Tone> for ButtonTone {
    fn from(tone: Tone) -> Self {
        match tone {
            Tone::Neutral => Self::Neutral,
            Tone::Info => Self::Info,
            Tone::Success => Self::Success,
            Tone::Warning => Self::Warning,
            Tone::Danger => Self::Danger,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// Interaction state used by button, toggle, radio and segmented renderers.
pub enum ControlState {
    Inactive,
    Hovered,
    Pressed,
    Focused,
    Selected,
    Disabled,
}

impl ControlState {
    pub fn of(response: &Response, selected: bool) -> Self {
        if !response.enabled() {
            Self::Disabled
        } else if selected {
            Self::Selected
        } else if response.is_pointer_button_down_on() {
            Self::Pressed
        } else if response.has_focus() {
            Self::Focused
        } else if response.hovered() {
            Self::Hovered
        } else {
            Self::Inactive
        }
    }
}

#[derive(Debug, Clone, Copy)]
/// Geometry shared by ordinary and icon buttons.
pub struct ButtonGeometry {
    pub radius: u8,
    pub border_width: f32,
    pub border: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct ButtonSpec {
    pub style: ButtonStyle,
    pub tone: ButtonTone,
    pub geometry: ButtonGeometry,
    pub enabled: bool,
    pub active: bool,
    pub loading: bool,
}

impl ButtonSpec {
    pub const fn new(style: ButtonStyle, tone: ButtonTone) -> Self {
        Self {
            style,
            tone,
            geometry: ButtonGeometry::ROUNDED,
            enabled: true,
            active: false,
            loading: false,
        }
    }

    pub const fn geometry(mut self, geometry: ButtonGeometry) -> Self {
        self.geometry = geometry;
        self
    }

    pub const fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub const fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    pub const fn active(mut self, active: bool) -> Self {
        self.active = active;
        self
    }
}

impl ButtonGeometry {
    fn resolved_radius(self, ctx: &egui::Context) -> u8 {
        let Some(tokens) = UiTokens::installed(ctx) else {
            return self.radius;
        };
        let radii = tokens.theme.radii();
        match self.radius {
            CONTROL_RADIUS => control_radius(ctx),
            4 => radii.radius_sm,
            u8::MAX => radii.radius_pill,
            custom => custom,
        }
    }

    pub const ROUNDED: Self = Self {
        radius: CONTROL_RADIUS,
        border_width: 1.0,
        border: true,
    };
    pub const COMPACT: Self = Self {
        radius: 4,
        border_width: 1.0,
        border: true,
    };
    pub const PILL: Self = Self {
        radius: u8::MAX,
        border_width: 1.0,
        border: true,
    };
    pub const NO_BORDER: Self = Self {
        radius: CONTROL_RADIUS,
        border_width: 0.0,
        border: false,
    };
    pub const SQUARE: Self = Self {
        radius: 0,
        border_width: 1.0,
        border: true,
    };
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// The visual density of a checkbox or toggle.
pub enum CheckStyle {
    /// A native-style square checkbox.
    Simple,
    /// A compact switch with a moving indicator.
    Toggle,
    /// A filled, high-contrast switch with a stronger selected state.
    Emphasis,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// The visual density of a radio or single-choice list item.
pub enum RadioStyle {
    /// A native-style circular radio.
    Simple,
    /// A bordered choice that reads as a persistent selection.
    Emphasis,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelectionStyle {
    Compact,
    Segmented,
    Card,
}

/// A dropdown with a surface fill and a centered chevron.
pub trait Dropdown {
    /// Draws the dropdown using the host's theme for `surface`.
    fn show_select<R>(
        self,
        ui: &mut Ui,
        surface: Surface,
        contents: impl FnOnce(&mut Ui) -> R,
    ) -> InnerResponse<Option<R>>;
}

impl Dropdown for ComboBox<'_> {
    fn show_select<R>(
        self,
        ui: &mut Ui,
        surface: Surface,
        contents: impl FnOnce(&mut Ui) -> R,
    ) -> InnerResponse<Option<R>> {
        with_style(ui, surface, Action::Secondary, |ui| {
            let theme = ControlColors::of(ui);
            let field = input_frame(ui, surface, control_radius(ui.ctx()));
            let focus = Stroke::new(2.0, theme.focus);
            let widgets = &mut ui.visuals_mut().widgets;
            for state in [
                &mut widgets.inactive,
                &mut widgets.hovered,
                &mut widgets.active,
                &mut widgets.open,
            ] {
                state.bg_stroke = field.stroke;
                state.bg_fill = field.fill;
                state.weak_bg_fill = field.fill;
                state.expansion = 0.0;
            }
            widgets.active.bg_stroke = focus;
            widgets.open.bg_stroke = focus;
            self.icon(|ui, rect, visuals, open| {
                let angle = if open { std::f32::consts::PI } else { 0.0 };
                paint_chevron(ui, rect.center(), angle, visuals.fg_stroke.color);
            })
            .show_ui(ui, contents)
        })
    }
}

pub(crate) fn paint_chevron(ui: &Ui, center: egui::Pos2, angle: f32, color: egui::Color32) {
    let rotation = egui::emath::Rot2::from_angle(angle);
    let points =
        [(-3.0, -1.5), (0.0, 1.5), (3.0, -1.5)].map(|(x, y)| center + rotation * egui::vec2(x, y));
    ui.painter()
        .add(egui::Shape::line(points.to_vec(), Stroke::new(1.25, color)));
}

/// Opens a dropdown from a button with the same style and geometry as other actions.
pub fn dropdown_button<R>(
    ui: &mut Ui,
    surface: Surface,
    spec: ButtonSpec,
    label: &str,
    contents: impl FnOnce(&mut Ui) -> R,
) -> InnerResponse<Option<R>> {
    let width = ui.available_width();
    let chevron = egui::Atom::paint(egui::Vec2::splat(12.0), |ui, args| {
        paint_chevron(ui, args.rect.center(), 0.0, args.fallback_text_color);
    });
    let response = button_with(
        ui,
        surface,
        spec,
        Button::new((label, egui::Atom::grow(), chevron))
            .truncate()
            .min_size(egui::vec2(width, 0.0)),
    );
    let popup = overlay::show(
        ui,
        &response,
        response.id.with("dropdown"),
        Some(width),
        contents,
    );
    InnerResponse::new(popup.map(|popup| popup.inner), response)
}

/// Draws a primary action and an independent chevron for related commands.
/// The menu callback can return a host command or render custom choices.
pub fn split_button<R>(
    ui: &mut Ui,
    surface: Surface,
    spec: ButtonSpec,
    primary: Button<'_>,
    menu_label: &str,
    contents: impl FnOnce(&mut Ui) -> R,
) -> InnerResponse<(Response, Option<R>)> {
    let split = split_button_with_sense(
        ui,
        surface,
        spec,
        primary,
        menu_label,
        egui::Sense::click(),
        |ui, _| contents(ui),
    );
    let (main, _, result) = split.inner;
    InnerResponse::new((main, result), split.response)
}

/// Split action with a caller-selected menu sense and both button responses.
pub fn split_button_with_sense<R>(
    ui: &mut Ui,
    surface: Surface,
    spec: ButtonSpec,
    primary: Button<'_>,
    menu_label: &str,
    menu_sense: egui::Sense,
    contents: impl FnOnce(&mut Ui, bool) -> R,
) -> InnerResponse<(Response, Response, Option<R>)> {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        let main = button_with(ui, surface, spec, primary);
        let menu = button_with(
            ui,
            surface,
            spec,
            Button::new(egui::Atom::paint(egui::vec2(12.0, 12.0), |ui, args| {
                paint_chevron(ui, args.rect.center(), 0.0, args.fallback_text_color);
            }))
            .sense(menu_sense),
        )
        .accessible_name(menu_label)
        .on_hover_text(menu_label);
        let id = menu.id.with("split-menu");
        let down = menu.has_focus() && consume_plain_keys(ui, [egui::Key::ArrowDown])[0];
        let keyboard = down || (menu.clicked() && !menu.clicked_by(egui::PointerButton::Primary));
        let opening = menu.clicked() || (down && !overlay::is_open(ui.ctx(), id));
        if down {
            ui.memory_mut(|memory| memory.move_focus(egui::FocusDirection::None));
        }
        let popup =
            overlay::show_toggled(ui, &menu, id, None, opening, |ui| contents(ui, keyboard));
        ui.ctx()
            .accesskit_node_builder(menu.id, |node| node.set_expanded(popup.is_some()));
        (main, menu, popup.map(|response| response.inner))
    })
}

/// Overrides the radius of shared buttons in this context.
pub fn set_control_radius(ctx: &egui::Context, radius: Option<u8>) {
    let id = control_radius_id();
    ctx.data_mut(|data| {
        if let Some(radius) = radius {
            data.insert_temp(id, radius);
        } else {
            data.remove::<u8>(id);
        }
    });
}

fn control_radius_id() -> egui::Id {
    egui::Id::unique("orange-control-radius")
}

fn control_radius(ctx: &egui::Context) -> u8 {
    ctx.data(|data| data.get_temp(control_radius_id()))
        .unwrap_or_else(|| {
            UiTokens::installed(ctx).map_or(CONTROL_RADIUS, |tokens| tokens.theme.radii().radius_md)
        })
}

/// Draws an action with the shared theme for `surface`.
pub fn button(
    ui: &mut Ui,
    surface: Surface,
    action: Action,
    enabled: bool,
    button: Button<'_>,
) -> Response {
    let theme = ControlColors::of(ui);
    let (fill, border, ink) = role_colors(theme, surface, action);
    let background = ui.painter().add(egui::Shape::Noop);
    let response = with_style(ui, surface, action, |ui| {
        bare_button(ui, ink, enabled, button)
    });
    let (hover, press) = motion(ui, &response);
    if ui.is_rect_visible(response.rect) {
        let fill = button_feedback_fill(fill, ink, hover * 0.07 + press * 0.09);
        let quiet = matches!(
            action,
            Action::Menu | Action::Tertiary | Action::Toggle(false)
        );
        let fill = if quiet && !response.has_focus() {
            fill.gamma_multiply(hover.max(press))
        } else {
            fill
        };
        let palette = UiTokens::installed(ui.ctx()).map(|tokens| tokens.theme);
        let stroke = if response.has_focus() {
            let ring = palette.map_or_else(
                || Stroke::new(1.0, theme.focus),
                |palette| palette.focus_ring,
            );
            focus_against(ring, fill)
        } else if quiet {
            Stroke::NONE
        } else {
            let width = palette.map_or(1.0, |palette| palette.control_outline().width);
            focus_against(Stroke::new(width, border), fill)
        };
        let fade = if response.enabled() { 1.0 } else { 0.45 };
        ui.painter().set(
            background,
            egui::epaint::RectShape::new(
                response.rect,
                control_radius(ui.ctx()),
                fill.gamma_multiply(fade),
                Stroke::new(stroke.width, stroke.color.gamma_multiply(fade)),
                egui::StrokeKind::Inside,
            ),
        );
    }
    response
}

/// Draws a button with explicit visual style, geometry and semantic tone.
pub fn button_with(
    ui: &mut Ui,
    surface: Surface,
    spec: ButtonSpec,
    egui_button: Button<'_>,
) -> Response {
    let style = spec.style;
    let tone = spec.tone;
    let geometry = spec.geometry;
    let enabled = spec.enabled && !spec.loading;
    let active = spec.active;
    let role = match (active, style) {
        (true, _) => Action::Toggle(true),
        (_, ButtonStyle::Solid | ButtonStyle::Tonal) => Action::Secondary,
        (_, ButtonStyle::Outline) => Action::Secondary,
        (_, ButtonStyle::Ghost | ButtonStyle::Link) => Action::Tertiary,
    };
    let theme = ControlColors::of(ui);
    let (mut base, mut border, mut ink) = role_colors(theme, surface, role);
    if style == ButtonStyle::Outline && !active {
        base = theme.background(surface);
        ink = theme.text;
    }
    let palette = UiTokens::for_surface(ui, surface).theme;
    if !active {
        let parent = theme.background(surface);
        match tone {
            ButtonTone::Secondary => {
                if matches!(style, ButtonStyle::Solid | ButtonStyle::Tonal) {
                    base = parent.lerp_to_gamma(theme.text, 0.18);
                }
            }
            ButtonTone::Tertiary => {
                base = parent.lerp_to_gamma(theme.text, 0.06);
                ink = theme.muted_text;
            }
            ButtonTone::Cancel => {
                base = parent.lerp_to_gamma(theme.text, 0.10);
                border = theme.muted_text;
                ink = theme.text;
            }
            ButtonTone::Menu => {
                base = palette.bg_input();
                border = palette.border_subtle().color;
                ink = theme.text;
            }
            _ => {}
        }
        ink = theme::ensure_contrast(ink, base, theme::TEXT_CONTRAST);
    }
    let accent = match tone {
        ButtonTone::Neutral
        | ButtonTone::Secondary
        | ButtonTone::Tertiary
        | ButtonTone::Cancel
        | ButtonTone::Menu => None,
        ButtonTone::Primary => Some(theme.primary),
        ButtonTone::Info => Some(palette.info),
        ButtonTone::Success => Some(palette.tip),
        ButtonTone::Warning => Some(palette.warning),
        ButtonTone::Danger => Some(theme.danger),
    };
    let (fill, border, ink) = match (accent, style, active) {
        (Some(accent), ButtonStyle::Solid, false) => (
            accent,
            accent,
            theme::ensure_contrast(ink, accent, theme::TEXT_CONTRAST),
        ),
        (Some(accent), _, _) => {
            let fill = if active || style == ButtonStyle::Tonal {
                base.lerp_to_gamma(accent, 0.12)
            } else {
                base
            };
            (
                fill,
                accent,
                theme::ensure_contrast(accent, fill, theme::TEXT_CONTRAST),
            )
        }
        (None, _, _) => (base, border, ink),
    };
    let ink = if enabled || spec.loading {
        ink
    } else {
        palette.text_muted
    };
    let egui_button = if spec.loading {
        egui_button.right_text(egui::Atom::paint(
            egui::Vec2::splat(12.0),
            move |ui, args| {
                if AnimationConfig::is_disabled(ui) {
                    ui.painter().circle_stroke(
                        args.rect.center(),
                        3.5,
                        Stroke::new(1.0, palette.text_muted),
                    );
                } else {
                    egui::Spinner::new()
                        .size(8.0)
                        .color(palette.text_muted)
                        .paint_at(ui, args.rect.shrink(2.0));
                }
            },
        ))
    } else {
        egui_button
    };
    let background = ui.painter().add(egui::Shape::Noop);
    let response = with_style(ui, surface, role, |ui| {
        bare_button(ui, ink, enabled, egui_button)
    });
    let (hover, press) = motion(ui, &response);
    if ui.is_rect_visible(response.rect) {
        let muted = match (style, active) {
            (ButtonStyle::Link, _) => egui::Color32::TRANSPARENT,
            (ButtonStyle::Ghost, false) => {
                button_feedback_fill(fill, ink, hover * 0.07 + press * 0.09)
                    .gamma_multiply(hover.max(press))
            }
            _ => button_feedback_fill(fill, ink, hover * 0.07 + press * 0.09),
        };
        let stroke = if response.has_focus() {
            focus_against(
                palette.focus_ring,
                if muted.is_opaque() { muted } else { fill },
            )
        } else if geometry.border
            && (style == ButtonStyle::Outline
                || (palette.control_outline() != Stroke::NONE && style != ButtonStyle::Link))
        {
            Stroke::new(
                geometry.border_width.max(palette.control_border().width),
                theme::ensure_contrast(border, fill, theme::UI_CONTRAST),
            )
        } else {
            Stroke::NONE
        };
        let fade = if enabled { 1.0 } else { 0.45 };
        ui.painter().set(
            background,
            egui::epaint::RectShape::new(
                response.rect,
                geometry.resolved_radius(ui.ctx()),
                muted.gamma_multiply(fade),
                Stroke::new(stroke.width, stroke.color.gamma_multiply(fade)),
                egui::StrokeKind::Inside,
            ),
        );
    }
    if style == ButtonStyle::Link
        && response.enabled()
        && (response.hovered() || response.has_focus())
        && ui.is_rect_visible(response.rect)
    {
        let inner = response.rect.shrink2(ui.spacing().button_padding);
        if inner.is_positive() {
            ui.painter()
                .hline(inner.x_range(), inner.bottom(), Stroke::new(1.0, ink));
        }
    }
    response
}

/// Standard confirmation and cancel pair for dialogs.
pub fn confirm_cancel(
    ui: &mut Ui,
    surface: Surface,
    confirm: &str,
    cancel: &str,
    confirm_tone: ButtonTone,
    confirm_enabled: bool,
) -> (Response, Response) {
    ui.horizontal_wrapped(|ui| {
        let cancel = button_with(
            ui,
            surface,
            ButtonSpec::new(ButtonStyle::Outline, ButtonTone::Cancel),
            Button::new(cancel),
        );
        let confirm = button_with(
            ui,
            surface,
            ButtonSpec::new(ButtonStyle::Solid, confirm_tone).enabled(confirm_enabled),
            Button::new(confirm),
        );
        (cancel, confirm)
    })
    .inner
}

/// Draws a button using an explicit visual treatment.
pub fn button_styled(
    ui: &mut Ui,
    surface: Surface,
    role: Action,
    style: ButtonStyle,
    enabled: bool,
    egui_button: Button<'_>,
) -> Response {
    let (tone, active) = match role {
        Action::Primary => (ButtonTone::Primary, false),
        Action::Secondary => (ButtonTone::Secondary, false),
        Action::Tertiary => (ButtonTone::Tertiary, false),
        Action::Destructive => (ButtonTone::Danger, false),
        Action::Menu => (ButtonTone::Menu, false),
        Action::Toggle(active) => (ButtonTone::Primary, active),
    };
    button_with(
        ui,
        surface,
        ButtonSpec::new(style, tone).active(active).enabled(enabled),
        egui_button,
    )
}

/// Draws the secondary outline treatment.
pub fn outline_button(
    ui: &mut Ui,
    surface: Surface,
    enabled: bool,
    button: Button<'_>,
) -> Response {
    button_with(
        ui,
        surface,
        ButtonSpec::new(ButtonStyle::Outline, ButtonTone::Secondary).enabled(enabled),
        button,
    )
}

/// A persistent on/off button that updates its boolean value and exposes hover,
/// pressed, focus and disabled states through the shared button renderer.
pub fn toggle_button(
    ui: &mut Ui,
    surface: Surface,
    value: &mut bool,
    enabled: bool,
    egui_button: Button<'_>,
) -> Response {
    let mut response = button(ui, surface, Action::Toggle(*value), enabled, egui_button);
    if response.clicked() {
        *value = !*value;
        response.mark_changed();
    }
    response
}

/// Draws a multi-select option list where several choices may be selected.
pub fn multi_select<T: Copy + PartialEq>(
    ui: &mut Ui,
    surface: Surface,
    selected: &mut Vec<T>,
    choices: &[(T, &str)],
) -> Response {
    multi_select_rows(ui, surface, selected, choices.iter().copied().enumerate())
}

fn multi_select_rows<'a, T: Copy + PartialEq>(
    ui: &mut Ui,
    surface: Surface,
    selected: &mut Vec<T>,
    choices: impl IntoIterator<Item = (impl egui::AsIdSalt, (T, &'a str))>,
) -> Response {
    checklist_rows(ui, choices, |ui, (id, (choice, label))| {
        let mut on = selected.contains(&choice);
        let item = ui
            .push_id(id, |ui| {
                checkbox(ui, surface, CheckStyle::Simple, &mut on, label)
            })
            .inner;
        if item.changed() {
            if on {
                selected.push(choice);
            } else {
                selected.retain(|value| *value != choice);
            }
        }
        item
    })
}

fn paint_clear_mark(ui: &Ui, rect: egui::Rect, ink: egui::Color32) {
    let arm = (rect.width().min(rect.height()) * 0.25).min(3.5);
    for sign in [-1.0, 1.0] {
        let half = egui::vec2(arm, sign * arm);
        ui.painter().line_segment(
            [rect.center() - half, rect.center() + half],
            egui::Stroke::new(1.4, ink),
        );
    }
}

fn paint_clear_icon(ui: &Ui, rect: egui::Rect, ink: egui::Color32) {
    #[cfg(feature = "icons")]
    icons::ControlIcon::Clear.draw(ui, rect, ink);
    #[cfg(not(feature = "icons"))]
    paint_clear_mark(ui, rect, ink);
}

fn motion(ui: &Ui, response: &Response) -> (f32, f32) {
    let config = AnimationConfig::from_ui(ui);
    let animate = |key, target| {
        config.animate(
            ui,
            response.id.with(key),
            f32::from(response.enabled() && target),
            Motion::Micro,
        )
    };
    (
        animate("hover", response.hovered()),
        animate("press", response.is_pointer_button_down_on()),
    )
}

/// Adds `button` with no fill or outline of its own and `ink` text: the caller paints its
/// background underneath, so its colours animate with hover and press.
fn bare_button(ui: &mut Ui, ink: egui::Color32, enabled: bool, button: Button<'_>) -> Response {
    for state in widget_states(&mut ui.visuals_mut().widgets) {
        state.bg_stroke = Stroke::NONE;
        state.bg_fill = egui::Color32::TRANSPARENT;
        state.weak_bg_fill = egui::Color32::TRANSPARENT;
        state.fg_stroke.color = ink;
    }
    ui.visuals_mut().override_text_color = Some(ink);
    ui.add_enabled(enabled, button.frame(true))
}

pub(crate) fn with_style<R>(
    ui: &mut Ui,
    surface: Surface,
    action: Action,
    draw: impl FnOnce(&mut Ui) -> R,
) -> R {
    let previous = ui.style().clone();
    style(ui, surface, action);
    let response = draw(ui);
    ui.set_style(previous);
    response
}

fn role_colors(
    theme: ControlColors,
    surface: Surface,
    action: Action,
) -> (egui::Color32, egui::Color32, egui::Color32) {
    let background = theme.background(surface);
    let neutral_fill = match surface {
        Surface::Card => theme.inset,
        Surface::Panel => theme.secondary,
        Surface::Dialog => background.lerp_to_gamma(theme.text, 0.055),
    };
    match action {
        Action::Primary => (theme.primary, theme.focus, theme.on_primary),
        Action::Toggle(true) => {
            let fill = theme.selected_fill(surface);
            (
                fill,
                theme.focus,
                theme::ensure_contrast(theme.text, fill, theme::SELECTED_TEXT_CONTRAST),
            )
        }
        Action::Secondary => {
            let fill = if matches!(surface, Surface::Panel) {
                theme.secondary
            } else {
                neutral_fill.lerp_to_gamma(theme.text, 0.14)
            };
            (
                fill,
                theme.border,
                theme::ensure_contrast(theme.text, fill, theme::TEXT_CONTRAST),
            )
        }
        Action::Destructive => (theme.danger_fill, theme.danger, theme.on_danger),
        Action::Tertiary => (background, theme.border, theme.muted_text),
        Action::Toggle(false) | Action::Menu => (background, theme.border, theme.text),
    }
}

fn focus_against(stroke: Stroke, fill: egui::Color32) -> Stroke {
    if stroke.is_empty() {
        Stroke::NONE
    } else {
        Stroke::new(
            stroke.width,
            theme::ensure_contrast(stroke.color, fill, theme::UI_CONTRAST),
        )
    }
}

fn button_feedback_fill(fill: egui::Color32, ink: egui::Color32, amount: f32) -> egui::Color32 {
    let feedback = fill.lerp_to_gamma(ink, amount);
    if theme::contrast(ink, feedback) >= theme::TEXT_CONTRAST {
        feedback
    } else {
        fill
    }
}

/// Draws a checkbox or switch with one shared selected, disabled and focus contract.
pub fn checkbox(
    ui: &mut Ui,
    surface: Surface,
    style: CheckStyle,
    value: &mut bool,
    label: &str,
) -> Response {
    match style {
        CheckStyle::Simple => with_style(ui, surface, Action::Secondary, |ui| {
            ControlSize::Compact.apply(ui.spacing_mut());
            ui.checkbox(value, label)
        }),
        CheckStyle::Toggle | CheckStyle::Emphasis => {
            let tokens = UiTokens::for_surface(ui, surface);
            tokens.scope(ui, None, |ui, tokens| {
                components::switch(ui, tokens, value, label)
            })
        }
    }
}

/// Draws one radio choice. Segmented radio groups should use `segmented`; this
/// primitive is for independent choices inside forms or popup menus.
pub fn radio<T: Copy + PartialEq>(
    ui: &mut Ui,
    surface: Surface,
    style: RadioStyle,
    value: &mut T,
    choice: T,
    label: &str,
) -> Response {
    let selected = *value == choice;
    match style {
        RadioStyle::Simple => ui.radio_value(value, choice, label),
        RadioStyle::Emphasis => {
            let mut response = button(
                ui,
                surface,
                if selected {
                    Action::Toggle(true)
                } else {
                    Action::Toggle(false)
                },
                true,
                Button::new(label).truncate(),
            );
            if response.clicked() {
                *value = choice;
                response.mark_changed();
            }
            response
        }
    }
}

/// Draws a themed single-choice dropdown from labels and values.
pub fn select<T: Copy + PartialEq>(
    ui: &mut Ui,
    surface: Surface,
    id: egui::Id,
    selected: &mut T,
    selected_label: &str,
    options: &[(T, &str)],
) -> Response {
    select_sized(ui, surface, id, selected, selected_label, options, None)
}

/// A single-choice dropdown with a host-specified width.
pub fn select_sized<T: Copy + PartialEq>(
    ui: &mut Ui,
    surface: Surface,
    id: egui::Id,
    selected: &mut T,
    selected_label: &str,
    options: &[(T, &str)],
    width: Option<f32>,
) -> Response {
    let mut changed = false;
    let combo = ComboBox::from_id_salt(id).selected_text(selected_label);
    let combo = if let Some(width) = width {
        combo.width(width)
    } else {
        combo
    };
    let mut response = combo
        .show_select(ui, surface, |ui| {
            for (value, label) in options {
                let is_selected = *selected == *value;
                if ui.selectable_label(is_selected, *label).clicked() && !is_selected {
                    *selected = *value;
                    changed = true;
                    ui.close();
                }
            }
        })
        .response;
    if changed {
        response.mark_changed();
    }
    response
}

/// Draws a themed checklist for independent boolean choices.
pub fn check_list(
    ui: &mut Ui,
    surface: Surface,
    style: CheckStyle,
    choices: &mut [(&mut bool, &str)],
) -> Response {
    checklist_rows(ui, choices, |ui, (value, label)| {
        checkbox(ui, surface, style, value, label)
    })
}

fn checklist_rows<T>(
    ui: &mut Ui,
    choices: impl IntoIterator<Item = T>,
    mut draw: impl FnMut(&mut Ui, T) -> Response,
) -> Response {
    let mut changed = false;
    let mut response = None;
    ui.vertical(|ui| {
        for choice in choices {
            let item = draw(ui, choice);
            changed |= item.changed();
            response = Some(item);
        }
    });
    let mut response = response
        .unwrap_or_else(|| ui.allocate_response(egui::vec2(0.0, 0.0), egui::Sense::hover()));
    if changed {
        response.mark_changed();
    }
    response
}

/// Draws dialog actions in a recessed footer. Returns Cancel and Confirm in that order.
pub fn dialog_actions(
    ui: &mut Ui,
    cancel: &str,
    confirm: Button<'_>,
    role: Action,
    enabled: bool,
) -> (Response, Response) {
    let theme = ControlColors::of(ui);
    ui.add_space(SPACE_SMALL);
    footer(ui, theme.dialog.lerp_to_gamma(theme.inset, 0.5), |ui| {
        ui.horizontal_wrapped(|ui| {
            let cancel = outline_button(ui, Surface::Dialog, true, Button::new(cancel));
            let confirm = button(ui, Surface::Dialog, role, enabled, confirm);
            (cancel, confirm)
        })
        .inner
    })
}

/// A full-width action area with the same border and insets in windows and dialogs.
pub fn footer<R>(ui: &mut Ui, fill: egui::Color32, contents: impl FnOnce(&mut Ui) -> R) -> R {
    let theme = UiTokens::for_surface(ui, Surface::Dialog).theme;
    egui::Frame::new()
        .fill(fill)
        .stroke(theme.container_border())
        .corner_radius(control_radius(ui.ctx()))
        .inner_margin(SPACE_MEDIUM)
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            contents(ui)
        })
        .inner
}

/// Paints the surface behind an existing, interactive list row.
pub fn list_row(ui: &Ui, surface: Surface, row: &Response, selected: bool) {
    paint_list_row(ui, surface, row, selected, ControlColors::of(ui).secondary);
}

pub(crate) fn paint_list_row(
    ui: &Ui,
    surface: Surface,
    row: &Response,
    selected: bool,
    idle: egui::Color32,
) {
    if !ui.is_rect_visible(row.rect) {
        return;
    }
    let theme = ControlColors::of(ui);
    let background = theme.background(surface);
    let base = if selected {
        background.lerp_to_gamma(theme.primary, 0.55)
    } else {
        idle
    };
    let (hover, press) = motion(ui, row);
    let fill = base.lerp_to_gamma(theme.text, hover * 0.06 + press * 0.06);
    let tokens = UiTokens::for_surface(ui, surface);
    let stroke = if row.has_focus() {
        tokens.theme.focus_ring
    } else {
        tokens.theme.control_outline()
    };
    ui.painter().rect(
        row.rect,
        tokens.theme.radii().radius_sm,
        fill,
        stroke,
        egui::StrokeKind::Inside,
    );
}

pub(crate) fn widget_states(
    widgets: &mut egui::style::Widgets,
) -> [&mut egui::style::WidgetVisuals; 4] {
    [
        &mut widgets.inactive,
        &mut widgets.hovered,
        &mut widgets.active,
        &mut widgets.open,
    ]
}

fn style(ui: &mut Ui, surface: Surface, action: Action) {
    let theme = ControlColors::of(ui);
    let (fill, outline, text) = role_colors(theme, surface, action);
    let accent = theme.focus;
    let palette = UiTokens::installed(ui.ctx()).map(|tokens| tokens.theme);
    let idle_width = palette.map_or(1.0, |palette| palette.control_outline().width);
    let focus_width = palette.map_or(1.0, |palette| palette.focus_ring.width);
    let visuals = ui.visuals_mut();
    visuals.button_frame = true;
    let widgets = &mut visuals.widgets;
    for (state, tint, border, width) in [
        (&mut widgets.inactive, 0.0, outline, idle_width),
        (
            &mut widgets.hovered,
            0.07,
            outline.lerp_to_gamma(text, 0.12),
            idle_width,
        ),
        (&mut widgets.active, 0.10, accent, focus_width),
        (&mut widgets.open, 0.10, accent, focus_width),
    ] {
        state.bg_fill = button_feedback_fill(fill, text, tint);
        state.weak_bg_fill = state.bg_fill;
        state.bg_stroke = Stroke::new(width, border);
        state.fg_stroke.color = text;
    }
    widgets.open.expansion = 0.0;
}

/// Maximum characters in an interactive search field.
pub const MAX_SEARCH_CHARS: usize = 1024;

/// A pill search field with a leading icon and a clear action that returns focus to
/// the field. `width` limits the field; `None` fills the row. The field's ID is
/// `ui.make_persistent_id(salt)`, for focus requests and keyboard navigation.
pub fn search(
    ui: &mut Ui,
    salt: &str,
    query: &mut String,
    hint: &str,
    search_icon: egui::Atom<'_>,
    clear_label: &str,
    width: Option<f32>,
) -> Response {
    let id = ui.make_persistent_id(salt);
    fields::TextField {
        placeholder: hint,
        leading: Some(search_icon),
        clear_label: Some(clear_label),
        char_limit: Some(MAX_SEARCH_CHARS),
        width,
        pill: true,
        ..fields::TextField::default()
    }
    .show(ui, id, query)
}

/// Takes this frame's mouse-wheel turns for a control under the pointer: the summed
/// vertical delta, with egui's smooth scrolling cleared so nothing behind it scrolls.
pub(crate) fn take_wheel(ui: &Ui) -> f32 {
    ui.input_mut(|input| {
        let wheel = input
            .raw
            .events
            .iter()
            .filter_map(|event| match event {
                egui::Event::MouseWheel { delta, .. } => Some(delta.y),
                _ => None,
            })
            .sum::<f32>();
        input.smooth_scroll_delta.y = 0.0;
        wheel
    })
}

/// Consumes unmodified navigation keys reserved by a focused control.
pub fn consume_plain_keys<const N: usize>(ui: &Ui, keys: [egui::Key; N]) -> [bool; N] {
    ui.input_mut(|input| keys.map(|key| input.consume_key(egui::Modifiers::NONE, key)))
}

/// Draws wrapping toolbar actions followed by a field that fills the remaining
/// row. All children inherit the enclosing control size. When the field
/// would fall below its minimum width, it wraps below.
pub fn action_row<R>(
    ui: &mut Ui,
    field_min: f32,
    actions: impl FnOnce(&mut Ui),
    field: impl FnOnce(&mut Ui) -> R,
) -> R {
    let full_width = ui.available_width().max(0.0);
    let height = single_line_height(ui);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(SPACE_MEDIUM, SPACE_SMALL);
        ui.spacing_mut().interact_size.y = height;
        actions(ui);
        let remaining = ui.available_rect_before_wrap().width().max(0.0);
        let width = if remaining >= field_min.min(full_width) {
            remaining
        } else {
            ui.end_row();
            full_width
        };
        ui.allocate_ui_with_layout(
            egui::vec2(width, height),
            egui::Layout::top_down(egui::Align::Min),
            field,
        )
        .inner
    })
    .inner
}

/// Two-column form grid with the same spacing as the shared fields.
pub fn form_grid(id: impl egui::AsIdSalt) -> egui::Grid {
    egui::Grid::new(id)
        .num_columns(2)
        .spacing(egui::vec2(SPACE_LARGE, SPACE_MEDIUM))
}

/// A wrapping inline message. The caller supplies the text, including the
/// meaning of the state, so its color is only a visual cue.
pub fn notice(ui: &mut Ui, tone: ButtonTone, text: impl Into<egui::WidgetText>) -> Response {
    let theme = ControlColors::of(ui);
    let accent = match tone {
        ButtonTone::Danger => theme.danger,
        ButtonTone::Warning => ui.visuals().warn_fg_color,
        ButtonTone::Success => egui::Color32::from_rgb(64, 154, 108),
        ButtonTone::Info | ButtonTone::Primary => theme.focus,
        ButtonTone::Neutral
        | ButtonTone::Secondary
        | ButtonTone::Tertiary
        | ButtonTone::Cancel
        | ButtonTone::Menu => theme.border,
    };
    egui::Frame::new()
        .fill(theme.dialog.lerp_to_gamma(accent, 0.11))
        .stroke(Stroke::new(1.0, theme.border.lerp_to_gamma(accent, 0.52)))
        .corner_radius(control_radius(ui.ctx()))
        .inner_margin(egui::vec2(SPACE_MEDIUM, SPACE_SMALL))
        .show(ui, |ui| {
            ui.visuals_mut().override_text_color = Some(theme.text);
            ui.add(egui::Label::new(text).wrap())
        })
        .inner
}

/// A themed single-line text field for forms and in-place editors: a shorthand for
/// [`fields::TextField`] with a placeholder.
pub fn text_field(
    ui: &mut Ui,
    surface: Surface,
    id: egui::Id,
    text: &mut String,
    hint: &str,
) -> Response {
    fields::TextField {
        placeholder: hint,
        surface: Some(surface),
        ..fields::TextField::default()
    }
    .show(ui, id, text)
}

/// A themed multi-line text area for JSON, scripts and descriptions: a shorthand for
/// [`text_area_with_options`] with the default options.
pub fn text_area(
    ui: &mut Ui,
    surface: Surface,
    id: egui::Id,
    text: &mut String,
    hint: &str,
) -> Response {
    text_area_with_options(ui, surface, id, text, hint, TextAreaOptions::default())
}

/// A counter caption supplied by the caller's locale.
#[derive(Debug, Clone, Copy)]
pub enum TextAreaCounter<'a> {
    Characters(&'a str),
    Words(&'a str),
}

pub(crate) fn input_frame(ui: &Ui, surface: Surface, radius: u8) -> egui::Frame {
    let theme = ControlColors::of(ui);
    let (fill, stroke) = if UiTokens::configured(ui.ctx()) {
        let palette = UiTokens::resolve(ui.ctx()).theme;
        (palette.bg_input(), palette.control_outline())
    } else {
        (theme.inset, Stroke::new(1.0, theme.border))
    };
    let stroke = if stroke.is_empty() {
        Stroke::NONE
    } else {
        Stroke::new(
            stroke.width,
            theme::ensure_contrast(stroke.color, theme.background(surface), theme::UI_CONTRAST),
        )
    };
    egui::Frame::new()
        .fill(fill)
        .stroke(stroke)
        .corner_radius(radius)
        .inner_margin(egui::Margin::symmetric(9, 4))
}

pub(crate) fn paint_input_focus(ui: &Ui, response: &Response, radius: u8) {
    if response.has_focus() {
        let theme = ControlColors::of(ui);
        ui.painter().rect_stroke(
            response.rect,
            radius,
            Stroke::new(2.0, theme.focus),
            egui::StrokeKind::Inside,
        );
    }
}

/// Multiline field appearance and input limits.
#[derive(Debug, Clone, Copy)]
pub struct TextAreaOptions<'a> {
    pub resize: egui::Vec2b,
    pub background: Option<egui::Color32>,
    pub padding: Option<egui::Margin>,
    pub align: egui::Align2,
    pub wrap: bool,
    pub max_characters: Option<usize>,
    pub max_words: Option<usize>,
    pub counter: Option<TextAreaCounter<'a>>,
}

impl Default for TextAreaOptions<'_> {
    fn default() -> Self {
        Self {
            resize: egui::Vec2b::new(false, false),
            background: None,
            padding: None,
            align: egui::Align2::LEFT_TOP,
            wrap: true,
            max_characters: None,
            max_words: None,
            counter: None,
        }
    }
}

/// Draws an editable multiline field with optional resize handles and a live count.
/// Word limits count whitespace-separated sequences.
pub fn text_area_with_options(
    ui: &mut Ui,
    surface: Surface,
    id: egui::Id,
    text: &mut String,
    hint: &str,
    options: TextAreaOptions<'_>,
) -> Response {
    let axes = options.resize;
    let width = ui.available_width().max(1.0);
    let key = id.with("area-size");
    let stored = ui
        .data(|data| data.get_temp::<egui::Vec2>(key))
        .unwrap_or(egui::vec2(width * 0.87, 94.0));
    let size = egui::vec2(
        if axes.x {
            stored.x.clamp(width.min(100.0), width)
        } else {
            width
        },
        if axes.y {
            stored.y.clamp(74.0, 280.0)
        } else {
            94.0
        },
    );
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let theme = ControlColors::of(ui);
    let mut child = ui.new_child(egui::UiBuilder::new().id_salt(id).max_rect(rect));
    child.set_clip_rect(rect.intersect(ui.clip_rect()));
    let radius = control_radius(ui.ctx());
    let mut frame = input_frame(ui, surface, radius);
    if let Some(fill) = options.background {
        frame = frame.fill(fill);
    }
    let mut padding = options.padding.unwrap_or(frame.inner_margin);
    let grip_gutter = if axes.x && axes.y { 18 } else { 14 };
    if axes.x {
        padding.right = padding.right.max(grip_gutter);
    }
    if axes.y {
        padding.bottom = padding.bottom.max(grip_gutter);
    }
    frame = frame.inner_margin(padding);
    let before = options.max_words.map(|_| text.clone());
    let before_cursor = before
        .as_ref()
        .and_then(|_| egui::TextEdit::load_state(ui.ctx(), id))
        .and_then(|state| state.cursor.char_range());
    let response = frame
        .show(&mut child, |ui| {
            let mut inner = ui.available_size();
            if options.counter.is_some() {
                let counter_height = ui.text_style_height(&egui::TextStyle::Body);
                inner.y = (inner.y - counter_height - ui.spacing().item_spacing.y).max(1.0);
            }
            let mut response = egui::ScrollArea::new([!options.wrap, true])
                .id_salt(id.with("scroll"))
                .auto_shrink([false, false])
                .max_height(inner.y)
                .show(ui, |ui| {
                    let mut no_wrap = |ui: &Ui, buffer: &dyn egui::TextBuffer, _: f32| {
                        ui.painter().layout_no_wrap(
                            buffer.as_str().to_owned(),
                            egui::TextStyle::Body.resolve(ui.style()),
                            theme.text,
                        )
                    };
                    let mut field = egui::TextEdit::multiline(text)
                        .align(options.align)
                        .char_limit(options.max_characters.unwrap_or(usize::MAX));
                    if !options.wrap {
                        field = field.layouter(&mut no_wrap);
                    }
                    ui.add(
                        field
                            .id(id)
                            .frame(egui::Frame::NONE)
                            .desired_width(ui.available_width())
                            .min_size(egui::vec2(ui.available_width(), inner.y))
                            .hint_text(egui::RichText::new(hint).color(theme.muted_text))
                            .text_color(theme.text),
                    )
                })
                .inner;
            if let (Some(limit), Some(before)) = (options.max_words, before)
                && response.changed()
                && text.split_whitespace().count() > limit.max(before.split_whitespace().count())
            {
                *text = before;
                if let Some(mut state) = egui::TextEdit::load_state(ui.ctx(), id) {
                    state.cursor.set_char_range(before_cursor);
                    state.store(ui.ctx(), id);
                }
                response.flags.remove(egui::response::Flags::CHANGED);
            }
            if let Some(counter) = options.counter {
                let (count, label) = match counter {
                    TextAreaCounter::Characters(label) => (text.chars().count(), label),
                    TextAreaCounter::Words(label) => (text.split_whitespace().count(), label),
                };
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.weak(format!("{count} {label}"));
                });
            }
            response
        })
        .inner;
    if response.has_focus() {
        ui.painter_at(rect).rect_stroke(
            rect,
            radius,
            Stroke::new(2.0, theme.focus),
            egui::StrokeKind::Inside,
        );
    }
    let (center, cursor) = match (axes.x, axes.y) {
        (false, true) => (
            rect.center_bottom() - egui::vec2(0.0, 7.0),
            egui::CursorIcon::ResizeVertical,
        ),
        (true, false) => (
            rect.right_center() - egui::vec2(7.0, 0.0),
            egui::CursorIcon::ResizeHorizontal,
        ),
        (true, true) => (
            rect.right_bottom() - egui::Vec2::splat(9.0),
            egui::CursorIcon::ResizeNwSe,
        ),
        _ => return response,
    };
    let target = match (axes.x, axes.y) {
        (true, false) => egui::vec2(14.0, 48.0),
        (false, true) => egui::vec2(48.0, 14.0),
        _ => egui::Vec2::splat(18.0),
    };
    let hit = egui::Rect::from_center_size(center, target).intersect(rect);
    let grip = ui
        .interact(hit, id.with("grip"), egui::Sense::drag())
        .on_hover_cursor(cursor);
    if grip.dragged() {
        let delta = grip.drag_delta();
        let next = egui::vec2(
            if axes.x {
                (size.x + delta.x).clamp(width.min(100.0), width)
            } else {
                size.x
            },
            if axes.y {
                (size.y + delta.y).clamp(74.0, 280.0)
            } else {
                size.y
            },
        );
        ui.data_mut(|data| data.insert_temp(key, next));
    }
    let (mark, size) = match (axes.x, axes.y) {
        (true, true) => (
            navigation::Grip::Corner { lines: 3 },
            egui::Vec2::splat(12.0),
        ),
        (true, false) => (navigation::Grip::Vertical, egui::vec2(5.0, 15.0)),
        _ => (navigation::Grip::Horizontal, egui::vec2(15.0, 5.0)),
    };
    mark.paint(
        ui.painter(),
        egui::Rect::from_center_size(center, size),
        Stroke::new(1.25, theme.muted_text),
    );
    response
}

fn surface_frame(ctx: &egui::Context, frame: egui::Frame, theme: ControlColors) -> egui::Frame {
    if let Some(tokens) = UiTokens::installed(ctx) {
        let corner_radius = if UiTokens::desktop_active(ctx) {
            frame.corner_radius
        } else {
            tokens.theme.radii().radius_lg.into()
        };
        frame
            .fill(theme.dialog)
            .stroke(tokens.theme.container_border())
            .corner_radius(corner_radius)
            .shadow(tokens.theme.elevation)
            .inner_margin(tokens.density.spacing().md)
    } else {
        frame
            .fill(theme.dialog)
            .stroke(Stroke::new(1.0, theme.border))
            .inner_margin(SPACE_MEDIUM)
    }
}

/// The overlay surface every window, modal and structured dialog shares: the dialog
/// layer, the container border, elevation and the window radius.
pub fn dialog_frame(ctx: &egui::Context) -> egui::Frame {
    let style = ctx.style_of(ctx.theme());
    let theme = ControlColors::resolve(ctx, &style.visuals);
    surface_frame(ctx, egui::Frame::window(&style), theme)
}

/// A window with the [`dialog_frame`] surface, for settings and other non-modal tools.
pub fn dialog_window(
    ctx: &egui::Context,
    title: impl Into<egui::WidgetText>,
) -> egui::Window<'static> {
    egui::Window::new(title).frame(dialog_frame(ctx))
}

/// The scrim drawn behind every modal surface.
pub(crate) const MODAL_BACKDROP: egui::Color32 = egui::Color32::from_black_alpha(160);

/// Builds a modal with the shared scrim and overlay surface. Use
/// [`patterns::dialog`] for a titled dialog with body and footer slots.
pub fn modal(ctx: &egui::Context, id: egui::Id) -> egui::Modal {
    egui::Modal::new(id)
        .backdrop_color(MODAL_BACKDROP)
        .frame(dialog_frame(ctx))
}

/// The shared frame for menus, popups and anchored editors.
pub fn popup_frame(ui: &Ui) -> egui::Frame {
    surface_frame(
        ui.ctx(),
        egui::Frame::popup(ui.style()),
        ControlColors::of(ui),
    )
    .shadow(egui::epaint::Shadow {
        offset: [0, 4],
        blur: 16,
        spread: 1,
        color: egui::Color32::from_black_alpha(85),
    })
}

/// Draws a foreground popup with the shared screen inset and preferred content width.
pub fn anchored_popup<R>(
    ctx: &egui::Context,
    id: egui::Id,
    anchor: egui::Pos2,
    preferred_width: f32,
    contents: impl FnOnce(&mut Ui) -> R,
) -> InnerResponse<R> {
    let bounds = ctx.content_rect().shrink(SPACE_SMALL);
    let width = preferred_width.min((bounds.width() - 2.0 * (SPACE_MEDIUM + 1.0)).max(1.0));
    egui::Area::new(id)
        .order(egui::Order::Foreground)
        .fixed_pos(bounds.clamp(anchor))
        .constrain_to(bounds)
        .show(ctx, |ui| {
            popup_frame(ui)
                .show(ui, |ui| {
                    ui.set_width(width);
                    contents(ui)
                })
                .inner
        })
}

/// Draws a compact icon button and gives the painter a centered square.
pub fn icon_button(
    ui: &mut Ui,
    width: f32,
    icon_color: Option<egui::Color32>,
    idle_fill: Option<egui::Color32>,
    paint: impl FnOnce(&Ui, egui::Rect, egui::Color32),
) -> Response {
    icon_button_with_sense(
        ui,
        width,
        icon_color,
        idle_fill,
        egui::Sense::click(),
        paint,
    )
}

/// An icon button with an explicit interaction sense for composite controls.
pub fn icon_button_with_sense(
    ui: &mut Ui,
    width: f32,
    icon_color: Option<egui::Color32>,
    idle_fill: Option<egui::Color32>,
    sense: egui::Sense,
    paint: impl FnOnce(&Ui, egui::Rect, egui::Color32),
) -> Response {
    let size = egui::vec2(width, ui.spacing().interact_size.y);
    let (rect, response) = ui.allocate_exact_size(size, sense);
    if ui.is_rect_visible(rect) {
        let visuals = ui.style().interact(&response);
        let (hover, press) = motion(ui, &response);
        let fill = match idle_fill {
            Some(fill) => fill.gamma_multiply(1.0 + hover.max(press) * 0.18),
            None => ui
                .visuals()
                .widgets
                .hovered
                .bg_fill
                .lerp_to_gamma(ui.visuals().widgets.active.bg_fill, press)
                .gamma_multiply(hover.max(press)),
        };
        let stroke = if response.has_focus() {
            UiTokens::installed(ui.ctx()).map_or(ui.visuals().selection.stroke, |tokens| {
                tokens.theme.focus_ring
            })
        } else {
            Stroke::NONE
        };
        let painter = ui.painter();
        painter.rect(
            rect,
            control_radius(ui.ctx()),
            fill,
            stroke,
            egui::StrokeKind::Inside,
        );

        let color = icon_color.unwrap_or(visuals.fg_stroke.color);
        let icon_size = rect.width().min(rect.height()).min(16.0);
        paint(
            ui,
            egui::Rect::from_center_size(rect.center(), egui::Vec2::splat(icon_size)),
            color,
        );
    }
    if let Some(cursor) = ui.visuals().interact_cursor
        && response.hovered()
    {
        ui.ctx().set_cursor_icon(cursor);
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_limits_a_multibyte_paste_before_matching() {
        let ctx = egui::Context::default();
        let mut query = String::new();
        for events in [
            vec![],
            vec![egui::Event::Paste("検".repeat(MAX_SEARCH_CHARS + 1))],
        ] {
            ctx.run_ui(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ui| {
                    search(
                        ui,
                        "bounded",
                        &mut query,
                        "Find",
                        "Find".into(),
                        "Clear",
                        None,
                    )
                    .request_focus();
                },
            )
            .drop_without_applying_deltas();
        }
        assert_eq!(query.chars().count(), MAX_SEARCH_CHARS);
        assert!(query.chars().all(|c| c == '検'));
    }

    #[test]
    fn search_and_clear_fit_narrow_and_wide_panels() {
        for width in [88.0, 112.0, 320.0] {
            let context = egui::Context::default();
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(width, 120.0),
                )),
                ..Default::default()
            };
            context
                .run_ui(input, |ui| {
                    let right = ui.available_rect_before_wrap().right();
                    let mut query = "a long search query".to_owned();
                    let row = search(
                        ui,
                        "search",
                        &mut query,
                        "Search",
                        egui::Atom::paint(egui::Vec2::splat(16.0), |_, _| {}),
                        "Clear search",
                        None,
                    );
                    assert!(row.rect.right() <= right + 0.5, "{width}: {:?}", row.rect);
                    assert!(ui.min_rect().right() <= right + 0.5);
                })
                .drop_without_applying_deltas();
        }
    }

    #[test]
    fn search_centers_content_and_clears_inside_the_field() {
        let ctx = egui::Context::default();
        let mut query = "Active search".to_owned();
        let mut frame = |events| {
            let mut rect = egui::Rect::NOTHING;
            let output = ctx.run_ui(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ui| {
                    ui.set_width(160.0);
                    rect = search(
                        ui,
                        "centered",
                        &mut query,
                        "Find",
                        egui::Atom::paint(egui::Vec2::splat(16.0), |_, _| {}),
                        "Clear search",
                        None,
                    )
                    .rect;
                },
            );
            (rect, output, query.clone())
        };
        let (field, output, _) = frame(vec![]);
        // The clear action draws its cross as two line segments after the text, inside
        // the same rounded field.
        let clear = output
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::LineSegment { points, .. } if points[0].x > field.right() => {
                    Some(points[0].lerp(points[1], 0.5))
                }
                _ => None,
            })
            .unwrap();
        assert!(clear.x <= 160.0);
        assert!((clear.y - field.center().y).abs() <= 1.0);
        let text_center = output
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Text(text) if text.galley.text() == "Active search" => {
                    Some(text.pos.y + text.galley.size().y * 0.5)
                }
                _ => None,
            })
            .unwrap();
        assert!((text_center - field.center().y).abs() <= 1.0);
        output.drop_without_applying_deltas();
        frame(vec![egui::Event::PointerMoved(clear)])
            .1
            .drop_without_applying_deltas();
        for pressed in [true, false] {
            let (_, output, text) = frame(vec![egui::Event::PointerButton {
                pos: clear,
                pressed,
                button: egui::PointerButton::Primary,
                modifiers: egui::Modifiers::NONE,
            }]);
            assert_eq!(text.is_empty(), !pressed);
            output.drop_without_applying_deltas();
        }
    }

    #[test]
    fn action_row_aligns_shared_controls_and_wraps_the_field_at_narrow_widths() {
        for (width, wraps) in [(285.0, true), (440.0, false)] {
            let ctx = egui::Context::default();
            ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(width, 220.0),
                    )),
                    ..Default::default()
                },
                |ui| {
                    let previous = ui.spacing().interact_size.y;
                    for (index, size) in [
                        ControlSize::Compact,
                        ControlSize::Standard,
                        ControlSize::Comfortable,
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        ui.push_id(index, |ui| {
                            size.apply(ui.spacing_mut());
                            let bounds = ui.available_rect_before_wrap();
                            let mut actions = [egui::Rect::NOTHING; 2];
                            let field = action_row(
                                ui,
                                120.0,
                                |ui| {
                                    actions[0] = button(
                                        ui,
                                        Surface::Panel,
                                        Action::Primary,
                                        true,
                                        Button::new("Apply").min_size(egui::vec2(124.0, 0.0)),
                                    )
                                    .rect;
                                    actions[1] = ComboBox::from_id_salt("format")
                                        .selected_text("WAV")
                                        .width(76.0)
                                        .show_select(ui, Surface::Panel, |_| ())
                                        .response
                                        .rect;
                                },
                                |ui| {
                                    let id = ui.make_persistent_id("value");
                                    if wraps {
                                        fields::NumericField {
                                            label: "Count",
                                            placeholder: "1",
                                            required: true,
                                            range: 1..=10,
                                            allowed: None,
                                        }
                                        .show(ui, id, &mut Some(1), |_| true, |_| "Invalid count")
                                        .response
                                        .rect
                                    } else {
                                        text_field(
                                            ui,
                                            Surface::Panel,
                                            id,
                                            &mut String::new(),
                                            "Name",
                                        )
                                        .rect
                                    }
                                },
                            );
                            for rect in actions.into_iter().chain([field]) {
                                assert!(
                                    (rect.height() - size.height()).abs() < 1.0,
                                    "{size:?} at width {width}: {rect:?}"
                                );
                                assert!(bounds.expand(1.0).contains_rect(rect), "{rect:?}");
                            }
                            for rect in &actions[1..] {
                                assert!(
                                    (rect.center().y - actions[0].center().y).abs() < 1.0,
                                    "{size:?} at width {width}: {actions:?}, field: {field:?}"
                                );
                            }
                            if wraps {
                                assert!(field.top() >= actions[1].bottom());
                            } else {
                                assert!(field.left() >= actions[1].right());
                                assert!((field.center().y - actions[1].center().y).abs() < 1.0);
                            }
                        });
                        assert!((ui.spacing().interact_size.y - previous).abs() < 1.0);
                    }
                },
            )
            .drop_without_applying_deltas();
        }
    }

    #[test]
    fn anchored_popup_stays_inside_the_screen_when_opened_at_an_edge() {
        let ctx = egui::Context::default();
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(240.0, 180.0));
        let mut shown = egui::Rect::NOTHING;
        for _ in 0..3 {
            ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(screen),
                    ..Default::default()
                },
                |ui| {
                    shown = anchored_popup(
                        ui.ctx(),
                        egui::Id::unique("edge-popup"),
                        screen.right_bottom(),
                        312.0,
                        |ui| {
                            ui.label("Popup near the bottom right");
                        },
                    )
                    .response
                    .rect;
                },
            )
            .drop_without_applying_deltas();
        }
        assert!(screen.contains_rect(shown), "{shown:?} outside {screen:?}");
    }

    #[test]
    fn notices_wrap_long_text_in_a_narrow_surface() {
        let ctx = egui::Context::default();
        let message = "Could not complete the requested operation. Review the details.";
        let output = ctx.run_ui(egui::RawInput::default(), |ui| {
            ui.set_width(148.0);
            let row = notice(ui, ButtonTone::Danger, message);
            assert!(row.rect.width() < 148.0);
        });
        assert!(output.shapes.iter().any(|shape| matches!(&shape.shape,
            egui::Shape::Text(text) if text.galley.text() == message && text.galley.rows.len() > 1
        )));
        output.drop_without_applying_deltas();
    }

    #[test]
    fn menu_labels_and_shortcut_share_a_center_line_in_both_themes() {
        for visuals in [egui::Visuals::light(), egui::Visuals::dark()] {
            let ctx = egui::Context::default();
            ctx.set_visuals(visuals);
            let mut row = egui::Rect::NOTHING;
            let output = ctx.run_ui(egui::RawInput::default(), |ui| {
                ui.set_width(200.0);
                let tokens = UiTokens::for_surface(ui, Surface::Dialog);
                row = menu::row_with_icon(
                    ui,
                    tokens,
                    "Copy item",
                    Some("Ctrl+C"),
                    false,
                    |_, _, _| {},
                )
                .rect;
            });
            let find = |caption| {
                output
                    .shapes
                    .iter()
                    .find_map(|shape| match &shape.shape {
                        egui::Shape::Text(text) if text.galley.text() == caption => {
                            Some(egui::Rect::from_min_size(text.pos, text.galley.size()))
                        }
                        _ => None,
                    })
                    .unwrap()
            };
            let label = find("Copy item");
            let shortcut = find("Ctrl+C");
            assert!(row.contains_rect(label) && row.contains_rect(shortcut));
            assert!(label.right() < shortcut.left());
            assert!((label.center().y - shortcut.center().y).abs() < 2.5);
            assert!((label.center().y - row.center().y).abs() < 2.5);
            output.drop_without_applying_deltas();
        }
    }

    #[test]
    fn icon_buttons_center_the_painter_and_fit_compact_sizes() {
        let context = egui::Context::default();
        context
            .run_ui(egui::RawInput::default(), |ui| {
                for width in [12.0, 28.0, 48.0] {
                    let mut painted = None;
                    let button = icon_button(ui, width, None, None, |_, rect, _| {
                        painted = Some(rect);
                    });
                    let painted = painted.unwrap();
                    assert_eq!(painted.center(), button.rect.center());
                    assert!(button.rect.contains_rect(painted));
                    assert_eq!(painted.width(), painted.height());
                }
            })
            .drop_without_applying_deltas();
    }

    #[test]
    fn controls_restore_the_hosts_styles() {
        let context = egui::Context::default();
        context
            .run_ui(egui::RawInput::default(), |ui| {
                for visuals in [egui::Visuals::light(), egui::Visuals::dark()] {
                    *ui.visuals_mut() = visuals;
                    let theme = ui.style().clone();
                    let _ = button(
                        ui,
                        Surface::Dialog,
                        Action::Primary,
                        true,
                        Button::new("Save"),
                    );
                    let _ = ComboBox::from_id_salt("kind")
                        .selected_text("Folder")
                        .show_select(ui, Surface::Panel, |ui| ui.label("Folder"));
                    assert_eq!(ui.style(), &theme);
                }
            })
            .drop_without_applying_deltas();
    }

    #[test]
    fn host_colors_apply_to_button_roles_and_can_be_reset() {
        let context = egui::Context::default();
        context
            .run_ui(egui::RawInput::default(), |ui| {
                let mut theme = ControlColors::of(ui);
                theme.primary = egui::Color32::DARK_BLUE;
                theme.secondary = egui::Color32::LIGHT_GRAY;
                theme.danger_fill = egui::Color32::DARK_RED;
                ControlColors::set(ui.ctx(), Some(theme));
                let supplied = ControlColors::of(ui);
                for (role, expected) in [
                    (Action::Primary, theme.primary),
                    (Action::Secondary, theme.secondary),
                    (Action::Destructive, theme.danger_fill),
                ] {
                    assert_eq!(role_colors(supplied, Surface::Panel, role).0, expected);
                }
                ControlColors::set(ui.ctx(), None);
                assert_eq!(
                    ControlColors::of(ui).primary,
                    ui.visuals().selection.bg_fill
                );
            })
            .drop_without_applying_deltas();
    }

    #[test]
    fn button_geometry_tones_active_and_disabled_states_share_the_contract() {
        let ctx = egui::Context::default();
        ctx.run_ui(egui::RawInput::default(), |ui| {
            for geometry in [
                ButtonGeometry::ROUNDED,
                ButtonGeometry::COMPACT,
                ButtonGeometry::PILL,
                ButtonGeometry::NO_BORDER,
                ButtonGeometry::SQUARE,
            ] {
                let enabled = button_with(
                    ui,
                    Surface::Panel,
                    ButtonSpec::new(ButtonStyle::Solid, ButtonTone::Info).geometry(geometry),
                    Button::new("Enabled"),
                );
                assert!(enabled.enabled());
                let disabled = button_with(
                    ui,
                    Surface::Panel,
                    ButtonSpec::new(ButtonStyle::Outline, ButtonTone::Neutral)
                        .geometry(geometry)
                        .enabled(false),
                    Button::new("Disabled"),
                );
                assert!(!disabled.enabled());
            }
        })
        .drop_without_applying_deltas();

        ctx.run_ui(egui::RawInput::default(), |ui| {
            let mut active = false;
            let response = toggle_button(ui, Surface::Panel, &mut active, true, Button::new("Run"));
            assert!(!active);
            assert!(response.rect.height() > 0.0);
        })
        .drop_without_applying_deltas();
    }

    #[test]
    fn filled_button_roles_remain_distinct_in_light_and_dark_palettes() {
        use ButtonTone::{Cancel, Menu, Primary, Secondary, Tertiary};
        for mode in [ThemeMode::Light, ThemeMode::Dark] {
            let ctx = egui::Context::default();
            UiTokens::install(&ctx, mode, Density::Compact);
            let mut bounds = Vec::new();
            let output = ctx.run_ui(egui::RawInput::default(), |ui| {
                for tone in [Primary, Secondary, Tertiary, Cancel, Menu] {
                    let response = button_with(
                        ui,
                        Surface::Card,
                        ButtonSpec::new(ButtonStyle::Solid, tone),
                        Button::new(format!("{tone:?}")),
                    );
                    bounds.push(response.rect);
                }
            });
            let fills: std::collections::HashSet<_> = output
                .shapes
                .iter()
                .filter_map(|shape| match &shape.shape {
                    egui::Shape::Rect(rect)
                        if rect.fill.is_opaque() && bounds.contains(&rect.rect) =>
                    {
                        Some(rect.fill)
                    }
                    _ => None,
                })
                .collect();
            output.drop_without_applying_deltas();
            assert_eq!(fills.len(), bounds.len(), "{mode:?}");
        }
    }

    #[test]
    fn confirm_cancel_keeps_cancel_available_and_confirm_disabled_when_needed() {
        let ctx = egui::Context::default();
        ctx.run_ui(egui::RawInput::default(), |ui| {
            let (cancel, confirm) = confirm_cancel(
                ui,
                Surface::Dialog,
                "Confirm",
                "Cancel",
                ButtonTone::Danger,
                false,
            );
            assert!(cancel.enabled());
            assert!(!confirm.enabled());
        })
        .drop_without_applying_deltas();
    }

    #[test]
    fn dialog_actions_keep_cancel_available_and_wrap_in_a_narrow_dialog() {
        let ctx = egui::Context::default();
        for (width, enabled) in [(116.0, false), (320.0, true)] {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(width, 160.0),
                )),
                ..Default::default()
            };
            ctx.run_ui(input, |ui| {
                let bounds = ui.available_rect_before_wrap();
                let (cancel, confirm) = dialog_actions(
                    ui,
                    "Cancel",
                    Button::new("Remove package"),
                    Action::Destructive,
                    enabled,
                );
                assert!(cancel.enabled());
                assert_eq!(confirm.enabled(), enabled);
                assert!(bounds.contains_rect(cancel.rect));
                assert!(bounds.contains_rect(confirm.rect));
                assert!(!cancel.rect.intersects(confirm.rect));
                if enabled {
                    assert!(cancel.rect.right() < confirm.rect.left());
                } else {
                    assert!(cancel.rect.bottom() < confirm.rect.top());
                }
            })
            .drop_without_applying_deltas();
        }
    }

    #[test]
    fn hover_color_transitions_between_idle_and_active() {
        let ctx = egui::Context::default();
        ctx.style_mut_of(ctx.theme(), |style| style.animation_time = 0.2);
        let frame = |time, events| {
            let mut rect = egui::Rect::NOTHING;
            let output = ctx.run_ui(
                egui::RawInput {
                    time: Some(time),
                    events,
                    ..Default::default()
                },
                |ui| {
                    rect = button(
                        ui,
                        Surface::Panel,
                        Action::Secondary,
                        true,
                        Button::new("Save"),
                    )
                    .rect;
                },
            );
            let fill = orange_testkit::ui::rect_fill(&output.shapes, rect).unwrap();
            output.drop_without_applying_deltas();
            (rect, fill)
        };
        let (rect, idle) = frame(0.0, vec![]);
        frame(0.02, vec![egui::Event::PointerMoved(rect.center())]);
        let (_, transition) = frame(0.12, vec![]);
        let (_, hovered) = frame(0.30, vec![]);
        assert_ne!(transition, idle);
        assert_ne!(transition, hovered);
    }
}

#[cfg(test)]
#[test]
fn gallery_palettes_have_readable_input_and_toggle_boundaries() {
    for palette in [
        theme::Theme::DARK,
        theme::Theme::LIGHT,
        theme::Theme::MONOKAI,
        theme::Theme::BUBBLEGUM,
        theme::Theme::high_contrast_dark(),
        theme::Theme::high_contrast_light(),
    ] {
        let context = egui::Context::default();
        UiTokens::install(&context, ThemeMode::Custom(palette), Density::Comfy);
        let output = context.run_ui(egui::RawInput::default(), |ui| {
            let input = input_frame(ui, Surface::Card, CONTROL_RADIUS);
            if palette.border_policy == BorderPolicy::HighContrast {
                assert!(theme::contrast(input.stroke.color, palette.bg_surface()) >= 3.0);
                assert!(theme::contrast(input.stroke.color, input.fill) >= 3.0);
            } else {
                assert_eq!(input.stroke, Stroke::NONE);
                assert_ne!(input.fill, palette.bg_surface());
            }
            assert!(theme::contrast(palette.text_muted, input.fill) >= 4.5);
            let (fill, _, ink) =
                role_colors(ControlColors::of(ui), Surface::Card, Action::Toggle(true));
            for amount in [0.0, 0.07, 0.16] {
                assert!(theme::contrast(ink, button_feedback_fill(fill, ink, amount)) >= 4.5);
            }
        });
        output.drop_without_applying_deltas();
    }
}

#[cfg(test)]
#[test]
fn diagonal_drags_only_move_enabled_text_area_edges() {
    for axes in [
        egui::Vec2b::new(false, true),
        egui::Vec2b::new(true, false),
        egui::Vec2b::TRUE,
    ] {
        let ctx = egui::Context::default();
        let id = egui::Id::unique("resize-axis-test");
        let mut draft = String::from("Keep this draft");
        let mut frame = |events| {
            let mut start = egui::Pos2::ZERO;
            ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(300.0, 240.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| {
                    ui.set_width(200.0);
                    start = ui.next_widget_position();
                    text_area_with_options(
                        ui,
                        Surface::Card,
                        id,
                        &mut draft,
                        "",
                        TextAreaOptions {
                            resize: axes,
                            ..TextAreaOptions::default()
                        },
                    );
                },
            )
            .drop_without_applying_deltas();
            start
        };
        let origin = frame(vec![]);
        let offset = match (axes.x, axes.y) {
            (false, true) => egui::vec2(100.0, 90.0),
            (true, false) => egui::vec2(170.0, 47.0),
            _ => egui::vec2(168.0, 88.0),
        };
        let at = origin + offset;
        frame(vec![egui::Event::PointerMoved(at)]);
        frame(vec![egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: Default::default(),
        }]);
        frame(vec![egui::Event::PointerMoved(at + egui::vec2(16.0, 18.0))]);
        let size = ctx
            .data(|d| d.get_temp::<egui::Vec2>(id.with("area-size")))
            .expect("grip handles drag");
        assert_eq!(size.x, if axes.x { 190.0 } else { 200.0 });
        assert_eq!(size.y, if axes.y { 112.0 } else { 94.0 });
        assert_eq!(draft, "Keep this draft");
    }
}
