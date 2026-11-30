use std::time::Duration;

use egui::{Button, Response, Ui};
use orange_ui_controls::{
    Action, ControlSize, Divider, Surface, UiTokens, button, components,
    navigation::{
        self, CalendarDate, CalendarDayMarker, CalendarDayStyle, CalendarMonthPair,
        CalendarMonthStyle, CalendarPickerConfig, CalendarRange, ClockPickerConfig,
        DayPeriodLabels, IntervalUnit, MultiSelect, MultiSelectLabels, RepeatInterval,
        SearchDropdown, TableCellStyle, TableColumnWidths, TableSort, TimeOfDay,
    },
    overlay,
    patterns::{self, CheckState, OptionRow, OptionStyle, Tone},
    service_status::{self, ServiceRow, Status},
    table_filter::{AppliedColumnFilter, ColumnFilterDraft, ColumnKind, Condition, FilterError},
};

#[derive(Clone, Copy)]
pub(super) enum Glyph {
    Wave,
    Files,
    Search,
    Sun,
    Moon,
    Copy,
    Edit,
    Play,
    Trash,
    Browse,
}

impl Glyph {
    pub(super) fn atom(self) -> egui::Atom<'static> {
        egui::Atom::paint(egui::Vec2::splat(16.0), move |ui, args| {
            self.draw(ui, args.rect, args.fallback_text_color)
        })
    }

    pub(super) fn draw(self, ui: &Ui, rect: egui::Rect, ink: egui::Color32) {
        #[cfg(feature = "icons")]
        {
            use orange_ui_controls::icons::{self, ControlIcon, Lucide, UiIcon, phosphor};
            let icon = match self {
                Self::Files => return ControlIcon::Folder.draw(ui, rect, ink),
                Self::Search => return ControlIcon::Search.draw(ui, rect, ink),
                Self::Trash => return ControlIcon::Delete.draw(ui, rect, ink),
                Self::Browse => return ControlIcon::OpenFolder.draw(ui, rect, ink),
                Self::Wave => UiIcon::Phosphor(phosphor::WAVEFORM),
                Self::Sun => UiIcon::Lucide(Lucide::Sun),
                Self::Moon => UiIcon::Lucide(Lucide::Moon),
                Self::Copy => UiIcon::Lucide(Lucide::Copy),
                Self::Edit => UiIcon::Material(icons::EDIT),
                Self::Play => UiIcon::Lucide(Lucide::Play),
            };
            icons::draw_centered_icon(ui, rect, icon, ink);
        }
        #[cfg(not(feature = "icons"))]
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            match self {
                Self::Wave => "~",
                Self::Files => "F",
                Self::Search => "?",
                Self::Sun => "+",
                Self::Moon => "-",
                Self::Copy => "C",
                Self::Edit => "E",
                Self::Play => ">",
                Self::Trash => "D",
                Self::Browse => "F",
            },
            egui::FontId::proportional(14.0),
            ink,
        );
    }
}

pub(super) fn icon(ui: &mut Ui, glyph: Glyph) -> Response {
    let (rect, response) = ui.allocate_exact_size(egui::Vec2::splat(18.0), egui::Sense::hover());
    glyph.draw(ui, rect, ui.visuals().text_color());
    response
}

pub(super) fn icon_button(ui: &mut Ui, glyph: Glyph, label: &str) -> Response {
    orange_ui_controls::icon_button(
        ui,
        ui.spacing().interact_size.y + 4.0,
        None,
        None,
        |ui, rect, ink| glyph.draw(ui, rect, ink),
    )
    .accessible_name(label)
    .on_hover_text(label)
}

pub(super) fn search_field(
    ui: &mut Ui,
    id: &str,
    value: &mut String,
    hint: &str,
    width: f32,
) -> Response {
    orange_ui_controls::search(
        ui,
        id,
        value,
        hint,
        Glyph::Search.atom(),
        "Clear search",
        Some(width),
    )
}
#[derive(Clone, Copy, PartialEq)]
enum Filter {
    All,
    Wav,
    Presets,
}

#[derive(Clone, Copy)]
enum Dialog {
    Confirm,
    Form,
    Settings,
    Media,
}

struct Toast {
    id: u64,
    label: &'static str,
    tone: Tone,
    started: f64,
    lifetime: patterns::ToastLifetime,
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
enum TableVariant {
    Tonal,
    Striped,
    Scrolling,
    Actions,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
enum TrackValue {
    Name(&'static str),
    Duration(u16),
}

const TRACKS: [(&str, u16); 5] = [
    ("Room", 42),
    ("Brass", 106),
    ("Bass", 72),
    ("Voice", 61),
    ("Piano", 72),
];

struct TrackOrder {
    sort: TableSort,
    rows: [usize; TRACKS.len()],
}

impl Default for TrackOrder {
    fn default() -> Self {
        Self {
            sort: TableSort::default(),
            rows: std::array::from_fn(|index| index),
        }
    }
}

impl TrackOrder {
    fn rows(&mut self, sort: TableSort) -> [usize; TRACKS.len()] {
        if self.sort != sort {
            self.rows = std::array::from_fn(|index| index);
            sort.order(&mut self.rows, |column, &a, &b| match column {
                0 => TRACKS[a].0.cmp(TRACKS[b].0),
                _ => TRACKS[a].1.cmp(&TRACKS[b].1),
            });
            self.sort = sort;
        }
        self.rows
    }
}

fn track_action(
    ui: &mut Ui,
    key: (&'static str, usize),
    size: egui::Vec2,
    button: Button<'_>,
) -> Response {
    let id = ui.scope_id().with(key);
    orange_ui_controls::layout::slot(ui, size, egui::Layout::top_down(egui::Align::Min), |ui| {
        ui.scope_builder(egui::UiBuilder::new().scope_id(id), |ui| {
            ui.add_sized(size, button)
        })
        .inner
    })
    .inner
}

#[cfg(test)]
#[test]
fn sorted_and_filtered_track_buttons_keep_identity_for_keyboard_activation() {
    let ctx = egui::Context::default();
    let mut order = TrackOrder::default();
    let mut focused_track = None;
    let mut frame = |sort, filter, events| {
        let mut activated = None;
        ctx.run_ui(
            egui::RawInput {
                events,
                ..Default::default()
            },
            |ui| {
                egui::Grid::new("tracks").show(ui, |ui| {
                    for index in order.rows(sort) {
                        if filter == Some(index) {
                            continue;
                        }
                        let row = track_action(
                            ui,
                            ("track", index),
                            egui::vec2(100.0, 24.0),
                            Button::new(TRACKS[index].0),
                        );
                        if index == 2 {
                            assert_eq!(*focused_track.get_or_insert(row.id), row.id);
                        }
                        if row.clicked() {
                            activated = Some(index);
                        }
                        ui.end_row();
                    }
                });
            },
        )
        .drop_without_applying_deltas();
        (focused_track, activated)
    };
    let mut sort = TableSort::default();
    let (focus, _) = frame(sort, None, vec![]);
    ctx.memory_mut(|memory| memory.request_focus(focus.unwrap()));
    sort.set(1, true);
    frame(sort, Some(1), vec![]);
    assert!(ctx.memory(|memory| memory.has_focus(focus.unwrap())));
    let (_, activated) = frame(
        sort,
        Some(4),
        vec![egui::Event::Key {
            key: egui::Key::Enter,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }],
    );
    assert_eq!(activated, Some(2));
}

pub(super) struct Catalog {
    radio: [usize; 3],
    checks: [bool; 3],
    mixed: CheckState,
    switches: [bool; 4],
    tabs: [usize; 4],
    inspector_open: [bool; 4],
    page: usize,
    page_size: usize,
    month_only: CalendarDate,
    sort: TableSort,
    track_order: TrackOrder,
    table_variant: TableVariant,
    active_track: Option<usize>,
    track_filters: [AppliedColumnFilter<TrackValue>; 2],
    track_filter_drafts: [ColumnFilterDraft<TrackValue>; 2],
    services: [Status; 4],
    track_queries: [String; 2],
    step: usize,
    dropdown: MultiSelect<&'static str>,
    combo: usize,
    format_picker: SearchDropdown,
    region_picker: SearchDropdown,
    region: usize,
    query: String,
    expanded: bool,
    filter: Filter,
    modal: Option<Dialog>,
    tab: usize,
    draft: String,
    project: String,
    notes: String,
    bold: bool,
    checklist: bool,
    menu_monitor: bool,
    date: CalendarDate,
    inline_date: CalendarDate,
    inline_month: CalendarDate,
    calendar_agenda: bool,
    range_months: CalendarMonthPair,
    range: CalendarRange,
    applied_range: CalendarRange,
    interval: RepeatInterval,
    timer_seconds: f64,
    timer_started: Option<f64>,
    stopwatch: bool,
    time: TimeOfDay,
    twelve_hour: bool,
    repeat_next: Option<f64>,
    repeat_count: u32,
    alarm: Option<jiff::Timestamp>,
    timestamp: Option<f32>,
    toasts: Vec<Toast>,
    next_toast: u64,
    deleted: bool,
}

impl Default for Catalog {
    fn default() -> Self {
        Self {
            radio: [0; 3],
            checks: [true, false, true],
            mixed: CheckState::Mixed,
            switches: [true, false, true, false],
            tabs: [0, 0, 1, 1],
            inspector_open: [true; 4],
            page: 0,
            page_size: 20,
            month_only: local_day(),
            sort: TableSort::default(),
            track_order: TrackOrder::default(),
            table_variant: TableVariant::Striped,
            active_track: None,
            track_filters: Default::default(),
            track_filter_drafts: Default::default(),
            services: [
                Status::Connected,
                Status::Connected,
                Status::Degraded,
                Status::Idle,
            ],
            track_queries: Default::default(),
            step: 1,
            dropdown: MultiSelect::default(),
            combo: 0,
            format_picker: SearchDropdown::default(),
            region_picker: SearchDropdown::default(),
            region: 0,
            query: String::new(),
            expanded: false,
            filter: Filter::All,
            modal: None,
            tab: 0,
            draft: String::new(),
            project: "Session 01".into(),
            notes: "Check room tone before the first take.".into(),
            bold: false,
            checklist: false,
            menu_monitor: true,
            date: local_day(),
            inline_date: local_day(),
            inline_month: local_day(),
            calendar_agenda: false,
            range_months: CalendarMonthPair::consecutive(local_day()),
            range: CalendarRange::default(),
            applied_range: CalendarRange::default(),
            interval: RepeatInterval {
                count: std::num::NonZeroU16::new(10).unwrap(),
                unit: IntervalUnit::Minutes,
            },
            timer_seconds: 60.0,
            timer_started: None,
            stopwatch: false,
            time: TimeOfDay::new(0, 0, 42),
            twelve_hour: false,
            repeat_next: None,
            repeat_count: 0,
            alarm: None,
            timestamp: None,
            toasts: Vec::new(),
            next_toast: 0,
            deleted: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Demo {
    Menus,
    Services,
    Profiles,
    Dialogs,
    DateTime,
    Calendar,
    Feedback,
    SortableTable,
    Selection,
    Navigation,
}

impl Catalog {
    pub(super) fn take_timestamp(&mut self) -> Option<f32> {
        self.timestamp.take()
    }

    pub(super) fn selections(&mut self, ui: &mut Ui, tokens: UiTokens) {
        ui.heading("Selection controls");
        for (label, size) in [
            ("Sm", orange_ui_controls::ControlSize::Compact),
            ("Md", orange_ui_controls::ControlSize::Standard),
            ("Lg", orange_ui_controls::ControlSize::Comfortable),
        ] {
            ui.scope(|ui| {
                size.apply(ui.spacing_mut());
                ui.horizontal_wrapped(|ui| {
                    ui.strong(label);
                    for (name, tone) in [
                        ("Primary", orange_ui_controls::ButtonTone::Primary),
                        ("Info", orange_ui_controls::ButtonTone::Info),
                        ("Success", orange_ui_controls::ButtonTone::Success),
                        ("Warning", orange_ui_controls::ButtonTone::Warning),
                        ("Danger", orange_ui_controls::ButtonTone::Danger),
                    ] {
                        orange_ui_controls::button_with(
                            ui,
                            Surface::Card,
                            orange_ui_controls::ButtonSpec::new(
                                orange_ui_controls::ButtonStyle::Tonal,
                                tone,
                            ),
                            Button::new(name),
                        );
                    }
                });
            });
        }
        for (index, (title, style, rows)) in [
            (
                "Inline radio",
                OptionStyle::Inline,
                [("Stereo", ""), ("Mono", "")],
            ),
            (
                "Description radio",
                OptionStyle::Description,
                [
                    ("Local", "Use the recordings in this project."),
                    ("Remote", "Use shared session files."),
                ],
            ),
            (
                "Selection cards",
                OptionStyle::Card,
                [
                    ("Studio", "Low-latency monitoring"),
                    ("Field", "Portable recording"),
                ],
            ),
        ]
        .into_iter()
        .enumerate()
        {
            ui.strong(title);
            for (choice, (label, description)) in rows.into_iter().enumerate() {
                let option = OptionRow {
                    title: label,
                    description: (!description.is_empty()).then_some(description),
                    shortcut: None,
                    style,
                    exclusive: true,
                };
                if option
                    .show(ui, tokens, self.radio[index] == choice, |ui| {
                        icon(ui, [Glyph::Wave, Glyph::Files][choice]);
                    })
                    .clicked()
                {
                    self.radio[index] = choice;
                }
            }
        }
        Divider::Section.show(ui, tokens);
        ui.heading("Checkboxes and switches");
        super::check(ui, &mut self.checks[0], "Standard checkbox");
        patterns::tri_checkbox(ui, tokens, "Mixed selection", &mut self.mixed);
        for (index, style, title, description, shortcut) in [
            (1, OptionStyle::Chip, "Tags", None, None),
            (
                2,
                OptionStyle::Card,
                "Monitor input",
                Some("Send the input to the monitor bus."),
                Some("Ctrl+M"),
            ),
        ] {
            if (OptionRow {
                title,
                description,
                shortcut,
                style,
                exclusive: false,
            })
            .show(ui, tokens, self.checks[index], |ui| {
                icon(ui, Glyph::Wave);
            })
            .clicked()
            {
                self.checks[index] = !self.checks[index];
            }
        }
        components::switch(ui, tokens, &mut self.switches[0], "Default switch");
        tokens.scope(
            ui,
            Some(orange_ui_controls::Density::Comfy),
            |ui, tokens| {
                components::switch_with(
                    ui,
                    tokens,
                    &mut self.switches[1],
                    "Comfy labeled switch",
                    components::SwitchLabel::Before,
                    |_, _, _, _| {},
                );
            },
        );
        components::switch_with(
            ui,
            tokens,
            &mut self.switches[2],
            "Day / night",
            components::SwitchLabel::After,
            |ui, rect, ink, on| {
                if on { Glyph::Sun } else { Glyph::Moon }.draw(ui, rect, ink);
            },
        );
        components::card(ui, tokens, |ui| {
            ui.strong("Audio monitoring");
            components::switch_with(
                ui,
                tokens,
                &mut self.switches[3],
                "Follow session output",
                components::SwitchLabel::Inside {
                    off: "Off",
                    on: "On",
                },
                |_, _, _, _| {},
            );
        });
    }

    pub(super) fn show(&mut self, ui: &mut Ui, tokens: UiTokens, demos: &[Demo]) {
        let mut panels = demos
            .split(|demo| matches!(demo, Demo::Calendar))
            .peekable();
        while let Some(group) = panels.next() {
            super::card_grid(ui, group.len(), 295.0, 2, |ui, index| {
                self.show_card(ui, tokens, group[index]);
            });
            if panels.peek().is_some() {
                self.show_card(ui, tokens, Demo::Calendar);
            }
        }
    }

    fn show_card(&mut self, ui: &mut Ui, tokens: UiTokens, demo: Demo) {
        ui.push_id(demo, |ui| {
            components::card(ui, tokens, |ui| {
                ui.set_min_width(ui.available_width());
                match demo {
                    Demo::Menus => self.menus(ui, tokens),
                    Demo::Services => self.service_status(ui),
                    Demo::Profiles => super::profiles::show(ui, tokens),
                    Demo::Dialogs => self.dialogs(ui, tokens),
                    Demo::DateTime => self.pickers(ui, tokens),
                    Demo::Calendar => self.calendars(ui),
                    Demo::Feedback => self.feedback(ui, tokens),
                    Demo::SortableTable => self.table(ui, tokens),
                    Demo::Selection => {
                        self.selections(ui, tokens);
                        Divider::Section.show(ui, tokens);
                        self.tabs(ui, tokens);
                    }
                    Demo::Navigation => {
                        ui.heading("Pagination and steps");
                        let first_item = self.page.saturating_mul(self.page_size);
                        let before = self.page_size;
                        let current = format!("{} per page", self.page_size);
                        orange_ui_controls::select(
                            ui,
                            Surface::Card,
                            egui::Id::unique("page-size"),
                            &mut self.page_size,
                            &current,
                            &[
                                (10, "10 per page"),
                                (20, "20 per page"),
                                (50, "50 per page"),
                                (100, "100 per page"),
                            ],
                        );
                        if before != self.page_size {
                            self.page = first_item / self.page_size;
                        }
                        navigation::pagination_full(
                            ui,
                            &mut self.page,
                            20_000usize.div_ceil(self.page_size),
                            navigation::PageLabels {
                                first: "First page",
                                previous: "Previous page",
                                next: "Next page",
                                last: "Last page",
                                page: "Page",
                                jump: "Jump to page",
                                of: "of",
                            },
                        );
                        navigation::stepper(
                            ui,
                            tokens,
                            &["Source", "Edit", "Publish"],
                            &mut self.step,
                        );
                    }
                }
            });
        });
    }

    fn tabs(&mut self, ui: &mut Ui, tokens: UiTokens) {
        use orange_ui_controls::tabs::{Tab, TabEvent, TabStyle};
        ui.heading("Tab styles");
        for (index, (label, style)) in [
            ("Tonal pill", TabStyle::TonalPill),
            ("Soft bordered", TabStyle::SoftBordered),
            ("Underline", TabStyle::UnderlineTabs),
            ("Enclosed", TabStyle::EnclosedTabs),
        ]
        .into_iter()
        .enumerate()
        {
            ui.weak(label);
            let tabs = [
                Tab {
                    id: 0,
                    label: "Mix",
                    badge: None,
                    icon: Some(Glyph::Wave.atom()),
                    close_label: None,
                },
                Tab {
                    id: 1,
                    label: "Takes",
                    badge: Some("4"),
                    icon: None,
                    close_label: None,
                },
                Tab {
                    id: 2,
                    label: "Inspector",
                    badge: None,
                    icon: None,
                    close_label: Some("Close Inspector"),
                },
            ];
            let visible = tabs
                .into_iter()
                .filter(|tab| tab.id != 2 || self.inspector_open[index]);
            match style.show(
                ui,
                ui.scope_id().with(index),
                tokens,
                self.tabs[index],
                visible,
            ) {
                Some(TabEvent::Select(next)) => self.tabs[index] = next,
                Some(TabEvent::Close(_)) => {
                    self.inspector_open[index] = false;
                    if self.tabs[index] == 2 {
                        self.tabs[index] = 1;
                    }
                }
                None => {}
            }
            if !self.inspector_open[index] && ui.small_button("Reopen Inspector").clicked() {
                self.inspector_open[index] = true;
            }
        }
    }

    fn table(&mut self, ui: &mut Ui, tokens: UiTokens) {
        ui.heading("Sortable track table");
        let style = ui.weak("Table style");
        orange_ui_controls::pill_segmented(
            ui,
            tokens,
            &style,
            &mut self.table_variant,
            &[
                (TableVariant::Tonal, "Tonal columns"),
                (TableVariant::Striped, "Striped rows"),
                (TableVariant::Scrolling, "Scroll"),
                (TableVariant::Actions, "Actions"),
            ],
        );
        if self.table_variant == TableVariant::Scrolling {
            let content_width = ui.available_width().max(510.0);
            orange_ui_controls::scroll_view::ScrollView::default().show(
                ui,
                tokens,
                egui::ScrollArea::horizontal().auto_shrink([false, true]),
                |ui| {
                    ui.set_width(content_width);
                    self.track_table(ui);
                },
            );
        } else {
            self.track_table(ui);
        }
    }

    fn track_table(&mut self, ui: &mut Ui) {
        if self.track_filters.iter().any(AppliedColumnFilter::active) {
            ui.horizontal_wrapped(|ui| {
                for (filter, label) in self.track_filters.iter_mut().zip(["Track", "Duration"]) {
                    if filter.active()
                        && patterns::filter_chip(ui, label, &format!("Remove {label} filter"))
                            .clicked()
                    {
                        *filter = Default::default();
                    }
                }
            });
        }
        let durations = TRACKS.map(|(_, seconds)| format!("{}:{:02}", seconds / 60, seconds % 60));
        let actions = self.table_variant == TableVariant::Actions;
        let tonal = self.table_variant == TableVariant::Tonal;
        let striped = self.table_variant == TableVariant::Striped;
        let theme = UiTokens::resolve(ui.ctx()).theme;
        let widths = TableColumnWidths::new(
            ui.available_width(),
            ui.spacing().item_spacing.x,
            2,
            actions.then_some(60.0),
        );
        let width = widths.flexible();
        let height = ui.spacing().interact_size.y;
        let visible_count = egui::Grid::new(("gallery-track-table", self.table_variant))
            .num_columns(if actions { 3 } else { 2 })
            .with_row_color(move |row, _| {
                if row == 0 && !tonal {
                    Some(theme.nested_surface(2))
                } else if striped && row % 2 == 0 {
                    Some(theme.nested_surface(1))
                } else {
                    None
                }
            })
            .min_col_width(0.0)
            .min_row_height(height)
            .show(ui, |ui| {
                for (column, (name, kind)) in [
                    ("Track", ColumnKind::Text),
                    ("Duration", ColumnKind::Duration),
                ]
                .into_iter()
                .enumerate()
                {
                    let values = TRACKS
                        .iter()
                        .zip(&durations)
                        .map(|(&(track, seconds), duration)| {
                            if column == 0 {
                                (TrackValue::Name(track), track)
                            } else {
                                (TrackValue::Duration(seconds), duration.as_str())
                            }
                        })
                        .collect::<std::collections::BTreeMap<_, _>>();
                    ui.push_id(column, |ui| {
                        navigation::table_cell_styled(
                            ui,
                            egui::vec2(width, height),
                            TableCellStyle {
                                alignment: egui::Align::Min,
                                fill: tonal.then(|| theme.nested_surface(column + 2)),
                            },
                            |ui| {
                                let button_width = height.min(width / 2.0);
                                let title_width =
                                    (width - button_width - ui.spacing().item_spacing.x).max(1.0);
                                ui.allocate_ui(egui::vec2(title_width, height), |ui| {
                                    ui.set_width(title_width);
                                    self.sort.header(ui, column, name);
                                });
                                self.track_filter_popup(
                                    ui,
                                    column,
                                    name,
                                    kind,
                                    values,
                                    button_width,
                                );
                            },
                        );
                    });
                }
                if let Some(width) = widths.trailing() {
                    ui.add_sized(
                        [width, height],
                        egui::Label::new("Action")
                            .truncate()
                            .halign(egui::Align::Center),
                    );
                }
                ui.end_row();
                let mut visible_count = 0;
                for index in self.track_order.rows(self.sort) {
                    let (name, seconds) = TRACKS[index];
                    if !(self.track_filters[0].matches_text(&TrackValue::Name(name), name)
                        && self.track_filters[1]
                            .matches_number(&TrackValue::Duration(seconds), f64::from(seconds)))
                    {
                        continue;
                    }
                    visible_count += 1;
                    if actions {
                        if track_action(
                            ui,
                            ("track", index),
                            egui::vec2(width, height),
                            Button::new((name, egui::Atom::grow()))
                                .selected(self.active_track == Some(index))
                                .truncate(),
                        )
                        .clicked()
                        {
                            self.active_track = Some(index);
                        }
                    } else {
                        navigation::table_cell_styled(
                            ui,
                            egui::vec2(width, height),
                            TableCellStyle {
                                alignment: egui::Align::Min,
                                fill: tonal.then(|| theme.nested_surface(1)),
                            },
                            |ui| {
                                ui.add_space(6.0);
                                ui.add(egui::Label::new(name).truncate());
                            },
                        );
                    }
                    navigation::table_cell_styled(
                        ui,
                        egui::vec2(width, height),
                        TableCellStyle {
                            alignment: egui::Align::Max,
                            fill: tonal.then(|| theme.nested_surface(2)),
                        },
                        |ui| {
                            ui.add_space(6.0);
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(&durations[index]).monospace(),
                                )
                                .truncate(),
                            );
                        },
                    );
                    if let Some(width) = widths.trailing()
                        && track_action(
                            ui,
                            ("cue", index),
                            egui::vec2(width, height),
                            Button::new("Cue").truncate(),
                        )
                        .clicked()
                    {
                        self.active_track = Some(index);
                        self.timestamp = Some(f32::from(seconds));
                    }
                    ui.end_row();
                }
                visible_count
            })
            .inner;
        let active_filters = self
            .track_filters
            .iter()
            .filter(|filter| filter.active())
            .count();
        if active_filters != 0 {
            ui.horizontal_wrapped(|ui| {
                ui.weak(format!(
                    "{visible_count} of {} tracks · {active_filters} filters",
                    TRACKS.len()
                ));
                if super::action(ui, "Clear filters").clicked() {
                    self.track_filters = Default::default();
                }
            });
        }
        if visible_count == 0 {
            ui.weak("No tracks match the filters.");
        }
    }

    fn track_filter_popup(
        &mut self,
        ui: &mut Ui,
        column: usize,
        name: &str,
        kind: ColumnKind,
        values: std::collections::BTreeMap<TrackValue, &str>,
        button_width: f32,
    ) {
        let applied = &mut self.track_filters[column];
        let toggle =
            orange_ui_controls::icon_button(ui, button_width, None, None, |ui, rect, ink| {
                let points = [
                    (-5.0, -4.0),
                    (5.0, -4.0),
                    (1.5, 0.0),
                    (1.5, 4.0),
                    (-1.5, 5.0),
                    (-1.5, 0.0),
                    (-5.0, -4.0),
                ]
                .map(|(x, y)| rect.center() + egui::vec2(x, y));
                let color = if applied.active() {
                    UiTokens::resolve(ui.ctx()).theme.primary
                } else {
                    ink
                };
                ui.painter().add(egui::Shape::line(
                    points.to_vec(),
                    egui::Stroke::new(1.3, color),
                ));
            })
            .accessible_name(if applied.active() {
                format!("Filter {name}, active")
            } else {
                format!("Filter {name}")
            })
            .on_hover_text(format!("Filter {name}"));
        let popup_id = toggle.id.with("filter");
        let draft = &mut self.track_filter_drafts[column];
        let query = &mut self.track_queries[column];
        if toggle.clicked() && !overlay::is_open(ui.ctx(), popup_id) {
            *draft = applied.draft().clone();
            query.clear();
        }
        let width = (ui.ctx().content_rect().width() - 24.0).clamp(1.0, 232.0);
        overlay::show(ui, &toggle, popup_id, Some(width), |ui| {
            ui.set_width(width);
            ui.strong(name);
            let sort_labels = match kind {
                ColumnKind::Text => ["Sort A–Z", "Sort Z–A"],
                _ => ["Smallest first", "Largest first"],
            };
            ui.horizontal_wrapped(|ui| {
                for (index, label) in sort_labels.into_iter().enumerate() {
                    let descending = index == 1;
                    if ui
                        .selectable_label(self.sort.active() == Some((column, descending)), label)
                        .clicked()
                    {
                        self.sort.set(column, descending);
                    }
                }
                if self.sort.active().is_some_and(|(key, _)| key == column)
                    && super::action(ui, "Clear sort").clicked()
                {
                    self.sort.clear();
                }
            });
            ui.separator();
            filter_conditions(ui, draft, kind);
            ui.separator();
            ui.label("Values");
            search_field(ui, "column-values", query, "Find values", width);
            let search = query.to_lowercase();
            let visible = || {
                values
                    .iter()
                    .filter(|(_, label)| label.to_lowercase().contains(&search))
            };
            egui::ScrollArea::vertical()
                .max_height(120.0)
                .show(ui, |ui| {
                    for (&key, &label) in visible() {
                        let mut checked = !draft.excluded.contains(&key);
                        if super::check(ui, &mut checked, label).changed() {
                            draft.set_included([&key], checked);
                        }
                    }
                });
            let shown = visible().count();
            let has_values = shown > 0;
            if !has_values {
                ui.weak("No matching values");
            } else {
                let selected = visible()
                    .filter(|(key, _)| !draft.excluded.contains(key))
                    .count();
                ui.weak(format!("{selected} of {shown} shown values selected"));
            }
            ui.horizontal_wrapped(|ui| {
                for (button, included) in [("Select shown", true), ("Deselect shown", false)] {
                    if ui.add_enabled(has_values, Button::new(button)).clicked() {
                        draft.set_included(visible().map(|(key, _)| key), included);
                    }
                }
                if super::action(ui, "Reset draft").clicked() {
                    *draft = ColumnFilterDraft::default();
                    query.clear();
                }
            });
            let next = draft.apply(kind);
            if let Err(error) = &next {
                let message = match error {
                    FilterError::UnsupportedCondition => "Choose a condition for this column.",
                    FilterError::MissingFirst => "Enter a value.",
                    FilterError::InvalidFirst => match kind {
                        ColumnKind::Duration => "Enter seconds, M:SS or H:MM:SS.",
                        _ => "Enter a valid number.",
                    },
                    FilterError::MissingLast => "Enter the end value.",
                    FilterError::InvalidLast => match kind {
                        ColumnKind::Duration => "Enter end seconds, M:SS or H:MM:SS.",
                        _ => "Enter a valid end number.",
                    },
                    FilterError::ReversedBounds => "The end must be at or after the start.",
                };
                ui.colored_label(UiTokens::resolve(ui.ctx()).theme.danger, message);
            }
            ui.horizontal_wrapped(|ui| {
                let (cancel, apply) = orange_ui_controls::confirm_cancel(
                    ui,
                    Surface::Dialog,
                    "Apply filter",
                    "Cancel",
                    orange_ui_controls::ButtonTone::Primary,
                    next.is_ok(),
                );
                if apply.clicked()
                    && let Ok(next) = next
                {
                    *applied = next;
                    toggle.request_focus();
                    overlay::close(ui, overlay::MenuCloseBehavior::CloseSelf);
                }
                if cancel.clicked() {
                    toggle.request_focus();
                    overlay::close(ui, overlay::MenuCloseBehavior::CloseSelf);
                }
            });
        });
    }

    fn service_status(&mut self, ui: &mut Ui) {
        ui.heading("Service connections");
        const NAMES: [&str; 4] = [
            "Twitch Broadcaster",
            "Twitch Bot",
            "YouTube Broadcaster",
            "YouTube Bot",
        ];
        let connected = self
            .services
            .iter()
            .filter(|status| **status == Status::Connected)
            .count();
        let summary = if connected == 4 {
            Status::Connected
        } else if self
            .services
            .iter()
            .any(|status| matches!(status, Status::Connected | Status::Degraded))
        {
            Status::Degraded
        } else if self.services.contains(&Status::Disconnected) {
            Status::Disconnected
        } else {
            Status::Idle
        };
        let snapshots = self.services;
        let rows: [_; 4] = std::array::from_fn(|index| ServiceRow {
            name: NAMES[index],
            status: snapshots[index],
            detail: match snapshots[index] {
                Status::Connected => [
                    "31 ms · Connected",
                    "48 ms · Connected",
                    "57 ms · Connected",
                    "42 ms · Connected",
                ][index],
                Status::Degraded => "240 ms · Degraded",
                Status::Disconnected => "Disconnected",
                Status::Idle => "Idle",
            },
        });
        service_status::dropdown_with_actions(
            ui,
            ui.scope_id(),
            &format!("Connected ({connected}/4)"),
            summary,
            &rows,
            |ui, index| {
                let (label, next) = match snapshots[index] {
                    Status::Connected => ("Disconnect", Status::Disconnected),
                    Status::Degraded => ("Reconnect", Status::Connected),
                    Status::Disconnected | Status::Idle => ("Connect", Status::Connected),
                };
                if button(
                    ui,
                    Surface::Dialog,
                    Action::Secondary,
                    true,
                    Button::new(label),
                )
                .clicked()
                {
                    self.services[index] = next;
                }
                if button(
                    ui,
                    Surface::Dialog,
                    Action::Tertiary,
                    true,
                    Button::new("Logs"),
                )
                .clicked()
                {
                    self.push_toast(ui, Tone::Info, NAMES[index]);
                }
            },
        );
    }

    fn menus(&mut self, ui: &mut Ui, tokens: UiTokens) {
        ui.heading("Menus and searchable dropdowns");
        let example = orange_ui_controls::split_button(
            ui,
            Surface::Card,
            orange_ui_controls::ButtonSpec::new(
                orange_ui_controls::ButtonStyle::Tonal,
                orange_ui_controls::ButtonTone::Primary,
            ),
            Button::new("Save"),
            "Other save actions",
            |ui| {
                let selected = super::menu_action(ui, "Save As").clicked();
                if selected {
                    ui.close();
                }
                selected
            },
        );
        let feedback = ui.scope_id().with("split-save-result");
        if example.inner.0.clicked() || example.inner.1 == Some(true) {
            let message = if example.inner.0.clicked() {
                "Save selected"
            } else {
                "Save As selected"
            };
            ui.data_mut(|data| data.insert_temp(feedback, message));
        }
        if let Some(message) = ui.data(|data| data.get_temp::<&'static str>(feedback)) {
            ui.weak(message);
        }
        patterns::help_popover(ui, "About save actions", |ui| {
            ui.label(
                "Save updates the current file. Save As lets you choose another name or location.",
            );
        });
        orange_ui_controls::layout::toolbar(ui, tokens, |ui| {
            let context = super::action(ui, "Right-click for context menu");
            overlay::context_menu(ui, &context, context.id.with("session-menu"), |ui| {
                self.menu_rows(ui, tokens)
            });
            orange_ui_controls::layout::toolbar_overflow(ui, "More actions", |ui| {
                self.menu_rows(ui, tokens)
            });
        });

        let formats = [
            ("wav", "WAV"),
            ("flac", "FLAC"),
            ("mp3", "MP3"),
            ("ogg", "Ogg"),
        ];
        let options = formats.map(|(_, label)| label);
        let format = ui.strong("Export format");
        self.format_picker
            .show(
                ui,
                egui::Id::unique("gallery-format"),
                &mut self.combo,
                &options,
                Some("Search audio formats"),
                |query, label| navigation::search_rank(query, label).is_some(),
            )
            .labelled_by(format.id);
        ui.add_space(tokens.density.spacing().xs);
        let region = ui.strong("Region");
        self.region_picker
            .show(
                ui,
                egui::Id::unique("gallery-region"),
                &mut self.region,
                &["Brazil", "Canada", "Malaysia", "Mexico", "Morocco", "Peru"],
                None,
                |_, _| true,
            )
            .labelled_by(region.id)
            .on_hover_text("Open the list, then type the first letter of a region.");
        ui.add_space(tokens.density.spacing().xs);
        ui.strong("Compatible formats");
        self.dropdown.show_choices(
            ui,
            MultiSelectLabels {
                trigger: "Choose formats",
                filter: "Filter formats",
                clear_filter: Some("Clear format filter"),
            },
            &formats,
            |label| format!("Remove {label}"),
        );
        ui.separator();
        let search_label = if self.expanded {
            "Hide asset filters"
        } else {
            "Find assets"
        };
        let search = button(
            ui,
            Surface::Card,
            Action::Toggle(self.expanded),
            true,
            Button::new((Glyph::Search.atom(), search_label)),
        );
        ui.ctx()
            .accesskit_node_builder(search.id, |node| node.set_expanded(self.expanded));
        if search.clicked() {
            self.expanded = !self.expanded;
            ui.ctx()
                .data_mut(|data| data.remove::<bool>(search.id.with("opened")));
        }
        if self.expanded {
            let width = ui.available_width();
            let field = search_field(ui, "asset-search", &mut self.query, "Search assets", width);
            if self.expanded
                && !ui
                    .ctx()
                    .data(|data| data.get_temp::<bool>(search.id.with("opened")))
                    .unwrap_or(false)
            {
                field.request_focus();
                ui.ctx()
                    .data_mut(|data| data.insert_temp(search.id.with("opened"), true));
            }
            if field.has_focus()
                && ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
            {
                self.expanded = false;
                search.request_focus();
            }
            let label = ui.weak("Asset type");
            orange_ui_controls::pill_segmented(
                ui,
                tokens,
                &label,
                &mut self.filter,
                &[
                    (Filter::All, "All"),
                    (Filter::Wav, "WAV"),
                    (Filter::Presets, "Presets"),
                ],
            );
            let query = self.query.to_lowercase();
            let mut found = false;
            for (name, category) in [
                ("rehearsal.wav", Filter::Wav),
                ("Studio Preset", Filter::Presets),
            ] {
                if (self.filter == Filter::All || self.filter == category)
                    && name.to_lowercase().contains(&query)
                {
                    found = true;
                    ui.label(name);
                }
            }
            if !found {
                ui.weak("No matching assets.");
            }
        }
    }

    fn menu_rows(&mut self, ui: &mut Ui, tokens: UiTokens) {
        ui.set_width((ui.ctx().content_rect().width() - 24.0).clamp(1.0, 170.0));
        if orange_ui_controls::menu::row_with_icon(
            ui,
            tokens,
            "Copy project name",
            Some("Ctrl+C"),
            false,
            |ui, rect, ink| Glyph::Copy.draw(ui, rect, ink),
        )
        .clicked()
        {
            ui.ctx().copy_text(self.project.clone());
            overlay::close(ui, overlay::MenuCloseBehavior::CloseAll);
        }
        if orange_ui_controls::menu::row_with_icon(
            ui,
            tokens,
            "Rename",
            Some("F2"),
            false,
            |ui, rect, ink| Glyph::Edit.draw(ui, rect, ink),
        )
        .clicked()
        {
            self.draft.clone_from(&self.project);
            self.modal = Some(Dialog::Form);
            overlay::close(ui, overlay::MenuCloseBehavior::CloseAll);
        }
        orange_ui_controls::menu::separator(ui, tokens);
        if super::check(ui, &mut self.menu_monitor, "Monitor input").changed() {
            overlay::close(ui, overlay::MenuCloseBehavior::KeepOpen);
        }
        let submenu = orange_ui_controls::menu::row(ui, tokens, "Export", None, None, true);
        overlay::show(ui, &submenu, submenu.id.with("export"), Some(132.0), |ui| {
            ui.set_width((ui.ctx().content_rect().width() - 24.0).clamp(1.0, 132.0));
            if orange_ui_controls::menu::row(ui, tokens, "Copy metadata", None, None, false)
                .clicked()
            {
                ui.ctx().copy_text(format!("{} · 48 kHz", self.project));
                overlay::close(ui, overlay::MenuCloseBehavior::CloseSelf);
            }
        });
    }

    fn dialogs(&mut self, ui: &mut Ui, tokens: UiTokens) {
        ui.heading("Cards, dialogs and popovers");
        let deleted = self.deleted;
        let (rename, clear) = patterns::structured_card(
            ui,
            tokens,
            |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.strong(&self.project);
                    if !deleted {
                        patterns::badge(ui, tokens, Tone::Success, "Take ready");
                    }
                });
                ui.weak("Session workspace");
            },
            |ui| {
                ui.label(if deleted {
                    "The demo take was cleared."
                } else {
                    "The rehearsal take is ready to review."
                });
            },
            |ui| {
                ui.horizontal_wrapped(|ui| {
                    let rename = super::action(ui, "Rename project").clicked();
                    let clear = !deleted && super::action(ui, "Clear take").clicked();
                    (rename, clear)
                })
                .inner
            },
        )
        .inner;
        if rename {
            self.draft.clone_from(&self.project);
            self.modal = Some(Dialog::Form);
        }
        if clear {
            self.modal = Some(Dialog::Confirm);
        }
        ui.horizontal_wrapped(|ui| {
            if super::action(ui, "Image preview").clicked() {
                self.modal = Some(Dialog::Media);
            }
            if super::action(ui, "Settings tabs").clicked() {
                self.modal = Some(Dialog::Settings);
            }
            let defaults = super::action(ui, "Session defaults");
            overlay::show(ui, &defaults, defaults.id.with("defaults"), None, |ui| {
                ui.strong("Audio defaults");
                ui.label("48 kHz · 256 samples");
            });
            super::action(ui, "Tooltip").on_hover_ui(|ui| {
                ui.strong("Global Search");
                ui.label("Jump to a component section.");
                ui.monospace("Ctrl+K");
            });
        });
        orange_ui_controls::tree::section(
            ui,
            Surface::Card,
            egui::CollapsingHeader::new("Project notebook").default_open(true),
            |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.toggle_value(&mut self.bold, "Bold");
                    if ui.toggle_value(&mut self.checklist, "Checklist").changed() && self.checklist
                    {
                        self.notes.insert_str(0, "☐ ");
                    }
                    if super::action(ui, "@00:42").clicked() {
                        self.timestamp = Some(42.0);
                    }
                });
                let font = if self.bold {
                    egui::TextStyle::Heading
                } else {
                    egui::TextStyle::Body
                };
                ui.add(
                    egui::TextEdit::multiline(&mut self.notes)
                        .font(font)
                        .margin(egui::Margin::symmetric(8, 6))
                        .desired_rows(2)
                        .desired_width(ui.available_width()),
                );
            },
        );
    }

    pub(super) fn show_modal(&mut self, ui: &mut Ui, tokens: UiTokens) {
        let Some(kind) = self.modal else { return };
        let title = match kind {
            Dialog::Confirm => "Clear take?",
            Dialog::Form => "Rename project",
            Dialog::Settings => "Session settings",
            Dialog::Media => "Image preview",
        };
        let focus = ui.scope_id().with("rename-focus");
        let autofocus = matches!(kind, Dialog::Form)
            && !ui.data(|data| data.get_temp::<bool>(focus).unwrap_or_default());
        let response = patterns::dialog(
            ui.ctx(),
            ui.scope_id().with("patterns-dialog"),
            tokens,
            patterns::DialogOptions {
                close_label: (!matches!(kind, Dialog::Confirm)).then_some("Close dialog"),
                size: match kind {
                    Dialog::Confirm | Dialog::Form => patterns::DialogSize::Compact,
                    Dialog::Settings => patterns::DialogSize::Standard,
                    Dialog::Media => patterns::DialogSize::Wide,
                },
                dismissal: match kind {
                    Dialog::Confirm => patterns::DialogDismissal::Explicit,
                    Dialog::Form => patterns::DialogDismissal::Escape,
                    _ => patterns::DialogDismissal::EscapeOrBackdrop,
                },
                ..patterns::DialogOptions::new(title)
            },
            |ui| {
                match kind {
                    Dialog::Confirm => {
                        ui.label("Clear the rehearsal take from this demo session.");
                    }
                    Dialog::Form => {
                        ControlSize::Standard.apply(ui.spacing_mut());
                        orange_ui_controls::form_grid("rename-project").show(ui, |ui| {
                            let label = ui.label("Project name");
                            let input = orange_ui_controls::fields::TextField {
                                placeholder: "Project name",
                                char_limit: Some(80),
                                surface: Some(Surface::Dialog),
                                ..Default::default()
                            }
                            .show(ui, label.id.with("edit"), &mut self.draft)
                            .labelled_by(label.id);
                            if autofocus && !ui.is_sizing_pass() {
                                input.request_focus();
                                ui.data_mut(|data| data.insert_temp(focus, true));
                            }
                            ui.end_row();
                        });
                    }
                    Dialog::Media => paint_media_preview(ui, tokens),
                    Dialog::Settings => {
                        orange_ui_controls::notebook(
                            ui,
                            Surface::Dialog,
                            orange_ui_controls::NotebookOrientation::Horizontal,
                            &mut self.tab,
                            &[(0, "General"), (1, "Audio"), (2, "Files")],
                        );
                        ui.label(
                            [
                                "Session settings apply to this preview.",
                                "Sample rate 48 kHz · 256 samples",
                                "Project folder: Session 01",
                            ][self.tab],
                        );
                    }
                }
                !self.draft.trim().is_empty()
            },
            |ui, valid| {
                let label = match kind {
                    Dialog::Confirm => "Clear",
                    Dialog::Form => "Save",
                    Dialog::Settings | Dialog::Media => "Done",
                };
                ui.horizontal_wrapped(|ui| {
                    if matches!(kind, Dialog::Form) {
                        ControlSize::Standard.apply(ui.spacing_mut());
                    }
                    let action = if matches!(kind, Dialog::Confirm) {
                        Action::Destructive
                    } else {
                        Action::Primary
                    };
                    let accept = button(
                        ui,
                        Surface::Dialog,
                        action,
                        !matches!(kind, Dialog::Form) || *valid,
                        Button::new(label),
                    )
                    .clicked();
                    let cancel = matches!(kind, Dialog::Form | Dialog::Confirm)
                        && super::dialog_action(ui, "Cancel").clicked();
                    (accept, cancel)
                })
                .inner
            },
        );
        let (accept, cancel) = response.action;
        if accept {
            match kind {
                Dialog::Confirm => {
                    self.deleted = true;
                    self.push_toast(ui, Tone::Warning, "Take cleared");
                }
                Dialog::Form => self.project = self.draft.trim().to_owned(),
                Dialog::Settings | Dialog::Media => {}
            }
        }
        if accept || cancel || response.close.is_some() {
            self.modal = None;
            ui.data_mut(|data| data.remove::<bool>(focus));
        }
    }

    fn calendars(&mut self, ui: &mut Ui) {
        ui.heading("Calendar and date ranges");
        let theme = UiTokens::resolve(ui.ctx()).theme;
        let today = local_day();
        let events = [
            (
                8,
                CalendarDayMarker {
                    color: theme.primary,
                    label: "Recording session",
                },
            ),
            (
                17,
                CalendarDayMarker {
                    color: theme.success(),
                    label: "Mix approved",
                },
            ),
            (
                23,
                CalendarDayMarker {
                    color: theme.warning,
                    label: "Delivery due",
                },
            ),
        ];
        let decorate = |date: CalendarDate| CalendarDayStyle {
            fill: (date == today).then_some(theme.bg_surface().lerp_to_gamma(theme.primary, 0.22)),
            marker: events
                .iter()
                .find_map(|&(day, marker)| (date.parts().2 == day).then_some(marker)),
            ..Default::default()
        };
        let month_style = |level| CalendarMonthStyle {
            max_width: 280.0,
            island_level: Some(level),
            weekend_ink: Some(theme.text_muted),
            weekend_fill: Some(
                theme
                    .nested_surface(level)
                    .lerp_to_gamma(theme.primary, 0.08),
            ),
            day: Some(&decorate),
            ..Default::default()
        };
        let date_label = ui.label("Session date");
        self.date
            .show_picker_styled(
                ui,
                CalendarPickerConfig {
                    weekdays: WEEKDAYS,
                    months: Some(MONTHS),
                    previous: "Previous month",
                    next: "Next month",
                    today: Some((today, "Today")),
                },
                month_style(1),
            )
            .0
            .labelled_by(date_label.id);

        ui.separator();
        ui.strong("Month and year only");
        month_header(ui, &mut self.month_only, |_| {});
        ui.separator();
        let view = ui.strong("Session calendar");
        orange_ui_controls::pill_segmented(
            ui,
            UiTokens::resolve(ui.ctx()),
            &view,
            &mut self.calendar_agenda,
            &[(false, "Month"), (true, "Agenda")],
        );
        let mut jump = false;
        month_header(ui, &mut self.inline_month, |ui| {
            jump = super::action(ui, "Today").clicked();
        });
        if jump {
            self.inline_date = today;
            self.inline_month = today;
        }
        if self.calendar_agenda {
            let (year, month, _) = self.inline_month.parts();
            for (day, event) in events {
                let date = CalendarDate::new(year, month, day);
                let label = format!("{date}  {}", event.label);
                if button(
                    ui,
                    Surface::Card,
                    Action::Toggle(date == self.inline_date),
                    true,
                    Button::new(label),
                )
                .clicked()
                {
                    self.inline_date = date;
                }
            }
        } else if let Some(date) = navigation::calendar_month_styled(
            ui,
            ui.scope_id().with("single"),
            self.inline_month,
            WEEKDAYS,
            CalendarRange {
                start: Some(self.inline_date),
                end: None,
            },
            month_style(2),
        ) {
            self.inline_date = date;
        }
        ui.separator();
        ui.strong("Date range");
        let draw_months = |ui: &mut Ui, gallery: &mut Self| {
            let selected = gallery.range;
            let mut choose = |ui: &mut Ui, index: usize| {
                let mut month = gallery.range_months.months()[index];
                ui.push_id(("range-month-header", index), |ui| {
                    month_header(ui, &mut month, |_| {});
                });
                if month != gallery.range_months.months()[index] {
                    if index == 0 {
                        gallery.range_months.set_left(month);
                    } else {
                        gallery.range_months.set_right(month);
                    }
                }
                let month = gallery.range_months.months()[index];
                if let Some(date) = navigation::calendar_month_styled(
                    ui,
                    ui.scope_id().with(index),
                    month,
                    WEEKDAYS,
                    selected,
                    month_style(2),
                ) {
                    gallery.range.select(date);
                }
            };
            let gap = ui.spacing().item_spacing.x.max(8.0);
            if ui.available_width() >= 2.0 * 220.0 + gap {
                let width = ((ui.available_width() - gap) / 2.0).min(280.0);
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for index in 0..2 {
                        ui.allocate_ui_with_layout(
                            egui::vec2(width, 0.0),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                ui.set_width(width);
                                choose(ui, index);
                            },
                        );
                    }
                });
            } else {
                choose(ui, 0);
                choose(ui, 1);
            }
        };
        egui::Frame::new()
            .fill(theme.nested_surface(1))
            .stroke(theme.container_border())
            .corner_radius(theme.radii().radius_lg)
            .inner_margin(8.0)
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for (label, value) in [("Start", self.range.start), ("End", self.range.end)] {
                        let value =
                            value.map_or_else(|| "Choose date".to_owned(), |date| date.to_string());
                        ui.label(format!("{label}  {value}"));
                    }
                    if self.range.start.is_some() && super::action(ui, "Clear dates").clicked() {
                        self.range = CalendarRange::default();
                    }
                });
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    let mut linked = self.range_months.linked();
                    if super::check(ui, &mut linked, "Keep months together").changed() {
                        self.range_months.set_linked(linked);
                    }
                    if super::action(ui, "Today").clicked() {
                        self.range_months.set_left(today);
                    }
                    for (label, month) in
                        [("This month", today), ("Next month", today.shift_month(1))]
                    {
                        if super::action(ui, label).clicked() {
                            self.range = CalendarRange::month(month);
                            self.range_months.set_left(month);
                        }
                    }
                });
                draw_months(ui, self);
                if self.range.start.is_some() && self.range.end.is_none() {
                    ui.weak("Choose an end date");
                }
                let (cancel, apply) = orange_ui_controls::confirm_cancel(
                    ui,
                    Surface::Card,
                    "Apply dates",
                    "Cancel",
                    orange_ui_controls::ButtonTone::Primary,
                    (self.range.end.is_some() || self.range.start.is_none())
                        && self.range != self.applied_range,
                );
                if cancel.clicked() {
                    self.range = self.applied_range;
                }
                if apply.clicked() {
                    self.applied_range = self.range;
                }
                if let (Some(start), Some(end)) = (self.applied_range.start, self.applied_range.end)
                {
                    ui.weak(format!("Applied: {start} to {end}"));
                }
            });
    }

    fn pickers(&mut self, ui: &mut Ui, tokens: UiTokens) {
        ui.heading("Time, timer and interval");
        ui.strong("Time of day");
        super::check(ui, &mut self.twelve_hour, "12-hour clock");
        self.time.show_picker(
            ui,
            tokens,
            ClockPickerConfig {
                units: ["Hours", "Minutes", "Seconds"],
                period: self.twelve_hour.then_some(DayPeriodLabels {
                    unit: "Period",
                    am: "AM",
                    pm: "PM",
                }),
                edit: "Edit time",
                confirm: "Done",
            },
        );
        self.alarm(ui);
        ui.separator();
        ui.strong("Recurring interval");
        let old_interval = self.interval;
        let mut count = self.interval.count.get();
        ui.horizontal_wrapped(|ui| {
            ui.label("Repeat every");
            ui.add(
                egui::DragValue::new(&mut count)
                    .range(1..=1440)
                    .update_while_editing(false),
            )
            .accessible_name("Interval count");
            let label = |unit| match unit {
                IntervalUnit::Seconds => "seconds",
                IntervalUnit::Minutes => "minutes",
                IntervalUnit::Hours => "hours",
            };
            let current = label(self.interval.unit);
            orange_ui_controls::select(
                ui,
                Surface::Card,
                egui::Id::unique("interval-unit"),
                &mut self.interval.unit,
                current,
                &[
                    IntervalUnit::Seconds,
                    IntervalUnit::Minutes,
                    IntervalUnit::Hours,
                ]
                .map(|unit| (unit, label(unit))),
            );
        });
        if let Some(count) = std::num::NonZeroU16::new(count) {
            self.interval.count = count;
        }
        self.recurring_timer(ui, old_interval != self.interval);
        ui.separator();
        self.timer(ui);
    }

    fn alarm(&mut self, ui: &mut Ui) {
        let now = jiff::Zoned::now();
        ui.horizontal_wrapped(|ui| {
            if let Some(alarm) = self.alarm {
                let local = alarm.to_zoned(now.time_zone().clone());
                ui.label(format!(
                    "Alarm set for {} at {}",
                    local.date(),
                    local.time()
                ));
                if super::action(ui, "Cancel alarm").clicked() {
                    self.alarm = None;
                }
            } else if super::action(ui, "Set alarm for this time").clicked() {
                let [hour, minute, second] =
                    self.time.parts().map(|part| i8::try_from(part).unwrap());
                let zone = now.time_zone();
                let at = |date: jiff::civil::Date| {
                    date.at(hour, minute, second, 0)
                        .to_zoned(zone.clone())
                        .ok()
                        .map(|time| time.timestamp())
                };
                self.alarm = at(now.date())
                    .filter(|&time| time > now.timestamp())
                    .or_else(|| now.date().tomorrow().ok().and_then(at));
                ui.ctx().request_repaint();
            }
        });
    }

    fn recurring_timer(&mut self, ui: &mut Ui, interval_changed: bool) {
        let now = ui.input(|input| input.time);
        let period = self.interval.duration().as_secs_f64();
        if let Some(next) = self.repeat_next {
            if interval_changed {
                self.repeat_next = Some(now + period);
            } else if now >= next {
                let completed = ((now - next) / period).floor() + 1.0;
                self.repeat_count = self.repeat_count.saturating_add(completed as u32);
                self.repeat_next = Some(next + completed * period);
            }
            ui.ctx().request_repaint_after(Duration::from_millis(100));
        }
        ui.horizontal_wrapped(|ui| {
            let running = self.repeat_next.is_some();
            if ui
                .button(if running {
                    "Stop interval"
                } else {
                    "Start interval"
                })
                .clicked()
            {
                self.repeat_next = (!running).then_some(now + period);
                if !running {
                    self.repeat_count = 0;
                }
                ui.ctx().request_repaint();
            }
            if let Some(next) = self.repeat_next {
                let seconds = (next - now).ceil().max(0.0) as u64;
                ui.monospace(format!(
                    "{:02}:{:02}:{:02}",
                    seconds / 3600,
                    seconds / 60 % 60,
                    seconds % 60
                ));
                ui.weak(format!("{} completed", self.repeat_count));
            }
        });
    }

    fn timer(&mut self, ui: &mut Ui) {
        let now = ui.input(|input| input.time);
        let mut seconds = self.timer_seconds;
        if let Some(start) = self.timer_started {
            let elapsed = (now - start).max(0.0);
            if self.stopwatch {
                seconds += elapsed;
            } else {
                seconds = (seconds - elapsed).max(0.0);
            }
            if seconds == 0.0 && !self.stopwatch {
                self.timer_started = None;
                self.timer_seconds = 0.0;
            } else {
                ui.ctx().request_repaint_after(Duration::from_millis(100));
            }
        }
        let change_mode = super::check(ui, &mut self.stopwatch, "Stopwatch mode").changed();
        if !self.stopwatch && self.timer_started.is_none() {
            let label = ui.label("Duration in seconds");
            let mut duration = Some(seconds.ceil() as u32);
            let edit = orange_ui_controls::fields::NumericField {
                label: "Duration in seconds",
                placeholder: "0–86400",
                required: true,
                range: 0..=86_400,
                allowed: None,
            }
            .show(
                ui,
                ui.scope_id().with("countdown-duration"),
                &mut duration,
                |_| true,
                |_| "Enter a whole number from 0 through 86400.",
            );
            edit.response.labelled_by(label.id);
            if edit.committed
                && let Some(duration) = duration
            {
                seconds = f64::from(duration);
                self.timer_seconds = seconds;
            }
        }
        let shown = seconds.ceil() as u64;
        ui.monospace(format!(
            "{:02}:{:02}:{:02}",
            shown / 3600,
            shown / 60 % 60,
            shown % 60
        ));
        ui.horizontal_wrapped(|ui| {
            let running = self.timer_started.is_some();
            if ui
                .add_enabled(
                    running || self.stopwatch || seconds > 0.0,
                    Button::new(if running { "Pause" } else { "Start" }),
                )
                .clicked()
            {
                self.timer_seconds = seconds;
                self.timer_started = (!running).then_some(now);
            }
            if super::action(ui, "Reset").clicked() || change_mode {
                self.timer_seconds = 0.0;
                self.timer_started = None;
            }
            if !self.stopwatch {
                for (label, plus) in [("+1m", 60.0), ("+5m", 300.0), ("+10m", 600.0)] {
                    if super::action(ui, label).clicked() {
                        seconds = (seconds + plus).min(86_400.0);
                        self.timer_seconds = seconds;
                        if self.timer_started.is_some() {
                            self.timer_started = Some(now);
                        }
                    }
                }
            }
        });
    }

    fn push_toast(&mut self, ui: &Ui, tone: Tone, label: &'static str) {
        let now = ui.input(|input| input.time);
        if let Some(existing) = self.toasts.iter_mut().find(|toast| toast.label == label) {
            existing.started = now;
            return;
        }
        if self.toasts.len() >= 4 {
            if let Some(index) = self
                .toasts
                .iter()
                .position(|t| t.lifetime != patterns::ToastLifetime::PERSISTENT)
            {
                self.toasts.remove(index);
            } else {
                return;
            }
        }
        self.toasts.push(Toast {
            id: self.next_toast,
            label,
            tone,
            started: now,
            lifetime: if tone == Tone::Danger {
                patterns::ToastLifetime::PERSISTENT
            } else {
                patterns::ToastLifetime::timed(Duration::from_secs(7))
            },
        });
        self.next_toast = self.next_toast.wrapping_add(1);
    }

    fn feedback(&mut self, ui: &mut Ui, tokens: UiTokens) {
        ui.heading("Feedback and loading");
        ui.horizontal_wrapped(|ui| {
            for (tone, label, message) in [
                (Tone::Info, "Info", "Session opened"),
                (Tone::Success, "Success", "Project saved"),
                (Tone::Warning, "Warning", "Take cleared"),
                (Tone::Danger, "Error", "Export unavailable"),
            ] {
                patterns::badge(ui, tokens, tone, label);
                if super::action(ui, format!("Toast {label}")).clicked() {
                    if tone == Tone::Warning {
                        self.deleted = true;
                    }
                    self.push_toast(ui, tone, message);
                }
            }
        });
        ui.label("Uploading · 64%");
        patterns::progress(ui, tokens, Some(0.64), "Uploading 64 percent");
        ui.label("Waiting for sync");
        patterns::progress(ui, tokens, None, "Waiting for sync");
        patterns::skeleton(ui, tokens, &[0.92, 0.62, 0.78]);
        patterns::empty_state(
            ui,
            tokens,
            "No recent exports",
            "Exports appear here after rendering.",
        );
    }

    pub(super) fn toasts(&mut self, ui: &Ui, tokens: UiTokens) {
        if let Some(alarm) = self.alarm {
            if jiff::Timestamp::now() >= alarm {
                self.alarm = None;
                self.push_toast(ui, Tone::Info, "Alarm due");
            } else {
                ui.ctx().request_repaint_after(Duration::from_secs(1));
            }
        }
        let now = ui.input(|input| input.time);
        let remaining = |toast: &Toast| {
            toast
                .lifetime
                .remaining(Duration::from_secs_f64((now - toast.started).max(0.0)))
        };
        self.toasts.retain(|toast| remaining(toast) != Some(0.0));
        if self.toasts.is_empty() {
            return;
        }
        egui::Area::new(egui::Id::unique("gallery-toasts"))
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::RIGHT_BOTTOM, egui::vec2(-18.0, -54.0))
            .show(ui.ctx(), |ui| {
                tokens.scope(ui, None, |ui, tokens| {
                    ui.set_width((ui.ctx().content_rect().width() - 40.0).clamp(125.0, 275.0));
                    self.toasts.retain(|toast| {
                        let action = ui
                            .push_id(toast.id, |ui| {
                                patterns::toast_with_body(
                                    ui,
                                    tokens,
                                    patterns::Toast {
                                        tone: toast.tone,
                                        message: toast.label,
                                        remaining: remaining(toast).map(|value| (value,"Time remaining")),
                                        dismiss_label: "Dismiss",
                                        undo_label: (toast.tone == Tone::Warning).then_some("Undo"),
                                    },
                                    match toast.tone {Tone::Danger => Some("Choose an available output folder and retry the export."), Tone::Warning => Some("Undo restores the cleared take."), _ => None},
                                )
                            })
                            .inner;
                        if action == patterns::ToastAction::Undo {
                            self.deleted = false;
                        }
                        action == patterns::ToastAction::None
                    });
                });
            });
        if self
            .toasts
            .iter()
            .any(|t| t.lifetime != patterns::ToastLifetime::PERSISTENT)
        {
            ui.ctx().request_repaint_after(Duration::from_millis(100));
        }
    }
}

fn filter_conditions(ui: &mut Ui, filter: &mut ColumnFilterDraft<TrackValue>, kind: ColumnKind) {
    let condition_label = |condition| match condition {
        Condition::Any => "Any value",
        Condition::Contains => "Contains",
        Condition::DoesNotContain => "Does not contain",
        Condition::Equals => "Equals",
        Condition::StartsWith => "Starts with",
        Condition::GreaterThan => "Greater than",
        Condition::LessThan => "Less than",
        Condition::Between => "Between",
    };
    let kind_label = ui.label(match kind {
        ColumnKind::Text => "Text condition",
        ColumnKind::Number => "Number condition",
        ColumnKind::Duration => "Duration condition",
    });
    let trigger = ui
        .button(condition_label(filter.condition))
        .labelled_by(kind_label.id);
    overlay::show(
        ui,
        &trigger,
        trigger.id.with("conditions"),
        Some(145.0),
        |ui| {
            for &condition in kind.conditions() {
                if ui
                    .selectable_value(&mut filter.condition, condition, condition_label(condition))
                    .clicked()
                {
                    overlay::close(ui, overlay::MenuCloseBehavior::CloseSelf);
                }
            }
        },
    );
    let value_hint = match kind {
        ColumnKind::Text => "Text",
        ColumnKind::Number => "Number",
        ColumnKind::Duration => "Seconds, M:SS or H:MM:SS",
    };
    if filter.condition != Condition::Any {
        let label = if filter.condition == Condition::Between {
            "Start value"
        } else {
            "Condition value"
        };
        ui.add(
            egui::TextEdit::singleline(&mut filter.first)
                .hint_text(value_hint)
                .desired_width(ui.available_width())
                .char_limit(128),
        )
        .accessible_name(label);
    }
    if filter.condition == Condition::Between {
        ui.add(
            egui::TextEdit::singleline(&mut filter.last)
                .hint_text(value_hint)
                .desired_width(ui.available_width())
                .char_limit(32),
        )
        .accessible_name("End value");
    }
}

const WEEKDAYS: [&str; 7] = ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"];
const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

fn local_day() -> CalendarDate {
    let date = jiff::Zoned::now().date();
    CalendarDate::new(
        i32::from(date.year()),
        date.month().unsigned_abs(),
        date.day().unsigned_abs(),
    )
}

fn month_header(ui: &mut Ui, date: &mut CalendarDate, actions: impl FnOnce(&mut Ui)) {
    ui.horizontal_wrapped(|ui| {
        let (year, month, day) = date.parts();
        if super::action(ui, "<")
            .accessible_name("Previous month")
            .clicked()
        {
            *date = date.shift_month(-1);
        }
        let month_button = super::action(ui, MONTHS[usize::from(month - 1)]);
        overlay::show(
            ui,
            &month_button,
            month_button.id.with("months"),
            None,
            |ui| {
                let width = (ui.ctx().content_rect().width() - 32.0).clamp(150.0, 276.0);
                ui.set_width(width);
                let cell = (width - 2.0 * ui.spacing().item_spacing.x) / 3.0;
                egui::Grid::new("quick-months")
                    .num_columns(3)
                    .min_col_width(cell)
                    .show(ui, |ui| {
                        for (index, label) in (1u8..=12).zip(MONTHS) {
                            if ui
                                .add_sized(
                                    [cell, ui.spacing().interact_size.y],
                                    Button::new(label).truncate().selected(month == index),
                                )
                                .clicked()
                            {
                                *date = CalendarDate::new(year, index, day);
                                overlay::close(ui, overlay::MenuCloseBehavior::CloseSelf);
                            }
                            if index % 3 == 0 {
                                ui.end_row();
                            }
                        }
                    });
            },
        );
        let mut year = year;
        if ui
            .add(
                egui::DragValue::new(&mut year)
                    .range(1..=9999)
                    .update_while_editing(false),
            )
            .accessible_name("Year")
            .changed()
        {
            *date = CalendarDate::new(year, month, day);
        }
        if super::action(ui, ">")
            .accessible_name("Next month")
            .clicked()
        {
            *date = date.shift_month(1);
        }
        actions(ui);
    });
}

fn paint_media_preview(ui: &mut Ui, tokens: UiTokens) {
    let target_width = (ui.ctx().content_rect().width() - 32.0).clamp(120.0, 480.0);
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(target_width, target_width * 9.0 / 16.0),
        egui::Sense::hover(),
    );
    let palette = tokens.theme;
    ui.painter()
        .rect_filled(rect, palette.radius, palette.bg_canvas());
    for (index, ink) in [
        palette.primary,
        palette.info,
        palette.tip,
        palette.warning,
        palette.danger,
    ]
    .into_iter()
    .enumerate()
    {
        let x = rect.left() + rect.width() * (0.1 + index as f32 * 0.16);
        ui.painter().rect_filled(
            egui::Rect::from_min_size(
                egui::pos2(x, rect.top() + rect.height() * 0.17),
                egui::vec2(rect.width() * 0.14, rect.height() * 0.66),
            ),
            4,
            ink,
        );
    }
}
