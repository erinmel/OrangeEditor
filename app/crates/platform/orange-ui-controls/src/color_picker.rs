//! A reusable sRGB picker with straight alpha. The caller owns the committed color.
use crate::overlay::{self, MenuCloseBehavior};
use egui::{
    Color32, Id, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2,
    ecolor::{hsv_from_rgb, linear_u8_from_linear_f32, rgb_from_hsv},
    epaint::{Mesh, Vertex, WHITE_UV},
    pos2, vec2,
};

/// Labels supplied by the calling application's locale.
#[derive(Debug, Clone, Copy)]
pub struct Labels<'a> {
    pub channels: [&'a str; 4],
    pub hue: &'a str,
    pub saturation_value: &'a str,
    pub recent: &'a str,
    pub value: &'a str,
    pub invalid_value: &'a str,
    pub apply: &'a str,
    pub cancel: &'a str,
}

#[derive(Clone)]
struct Draft {
    color: [u8; 4],
    hsv: Hsv,
    format: Format,
    text: String,
    invalid: bool,
}

impl Draft {
    fn new(color: [u8; 4], show_alpha: bool) -> Self {
        let mut draft = Self {
            color,
            hsv: opaque_hsv(color),
            format: Format::Hex,
            text: String::new(),
            invalid: false,
        };
        draft.refresh_text(show_alpha);
        draft
    }

    fn sample_rgb(&mut self) {
        self.color[..3].copy_from_slice(&self.hsv.rgb());
    }

    fn set_color(&mut self, color: [u8; 4]) {
        self.color = color;
        let mut hsv = opaque_hsv(color);
        if hsv.s == 0.0 {
            hsv.h = self.hsv.h;
        }
        if hsv.v == 0.0 {
            hsv.s = self.hsv.s;
        }
        self.hsv = hsv;
    }

    fn refresh_text(&mut self, show_alpha: bool) {
        self.text = self.format.encode(self.color, show_alpha);
        self.invalid = false;
    }
}

#[derive(Clone, Copy)]
struct Hsv {
    h: f32,
    s: f32,
    v: f32,
}

impl Hsv {
    fn rgb(self) -> [u8; 3] {
        rgb_from_hsv((self.h, self.s, self.v)).map(linear_u8_from_linear_f32)
    }
}

fn opaque_hsv([r, g, b, _]: [u8; 4]) -> Hsv {
    let (h, s, v) = hsv_from_rgb([r, g, b].map(|channel| f32::from(channel) / 255.0));
    Hsv { h, s, v }
}

/// Draw the swatch using the same transparency pattern as the picker.
pub fn swatch(ui: &Ui, rect: Rect, [r, g, b, a]: [u8; 4]) {
    let theme = super::ControlColors::of(ui);
    if a != 255 {
        checkers(ui, rect, theme);
    }
    ui.painter()
        .rect_filled(rect, 0.0, Color32::from_rgba_unmultiplied(r, g, b, a));
    ui.painter().rect_stroke(
        rect,
        0.0,
        Stroke::new(1.0, theme.border),
        StrokeKind::Inside,
    );
}

fn checkers(ui: &Ui, rect: Rect, theme: super::ControlColors) {
    let size = 3.0;
    let dark = theme.inset.lerp_to_gamma(theme.text, 0.16);
    let light = theme.inset.lerp_to_gamma(theme.text, 0.38);
    let mut mesh = Mesh::default();
    mesh.add_colored_rect(rect, light);
    let mut y = rect.top();
    let mut offset = 0.0;
    while y < rect.bottom() {
        let mut x = rect.left() + offset;
        while x < rect.right() {
            let square = Rect::from_min_size(pos2(x, y), Vec2::splat(size)).intersect(rect);
            mesh.add_colored_rect(square, dark);
            x += size * 2.0;
        }
        y += size;
        offset = size - offset;
    }
    ui.painter().add(mesh);
}

const RECENTS: &str = "orange-recent-colors";
const FAVORITES: &str = "orange-favorite-colors";

#[derive(Clone, Copy)]
struct ColorDrag([u8; 4]);

/// Saved swatches for hosts that persist their interface settings.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct PaletteHistory {
    pub recent: Vec<[u8; 4]>,
    pub favorites: Vec<[u8; 4]>,
}

impl PaletteHistory {
    pub fn read(ctx: &egui::Context) -> Self {
        ctx.data(|data| Self {
            recent: data.get_temp(Id::unique(RECENTS)).unwrap_or_default(),
            favorites: data.get_temp(Id::unique(FAVORITES)).unwrap_or_default(),
        })
    }

    pub fn restore(self, ctx: &egui::Context) {
        ctx.data_mut(|data| {
            for (key, source, limit) in [(RECENTS, self.recent, 8), (FAVORITES, self.favorites, 16)]
            {
                let mut colors = Vec::with_capacity(limit);
                for color in source {
                    if !colors.contains(&color) {
                        colors.push(color);
                    }
                    if colors.len() == limit {
                        break;
                    }
                }
                data.insert_temp(Id::unique(key), colors);
            }
        });
    }
}

const DEFAULT_FORMATS: &[Format] = &[Format::Hex, Format::Rgb, Format::Hsl, Format::Cmyk];

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Mode {
    Inline,
    #[default]
    SwatchPopover,
    CompactInput,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum PickerShape {
    #[default]
    Square,
    Triangle,
    Wheel,
}

#[derive(Clone, Copy, Debug)]
pub struct EyedropperLabels<'a> {
    pub trigger: &'a str,
    pub loading: &'a str,
    pub select_pixel: &'a str,
    pub desktop_unavailable: &'a str,
    pub viewport_fallback: &'a str,
}

#[derive(Clone, Copy, Debug)]
pub struct ColorPickerConfig<'a> {
    pub mode: Mode,
    pub allow_alpha: bool,
    pub shape: PickerShape,
    pub eyedropper: Option<EyedropperLabels<'a>>,
    pub formats: &'a [Format],
    pub show_recents: bool,
    pub favorites: Option<FavoriteLabels<'a>>,
    pub show_actions: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct FavoriteLabels<'a> {
    pub heading: &'a str,
    pub add: &'a str,
    pub remove: &'a str,
}

impl Default for ColorPickerConfig<'_> {
    fn default() -> Self {
        Self {
            mode: Mode::SwatchPopover,
            allow_alpha: true,
            shape: PickerShape::Square,
            eyedropper: None,
            formats: DEFAULT_FORMATS,
            show_recents: true,
            favorites: None,
            show_actions: true,
        }
    }
}

impl ColorPickerConfig<'_> {
    pub fn show(self, ui: &mut Ui, id: Id, color: &mut [u8; 4], labels: Labels<'_>) {
        if !self.allow_alpha {
            color[3] = 255;
        }
        if self.mode == Mode::Inline {
            if let Some(next) = picker_body(ui, id, *color, labels, self, false) {
                *color = next;
            }
            return;
        }
        let trigger = ui
            .horizontal(|ui| {
                let height = ui.spacing().interact_size.y;
                let (rect, response) =
                    ui.allocate_exact_size(vec2(height * 1.65, height), Sense::click_and_drag());
                swatch(ui, rect.shrink(2.0), *color);
                color_drag(ui, &response, *color, self.allow_alpha);
                let response = response
                    .accessible_name(labels.value)
                    .on_hover_text(labels.value);
                if self.mode == Mode::CompactInput {
                    let format = ui
                        .data(|data| data.get_temp(id.with("selected-format")))
                        .filter(|format| self.formats.contains(format))
                        .or_else(|| self.formats.first().copied())
                        .unwrap_or(Format::Hex);
                    let mut text = ui
                        .data(|data| data.get_temp::<String>(id.with("edit")))
                        .unwrap_or_else(|| format.encode(*color, self.allow_alpha));
                    let radius = super::control_radius(ui.ctx());
                    let frame = super::input_frame(ui, super::Surface::Dialog, radius);
                    let width =
                        (ui.available_width().min(170.0) - frame.inner_margin.sum().x).max(1.0);
                    let field = ui
                        .add(
                            egui::TextEdit::singleline(&mut text)
                                .id(id.with("compact-value"))
                                .char_limit(96)
                                .frame(frame)
                                .align(egui::Align2::LEFT_CENTER)
                                .desired_width(width),
                        )
                        .accessible_name(labels.value);
                    super::paint_input_focus(ui, &field, radius);
                    if field.changed()
                        && let Some(mut edited) = parse(&text)
                    {
                        if !self.allow_alpha {
                            edited[3] = 255;
                        }
                        *color = edited;
                    }
                    let editing = field.has_focus();
                    ui.data_mut(|data| {
                        if editing {
                            data.insert_temp(id.with("edit"), text);
                        } else {
                            data.remove::<String>(id.with("edit"));
                        }
                    });
                } else {
                    ui.add(egui::Label::new(hex(*color, self.allow_alpha)).truncate());
                }
                response
            })
            .inner;
        if let Some(next) = picker_popup(ui, &trigger, id, *color, labels, self) {
            *color = next;
        }
    }
}

/// Attach a picker to any clickable response. Returns a color when Apply is clicked.
/// Recent colors are shared by all pickers in this egui context for its lifetime.
pub fn popup(
    parent: &Ui,
    anchor: &Response,
    current: [u8; 4],
    show_alpha: bool,
    labels: Labels<'_>,
) -> Option<[u8; 4]> {
    popup_with_formats(parent, anchor, current, show_alpha, labels, DEFAULT_FORMATS)
}

/// Opens a popup with the requested set of display formats.
pub fn popup_with_formats(
    parent: &Ui,
    anchor: &Response,
    current: [u8; 4],
    show_alpha: bool,
    labels: Labels<'_>,
    formats: &[Format],
) -> Option<[u8; 4]> {
    let id = anchor.id.with("orange-color-picker");
    picker_popup(
        parent,
        anchor,
        id,
        current,
        labels,
        ColorPickerConfig {
            allow_alpha: show_alpha,
            formats,
            ..Default::default()
        },
    )
}

fn picker_popup(
    parent: &Ui,
    anchor: &Response,
    id: Id,
    current: [u8; 4],
    labels: Labels<'_>,
    config: ColorPickerConfig<'_>,
) -> Option<[u8; 4]> {
    if anchor.enabled()
        && let Some(color) = dropped_color(parent, anchor, config.allow_alpha)
    {
        overlay::close_id(parent.ctx(), id);
        parent.data_mut(|data| reset(data, id));
        if config.show_recents {
            remember_recent(parent, color);
        }
        return (color != current).then_some(color);
    }
    if !anchor.clicked() && !overlay::is_open(&anchor.ctx, id) {
        anchor.ctx.data_mut(|data| {
            data.remove::<crate::screen_picker::Session>(id.with("desktop-sample"))
        });
        return None;
    }
    let mut current = current;
    if !config.allow_alpha {
        current[3] = 255;
    }
    if anchor.clicked() {
        anchor.ctx.data_mut(|data| reset(data, id));
    }
    overlay::show(parent, anchor, id, None, |ui| {
        picker_body(ui, id, current, labels, config, true)
    })
    .and_then(|popup| popup.inner)
}

/// Discards uncommitted changes in an inline color picker.
pub fn reset(data: &mut egui::util::IdTypeMap, id: Id) {
    data.remove::<Option<Draft>>(id);
}

/// Draws a color picker in an existing menu. The menu closes on Apply or Cancel.
pub fn inline(
    ui: &mut Ui,
    id: Id,
    current: [u8; 4],
    show_alpha: bool,
    labels: Labels<'_>,
) -> Option<[u8; 4]> {
    inline_with_formats(ui, id, current, show_alpha, labels, DEFAULT_FORMATS)
}

/// Draws the picker with the given display choices. An empty list uses Hex.
pub fn inline_with_formats(
    ui: &mut Ui,
    id: Id,
    current: [u8; 4],
    show_alpha: bool,
    labels: Labels<'_>,
    formats: &[Format],
) -> Option<[u8; 4]> {
    picker_body(
        ui,
        id,
        current,
        labels,
        ColorPickerConfig {
            allow_alpha: show_alpha,
            formats,
            ..Default::default()
        },
        true,
    )
}

fn picker_body(
    ui: &mut Ui,
    id: Id,
    current: [u8; 4],
    labels: Labels<'_>,
    config: ColorPickerConfig<'_>,
    close_on_action: bool,
) -> Option<[u8; 4]> {
    let show_alpha = config.allow_alpha;
    let formats = config.formats;
    let recent_id = Id::unique(RECENTS);
    let theme = super::ControlColors::of(ui);
    let mut applied = None;
    let mut draft = ui
        .data_mut(|data| data.get_temp_mut_or_default::<Option<Draft>>(id).take())
        .unwrap_or_else(|| {
            let mut draft = Draft::new(current, show_alpha);
            if let Some(format) = ui.data(|data| data.get_temp(id.with("selected-format"))) {
                draft.format = format;
                draft.refresh_text(show_alpha);
            }
            draft
        });
    let wanted = if formats.is_empty() {
        &[Format::Hex][..]
    } else {
        formats
    };
    let choices: Vec<_> = DEFAULT_FORMATS
        .iter()
        .copied()
        .filter(|mode| wanted.contains(mode))
        .map(|mode| (mode, mode.label(show_alpha)))
        .collect();
    if !wanted.contains(&draft.format) {
        draft.format = wanted[0];
        draft.refresh_text(show_alpha);
    }
    if !show_alpha && draft.color[3] != 255 {
        draft.color[3] = 255;
        draft.refresh_text(false);
    }
    if !config.show_actions && draft.color != current {
        draft.set_color(current);
        draft.refresh_text(show_alpha);
    }
    let available = if config.mode == Mode::Inline {
        ui.available_width()
    } else {
        ui.ctx().content_rect().width() - 28.0
    };
    let width = available.clamp(1.0, 280.0);
    let track = 18.0;
    let gap = super::SPACE_MEDIUM;
    let wheel = config.shape == PickerShape::Wheel;
    let bars = f32::from(u8::from(show_alpha) + u8::from(!wheel));
    let diameter = (width - bars * (track + gap)).clamp(1.0, 180.0);
    ui.set_width(width);
    ui.spacing_mut().item_spacing.x = gap;
    let old = draft.color;
    ui.horizontal(|ui| {
        let (rect, response) = ui.allocate_exact_size(vec2(40.0, 26.0), Sense::DRAG);
        let label = hex(draft.color, show_alpha);
        let response = response.accessible_name(labels.value).on_hover_text(&label);
        swatch(ui, rect.shrink(2.0), draft.color);
        color_drag(ui, &response, draft.color, show_alpha);
        if let Some(color) = dropped_color(ui, &response, show_alpha) {
            draft.set_color(color);
        }
        ui.label(labels.value);
    });
    ui.add_space(super::SPACE_SMALL);
    ui.horizontal(|ui| {
        ui.add_space((width - diameter - bars * (track + gap)) * 0.5);
        let help = if wheel {
            format!("{} · {}", labels.hue, labels.saturation_value)
        } else {
            labels.saturation_value.to_owned()
        };
        let area = target(ui, Vec2::splat(diameter), &help);
        let tone = (!wheel).then(|| target(ui, vec2(track, diameter), labels.hue));
        let alpha = show_alpha.then(|| target(ui, vec2(track, diameter), labels.channels[3]));
        let field = area.rect;
        let triangle = match config.shape {
            PickerShape::Wheel => Some(SvTriangle::wheel(field)),
            PickerShape::Triangle => Some(SvTriangle::standalone(field)),
            PickerShape::Square => None,
        };
        if let Some(color) = dropped_color(ui, &area, show_alpha) {
            draft.set_color(color);
        } else if let Some(pos) = picker_pointer(&area) {
            if let Some(triangle) = triangle {
                let drag_id = area.id.with("hsv-drag");
                let hit = |pos| {
                    let distance = field.center().distance(pos);
                    let radius = field.width() * 0.5;
                    if wheel && (radius * WHEEL_INNER..=radius).contains(&distance) {
                        HsvDrag::Hue
                    } else if triangle.contains(pos) {
                        HsvDrag::SaturationValue
                    } else {
                        HsvDrag::Outside
                    }
                };
                let active = area.dragged() || area.is_pointer_button_down_on();
                let saved = ui.data(|data| data.get_temp(drag_id));
                let drag = if active {
                    let origin = ui
                        .input(|input| input.pointer.press_origin())
                        .unwrap_or(pos);
                    let drag = saved.unwrap_or_else(|| hit(origin));
                    ui.data_mut(|data| data.insert_temp(drag_id, drag));
                    drag
                } else {
                    ui.data_mut(|data| data.remove_temp(drag_id))
                        .unwrap_or_else(|| hit(pos))
                };
                match drag {
                    HsvDrag::Hue => {
                        let delta = pos - field.center();
                        if delta.length_sq() > 0.0 {
                            draft.hsv.h =
                                (-delta.y.atan2(delta.x) / std::f32::consts::TAU).rem_euclid(1.0);
                            draft.sample_rgb();
                        }
                    }
                    HsvDrag::SaturationValue => {
                        triangle.select(&mut draft.hsv, pos);
                        draft.sample_rgb();
                    }
                    HsvDrag::Outside => {}
                }
            } else {
                let at = ((pos - field.min) / field.size()).clamp(Vec2::ZERO, Vec2::splat(1.0));
                draft.hsv.s = at.x;
                draft.hsv.v = 1.0 - at.y;
                draft.sample_rgb();
            }
        }
        if !ui.input(|input| input.pointer.primary_down()) {
            ui.data_mut(|data| data.remove::<HsvDrag>(area.id.with("hsv-drag")));
        }
        if let Some(at) = tone.as_ref().and_then(pointer) {
            draft.hsv.h = at.y;
            draft.sample_rgb();
        }
        if let Some(at) = alpha.as_ref().and_then(pointer) {
            draft.color[3] = linear_u8_from_linear_f32(1.0 - at.y);
        }
        let hsv = draft.hsv;
        if wheel {
            hue_ring(ui, field, hsv.h);
        }
        let marker = if let Some(triangle) = triangle {
            triangle.paint(ui, hsv.h);
            triangle.marker(hsv)
        } else {
            gradient(ui, field, 8, |x, y| picker_color(hsv.h, x, 1.0 - y));
            field
                .shrink(4.5)
                .clamp(field.lerp_inside(vec2(hsv.s, 1.0 - hsv.v)))
        };
        color_marker(ui, marker);
        if let Some(tone) = tone {
            gradient(ui, tone.rect, 24, |_, y| picker_color(y, 1.0, 1.0));
            bar_mark(ui, tone.rect, hsv.h);
        }
        if let Some(alpha) = alpha {
            checkers(ui, alpha.rect, theme);
            let [r, g, b, _] = draft.color;
            gradient(ui, alpha.rect, 24, |_, y| {
                Color32::from_rgba_unmultiplied(r, g, b, linear_u8_from_linear_f32(1.0 - y))
            });
            bar_mark(ui, alpha.rect, 1.0 - f32::from(draft.color[3]) / 255.0);
        }
    });
    if draft.color != old {
        draft.refresh_text(show_alpha);
    }
    ui.add_space(super::SPACE_SMALL);
    let format = draft.format;
    let radius = super::control_radius(ui.ctx());
    let format_button = |ui: &mut Ui| {
        ui.push_id(id.with("format"), |ui| {
            let chevron = egui::Atom::paint(Vec2::splat(12.0), |ui, args| {
                super::paint_chevron(ui, args.rect.center(), 0.0, args.fallback_text_color);
            });
            super::button_styled(
                ui,
                super::Surface::Dialog,
                super::Action::Menu,
                super::ButtonStyle::Tonal,
                choices.len() > 1,
                egui::Button::new((format.label(show_alpha), chevron))
                    .min_size(vec2(70.0, super::CONTROL_HEIGHT)),
            )
        })
        .inner
    };
    let value_field = |ui: &mut Ui, draft: &mut Draft, width: f32| {
        let response = ui
            .add(
                egui::TextEdit::singleline(&mut draft.text)
                    .id(id.with("value"))
                    .frame(super::input_frame(ui, super::Surface::Dialog, radius))
                    .align(egui::Align2::LEFT_CENTER)
                    .min_size(vec2(0.0, super::CONTROL_HEIGHT))
                    .desired_width((width - 12.0).max(1.0))
                    .font(egui::TextStyle::Monospace),
            )
            .accessible_name(format!(
                "{} ({})",
                labels.value,
                draft.format.label(show_alpha)
            ));
        super::paint_input_focus(ui, &response, radius);
        response
    };
    let sample_button = |ui: &mut Ui| config.eyedropper.and_then(|tool| eyedropper(ui, id, tool));
    let (format_picker, response, sample) = if width < 182.0 {
        let (format_picker, sample) = ui
            .horizontal_wrapped(|ui| (format_button(ui), sample_button(ui)))
            .inner;
        let response = value_field(ui, &mut draft, width);
        (format_picker, response, sample)
    } else {
        ui.horizontal(|ui| {
            let format_picker = format_button(ui);
            let reserve = if config.eyedropper.is_some() {
                super::CONTROL_HEIGHT + gap
            } else {
                0.0
            };
            let value_width = width - format_picker.rect.width() - gap - reserve;
            let response = value_field(ui, &mut draft, value_width);
            (format_picker, response, sample_button(ui))
        })
        .inner
    };
    if response.changed() {
        let color = parse(&draft.text);
        draft.invalid = color.is_none();
        if let Some(mut color) = color {
            if !show_alpha {
                color[3] = 255;
            }
            draft.set_color(color);
        }
    }
    if response.lost_focus() && !draft.invalid {
        draft.refresh_text(show_alpha);
    }
    if let Some(mut color) = sample {
        if !show_alpha {
            color[3] = 255;
        }
        draft.set_color(color);
        draft.refresh_text(show_alpha);
    }
    if let Some(tool) = config.eyedropper
        && ui.data(|data| {
            data.get_temp::<crate::screen_picker::Session>(id.with("desktop-sample"))
                .is_some()
        })
    {
        ui.weak(tool.select_pixel);
    }
    if choices.len() > 1 {
        overlay::show(
            ui,
            &format_picker,
            id.with("format-popup"),
            Some(96.0),
            |ui| {
                for (mode, name) in choices {
                    if ui.selectable_label(draft.format == mode, name).clicked() {
                        draft.format = mode;
                        overlay::close(ui, MenuCloseBehavior::CloseSelf);
                    }
                }
            },
        );
    }
    if draft.format != format {
        draft.refresh_text(show_alpha);
    }
    if draft.format == Format::Rgb {
        let before_channels = draft.color;
        ui.horizontal_top(|ui| {
            let mut edited = false;
            let count = if show_alpha { 4 } else { 3 };
            let columns = if show_alpha { 4.0 } else { 3.0 };
            let cell_width = (width + gap) / columns - gap;
            for (&name, channel) in labels.channels.iter().zip(&mut draft.color).take(count) {
                edited |= ui
                    .allocate_ui_with_layout(
                        vec2(
                            cell_width,
                            16.0 + ui.spacing().item_spacing.y + ui.spacing().interact_size.y,
                        ),
                        egui::Layout::top_down(egui::Align::Center),
                        |ui| {
                            let label = ui.add_sized(
                                [cell_width, 16.0],
                                egui::Label::new(egui::RichText::new(name).weak()).truncate(),
                            );
                            ui.add_sized(
                                [cell_width, ui.spacing().interact_size.y],
                                egui::DragValue::new(channel).range(0..=255),
                            )
                            .labelled_by(label.id)
                            .changed()
                        },
                    )
                    .inner;
            }
            if edited {
                draft.set_color(draft.color);
            }
        });
        if draft.color != before_channels {
            draft.refresh_text(show_alpha);
        }
    }
    if draft.invalid {
        ui.colored_label(theme.danger, labels.invalid_value);
    }
    if let Some(favorites) = config.favorites {
        let favorites_id = Id::unique(FAVORITES);
        let mut colors = ui
            .data(|data| data.get_temp::<Vec<[u8; 4]>>(favorites_id))
            .unwrap_or_default();
        let matches_draft = |color: &[u8; 4]| {
            if show_alpha {
                *color == draft.color
            } else {
                color[..3] == draft.color[..3]
            }
        };
        let current_favorite = colors.iter().any(matches_draft);
        ui.horizontal_wrapped(|ui| {
            ui.strong(favorites.heading);
            if super::button_styled(
                ui,
                super::Surface::Dialog,
                super::Action::Secondary,
                super::ButtonStyle::Tonal,
                !draft.invalid,
                egui::Button::new(if current_favorite {
                    favorites.remove
                } else {
                    favorites.add
                }),
            )
            .clicked()
            {
                if current_favorite {
                    colors.retain(|color| !matches_draft(color));
                } else {
                    colors.insert(0, draft.color);
                    colors.truncate(16);
                }
                ui.data_mut(|data| data.insert_temp(favorites_id, colors.clone()));
            }
        });
        color_history(ui, &colors, &mut draft, show_alpha);
    }
    if config.show_recents {
        let recent = ui
            .data(|data| data.get_temp::<Vec<[u8; 4]>>(recent_id))
            .unwrap_or_default();
        if !recent.is_empty() {
            ui.label(labels.recent);
            color_history(ui, &recent, &mut draft, show_alpha);
        }
    }
    if config.show_actions {
        ui.add_space(super::SPACE_SMALL);
        ui.horizontal_wrapped(|ui| {
            if super::button(
                ui,
                super::Surface::Dialog,
                super::Action::Primary,
                !draft.invalid,
                egui::Button::new(labels.apply),
            )
            .clicked()
            {
                applied = Some(draft.color);
                if close_on_action {
                    ui.close();
                }
            }
            if super::button(
                ui,
                super::Surface::Dialog,
                super::Action::Tertiary,
                true,
                egui::Button::new(labels.cancel),
            )
            .clicked()
            {
                let format = draft.format;
                draft = Draft::new(current, show_alpha);
                draft.format = format;
                draft.refresh_text(show_alpha);
                if close_on_action {
                    ui.close();
                }
            }
        });
    } else if !draft.invalid && draft.color != current {
        applied = Some(draft.color);
    }
    if config.show_recents
        && let Some(color) = applied
    {
        remember_recent(ui, color);
    }
    ui.data_mut(|data| {
        data.insert_temp(id.with("selected-format"), draft.format);
        *data.get_temp_mut_or_default::<Option<Draft>>(id) = Some(draft);
    });
    applied
}

fn remember_recent(ui: &Ui, color: [u8; 4]) {
    ui.data_mut(|data| {
        let colors = data.get_temp_mut_or_default::<Vec<[u8; 4]>>(Id::unique(RECENTS));
        colors.retain(|item| *item != color);
        colors.insert(0, color);
        colors.truncate(8);
    });
}

fn color_drag(ui: &mut Ui, response: &Response, color: [u8; 4], alpha: bool) {
    response.dnd_set_drag_payload(ColorDrag(color));
    if response.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        if let Some(at) = response.interact_pointer_pos() {
            crate::drag_feedback::preview(
                ui,
                response.id.with("color-preview"),
                at,
                crate::control_radius(ui.ctx()),
                &hex(color, alpha),
                |ui, rect, _| swatch(ui, rect, color),
            );
        }
    } else if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
    }
}

fn dropped_color(ui: &Ui, target: &Response, alpha: bool) -> Option<[u8; 4]> {
    if target.dnd_hover_payload::<ColorDrag>().is_some() {
        let theme = crate::UiTokens::resolve(ui.ctx()).theme;
        ui.painter().rect_stroke(
            target.rect.expand(2.0),
            3,
            theme.focus_ring,
            StrokeKind::Inside,
        );
    }
    let ColorDrag(mut color) = *target.dnd_release_payload::<ColorDrag>()?;
    if !alpha {
        color[3] = 255;
    }
    Some(color)
}

fn color_history(ui: &mut Ui, colors: &[[u8; 4]], draft: &mut Draft, alpha: bool) {
    ui.horizontal_wrapped(|ui| {
        for &color in colors {
            let [r, g, b, a] = color;
            let color = [r, g, b, if alpha { a } else { 255 }];
            let label = hex(color, alpha);
            let response = super::button(
                ui,
                super::Surface::Dialog,
                super::Action::Toggle(color == draft.color),
                true,
                egui::Button::new("")
                    .sense(Sense::click_and_drag())
                    .min_size(vec2(24.0, 24.0))
                    .selected(color == draft.color),
            )
            .accessible_name(&label)
            .on_hover_text(label);
            swatch(ui, response.rect.shrink(3.0), color);
            color_drag(ui, &response, color, alpha);
            if response.clicked() {
                draft.set_color(color);
                draft.refresh_text(alpha);
            }
        }
    });
}

fn hex([r, g, b, a]: [u8; 4], alpha: bool) -> String {
    if alpha {
        format!("#{r:02X}{g:02X}{b:02X}{a:02X}")
    } else {
        format!("#{r:02X}{g:02X}{b:02X}")
    }
}

/// Text representations of the same sRGB sample. CMYK is an unprofiled conversion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Hex,
    Rgb,
    Hsl,
    Cmyk,
}

impl Format {
    fn label(self, alpha: bool) -> &'static str {
        match self {
            Self::Hex => "Hex",
            Self::Rgb if alpha => "RGBA",
            Self::Rgb => "RGB",
            Self::Hsl => "HSL",
            Self::Cmyk => "CMYK",
        }
    }

    fn encode(self, color: [u8; 4], alpha: bool) -> String {
        let [r, g, b, a] = color;
        match (self, alpha) {
            (Self::Hex, _) => hex(color, alpha),
            (Self::Rgb, false) => format!("rgb({r}, {g}, {b})"),
            (Self::Rgb, true) => {
                let alpha = format!("{:.3}", f32::from(a) / 255.0);
                let alpha = alpha.trim_end_matches('0').trim_end_matches('.');
                format!("rgba({r}, {g}, {b}, {alpha})")
            }
            (Self::Hsl, _) => hsl_text(color, alpha),
            (Self::Cmyk, _) => cmyk_text(color, alpha),
        }
    }
}

fn parse(text: &str) -> Option<[u8; 4]> {
    let text = text.trim();
    if let Some((name, body)) = text.split_once('(') {
        let body = body.strip_suffix(')')?;
        return match name.to_ascii_lowercase().as_str() {
            "rgb" | "rgba" => parse_rgb(body),
            "hsl" | "hsla" => parse_model::<3>(body, |[h, s, l]| {
                let [h, s, l] = [h.parse::<f32>().ok()?, percent(s)?, percent(l)?];
                if !h.is_finite() {
                    return None;
                }
                let h = h.rem_euclid(360.0) / 30.0;
                let chroma = s * l.min(1.0 - l);
                Some([0.0, 8.0, 4.0].map(|offset| {
                    let k = (offset + h) % 12.0;
                    l - chroma * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0)
                }))
            }),
            "cmyk" => parse_model::<4>(body, |channels| {
                let [c, m, y, k] = channels.map(percent);
                let black = 1.0 - k?;
                Some([1.0 - c?, 1.0 - m?, 1.0 - y?].map(|channel| channel * black))
            }),
            _ => None,
        };
    }
    let text = text.strip_prefix('#').unwrap_or(text);
    if !matches!(text.len(), 3 | 4 | 6 | 8) || !text.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let width = if text.len() < 6 { 1 } else { 2 };
    let mut color = [255; 4];
    for (index, channel) in color.iter_mut().take(text.len() / width).enumerate() {
        let at = index * width;
        let byte = u8::from_str_radix(&text[at..at + width], 16).ok()?;
        *channel = if width == 1 { byte * 17 } else { byte };
    }
    Some(color)
}

fn alpha_suffix(alpha: bool, a: u8) -> String {
    if alpha {
        format!(" / {:.3}", f32::from(a) / 255.0)
    } else {
        String::new()
    }
}

fn hsl_text([r, g, b, a]: [u8; 4], alpha: bool) -> String {
    let [r, g, b] = [r, g, b].map(|channel| f32::from(channel) / 255.0);
    let high = r.max(g).max(b);
    let low = r.min(g).min(b);
    let delta = high - low;
    let lightness = (high + low) * 0.5;
    let (hue, saturation) = if delta == 0.0 {
        (0.0, 0.0)
    } else {
        let sector = if high == r {
            (g - b) / delta
        } else if high == g {
            (b - r) / delta + 2.0
        } else {
            (r - g) / delta + 4.0
        };
        (
            60.0 * sector.rem_euclid(6.0),
            (delta / (2.0 * lightness.min(1.0 - lightness))).min(1.0),
        )
    };
    format!(
        "hsl({hue:.3} {:.3}% {:.3}%{})",
        saturation * 100.0,
        lightness * 100.0,
        alpha_suffix(alpha, a)
    )
}

fn cmyk_text([r, g, b, a]: [u8; 4], alpha: bool) -> String {
    let rgb = [r, g, b].map(|value| f32::from(value) / 255.0);
    let maximum = rgb[0].max(rgb[1]).max(rgb[2]);
    let [c, m, y] = rgb.map(|value| {
        if maximum > 0.0 {
            100.0 * (1.0 - value / maximum)
        } else {
            0.0
        }
    });
    format!(
        "cmyk({c:.3}% {m:.3}% {y:.3}% {:.3}%{})",
        100.0 * (1.0 - maximum),
        alpha_suffix(alpha, a)
    )
}

fn percent(text: &str) -> Option<f32> {
    let value = text.strip_suffix('%')?.parse::<f32>().ok()?;
    (0.0..=100.0).contains(&value).then_some(value / 100.0)
}

fn parse_model<const N: usize>(
    body: &str,
    rgb: impl FnOnce([&str; N]) -> Option<[f32; 3]>,
) -> Option<[u8; 4]> {
    let (body, alpha) = body
        .split_once('/')
        .map_or((body, None), |(body, alpha)| (body, Some(alpha.trim())));
    let mut components = body.split_ascii_whitespace();
    let values = std::array::from_fn(|_| components.next().unwrap_or_default());
    if components.next().is_some() {
        return None;
    }
    let alpha = match alpha {
        Some(text) if text.ends_with('%') => percent(text)?,
        Some(text) => text.parse::<f32>().ok()?,
        None => 1.0,
    };
    if !(0.0..=1.0).contains(&alpha) {
        return None;
    }
    let [r, g, b] = rgb(values)?;
    Some([r, g, b, alpha].map(linear_u8_from_linear_f32))
}

fn parse_rgb(body: &str) -> Option<[u8; 4]> {
    let (rgb, alpha) = if body.contains(',') {
        let mut parts = body.split(',').map(str::trim);
        let rgb = [parts.next()?, parts.next()?, parts.next()?];
        let alpha = parts.next();
        if parts.next().is_some() {
            return None;
        }
        (rgb, alpha)
    } else {
        let (rgb, alpha) = body
            .split_once('/')
            .map_or((body, None), |(rgb, alpha)| (rgb, Some(alpha.trim())));
        let mut parts = rgb.split_ascii_whitespace();
        let rgb = [parts.next()?, parts.next()?, parts.next()?];
        if parts.next().is_some() {
            return None;
        }
        (rgb, alpha)
    };
    let channel = |text: &str, scale| {
        let (number, scale) = text
            .strip_suffix('%')
            .map_or((text, scale), |number| (number, 100.0));
        let number = number.parse::<f32>().ok()?;
        (0.0..=scale)
            .contains(&number)
            .then(|| linear_u8_from_linear_f32(number / scale))
    };
    let [r, g, b] = rgb.map(|text| channel(text, 255.0));
    Some([
        r?,
        g?,
        b?,
        alpha.map_or(Some(255), |text| channel(text, 1.0))?,
    ])
}

fn picker_color(h: f32, s: f32, v: f32) -> Color32 {
    let [r, g, b] = Hsv { h, s, v }.rgb();
    Color32::from_rgb(r, g, b)
}

#[derive(Clone, Copy, Default)]
enum HsvDrag {
    Hue,
    SaturationValue,
    #[default]
    Outside,
}

const WHEEL_INNER: f32 = 0.80;
const WHEEL_SEGMENTS: u16 = 180;

fn hue_direction(hue: f32) -> Vec2 {
    Vec2::angled(-hue * std::f32::consts::TAU)
}

fn hue_ring(ui: &Ui, rect: Rect, hue: f32) {
    let mut mesh = Mesh::default();
    let center = rect.center();
    let radius = rect.width() * 0.5;
    let fringe = 0.5 / ui.ctx().pixels_per_point();
    for index in 0..=WHEEL_SEGMENTS {
        let hue = f32::from(index) / f32::from(WHEEL_SEGMENTS);
        let direction = hue_direction(hue);
        let color = picker_color(hue, 1.0, 1.0);
        for (distance, color) in [
            (radius + fringe, Color32::TRANSPARENT),
            (radius - fringe, color),
            (radius * WHEEL_INNER + fringe, color),
            (radius * WHEEL_INNER - fringe, Color32::TRANSPARENT),
        ] {
            mesh.vertices.push(Vertex {
                pos: center + direction * distance,
                uv: WHITE_UV,
                color,
            });
        }
        if index > 0 {
            for band in 0..3 {
                let first = u32::from(index - 1) * 4 + band;
                mesh.add_triangle(first, first + 1, first + 4);
                mesh.add_triangle(first + 1, first + 5, first + 4);
            }
        }
    }
    ui.painter().add(mesh);
    let pos = center + hue_direction(hue) * radius * ((1.0 + WHEEL_INNER) * 0.5);
    color_marker(ui, pos);
}

fn color_marker(ui: &Ui, pos: Pos2) {
    ui.painter()
        .circle_stroke(pos, 4.5, Stroke::new(2.5, Color32::BLACK));
    ui.painter()
        .circle_stroke(pos, 4.5, Stroke::new(1.0, Color32::WHITE));
}

#[derive(Clone, Copy)]
struct SvTriangle {
    white: Pos2,
    hue: Pos2,
    black: Pos2,
}

impl SvTriangle {
    fn standalone(rect: Rect) -> Self {
        let width = (rect.width() - 11.0).max(1.0);
        let height = width * 3.0_f32.sqrt() * 0.5;
        let center = rect.center();
        let top = center.y - height * 0.5;
        Self {
            white: pos2(center.x - width * 0.5, top),
            hue: pos2(center.x + width * 0.5, top),
            black: pos2(center.x, top + height),
        }
    }

    fn wheel(rect: Rect) -> Self {
        let radius = (rect.width() * 0.5 * WHEEL_INNER - 6.0).max(1.0);
        let corner = |angle| rect.center() + hue_direction(angle) * radius;
        Self {
            hue: corner(1.0 / 12.0),
            white: corner(5.0 / 12.0),
            black: corner(3.0 / 4.0),
        }
    }

    fn weights(self, point: Pos2) -> [f32; 3] {
        let white = self.white - self.black;
        let hue = self.hue - self.black;
        let point = point - self.black;
        let cross = |a: Vec2, b: Vec2| a.x * b.y - a.y * b.x;
        let divisor = cross(white, hue);
        let white_weight = cross(point, hue) / divisor;
        let hue_weight = cross(white, point) / divisor;
        [white_weight, hue_weight, 1.0 - white_weight - hue_weight]
    }

    fn contains(self, point: Pos2) -> bool {
        self.weights(point).iter().all(|weight| *weight >= -1e-6)
    }

    fn select(self, hsv: &mut Hsv, pos: Pos2) {
        let pos = if self.contains(pos) {
            pos
        } else {
            // A drag that leaves the triangle stays on the nearest edge.
            [
                (self.white, self.hue),
                (self.hue, self.black),
                (self.black, self.white),
            ]
            .map(|(start, end)| {
                let edge = end - start;
                start + edge * ((pos - start).dot(edge) / edge.length_sq()).clamp(0.0, 1.0)
            })
            .into_iter()
            .min_by(|a, b| pos.distance_sq(*a).total_cmp(&pos.distance_sq(*b)))
            .unwrap_or(pos)
        };
        let [white, hue, _] = self.weights(pos).map(|weight| weight.clamp(0.0, 1.0));
        hsv.v = (white + hue).min(1.0);
        if hsv.v > 1e-6 {
            hsv.s = hue / (white + hue);
        }
    }

    fn marker(self, hsv: Hsv) -> Pos2 {
        self.black
            + (self.white - self.black) * (hsv.v * (1.0 - hsv.s))
            + (self.hue - self.black) * (hsv.v * hsv.s)
    }

    fn paint(self, ui: &Ui, hue: f32) {
        let mut mesh = Mesh::default();
        for (pos, color) in [
            (self.white, Color32::WHITE),
            (self.hue, picker_color(hue, 1.0, 1.0)),
            (self.black, Color32::BLACK),
        ] {
            mesh.vertices.push(Vertex {
                pos,
                uv: WHITE_UV,
                color,
            });
        }
        mesh.add_triangle(0, 1, 2);
        let center = self.white + ((self.hue - self.white) + (self.black - self.white)) / 3.0;
        let fringe = 2.0 / ui.ctx().pixels_per_point();
        for pos in [self.white, self.hue, self.black] {
            mesh.vertices.push(Vertex {
                pos: pos + (pos - center).normalized() * fringe,
                uv: WHITE_UV,
                color: Color32::TRANSPARENT,
            });
        }
        for first in 0..3 {
            let next = (first + 1) % 3;
            mesh.add_triangle(first, next, first + 3);
            mesh.add_triangle(next, next + 3, first + 3);
        }
        ui.painter().add(mesh);
    }
}
#[derive(Clone)]
struct PixelCapture {
    image: std::sync::Arc<std::sync::OnceLock<std::sync::Arc<egui::ColorImage>>>,
    texture: Option<egui::TextureHandle>,
}

fn eyedropper_trigger(ui: &mut Ui, label: &str, active: bool) -> Response {
    let icon = egui::Atom::paint(Vec2::splat(16.0), |ui, args| {
        let p = args.rect.min;
        let point = |x, y| p + vec2(x, y);
        let stroke = Stroke::new(1.4, args.fallback_text_color);
        let painter = ui.painter();
        painter.add(egui::Shape::line(
            vec![
                point(2.0, 14.0),
                point(3.4, 10.5),
                point(9.0, 4.9),
                point(11.1, 7.0),
                point(5.5, 12.6),
                point(2.0, 14.0),
            ],
            stroke,
        ));
        painter.line_segment([point(7.6, 3.6), point(12.4, 8.4)], stroke);
        painter.add(egui::Shape::line(
            vec![
                point(9.1, 4.0),
                point(11.0, 2.1),
                point(12.6, 1.8),
                point(14.2, 3.4),
                point(13.9, 5.0),
                point(12.0, 6.9),
            ],
            stroke,
        ));
    });
    super::button(
        ui,
        super::Surface::Dialog,
        super::Action::Toggle(active),
        true,
        egui::Button::new(icon)
            .min_size(Vec2::splat(super::CONTROL_HEIGHT))
            .selected(active),
    )
    .accessible_name(label)
    .on_hover_text(label)
}

fn eyedropper(ui: &mut Ui, id: Id, labels: EyedropperLabels<'_>) -> Option<[u8; 4]> {
    use crate::screen_picker::Outcome;
    use std::sync::mpsc::TryRecvError;
    let session_id = id.with("desktop-sample");
    let unavailable_id = id.with("desktop-sample-unavailable");
    let session = ui.data(|data| data.get_temp::<crate::screen_picker::Session>(session_id));
    let trigger = eyedropper_trigger(ui, labels.trigger, session.is_some());
    if let Some(session) = session {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
        return match session.try_recv() {
            Err(TryRecvError::Empty) => {
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(16));
                None
            }
            result => {
                ui.data_mut(|data| data.remove::<crate::screen_picker::Session>(session_id));
                match result {
                    Ok(Outcome::Sample(color)) => Some(color),
                    Ok(Outcome::Cancelled) => None,
                    Ok(Outcome::Unavailable) | Err(_) => {
                        ui.data_mut(|data| data.insert_temp(unavailable_id, true));
                        None
                    }
                }
            }
        };
    }
    if trigger.clicked() {
        if let Some(session) = crate::screen_picker::start() {
            ui.data_mut(|data| {
                data.insert_temp(session_id, session);
                data.remove::<bool>(unavailable_id);
            });
            ui.ctx().request_repaint();
            return None;
        }
        ui.data_mut(|data| data.insert_temp(unavailable_id, true));
    }
    if ui
        .data(|data| data.get_temp::<bool>(unavailable_id))
        .unwrap_or(false)
    {
        let viewport = ui
            .button(labels.viewport_fallback)
            .on_hover_text(labels.desktop_unavailable);
        return show_viewport_eyedropper(
            ui,
            id,
            EyedropperLabels {
                select_pixel: labels.viewport_fallback,
                ..labels
            },
            &viewport,
            viewport.clicked(),
        );
    }
    None
}

#[cfg(test)]
fn viewport_eyedropper(
    ui: &mut Ui,
    id: Id,
    labels: EyedropperLabels<'_>,
    trigger: &Response,
) -> Option<[u8; 4]> {
    show_viewport_eyedropper(ui, id, labels, trigger, trigger.clicked())
}

fn show_viewport_eyedropper(
    ui: &mut Ui,
    id: Id,
    labels: EyedropperLabels<'_>,
    trigger: &Response,
    toggled: bool,
) -> Option<[u8; 4]> {
    let id = id.with("eyedropper");
    if toggled && !overlay::is_open(ui.ctx(), id) {
        let image = std::sync::Arc::new(std::sync::OnceLock::new());
        let reply = image.clone();
        let ctx = ui.ctx().clone();
        ui.ctx().request_screenshot(move |pixels| {
            let _ = reply.set(pixels);
            ctx.request_repaint();
        });
        ui.data_mut(|data| {
            data.insert_temp(
                id,
                PixelCapture {
                    image,
                    texture: None,
                },
            )
        });
    }
    let result = overlay::show_toggled(ui, trigger, id, None, toggled, |ui| {
        let mut capture = ui.data(|data| data.get_temp::<PixelCapture>(id))?;
        let Some(image) = capture.image.get() else {
            ui.label(labels.loading);
            return None;
        };
        if image.size.contains(&0) {
            return None;
        }
        ui.label(labels.select_pixel);
        if capture.texture.is_none() {
            capture.texture = Some(ui.ctx().load_texture(
                "color-eyedropper",
                image.clone(),
                egui::TextureOptions::NEAREST,
            ));
            ui.data_mut(|data| data.insert_temp(id, capture.clone()));
        }
        let texture = capture.texture.as_ref()?;
        let bounds = ui.ctx().content_rect().size() * 0.68;
        let size = texture.size_vec2();
        let scale = (bounds.x / size.x).min(bounds.y / size.y).min(1.0);
        let (rect, _) = ui.allocate_exact_size(size * scale, Sense::hover());
        ui.painter().image(
            texture.id(),
            rect,
            Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)),
            Color32::WHITE,
        );
        let response = ui
            .interact(rect, id.with("pixels"), Sense::click())
            .accessible_name(labels.select_pixel)
            .on_hover_cursor(egui::CursorIcon::Crosshair);
        let at = pointer(&response).filter(|_| response.clicked())?;
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "the normalized pointer is clamped to the image"
        )]
        let point = [
            ((at.x * size.x) as usize).min(image.size[0] - 1),
            ((at.y * size.y) as usize).min(image.size[1] - 1),
        ];
        let color = image
            .pixels
            .get(point[1] * image.size[0] + point[0])?
            .to_srgba_unmultiplied();
        overlay::close(ui, MenuCloseBehavior::CloseSelf);
        Some(color)
    })
    .and_then(|response| response.inner);
    if !overlay::is_open(ui.ctx(), id) {
        ui.data_mut(|data| data.remove::<PixelCapture>(id));
    }
    result
}

fn target(ui: &mut Ui, size: Vec2, help: &str) -> Response {
    ui.allocate_exact_size(size, Sense::click_and_drag())
        .1
        .accessible_name(help)
        .on_hover_text(help)
}

fn picker_pointer(response: &Response) -> Option<Pos2> {
    if !response.enabled()
        || !(response.clicked()
            || response.dragged()
            || response.drag_stopped()
            || response.is_pointer_button_down_on())
    {
        return None;
    }
    response.interact_pointer_pos().or_else(|| {
        if response.drag_stopped() {
            response.ctx.input(|input| input.pointer.latest_pos())
        } else {
            None
        }
    })
}

fn pointer(response: &Response) -> Option<Vec2> {
    let pos = picker_pointer(response)?;
    let rect = response.rect;
    Some(((pos - rect.min) / rect.size()).clamp(Vec2::ZERO, Vec2::splat(1.0)))
}

fn bar_mark(ui: &Ui, rect: Rect, value: f32) {
    let inset = 1.5_f32.min(rect.height() * 0.5);
    let y = egui::lerp(rect.top()..=rect.bottom(), value.clamp(0.0, 1.0))
        .clamp(rect.top() + inset, rect.bottom() - inset);
    let line = [pos2(rect.left(), y), pos2(rect.right(), y)];
    ui.painter()
        .line_segment(line, Stroke::new(3.0, Color32::BLACK));
    ui.painter()
        .line_segment(line, Stroke::new(1.0, Color32::WHITE));
}

fn gradient(ui: &Ui, rect: Rect, rows: u16, color: impl Fn(f32, f32) -> Color32) {
    let mut mesh = Mesh::default();
    for i in 0..=rows {
        let y = f32::from(i) / f32::from(rows);
        for x in [0.0, 1.0] {
            let pos: Pos2 = rect.lerp_inside(vec2(x, y));
            mesh.vertices.push(Vertex {
                pos,
                uv: WHITE_UV,
                color: color(x, y),
            });
        }
        if i > 0 {
            let top = u32::from(i - 1) * 2;
            mesh.add_triangle(top, top + 1, top + 2);
            mesh.add_triangle(top + 1, top + 3, top + 2);
        }
    }
    ui.painter().add(mesh);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn color_drop_waits_for_release_and_respects_the_destination_alpha_mode() {
        use egui::{Context, Event, Modifiers, PointerButton, RawInput};
        let ctx = Context::default();
        let original = [23, 97, 183, 64];
        let anchor = pos2(18.0, 18.0);
        let target = pos2(92.0, 18.0);
        let button = |pos, pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };

        for (alpha, expected) in [(true, original), (false, [23, 97, 183, 255])] {
            let frame = |events| {
                let mut accepted = None;
                ctx.run_ui(
                    RawInput {
                        events,
                        ..Default::default()
                    },
                    |ui| {
                        let source = ui.interact(
                            Rect::from_center_size(anchor, Vec2::splat(24.0)),
                            Id::unique("source"),
                            Sense::click_and_drag(),
                        );
                        color_drag(ui, &source, original, true);
                        let destination = ui.interact(
                            Rect::from_center_size(target, Vec2::splat(24.0)),
                            Id::unique("destination"),
                            Sense::click(),
                        );
                        accepted = dropped_color(ui, &destination, alpha);
                    },
                )
                .drop_without_applying_deltas();
                accepted
            };
            assert_eq!(frame(vec![]), None);
            assert_eq!(
                frame(vec![Event::PointerMoved(anchor), button(anchor, true)]),
                None
            );
            assert_eq!(frame(vec![Event::PointerMoved(target)]), None);
            assert_eq!(frame(vec![button(target, false)]), Some(expected));
            assert_eq!(frame(vec![]), None);
        }
    }

    #[test]
    fn hex_and_css_text_preserve_exact_eight_bit_alpha() {
        for alpha in 0..=255 {
            let color = [17, 131, 247, alpha];
            for format in [Format::Hex, Format::Rgb] {
                assert_eq!(parse(&format.encode(color, true)), Some(color));
            }
        }
        assert_eq!(parse("#1230"), Some([17, 34, 51, 0]));
        assert_eq!(parse("rgb(100% 0% 0% / 50%)"), Some([255, 0, 0, 128]));
        assert_eq!(parse("rgba(42, 22, 11, 0)"), Some([42, 22, 11, 0]));
        for invalid in [
            "#12",
            "rgba(256, 22, 11, 0)",
            "rgba(42,22,11, NaN)",
            "rgb(1,,2,3)",
        ] {
            assert_eq!(parse(invalid), None, "{invalid}");
        }
    }

    #[test]
    fn additional_display_formats_preserve_srgb_and_alpha() {
        for color in [
            [0, 0, 0, 0],
            [255, 255, 255, 255],
            [24, 167, 233, 21],
            [255, 0, 128, 128],
        ] {
            for format in [Format::Hex, Format::Rgb, Format::Hsl, Format::Cmyk] {
                assert_eq!(
                    parse(&format.encode(color, true)),
                    Some(color),
                    "{format:?}"
                );
            }
        }
        assert_eq!(parse("hsl(120 100% 50%)"), Some([0, 255, 0, 255]));
        assert_eq!(parse("cmyk(0% 100% 100% 0% / 50%)"), Some([255, 0, 0, 128]));
        assert_eq!(parse("cmyk(0% 101% 100% 0%)"), None);
    }

    #[test]
    fn changing_alpha_does_not_quantize_rgb_and_transparent_colors_keep_their_hue() {
        let rgb = [24, 167, 233];
        for alpha in [0, 1, 32, 255] {
            let mut draft = Draft::new([rgb[0], rgb[1], rgb[2], alpha], true);
            draft.sample_rgb();
            assert_eq!(draft.color, [rgb[0], rgb[1], rgb[2], alpha]);
        }
    }

    #[test]
    fn wheel_drag_stays_on_hue_and_favorites_follow_the_selected_color() {
        use orange_testkit::ui::{click, text_center};
        let ctx = egui::Context::default();
        let color = std::cell::Cell::new([255, 0, 0, 255]);
        let frame = |events| {
            let output = ctx.run_ui(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ui| {
                    let mut draft = color.get();
                    ColorPickerConfig {
                        mode: Mode::Inline,
                        shape: PickerShape::Wheel,
                        allow_alpha: false,
                        show_actions: false,
                        show_recents: false,
                        favorites: Some(FavoriteLabels {
                            heading: "Favorites",
                            add: "Add favorite",
                            remove: "Remove favorite",
                        }),
                        ..Default::default()
                    }
                    .show(
                        ui,
                        ui.scope_id(),
                        &mut draft,
                        Labels {
                            channels: ["R", "G", "B", "A"],
                            hue: "Hue",
                            saturation_value: "Saturation and value",
                            recent: "Recent",
                            value: "Color value",
                            invalid_value: "Invalid color",
                            apply: "Apply",
                            cancel: "Cancel",
                        },
                    );
                    color.set(draft);
                },
            );
            let shapes = output.shapes.clone();
            output.drop_without_applying_deltas();
            shapes
        };

        let shapes = frame(vec![]);
        let ring = shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Mesh(mesh)
                    if mesh.vertices.len() == (usize::from(WHEEL_SEGMENTS) + 1) * 4 =>
                {
                    Some(mesh)
                }
                _ => None,
            })
            .unwrap();
        let right = ring.vertices[0].pos;
        let left = ring.vertices[usize::from(WHEEL_SEGMENTS) * 2].pos;
        let center = left + (right - left) * 0.5;
        let radius = center.distance(right);
        let button = |pos, pressed| egui::Event::PointerButton {
            pos,
            pressed,
            button: egui::PointerButton::Primary,
            modifiers: egui::Modifiers::NONE,
        };
        let start = center + hue_direction(0.0) * radius * 0.9;
        let end = center + hue_direction(1.0 / 3.0) * radius * 0.35;
        frame(vec![egui::Event::PointerMoved(start), button(start, true)]);
        let triangle = |shapes: &[egui::epaint::ClippedShape]| {
            shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    egui::Shape::Mesh(mesh) if mesh.vertices.len() == 6 => Some([
                        mesh.vertices[0].pos,
                        mesh.vertices[1].pos,
                        mesh.vertices[2].pos,
                    ]),
                    _ => None,
                })
                .unwrap()
        };
        let changed = frame(vec![egui::Event::PointerMoved(end)]);
        assert_eq!(triangle(&shapes), triangle(&changed));
        frame(vec![button(end, false)]);
        assert_eq!(color.get(), [0, 255, 0, 255]);

        let shapes = frame(vec![]);
        let add = text_center(&shapes, "Add favorite").unwrap();
        click(add, egui::PointerButton::Primary, |events| {
            frame(events);
        });
        assert_eq!(PaletteHistory::read(&ctx).favorites, [color.get()]);
        let shapes = frame(vec![]);
        let remove = text_center(&shapes, "Remove favorite").unwrap();
        click(remove, egui::PointerButton::Primary, |events| {
            frame(events);
        });
        assert!(PaletteHistory::read(&ctx).favorites.is_empty());
    }

    #[test]
    fn compact_color_field_at_narrow_width_keeps_focus_selection_and_transparency() {
        for mode in [crate::ThemeMode::Light, crate::ThemeMode::Dark] {
            let ctx = egui::Context::default();
            crate::UiTokens::install(&ctx, mode, crate::Density::Compact);
            crate::UiTokens::set_radii(
                &ctx,
                Some(crate::theme::RadiusTokens {
                    radius_sm: 5,
                    radius_md: 11,
                    radius_lg: 14,
                    radius_pill: 24,
                }),
            );
            let id = Id::unique("narrow-compact-color");
            let field = id.with("compact-value");
            let mut color = [20, 140, 190, 0];
            let mut render = |events| {
                ctx.run_ui(
                    egui::RawInput {
                        events,
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(152.0, 180.0))),
                        ..Default::default()
                    },
                    |ui| {
                        ColorPickerConfig {
                            mode: Mode::CompactInput,
                            ..Default::default()
                        }
                        .show(
                            ui,
                            id,
                            &mut color,
                            Labels {
                                channels: ["R", "G", "B", "A"],
                                hue: "Hue",
                                saturation_value: "Saturation and brightness",
                                recent: "Recent",
                                value: "Color value",
                                invalid_value: "Invalid color",
                                apply: "Apply",
                                cancel: "Cancel",
                            },
                        );
                    },
                )
            };
            render(vec![]).drop_without_applying_deltas();
            ctx.memory_mut(|memory| memory.request_focus(field));
            let output = render(vec![
                egui::Event::Key {
                    key: egui::Key::A,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::COMMAND,
                },
                egui::Event::Copy,
            ]);
            let rect = ctx.read_response(field).expect("compact color field").rect;
            assert!(rect.right() <= ctx.content_rect().right());
            assert!(output.shapes.iter().any(|shape| matches!(&shape.shape,
                egui::Shape::Rect(r) if r.rect == rect && r.corner_radius.nw == 11 && r.stroke.width == 2.0
            )), "focus ring must follow the custom radius in {mode:?}");
            assert!(
                output
                    .platform_output
                    .commands
                    .iter()
                    .any(|command| matches!(command,
                        egui::OutputCommand::CopyText(text) if text == "#148CBE00"
                    )),
                "select-all must copy the entire value in {mode:?}"
            );
            assert!(
                output.shapes.iter().any(|shape| matches!(&shape.shape,
                    egui::Shape::Mesh(mesh) if mesh.vertices.first().zip(mesh.vertices.get(4))
                        .is_some_and(|(a, b)| crate::theme::contrast(a.color, b.color) >= 1.5)
                )),
                "transparent swatch must show both checker shades in {mode:?}"
            );
            output.drop_without_applying_deltas();
        }
    }

    #[test]
    fn the_picker_previews_and_round_trips_clipboard_text_before_apply() {
        let ctx = egui::Context::default();
        let current = [255, 0, 0, 255];
        let labels = Labels {
            channels: ["R", "G", "B", "A"],
            hue: "Hue",
            saturation_value: "Saturation and brightness",
            recent: "Recent",
            value: "Color value",
            invalid_value: "Invalid color",
            apply: "Use color",
            cancel: "Cancel",
        };
        let frame = |events| {
            let mut anchor = Pos2::ZERO;
            let mut picked = None;
            let output = ctx.run_ui(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ui| {
                    let button = ui.button("Picker");
                    anchor = button.rect.center();
                    picked = popup(ui, &button, current, true, labels);
                },
            );
            (anchor, picked, output)
        };
        let click = |pos| {
            let (_, picked, output) = frame(vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    pressed: true,
                    button: egui::PointerButton::Primary,
                    modifiers: egui::Modifiers::NONE,
                },
            ]);
            assert!(picked.is_none());
            output.drop_without_applying_deltas();
            frame(vec![egui::Event::PointerButton {
                pos,
                pressed: false,
                button: egui::PointerButton::Primary,
                modifiers: egui::Modifiers::NONE,
            }])
        };
        let (anchor, _, output) = frame(vec![]);
        output.drop_without_applying_deltas();
        let (_, _, output) = click(anchor);
        output.drop_without_applying_deltas();
        let (_, _, output) = frame(vec![]);
        let square = output
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Mesh(mesh) if mesh.vertices.len() == 18 => Some(Rect::from_min_max(
                    mesh.vertices[0].pos,
                    mesh.vertices.last()?.pos,
                )),
                _ => None,
            })
            .unwrap();
        assert!((square.width() - square.height()).abs() < 0.01);
        output.drop_without_applying_deltas();
        let (_, picked, output) = click(square.center());
        assert!(picked.is_none());
        let value = output
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Text(text) if text.galley.text().starts_with('#') => {
                    Some(text.pos + text.galley.size() * 0.5)
                }
                _ => None,
            })
            .unwrap();
        output.drop_without_applying_deltas();
        click(value).2.drop_without_applying_deltas();
        let modifiers = egui::Modifiers {
            ctrl: true,
            command: true,
            ..Default::default()
        };
        let select_all = || egui::Event::Key {
            key: egui::Key::A,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        };
        let pasted = "rgba(16, 155, 224, 0)";
        let (_, picked, output) = frame(vec![select_all(), egui::Event::Paste(pasted.to_owned())]);
        assert!(picked.is_none());
        output.drop_without_applying_deltas();
        let (_, picked, output) = frame(vec![select_all(), egui::Event::Copy]);
        assert!(picked.is_none());
        assert!(output.platform_output.commands.iter().any(|command| {
            matches!(command, egui::OutputCommand::CopyText(text) if text == pasted)
        }));
        let format_pos = orange_testkit::ui::text_center(&output.shapes, "Hex").unwrap();
        output.drop_without_applying_deltas();
        click(format_pos).2.drop_without_applying_deltas();
        let (_, _, output) = frame(vec![]);
        let hsl = orange_testkit::ui::text_center(&output.shapes, "HSL").unwrap();
        output.drop_without_applying_deltas();
        click(hsl).2.drop_without_applying_deltas();
        let (_, _, output) = frame(vec![]);
        assert!(output.shapes.iter().any(|shape| matches!(
            &shape.shape, egui::Shape::Text(text) if text.galley.text().starts_with("hsl")
        )));
        let apply = output
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Text(text) if text.galley.text() == labels.apply => {
                    Some(text.pos + text.galley.size() * 0.5)
                }
                _ => None,
            })
            .unwrap();
        output.drop_without_applying_deltas();
        let (_, picked, output) = click(apply);
        output.drop_without_applying_deltas();
        let picked = picked.unwrap();
        assert_eq!(picked, [16, 155, 224, 0]);
        assert_eq!(
            ctx.data_mut(|data| data.get_temp::<Vec<[u8; 4]>>(Id::unique(RECENTS))),
            Some(vec![picked])
        );
    }
}

#[cfg(test)]
#[test]
fn hsv_triangle_markers_round_trip_and_drags_project_to_edges() {
    let rect = Rect::from_min_size(Pos2::ZERO, Vec2::splat(180.0));
    for hue in [0.0, 0.25, 0.72] {
        for triangle in [SvTriangle::standalone(rect), SvTriangle::wheel(rect)] {
            let original = Hsv {
                h: hue,
                s: 0.62,
                v: 0.44,
            };
            let mut selected = Hsv {
                s: 0.0,
                v: 1.0,
                ..original
            };
            triangle.select(&mut selected, triangle.marker(original));
            assert!((selected.h - original.h).abs() < 1e-6);
            assert!((selected.s - original.s).abs() < 1e-6);
            assert!((selected.v - original.v).abs() < 1e-6);
            let beyond_hue = triangle.hue + (triangle.hue - triangle.black);
            triangle.select(&mut selected, beyond_hue);
            assert!((selected.s - 1.0).abs() < 1e-6);
            assert!((selected.v - 1.0).abs() < 1e-6);
            triangle.select(&mut selected, triangle.black);
            assert!(selected.v < 1e-6);
            assert!((selected.s - 1.0).abs() < 1e-6);
        }
    }
}
#[cfg(test)]
#[test]
fn eyedropper_samples_a_captured_viewport_pixel() {
    use orange_testkit::ui::click;
    let ctx = egui::Context::default();
    let id = Id::unique("pixel-capture-test");
    let expected = [41, 131, 229, 255];
    let trigger = std::cell::Cell::new(Pos2::ZERO);
    let frame = |events| {
        let mut picked = None;
        let output = ctx.run_ui(
            egui::RawInput {
                events,
                ..Default::default()
            },
            |ui| {
                let button = eyedropper_trigger(ui, "Sample viewport", false);
                trigger.set(button.rect.center());
                picked = viewport_eyedropper(
                    ui,
                    id,
                    EyedropperLabels {
                        trigger: "Sample viewport",
                        loading: "Capturing",
                        select_pixel: "Choose pixel",
                        desktop_unavailable: "Desktop sampling unavailable",
                        viewport_fallback: "Sample viewport",
                    },
                    &button,
                );
            },
        );
        for viewport in output.viewport_output.values() {
            for command in &viewport.commands {
                if let egui::ViewportCommand::Screenshot(callback) = command {
                    let pixels = egui::ColorImage::filled(
                        [100, 60],
                        Color32::from_rgba_unmultiplied(
                            expected[0],
                            expected[1],
                            expected[2],
                            expected[3],
                        ),
                    );
                    callback.clone().complete(std::sync::Arc::new(pixels));
                }
            }
        }
        let shapes = output.shapes.clone();
        output.drop_without_applying_deltas();
        (shapes, picked)
    };
    frame(vec![]);
    click(trigger.get(), egui::PointerButton::Primary, |events| {
        frame(events);
    });
    frame(vec![]);
    let center = ctx
        .read_response(id.with("eyedropper").with("pixels"))
        .expect("viewport sample image")
        .rect
        .center();
    let mut picked = None;
    click(center, egui::PointerButton::Primary, |events| {
        picked = frame(events).1.or(picked);
    });
    assert_eq!(picked, Some(expected));
    assert!(!overlay::is_open(&ctx, id.with("eyedropper")));
}
