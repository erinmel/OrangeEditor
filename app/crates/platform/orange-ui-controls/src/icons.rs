//! Bundled icons for controls. Application-specific mappings belong to the host.
pub use egui_lucide::Lucide;
/// Material Symbols by name, for checking the glyphs the editor writes as characters.
pub use egui_material_icons::icons as material;
pub use egui_phosphor::regular as phosphor;

const PHOSPHOR_FAMILY: &str = "orange-phosphor";
type IconPainter = fn(&egui::Ui, egui::Rect, egui::Color32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiIcon {
    Material(char),
    Phosphor(&'static str),
    Lucide(Lucide),
}

/// Common control icons. Applications can replace individual roles per egui context.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ControlIcon {
    Search,
    Clear,
    Delete,
    Folder,
    OpenFolder,
    Reveal,
    Conceal,
    Previous,
    Next,
    First,
    Last,
    Close,
    Check,
    ChevronDown,
    ChevronUp,
}

impl ControlIcon {
    fn override_id(self) -> egui::Id {
        egui::Id::unique(("orange-ui-control-icon", self))
    }

    /// Sets an override, or restores the bundled default with `None`.
    pub fn set_override(self, ctx: &egui::Context, icon: Option<UiIcon>) {
        crate::set_visual_override(ctx, self.override_id(), icon);
    }

    /// Installs a host painter for this semantic icon role, taking precedence
    /// over a font or SVG override.
    pub fn set_painter(self, ctx: &egui::Context, painter: Option<IconPainter>) {
        let key = self.override_id().with("painter");
        ctx.data_mut(|data| match painter {
            Some(painter) => {
                data.insert_temp(key, painter);
            }
            None => data.remove::<IconPainter>(key),
        });
        ctx.request_repaint();
    }

    pub(crate) fn draw_override(self, ui: &egui::Ui, rect: egui::Rect, ink: egui::Color32) -> bool {
        if let Some(painter) =
            ui.data(|data| data.get_temp::<IconPainter>(self.override_id().with("painter")))
        {
            painter(ui, rect, ink);
            return true;
        }
        if let Some(icon) = ui
            .ctx()
            .data(|data| data.get_temp::<UiIcon>(self.override_id()))
            .filter(|icon| icon.available(ui))
        {
            draw_centered_icon(ui, rect, icon, ink);
            true
        } else {
            false
        }
    }

    pub fn draw(self, ui: &egui::Ui, rect: egui::Rect, ink: egui::Color32) {
        if self.draw_override(ui, rect, ink) {
            return;
        }
        let icon = match self {
            Self::Search => {
                let center = rect.center() - egui::vec2(1.0, 1.0);
                let radius = rect.width().min(rect.height()).min(SIZE) * 0.24;
                let stroke = egui::Stroke::new(1.5, ink);
                ui.painter().circle_stroke(center, radius, stroke);
                ui.painter().line_segment(
                    [
                        center + egui::Vec2::splat(radius * 0.7),
                        center + egui::Vec2::splat(radius * 1.45),
                    ],
                    stroke,
                );
                return;
            }
            Self::Clear => {
                crate::paint_clear_mark(ui, rect, ink);
                return;
            }
            Self::Delete => UiIcon::Lucide(Lucide::Trash),
            Self::Folder => UiIcon::Lucide(Lucide::Folder),
            Self::OpenFolder => UiIcon::Lucide(Lucide::FolderOpen),
            Self::Reveal => UiIcon::Lucide(Lucide::Eye),
            Self::Conceal => UiIcon::Lucide(Lucide::EyeOff),
            Self::Previous => UiIcon::Lucide(Lucide::ChevronLeft),
            Self::Next => UiIcon::Lucide(Lucide::ChevronRight),
            Self::First => UiIcon::Lucide(Lucide::ChevronsLeft),
            Self::Last => UiIcon::Lucide(Lucide::ChevronsRight),
            Self::Close => UiIcon::Lucide(Lucide::X),
            Self::Check => UiIcon::Lucide(Lucide::Check),
            Self::ChevronDown => UiIcon::Lucide(Lucide::ChevronDown),
            Self::ChevronUp => UiIcon::Lucide(Lucide::ChevronUp),
        };
        draw_centered_icon(ui, rect, icon, ink);
    }

    pub fn atom(self) -> egui::Atom<'static> {
        slot(move |ui, rect, ink| self.draw(ui, rect, ink))
    }
}

pub const FAMILY: &str = egui_material_icons::FONT_FAMILY_OUTLINED;
pub const SIZE: f32 = 16.0;
pub const WIDTH: f32 = crate::ICON_BUTTON_SIDE;
pub const SEARCH: char = '\u{ef7a}';
pub const CLOSE: char = '\u{e5cd}';
pub const CHECK: char = '\u{f0be}';
pub const EDIT: char = '\u{f097}';
pub const DELETE: char = '\u{e92e}';
pub const KEYBOARD: char = '\u{e312}';
pub const CHECKED: char = '\u{e9de}';
pub const UNCHECKED: char = '\u{e835}';

/// Registers the bundled icon font and SVG loader once per context.
pub fn install(ctx: &egui::Context) {
    let first = ctx.data_mut(|data| {
        let id = egui::Id::unique("orange-control-icon-assets");
        let first = !data.get_temp::<bool>(id).unwrap_or(false);
        if first {
            data.insert_temp(id, true);
        }
        first
    });
    if first {
        egui_material_icons::initialize(ctx);
        ctx.add_font(egui::FontInsert::new(
            PHOSPHOR_FAMILY,
            egui::FontData::from_static(egui_phosphor::Variant::Regular.font_bytes()),
            vec![egui::InsertFontFamily {
                family: egui::FontFamily::Name(PHOSPHOR_FAMILY.into()),
                priority: egui::FontPriority::Highest,
            }],
        ));
        egui_extras::install_image_loaders(ctx);
    }
}

pub fn family() -> egui::FontFamily {
    egui::FontFamily::Name(FAMILY.into())
}

/// An inline glyph for text runs that mix text and icons.
pub fn text(icon: char) -> egui::RichText {
    egui::RichText::new(icon.to_string()).family(family())
}

/// Paints using the visible glyph bounds, so icons center independently of font metrics.
pub fn paint_centered(
    painter: &egui::Painter,
    center: egui::Pos2,
    icon: char,
    size: f32,
    color: egui::Color32,
) {
    paint_glyph(painter, center, icon.to_string(), family(), size, color);
}

fn paint_glyph(
    painter: &egui::Painter,
    center: egui::Pos2,
    text: String,
    family: egui::FontFamily,
    size: f32,
    color: egui::Color32,
) {
    if !size.is_finite() || size <= 0.0 || !painter.clip_rect().expand(size).contains(center) {
        return;
    }
    let glyph = painter.layout_no_wrap(
        text,
        egui::FontId::new(size, family),
        egui::Color32::PLACEHOLDER,
    );
    if glyph.num_vertices > 0 {
        painter.galley(center - glyph.mesh_bounds.center().to_vec2(), glyph, color);
    }
}

/// Paints visible glyph ink at the center of the slot. Lucide assets use their
/// centered vector view box rather than the font renderer.
pub fn draw_centered_icon(ui: &egui::Ui, rect: egui::Rect, icon: UiIcon, color: egui::Color32) {
    let size = rect
        .width()
        .min(rect.height())
        .min(ui.spacing().interact_size.y * 0.6);
    match icon {
        UiIcon::Material(icon) => paint_centered(ui.painter(), rect.center(), icon, size, color),
        UiIcon::Phosphor(ink) => paint_glyph(
            ui.painter(),
            rect.center(),
            ink.to_owned(),
            egui::FontFamily::Name(PHOSPHOR_FAMILY.into()),
            size,
            color,
        ),
        UiIcon::Lucide(icon) => paint_svg(
            ui,
            egui::Rect::from_center_size(rect.center(), egui::Vec2::splat(size)),
            icon,
            color,
        ),
    }
}

impl UiIcon {
    fn available(self, ui: &egui::Ui) -> bool {
        match self {
            Self::Lucide(_) => true,
            Self::Material(glyph) => {
                ui.fonts_mut(|fonts| fonts.has_glyph(&egui::FontId::new(SIZE, family()), glyph))
            }
            Self::Phosphor(text) => {
                let font = egui::FontId::new(SIZE, egui::FontFamily::Name(PHOSPHOR_FAMILY.into()));
                !text.is_empty()
                    && ui.fonts_mut(|fonts| text.chars().all(|glyph| fonts.has_glyph(&font, glyph)))
            }
        }
    }

    pub fn atom(self) -> egui::Atom<'static> {
        slot(move |ui, rect, color| draw_centered_icon(ui, rect, self, color))
    }
}

/// Reserves a standard icon slot and supplies its centered bounds and state color.
pub fn slot(paint: impl Fn(&egui::Ui, egui::Rect, egui::Color32) + 'static) -> egui::Atom<'static> {
    egui::Atom::paint(egui::Vec2::splat(SIZE), move |ui, args| {
        paint(ui, args.rect, args.fallback_text_color);
    })
}

pub fn centered(icon: char) -> egui::Atom<'static> {
    slot(move |ui, rect, color| paint_centered(ui.painter(), rect.center(), icon, SIZE, color))
}

pub fn paint_svg(ui: &egui::Ui, rect: egui::Rect, icon: Lucide, color: egui::Color32) {
    if !rect.is_positive() || !ui.is_rect_visible(rect) {
        return;
    }
    icon.size(rect.width().min(rect.height()))
        .color(egui::Color32::WHITE)
        .image()
        .tint(color)
        .paint_at(ui, rect);
}

#[cfg(test)]
#[test]
fn glyph_layout_is_shared_between_inks_and_skips_offscreen_slots() {
    let ctx = egui::Context::default();
    install(&ctx);
    let output = ctx.run_ui(Default::default(), |ui| {
        let painter = ui.painter().with_clip_rect(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(120.0, 60.0),
        ));
        for (x, ink) in [
            (20.0, egui::Color32::RED),
            (48.0, egui::Color32::BLUE),
            (300.0, egui::Color32::GREEN),
        ] {
            paint_centered(&painter, egui::pos2(x, 20.0), CHECK, 16.0, ink);
        }
    });
    let glyphs = output
        .shapes
        .iter()
        .filter_map(|shape| match &shape.shape {
            egui::Shape::Text(glyph) => Some(glyph),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(glyphs.len(), 2);
    assert!(std::sync::Arc::ptr_eq(&glyphs[0].galley, &glyphs[1].galley));
    assert_eq!(glyphs[0].fallback_color, egui::Color32::RED);
    assert_eq!(glyphs[1].fallback_color, egui::Color32::BLUE);
    output.drop_without_applying_deltas();
}

#[cfg(test)]
#[test]
fn control_icon_overrides_are_context_local_and_can_be_reset() {
    let first = egui::Context::default();
    let second = egui::Context::default();
    let render = |ctx: &egui::Context| {
        install(ctx);
        let output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::Vec2::splat(24.0));
            ControlIcon::Search.draw(ui, rect, egui::Color32::WHITE);
        });
        let glyph = output
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text) => text.galley.text().chars().next(),
                _ => None,
            });
        let magnifier = output.shapes.iter().any(|clipped| {
            matches!(&clipped.shape, egui::Shape::Circle(circle) if !circle.stroke.is_empty())
        });
        output.drop_without_applying_deltas();
        (glyph, magnifier)
    };
    ControlIcon::Search.set_override(&first, Some(UiIcon::Material(EDIT)));
    assert_eq!(render(&first), (Some(EDIT), false));
    assert_eq!(render(&second), (None, true));
    ControlIcon::Search.set_override(&first, None);
    assert_eq!(render(&first), (None, true));
    ControlIcon::Search.set_override(&first, Some(UiIcon::Material('\u{10ffff}')));
    assert_eq!(render(&first), (None, true));
}

#[cfg(test)]
#[test]
fn bundled_control_icons_are_available_and_center_on_ink() {
    let ctx = egui::Context::default();
    install(&ctx);
    let center = egui::pos2(60.0, 40.0);
    let glyphs = [
        CHECKED, UNCHECKED, SEARCH, CLOSE, CHECK, EDIT, DELETE, KEYBOARD,
    ];
    let output = ctx.run_ui(egui::RawInput::default(), |ui| {
        for glyph in glyphs {
            assert!(
                ui.fonts_mut(|fonts| fonts.has_glyph(&egui::FontId::new(SIZE, family()), glyph))
            );
            paint_centered(ui.painter(), center, glyph, SIZE, egui::Color32::WHITE);
        }
    });
    let mut rendered = 0;
    for shape in &output.shapes {
        if let egui::Shape::Text(text) = &shape.shape {
            let ink = text.galley.mesh_bounds.translate(text.pos.to_vec2());
            assert!(ink.center().distance(center) <= 0.5);
            rendered += 1;
        }
    }
    assert_eq!(rendered, glyphs.len());
    output.drop_without_applying_deltas();
}

#[cfg(test)]
#[test]
fn unified_font_icons_center_their_ink_in_both_densities() {
    let ctx = egui::Context::default();
    install(&ctx);
    let center = egui::pos2(60.0, 60.0);
    for density in [crate::Density::Compact, crate::Density::Comfy] {
        let output = ctx.run_ui(egui::RawInput::default(), |ui| {
            crate::UiTokens::resolve(ui.ctx()).scope(ui, Some(density), |ui, _| {
                let rect =
                    egui::Rect::from_center_size(center, egui::Vec2::splat(density.row_height()));
                draw_centered_icon(ui, rect, UiIcon::Material(SEARCH), egui::Color32::WHITE);
                draw_centered_icon(
                    ui,
                    rect,
                    UiIcon::Phosphor(phosphor::WAVEFORM),
                    egui::Color32::WHITE,
                );
            });
        });
        let centers = output
            .shapes
            .iter()
            .filter_map(|clipped| {
                if let egui::Shape::Text(text) = &clipped.shape {
                    Some(text.galley.mesh_bounds.center() + text.pos.to_vec2())
                } else {
                    None
                }
            })
            .collect::<Vec<_>>();
        output.drop_without_applying_deltas();
        assert_eq!(centers.len(), 2);
        assert!(
            centers
                .iter()
                .all(|ink_center| ink_center.distance(center) < 0.5)
        );
    }
}
