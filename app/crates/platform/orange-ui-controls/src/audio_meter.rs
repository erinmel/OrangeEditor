use egui::{Align2, Color32, FontId, Pos2, Rect, Response, Sense, Stroke, Ui, pos2, vec2};

use crate::{MeterOrientation, UiTokens};

pub const MIN_DBFS: f32 = -60.0;

#[test]
fn dragging_the_rms_threshold_updates_its_level() {
    let ctx = egui::Context::default();
    let lane = Rect::from_min_size(pos2(50.0, 35.0), vec2(40.0, 120.0));
    let meter = RmsMeter {
        lane,
        zoom: 1.0,
        reading: None,
        target: None,
    };
    let mut value = -30.0;
    let mut frame = |events| {
        ctx.run_ui(
            egui::RawInput {
                events,
                ..Default::default()
            },
            |ui| {
                meter.edit_target(ui, egui::Id::unique("rms"), &mut value, "Threshold");
            },
        )
        .drop_without_applying_deltas();
        value
    };
    let start = pos2(45.0, 65.0);
    frame(vec![]);
    frame(vec![
        egui::Event::PointerMoved(start),
        egui::Event::PointerButton {
            pos: start,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        },
    ]);
    assert_eq!(
        frame(vec![egui::Event::PointerMoved(start + vec2(0.0, 30.0))]),
        -60.0
    );
}

#[derive(Clone, Copy, Debug)]
pub struct ChannelLevel {
    pub rms: f32,
    pub peak: f32,
    pub held: f32,
    pub clipped: bool,
}

impl Default for ChannelLevel {
    fn default() -> Self {
        Self {
            rms: MIN_DBFS,
            peak: MIN_DBFS,
            held: MIN_DBFS,
            clipped: false,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum MeterStyle {
    Continuous,
    Segmented,
}

/// A color and the dBFS level at which it starts.
#[derive(Clone, Copy, Debug)]
pub struct MeterZone {
    pub from_db: f32,
    pub color: Color32,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum RmsFill {
    Continuous,
    #[default]
    Segmented,
    Gradient,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct RmsStyle<'a> {
    pub fill: RmsFill,
    /// Ascending zone starts. The first color continues to the meter floor.
    pub zones: &'a [MeterZone],
}

/// Visual ballistics. Ingest block measurements in dBFS, with elapsed wall time
/// in seconds. Clip state stays latched until the host resets it.
#[derive(Clone, Copy, Debug, Default)]
pub struct PeakBallistics {
    pub level: ChannelLevel,
    hold_remaining: f32,
}

impl PeakBallistics {
    pub fn advance(&mut self, rms: f32, peak: f32, elapsed: f32) {
        self.advance_in(rms, peak, elapsed, MIN_DBFS);
    }

    fn at_floor(floor: f32) -> Self {
        Self {
            level: ChannelLevel {
                rms: floor,
                peak: floor,
                held: floor,
                clipped: false,
            },
            hold_remaining: 0.0,
        }
    }

    fn advance_in(&mut self, rms: f32, peak: f32, elapsed: f32, floor: f32) {
        let elapsed = if elapsed.is_finite() {
            elapsed.max(0.0)
        } else {
            0.0
        };
        let peak = if peak.is_nan() { floor } else { peak };
        let rms = if rms.is_nan() { floor } else { rms };
        self.level.clipped |= peak >= 0.0;
        let peak = peak.clamp(floor, 0.0);
        let rms = rms.clamp(floor, peak);
        self.level.peak = peak.max(self.level.peak - 28.0 * elapsed);
        self.level.rms = rms
            .max(self.level.rms - 38.0 * elapsed)
            .min(self.level.peak);
        if peak >= self.level.held {
            self.level.held = peak;
            self.hold_remaining = 0.65;
        } else {
            let decay_time = (elapsed - self.hold_remaining).max(0.0);
            self.hold_remaining = (self.hold_remaining - elapsed).max(0.0);
            self.level.held = (self.level.held - 18.0 * decay_time).max(self.level.peak);
        }
    }
}

pub fn amplitude_dbfs(amplitude: f32) -> f32 {
    20.0 * amplitude.abs().max(1.0e-12).log10()
}

/// Stereo PPM display. The supplied channel labels and reset labels are
/// host-localized. Clicking a clip LED clears only its channel.
pub fn stereo_meter(
    ui: &mut Ui,
    tokens: UiTokens,
    orientation: MeterOrientation,
    style: MeterStyle,
    channels: &mut [ChannelLevel; 2],
    names: [&str; 2],
    reset_labels: [&str; 2],
) -> Response {
    let vertical = orientation == MeterOrientation::Vertical;
    let h = tokens.density.row_height();
    let available = ui.available_size_before_wrap().x.max(0.0);
    let size = if vertical {
        vec2(82.0_f32.min(available), h * 6.0 + 16.0)
    } else {
        vec2(available, h * 2.15)
    };
    let (outer, response) = ui.allocate_exact_size(size, Sense::hover());
    if !ui.is_rect_visible(outer) {
        return response;
    }
    let theme = tokens.theme;
    let pixel = ui.ctx().pixels_per_point().recip();
    let show_vertical_scale = outer.width() >= h + 32.0;
    let lanes = if vertical {
        Rect::from_min_max(
            outer.min + vec2(0.0, 18.0),
            pos2(
                if show_vertical_scale {
                    outer.left() + h
                } else {
                    outer.right()
                },
                outer.bottom() - 16.0,
            ),
        )
    } else {
        let lead = (outer.width() * 0.25).min(22.0);
        let tail = (outer.width() * 0.25).min(19.0);
        Rect::from_min_max(outer.min + vec2(lead, 3.0), outer.max - vec2(tail, 17.0))
    };
    if !lanes.is_positive() {
        return response;
    }
    let painter = ui.painter_at(outer);
    let font = FontId::monospace(9.5);
    let face = MeterFace {
        painter: &painter,
        tokens,
        orientation,
        style,
        floor: MIN_DBFS,
        zoom: 1.0,
        appearance: RmsStyle::default(),
    };
    let divider = if vertical {
        lanes.width()
    } else {
        lanes.height()
    };
    let half_gap = (pixel * 0.5).min(divider * 0.15);
    for (index, level) in channels.iter_mut().enumerate() {
        let lane = if vertical {
            let mid = lanes.center().x;
            if index == 0 {
                Rect::from_min_max(lanes.min, pos2(mid - half_gap, lanes.bottom()))
            } else {
                Rect::from_min_max(pos2(mid + half_gap, lanes.top()), lanes.max)
            }
        } else {
            let mid = lanes.center().y;
            if index == 0 {
                Rect::from_min_max(lanes.min, pos2(lanes.right(), mid - half_gap))
            } else {
                Rect::from_min_max(pos2(lanes.left(), mid + half_gap), lanes.max)
            }
        };
        face.lane(lane, *level);
        let caption = if vertical {
            Rect::from_min_max(
                pos2(lane.left(), lanes.bottom()),
                pos2(lane.right(), outer.bottom()),
            )
        } else {
            Rect::from_min_max(
                pos2(outer.left(), lane.top()),
                pos2(lanes.left(), lane.bottom()),
            )
        };
        let ink = theme.text_primary();
        let mut job =
            egui::text::LayoutJob::simple_singleline(names[index].to_owned(), font.clone(), ink);
        job.wrap.max_width = caption.width();
        job.wrap.max_rows = 1;
        let galley = painter.layout_job(job);
        painter
            .with_clip_rect(caption)
            .galley(caption.center() - galley.size() * 0.5, galley, ink);
        let center = if vertical {
            lane.center_top() - vec2(0.0, 8.0)
        } else {
            pos2(lane.right().midpoint(outer.right()), lane.center().y)
        };
        let slot = if vertical {
            Rect::from_x_y_ranges(lane.x_range(), outer.y_range())
        } else {
            Rect::from_x_y_ranges(outer.x_range(), lane.y_range())
        };
        let hit = Rect::from_center_size(center, vec2(15.0, 15.0)).intersect(slot);
        let reset = ui.interact(hit, response.id.with(index), Sense::click());
        reset.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::Button, reset.enabled(), reset_labels[index])
        });
        if reset.clicked() {
            level.clipped = false;
        }
        MeterFace {
            zoom: (hit.width().min(hit.height()) / 8.0).min(1.0),
            ..face
        }
        .clip_light(center, level.clipped);
        theme.focus(ui, &reset);
        reset.on_hover_text(reset_labels[index]);
    }
    if !vertical || show_vertical_scale {
        face.scale(lanes, STEREO_TICKS);
    }
    response
}

const STEREO_TICKS: &[(i16, &str)] = &[
    (-60, "-60"),
    (-54, "-54"),
    (-48, "-48"),
    (-42, "-42"),
    (-36, "-36"),
    (-30, "-30"),
    (-24, "-24"),
    (-18, "-18"),
    (-12, "-12"),
    (-6, "-6"),
    (0, "0"),
];
const MONO_TICKS: &[(i16, &str)] = &[
    (-120, "-120"),
    (-100, "-100"),
    (-80, "-80"),
    (-60, "-60"),
    (-40, "-40"),
    (-30, "-30"),
    (-20, "-20"),
    (-10, "-10"),
    (0, "0"),
];

struct MeterFace<'a> {
    painter: &'a egui::Painter,
    tokens: UiTokens,
    orientation: MeterOrientation,
    style: MeterStyle,
    floor: f32,
    zoom: f32,
    appearance: RmsStyle<'a>,
}

impl MeterFace<'_> {
    fn clip_light(&self, center: Pos2, clipped: bool) {
        let red = self.tokens.theme.meter_zone_inks()[2];
        let ink = if clipped {
            red
        } else {
            self.tokens.theme.bg_canvas().lerp_to_gamma(red, 0.25)
        };
        self.painter.circle_filled(center, 4.0 * self.zoom, ink);
    }

    fn lane(&self, lane: Rect, level: ChannelLevel) {
        paint_lane(
            self.painter,
            lane,
            self.tokens.theme,
            self.orientation,
            self.style,
            self.floor,
            level,
            self.appearance,
        );
    }

    fn scale(&self, lanes: Rect, ticks: &[(i16, &str)]) {
        paint_scale(
            self.painter,
            lanes,
            self.tokens.theme,
            self.orientation,
            self.floor,
            ticks,
            self.zoom,
        );
    }
}

pub const RMS_FLOOR_DBFS: f32 = -120.0;

#[derive(Clone, Copy)]
struct RmsMotion {
    ballistics: PeakBallistics,
    time: f64,
}

/// Single-channel RMS version of the shared meter. A missing reading clears the
/// lane immediately. The optional target is a document value supplied by the caller.
#[derive(Debug, Clone, Copy)]
pub struct RmsMeter {
    pub lane: Rect,
    pub zoom: f32,
    pub reading: Option<f32>,
    pub target: Option<(f32, Color32)>,
}

#[derive(Debug, Clone, Copy)]
pub struct ChannelReading {
    pub rms: f32,
    pub peak: f32,
    pub clipped: bool,
}

impl RmsMeter {
    pub fn show(self, ui: &Ui, painter: &egui::Painter, id: egui::Id, tokens: UiTokens) {
        self.show_channels(ui, painter, id, tokens, &[]);
    }

    /// Adds channel lanes and latched sample-peak lights when the host has real
    /// channel measurements. The target still refers to the aggregate RMS rule.
    pub fn show_channels(
        self,
        ui: &Ui,
        painter: &egui::Painter,
        id: egui::Id,
        tokens: UiTokens,
        channels: &[(&str, ChannelReading)],
    ) {
        self.show_styled(ui, painter, id, tokens, channels, RmsStyle::default());
    }

    pub fn show_styled(
        self,
        ui: &Ui,
        painter: &egui::Painter,
        id: egui::Id,
        tokens: UiTokens,
        channels: &[(&str, ChannelReading)],
        style: RmsStyle<'_>,
    ) {
        self.show_lanes(ui, painter, id, tokens, channels, None, style);
    }

    /// Draws empty stereo lanes and clears their peak history. The target remains
    /// visible so the meter can still be used to edit its threshold.
    pub fn show_stereo_preview(
        self,
        ui: &Ui,
        painter: &egui::Painter,
        id: egui::Id,
        tokens: UiTokens,
        labels: [&str; 2],
    ) {
        self.show_lanes(
            ui,
            painter,
            id,
            tokens,
            &[],
            Some(labels),
            RmsStyle::default(),
        );
    }

    /// Makes the threshold handle editable. Call before painting the meter
    /// and pass the updated value to its target.
    pub fn edit_target(self, ui: &Ui, id: egui::Id, db: &mut f32, label: &str) -> Response {
        let y = meter_position(self.lane, MeterOrientation::Vertical, RMS_FLOOR_DBFS, *db);
        let center = pos2(self.lane.left() - 5.0 * self.zoom, y);
        let hit = Rect::from_center_size(center, vec2(20.0, 20.0) * self.zoom);
        let mut response = ui
            .interact(hit, id.with("threshold"), Sense::click_and_drag())
            .on_hover_and_drag_cursor(egui::CursorIcon::ResizeVertical)
            .on_hover_text(label);
        let before = *db;
        if let Some(point) = response.interact_pointer_pos() {
            *db = self.db_at(point).round();
        }
        if response.has_focus() {
            let [up, down] =
                crate::consume_plain_keys(ui, [egui::Key::ArrowUp, egui::Key::ArrowDown]);
            *db = (*db + f32::from(up) - f32::from(down)).clamp(RMS_FLOOR_DBFS, 0.0);
        }
        if before != *db {
            response.mark_changed();
        }
        response
            .widget_info(|| egui::WidgetInfo::slider(response.enabled(), f64::from(*db), label));
        let theme = UiTokens::resolve(ui.ctx()).theme;
        theme.focus(ui, &response);
        response
    }

    #[allow(clippy::too_many_arguments)]
    fn show_lanes(
        self,
        ui: &Ui,
        painter: &egui::Painter,
        id: egui::Id,
        tokens: UiTokens,
        channels: &[(&str, ChannelReading)],
        preview: Option<[&str; 2]>,
        appearance: RmsStyle<'_>,
    ) {
        if !self.lane.is_positive()
            || !self.lane.is_finite()
            || !self.lane.size().is_finite()
            || !self.zoom.is_finite()
            || self.zoom <= 0.0
            || !ui.is_rect_visible(self.lane)
        {
            return;
        }
        let floor = RMS_FLOOR_DBFS;
        let face = MeterFace {
            painter,
            tokens,
            orientation: MeterOrientation::Vertical,
            style: if appearance.fill == RmsFill::Segmented {
                MeterStyle::Segmented
            } else {
                MeterStyle::Continuous
            },
            floor,
            zoom: self.zoom,
            appearance,
        };
        let lanes = self.lane;
        let gap = (0.5 / ui.pixels_per_point()).min(lanes.width() * 0.25);
        let middle = lanes.center().x;
        let split = [
            Rect::from_min_max(lanes.min, pos2(middle - gap, lanes.bottom())),
            Rect::from_min_max(pos2(middle + gap, lanes.top()), lanes.max),
        ];
        let draw = |channel: usize, lane: Rect, label: &str, reading: Option<ChannelReading>| {
            let level = Self::advance(
                ui,
                id.with(channel),
                reading.map(|reading| (reading.rms, reading.peak)),
            );
            face.lane(lane, level);
            face.clip_light(
                lane.center_top() - vec2(0.0, 7.0 * self.zoom),
                reading.is_some_and(|reading| reading.clipped),
            );
            let _ = painter.text(
                lane.center_bottom() + vec2(0.0, 7.0 * self.zoom),
                Align2::CENTER_CENTER,
                label,
                FontId::monospace(10.0 * self.zoom),
                tokens.theme.text_primary(),
            );
        };
        match (channels, preview) {
            ([(left, first), (right, second)], _) => {
                draw(0, split[0], left, Some(*first));
                draw(1, split[1], right, Some(*second));
            }
            ([(name, reading)], _) => {
                draw(0, lanes, name, Some(*reading));
                ui.data_mut(|data| data.remove::<RmsMotion>(id.with(1)));
            }
            (_, Some([left, right])) => {
                draw(0, split[0], left, None);
                draw(1, split[1], right, None);
                ui.data_mut(|data| data.remove::<RmsMotion>(id));
            }
            _ => {
                let level = Self::advance(ui, id, self.reading.map(|db| (db, db)));
                face.lane(lanes, level);
                face.clip_light(
                    lanes.center_top() - vec2(0.0, 7.0 * self.zoom),
                    level.clipped,
                );
                ui.data_mut(|data| {
                    data.remove::<RmsMotion>(id.with(0));
                    data.remove::<RmsMotion>(id.with(1));
                });
            }
        }
        face.scale(lanes, MONO_TICKS);
        if let Some((db, ink)) = self.target.filter(|(db, _)| db.is_finite()) {
            let y = meter_position(lanes, MeterOrientation::Vertical, floor, db);
            let left = lanes.left();
            let z = self.zoom;
            let span = left..=lanes.right();
            painter.hline(
                span.clone(),
                y,
                Stroke::new(3.0 * z, tokens.theme.bg_canvas()),
            );
            painter.hline(span, y, Stroke::new(1.5 * z, ink));
            painter.add(egui::Shape::convex_polygon(
                vec![
                    pos2(left - 10.0 * z, y - 5.0 * z),
                    pos2(left - 4.0 * z, y - 5.0 * z),
                    pos2(left + 1.0 * z, y),
                    pos2(left - 4.0 * z, y + 5.0 * z),
                    pos2(left - 10.0 * z, y + 5.0 * z),
                ],
                ink,
                Stroke::new(z, tokens.theme.bg_canvas()),
            ));
        }
    }

    fn advance(ui: &Ui, id: egui::Id, reading: Option<(f32, f32)>) -> ChannelLevel {
        let floor = RMS_FLOOR_DBFS;
        let now = ui.input(|input| input.time);
        if let Some((rms, peak)) = reading.filter(|(rms, peak)| rms.is_finite() && peak.is_finite())
        {
            let level = ui.data_mut(|data| {
                let mut state = data.get_temp::<RmsMotion>(id).unwrap_or(RmsMotion {
                    ballistics: PeakBallistics::at_floor(floor),
                    time: now,
                });
                #[expect(
                    clippy::cast_possible_truncation,
                    reason = "elapsed display time is bounded"
                )]
                let elapsed = (now - state.time).clamp(0.0, 10.0) as f32;
                state.ballistics.advance_in(rms, peak, elapsed, floor);
                state.time = now;
                data.insert_temp(id, state);
                state.ballistics.level
            });
            let peak = peak.clamp(floor, 0.0);
            if level.peak > peak || level.rms > rms.clamp(floor, peak) || level.held > level.peak {
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(16));
            }
            level
        } else {
            ui.data_mut(|data| data.remove::<RmsMotion>(id));
            PeakBallistics::at_floor(floor).level
        }
    }

    pub fn db_at(self, point: Pos2) -> f32 {
        let height = self.lane.height();
        if height <= 0.0
            || !height.is_finite()
            || !point.y.is_finite()
            || !self.lane.top().is_finite()
        {
            return RMS_FLOOR_DBFS;
        }
        let fraction = ((point.y - self.lane.top()) / height).clamp(0.0, 1.0);
        RMS_FLOOR_DBFS * fraction
    }
}

fn meter_position(lane: Rect, orientation: MeterOrientation, floor: f32, db: f32) -> f32 {
    let db = if db.is_nan() { floor } else { db };
    let fraction = ((db - floor) / -floor).clamp(0.0, 1.0);
    match orientation {
        MeterOrientation::Vertical => egui::lerp(lane.y_range(), 1.0 - fraction),
        MeterOrientation::Horizontal => egui::lerp(lane.x_range(), fraction),
    }
}

#[allow(
    clippy::too_many_arguments,
    reason = "shared meter lane geometry and appearance"
)]
fn paint_lane(
    painter: &egui::Painter,
    lane: Rect,
    theme: crate::theme::Theme,
    orientation: MeterOrientation,
    style: MeterStyle,
    floor: f32,
    level: ChannelLevel,
    appearance: RmsStyle<'_>,
) {
    if !lane.is_positive() {
        return;
    }
    let vertical = orientation == MeterOrientation::Vertical;
    let pixel = painter.ctx().pixels_per_point().recip();
    let scale = |db| meter_position(lane, orientation, floor, db);
    let colors = theme.meter_zone_inks();
    let position = |lane: Rect, db| {
        if vertical {
            pos2(lane.center().x, scale(db))
        } else {
            pos2(scale(db), lane.center().y)
        }
    };
    let interval = |start, end| {
        let a: Pos2 = position(lane, start);
        let b: Pos2 = position(lane, end);
        if vertical {
            Rect::from_min_max(pos2(lane.left(), b.y), pos2(lane.right(), a.y))
        } else {
            Rect::from_min_max(pos2(a.x, lane.top()), pos2(b.x, lane.bottom()))
        }
    };
    let [low, mid, high] = colors;
    let default = [
        MeterZone {
            from_db: floor,
            color: low,
        },
        MeterZone {
            from_db: -20.0,
            color: mid,
        },
        MeterZone {
            from_db: -9.0,
            color: high,
        },
    ];
    let zones = appearance.zones;
    let zones = if !zones.is_empty()
        && zones
            .iter()
            .all(|zone| (floor..=0.0).contains(&zone.from_db))
        && zones
            .windows(2)
            .all(|pair| pair[0].from_db < pair[1].from_db)
    {
        zones
    } else {
        &default
    };
    if vertical && appearance.fill == RmsFill::Gradient {
        let mut stops = Vec::with_capacity(zones.len() + 2);
        stops.push(crate::visualizations::MeterStop {
            fraction: 0.0,
            color: zones[0].color,
        });
        for zone in zones {
            stops.push(crate::visualizations::MeterStop {
                fraction: (zone.from_db - floor) / -floor,
                color: zone.color,
            });
        }
        stops.push(crate::visualizations::MeterStop {
            fraction: 1.0,
            color: zones[zones.len() - 1].color,
        });
        crate::visualizations::paint_vertical_meter(
            painter,
            lane,
            (level.peak - floor) / -floor,
            0.0,
            &stops,
            theme.text_primary(),
            0.22,
        );
    } else {
        for (index, zone) in zones.iter().enumerate() {
            let start = if index == 0 { floor } else { zone.from_db };
            let end = zones.get(index + 1).map_or(0.0, |next| next.from_db);
            painter.rect_filled(
                interval(start, end),
                0,
                theme.bg_canvas().lerp_to_gamma(zone.color, 0.22),
            );
            if level.peak > start {
                painter.rect_filled(interval(start, level.peak.min(end)), 0, zone.color);
            }
        }
    }
    if let MeterStyle::Segmented = style {
        let step = if floor < MIN_DBFS { 4.0 } else { 2.0 };
        let length = if vertical {
            lane.height()
        } else {
            lane.width()
        };
        if length * step / -floor >= 2.0 * pixel {
            let mut dividers = egui::Mesh::default();
            let mut db = -step;
            while db > floor {
                let tick = position(lane, db);
                let rect = if vertical {
                    Rect::from_center_size(tick, vec2(lane.width(), pixel))
                } else {
                    Rect::from_center_size(tick, vec2(pixel, lane.height()))
                };
                dividers.add_colored_rect(rect, theme.bg_canvas());
                db -= step;
            }
            painter.add(egui::Shape::mesh(dividers));
        }
    }
    let inset = if vertical {
        vec2(lane.width() * 0.27, 0.0)
    } else {
        vec2(0.0, lane.height() * 0.3)
    };
    if level.rms > floor {
        painter.rect_filled(
            interval(floor, level.rms).shrink2(inset),
            0,
            Color32::from_white_alpha(if theme.dark { 150 } else { 195 }),
        );
    }
    if level.held > floor {
        let tick = position(lane, level.held);
        let stroke = Stroke::new(2.0 * pixel, theme.text_primary());
        if vertical {
            painter.hline(lane.x_range(), tick.y, stroke);
        } else {
            painter.vline(tick.x, lane.y_range(), stroke);
        }
    }
}

fn paint_scale(
    painter: &egui::Painter,
    lanes: Rect,
    theme: crate::theme::Theme,
    orientation: MeterOrientation,
    floor: f32,
    ticks: &[(i16, &str)],
    zoom: f32,
) {
    let vertical = orientation == MeterOrientation::Vertical;
    let pixel = painter.ctx().pixels_per_point().recip();
    let font = FontId::monospace(9.5 * zoom);
    for &(db, label) in ticks {
        let at = meter_position(lanes, orientation, floor, f32::from(db));
        let stroke = Stroke::new(pixel, theme.text_muted);
        if vertical {
            painter.hline(
                lanes.right() + zoom..=lanes.right() + 5.0 * zoom,
                at,
                stroke,
            );
            painter.text(
                pos2(lanes.right() + 8.0 * zoom, at),
                Align2::LEFT_CENTER,
                label,
                font.clone(),
                theme.text_muted,
            );
        } else {
            painter.vline(at, lanes.bottom()..=lanes.bottom() + 4.0 * zoom, stroke);
            if lanes.width() >= 280.0
                || db % 12 == 0 && lanes.width() >= 150.0
                || lanes.width() >= 32.0 && (f32::from(db) == floor || db == 0)
            {
                painter.text(
                    pos2(at, lanes.bottom() + 5.0 * zoom),
                    Align2::CENTER_TOP,
                    label,
                    font.clone(),
                    theme.text_muted,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stereo_meters_fit_a_compact_column_in_both_orientations() {
        let ctx = egui::Context::default();
        ctx.run_ui(egui::RawInput::default(), |ui| {
            ui.set_width(24.0);
            let tokens = UiTokens::resolve(ui.ctx());
            let bounds = ui.available_rect_before_wrap();
            for orientation in [MeterOrientation::Vertical, MeterOrientation::Horizontal] {
                let mut levels = [ChannelLevel::default(); 2];
                let meter = stereo_meter(
                    ui,
                    tokens,
                    orientation,
                    MeterStyle::Segmented,
                    &mut levels,
                    ["Left", "Right"],
                    ["Reset left", "Reset right"],
                );
                assert!(bounds.contains_rect(meter.rect));
                let lights = [0usize, 1].map(|index| {
                    let light = ui
                        .ctx()
                        .read_response(meter.id.with(index))
                        .expect("clip reset remains available");
                    assert!(meter.rect.contains_rect(light.rect));
                    light.rect
                });
                assert!(!lights[0].intersects(lights[1]));
            }
        })
        .drop_without_applying_deltas();
    }

    #[test]
    fn rms_meter_shares_ballistics_at_the_trigger_floor_and_clears_on_disconnect() {
        let ctx = egui::Context::default();
        let lane = Rect::from_min_size(pos2(8.0, 8.0), vec2(40.0, 120.0));
        let id = egui::Id::unique("rms-test");
        for (index, reading) in [Some(-70.0), Some(-100.0), None].into_iter().enumerate() {
            let time = [0.0, 0.2, 0.3][index];
            let mut state = None;
            ctx.run_ui(
                egui::RawInput {
                    time: Some(time),
                    ..Default::default()
                },
                |ui| {
                    let meter = RmsMeter {
                        lane,
                        zoom: 1.0,
                        reading,
                        target: Some((-35.0, Color32::YELLOW)),
                    };
                    assert_eq!(meter.db_at(lane.left_top()), 0.0);
                    assert_eq!(meter.db_at(lane.left_bottom()), RMS_FLOOR_DBFS);
                    meter.show(ui, ui.painter(), id, UiTokens::resolve(&ctx));
                    state = ui.data(|data| data.get_temp::<RmsMotion>(id));
                },
            )
            .drop_without_applying_deltas();
            match index {
                0 => assert_eq!(state.unwrap().ballistics.level.rms, -70.0),
                1 => {
                    let level = state.unwrap().ballistics.level;
                    assert!(-100.0 < level.rms && level.rms < -70.0);
                    assert_eq!(level.held, -70.0);
                }
                _ => assert!(state.is_none()),
            }
        }
    }

    #[test]
    fn rms_meter_paints_each_live_channel_and_only_its_own_clip_light() {
        let ctx = egui::Context::default();
        let lane = Rect::from_min_size(pos2(20.0, 20.0), vec2(44.0, 160.0));
        let mut red = Color32::TRANSPARENT;
        let output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let tokens = UiTokens::resolve(&ctx);
            red = tokens.theme.meter_zone_inks()[2];
            RmsMeter {
                lane,
                zoom: 1.0,
                reading: Some(-16.0),
                target: None,
            }
            .show_channels(
                ui,
                ui.painter(),
                egui::Id::unique("stereo-test"),
                tokens,
                &[
                    (
                        "L",
                        ChannelReading {
                            rms: -12.0,
                            peak: 0.0,
                            clipped: true,
                        },
                    ),
                    (
                        "R",
                        ChannelReading {
                            rms: -30.0,
                            peak: -18.0,
                            clipped: false,
                        },
                    ),
                ],
            );
        });
        let lit = output
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                egui::Shape::Circle(dot) if dot.fill == red && dot.center.y < lane.top() => {
                    Some(dot.center)
                }
                _ => None,
            })
            .collect::<Vec<_>>();
        assert!(matches!(lit.as_slice(), [left] if left.x < lane.center().x));
        for label in ["L", "R"] {
            assert!(output.shapes.iter().any(|shape| matches!(&shape.shape,
                egui::Shape::Text(text) if text.galley.text() == label)));
        }
        output.drop_without_applying_deltas();
    }

    #[test]
    fn single_rms_lane_shows_and_clears_its_clip_light() {
        let ctx = egui::Context::default();
        let lane = Rect::from_min_size(pos2(20.0, 20.0), vec2(44.0, 160.0));
        let id = egui::Id::unique("single-clip");
        for (reading, clipped) in [(Some(0.2), true), (Some(-15.0), true), (None, false)] {
            let mut red = Color32::TRANSPARENT;
            let output = ctx.run_ui(egui::RawInput::default(), |ui| {
                let tokens = UiTokens::resolve(&ctx);
                red = tokens.theme.meter_zone_inks()[2];
                RmsMeter {
                    lane,
                    zoom: 1.0,
                    reading,
                    target: None,
                }
                .show(ui, ui.painter(), id, tokens);
            });
            assert_eq!(
                output.shapes.iter().any(|item| matches!(&item.shape,
                egui::Shape::Circle(dot) if dot.center.x == lane.center().x
                    && dot.center.y < lane.top() && dot.fill == red)),
                clipped
            );
            output.drop_without_applying_deltas();
        }
    }

    #[test]
    fn invalid_meter_samples_and_pointer_geometry_are_safe() {
        let mut meter = PeakBallistics::default();
        meter.advance(f32::NAN, f32::NAN, f32::INFINITY);
        assert_eq!(meter.level.rms, MIN_DBFS);
        assert_eq!(meter.level.peak, MIN_DBFS);
        assert!(!meter.level.clipped);
        meter.advance(f32::NEG_INFINITY, f32::INFINITY, -1.0);
        assert_eq!(meter.level.rms, MIN_DBFS);
        assert_eq!(meter.level.peak, 0.0);
        assert!(meter.level.clipped);

        let collapsed = RmsMeter {
            lane: Rect::from_min_size(pos2(10.0, 10.0), vec2(30.0, 0.0)),
            zoom: 1.0,
            reading: None,
            target: None,
        };
        assert_eq!(collapsed.db_at(collapsed.lane.center()), RMS_FLOOR_DBFS);
        assert_eq!(collapsed.db_at(pos2(10.0, f32::NAN)), RMS_FLOOR_DBFS);
    }

    #[test]
    fn clip_latches_and_hold_decays_after_the_hold_window() {
        let mut meter = PeakBallistics::default();
        meter.advance(-12.0, 1.0, 0.01);
        assert!(meter.level.clipped);
        assert_eq!(meter.level.held, 0.0);
        meter.advance(-55.0, -42.0, 0.5);
        assert_eq!(meter.level.held, 0.0);
        meter.advance(-55.0, -42.0, 0.5);
        assert!(meter.level.held < 0.0 && meter.level.held >= meter.level.peak);
        assert!(meter.level.clipped);
    }
}
