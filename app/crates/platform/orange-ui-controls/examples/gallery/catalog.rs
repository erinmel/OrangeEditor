use std::num::NonZeroU16;

use egui::{Button, Id, Label, Response, RichText, Ui};
use orange_ui_controls::{
    Action, ButtonGeometry, ButtonSpec, ButtonStyle, ButtonTone, CheckStyle, DialFace, KnobStyle,
    NotchStyle, NotebookOrientation, RadioStyle, SliderBehavior, SliderGuide, SliderMarks,
    SliderStyle, StepLabels, Surface, ThumbStyle, UiTokens, button, button_with, checkbox,
    components::{self, MenuItem, MenuTrigger, PasswordLabels, PathPicker},
    dial, guided_slider, knob, logarithmic_slider,
    note::{Note, NoteState, NoteTone},
    notebook, pill_segmented, radio, rotary, stepped_slider,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum State {
    Normal,
    Disabled,
    Error,
}

#[derive(Clone, Copy)]
pub enum Widget {
    Buttons,
    Sliders,
    Choices,
    Text,
    Color,
    Card,
    Note(NoteTone),
    Pill,
    Switch,
    Password,
    File,
    Files,
    Folder,
    Menu(MenuTrigger),
    Modal,
}

#[derive(Clone, Copy)]
pub struct Entry {
    pub id: &'static str,
    pub title: &'static str,
    pub widget: Widget,
}

impl Entry {
    pub fn alternate(self) -> Option<(&'static str, State)> {
        match self.widget {
            Widget::Password | Widget::File | Widget::Files | Widget::Folder => {
                Some(("Validation error", State::Error))
            }
            Widget::Pill => Some(("Disabled", State::Disabled)),
            _ => None,
        }
    }
}

pub const ENTRIES: &[Entry] = &[
    Entry {
        id: "2.1.1",
        title: "Buttons",
        widget: Widget::Buttons,
    },
    Entry {
        id: "2.3.1",
        title: "Sliders and knobs",
        widget: Widget::Sliders,
    },
    Entry {
        id: "2.2.3",
        title: "Checkboxes, radio buttons and tabs",
        widget: Widget::Choices,
    },
    Entry {
        id: "2.2.1",
        title: "Segmented control",
        widget: Widget::Pill,
    },
    Entry {
        id: "2.2.2",
        title: "Switches",
        widget: Widget::Switch,
    },
    Entry {
        id: "3.1.2",
        title: "Text fields",
        widget: Widget::Text,
    },
    Entry {
        id: "3.1.1",
        title: "Password field",
        widget: Widget::Password,
    },
    Entry {
        id: "3.3.1",
        title: "Color picker",
        widget: Widget::Color,
    },
    Entry {
        id: "1.1.1",
        title: "Card",
        widget: Widget::Card,
    },
    Entry {
        id: "1.2.1",
        title: "Info Note",
        widget: Widget::Note(NoteTone::Info),
    },
    Entry {
        id: "1.2.2",
        title: "Tip Note",
        widget: Widget::Note(NoteTone::Tip),
    },
    Entry {
        id: "1.2.3",
        title: "Warning Note",
        widget: Widget::Note(NoteTone::Warning),
    },
    Entry {
        id: "1.2.4",
        title: "Danger Note",
        widget: Widget::Note(NoteTone::Danger),
    },
    Entry {
        id: "3.2.1",
        title: "File",
        widget: Widget::File,
    },
    Entry {
        id: "3.2.2",
        title: "Multiple files",
        widget: Widget::Files,
    },
    Entry {
        id: "3.2.3",
        title: "Folder",
        widget: Widget::Folder,
    },
    Entry {
        id: "4.1.1",
        title: "Trigger menu",
        widget: Widget::Menu(MenuTrigger::Button),
    },
    Entry {
        id: "4.1.2",
        title: "Context menu",
        widget: Widget::Menu(MenuTrigger::Context),
    },
    Entry {
        id: "4.2.1",
        title: "Modal",
        widget: Widget::Modal,
    },
];

#[derive(Default)]
pub struct Fixture {
    note: NoteState,
    segment: u8,
    checked: bool,
    password: String,
    masked_password: String,
    revealed: bool,
    activated: bool,
    modal: bool,
    extra_item: bool,
    continuous: f32,
    guided: f32,
    stepped: u16,
    large_range: f32,
    dense_steps: u16,
    cutoff_hz: f32,
    knob: f32,
    trim: f32,
    pan: f32,
    phase: f32,
    hold: f32,
    styled: [u16; 5],
    reset: f32,
    tab: u8,
    text: String,
    email: String,
    stepper: f64,
    recorder: orange_ui_controls::fields::KeybindRecorder,
    shortcut: Option<egui::KeyboardShortcut>,
    track_showcase: [f32; 3],
    areas: [String; 3],
    segment_examples: [u8; 4],
    color: [u8; 4],
    opaque_color: [u8; 4],
    picker_shape: orange_ui_controls::color_picker::PickerShape,
    picked: Option<(String, String)>,
    files: Vec<std::path::PathBuf>,
}

impl Fixture {
    pub fn sample() -> Self {
        Self {
            checked: true,
            continuous: 65.0,
            guided: 42.0,
            stepped: 75,
            large_range: 55_000.0,
            dense_steps: 48_000,
            cutoff_hz: 1000.0,
            knob: 35.0,
            trim: -4.0,
            phase: 350.0,
            stepper: 12.0,
            track_showcase: [-0.32, 0.82, 0.54],
            hold: 150.0,
            styled: [50, 25, 75, 50, 75],
            reset: 4.0,
            color: [225, 134, 82, 255],
            opaque_color: [225, 134, 82, 255],
            ..Self::default()
        }
    }
}

pub fn preview(
    ui: &mut Ui,
    tokens: UiTokens,
    entry: Entry,
    state: State,
    width: f32,
    fixture: &mut Fixture,
) {
    ui.push_id((entry.id, state as u8), |ui| {
        let bounds = egui::Rect::from_min_size(
            ui.next_widget_position(),
            egui::vec2(width, ui.available_height()),
        );
        ui.scope_builder(egui::UiBuilder::new().max_rect(bounds), |ui| {
            ui.set_width(width);
            ui.add_enabled_ui(state != State::Disabled, |ui| {
                render(ui, tokens, entry.widget, state, fixture);
            });
        });
    });
}

fn render(
    ui: &mut Ui,
    tokens: UiTokens,
    widget: Widget,
    state: State,
    fixture: &mut Fixture,
) -> Option<Response> {
    let error = state == State::Error;
    let response = match widget {
        Widget::Buttons => {
            buttons(ui, fixture);
            return None;
        }
        Widget::Sliders => {
            sliders(ui, fixture);
            return None;
        }
        Widget::Choices => {
            checkbox(
                ui,
                Surface::Card,
                CheckStyle::Simple,
                &mut fixture.checked,
                "Keep history",
            );
            ui.horizontal_wrapped(|ui| {
                radio(
                    ui,
                    Surface::Card,
                    RadioStyle::Simple,
                    &mut fixture.segment,
                    0,
                    "Local",
                );
                radio(
                    ui,
                    Surface::Card,
                    RadioStyle::Simple,
                    &mut fixture.segment,
                    1,
                    "Remote",
                );
            });
            notebook(
                ui,
                Surface::Card,
                if ui.available_width() < 160.0 {
                    NotebookOrientation::Vertical
                } else {
                    NotebookOrientation::Horizontal
                },
                &mut fixture.tab,
                &[(0, "General"), (1, "Audio")],
            )
        }
        Widget::Text => {
            use orange_ui_controls::fields::{TextField, Validation, numeric_stepper};
            let label = ui.label("Name");
            let id = ui.scope_id().with("name");
            TextField {
                placeholder: "Project name",
                clear_label: Some("Clear project name"),
                char_limit: Some(64),
                counter_label: Some("characters"),
                ..Default::default()
            }
            .show(ui, id, &mut fixture.text)
            .labelled_by(label.id);
            let label = ui.label("Contact email");
            let invalid = !fixture.email.is_empty()
                && !fixture.email.split_once('@').is_some_and(|(name, domain)| {
                    !name.is_empty()
                        && domain.contains('.')
                        && !domain.ends_with('.')
                        && !fixture.email.contains(char::is_whitespace)
                });
            TextField {
                placeholder: "name@example.com",
                leading: Some(super::advanced::Glyph::Edit.atom()),
                validation: if invalid {
                    Validation::Error("Enter an address like name@example.com.")
                } else {
                    Validation::Default
                },
                ..Default::default()
            }
            .show(ui, id.with("email"), &mut fixture.email)
            .labelled_by(label.id);
            numeric_stepper(
                ui,
                &mut fixture.stepper,
                0.0..=120.0,
                1.0,
                "Count",
                ["Decrease count", "Increase count"],
            );
            fixture.recorder.show(
                ui,
                &mut fixture.shortcut,
                "Record shortcut",
                "Press a shortcut, then Enter",
            );
            for (index, (name, options)) in [
                ("Vertical resize", egui::Vec2b::new(false, true)),
                ("Horizontal resize", egui::Vec2b::new(true, false)),
                ("Two-axis resize", egui::Vec2b::new(true, true)),
            ]
            .into_iter()
            .enumerate()
            {
                ui.add_space(tokens.density.spacing().md);
                let label = ui
                    .horizontal(|ui| {
                        #[cfg(feature = "icons")]
                        {
                            let (slot, _) = ui
                                .allocate_exact_size(egui::vec2(16.0, 16.0), egui::Sense::hover());
                            orange_ui_controls::icons::draw_centered_icon(
                                ui,
                                slot,
                                orange_ui_controls::icons::UiIcon::Material('\u{e262}'),
                                tokens.theme.text_muted,
                            );
                        }
                        ui.label(name)
                    })
                    .inner;
                let id = ui.scope_id().with(("area", index));
                orange_ui_controls::resizable_text_area(
                    ui,
                    Surface::Card,
                    id,
                    &mut fixture.areas[index],
                    "Write a description",
                    options,
                )
                .labelled_by(label.id);
            }
            return None;
        }
        Widget::Color => {
            use orange_ui_controls::color_picker::{
                ColorPickerConfig, EyedropperLabels, FavoriteLabels, Labels, Mode, PickerShape,
            };
            let shape = ui.label("Picker shape");
            pill_segmented(
                ui,
                tokens,
                &shape,
                &mut fixture.picker_shape,
                &[
                    (PickerShape::Square, "Square"),
                    (PickerShape::Triangle, "Triangle"),
                    (PickerShape::Wheel, "Wheel"),
                ],
            );
            let eyedropper = Some(EyedropperLabels {
                trigger: "Eyedropper",
                loading: "Capturing this window…",
                select_pixel: "Choose a pixel from this window",
            });
            let labels = Labels {
                channels: ["Red", "Green", "Blue", "Alpha"],
                hue: "Hue",
                saturation_value: "Saturation and value",
                recent: "Recent colors",
                value: "Color value",
                invalid_value: "Enter a valid Hex, RGB, HSL, or CMYK value.",
                apply: "Apply",
                cancel: "Cancel",
            };
            let color = ui
                .push_id("inline-color", |ui| {
                    ui.weak("Inline · live");
                    ColorPickerConfig {
                        mode: Mode::Inline,
                        shape: fixture.picker_shape,
                        eyedropper,
                        show_actions: false,
                        show_recents: false,
                        ..Default::default()
                    }
                    .show(ui, ui.scope_id(), &mut fixture.color, labels);
                })
                .response;
            ui.push_id("popup-color", |ui| {
                ui.weak("Swatch popover · Apply / Cancel");
                ColorPickerConfig {
                    shape: fixture.picker_shape,
                    eyedropper,
                    favorites: Some(FavoriteLabels {
                        heading: "Favorites",
                        add: "Add favorite",
                        remove: "Remove favorite",
                    }),
                    ..Default::default()
                }
                .show(ui, ui.scope_id(), &mut fixture.color, labels);
            });
            ui.push_id("compact-color", |ui| {
                ui.weak("Compact · opaque");
                ColorPickerConfig {
                    mode: Mode::CompactInput,
                    allow_alpha: false,
                    ..Default::default()
                }
                .show(ui, ui.scope_id(), &mut fixture.opaque_color, labels);
            });
            color
        }
        Widget::Card => {
            components::card(ui, tokens, |ui| {
                ui.add(Label::new(RichText::new("Sync settings").strong()).wrap());
                ui.add(Label::new("Changes sync in the background.").wrap())
            })
            .inner
        }
        Widget::Note(tone) => {
            if fixture.note.dismissed {
                let response = ui.button("Restore");
                if response.clicked() {
                    fixture.note = NoteState::default();
                }
                response
            } else {
                let (title, body) = match tone {
                    NoteTone::Info => (
                        "Offline editing",
                        "Local edits are available while the session is offline.",
                    ),
                    NoteTone::Tip => (
                        "Fine adjustment",
                        "Hold Shift while dragging a knob for smaller changes.",
                    ),
                    NoteTone::Warning => (
                        "Input is clipping",
                        "Lower the input gain until the clip light stays off.",
                    ),
                    NoteTone::Danger => (
                        "Recording interrupted",
                        "The device disconnected. Reconnect it before starting another take.",
                    ),
                };
                Note {
                    tone,
                    title,
                    body,
                    collapse_labels: Some(["Collapse", "Expand"]),
                    dismiss_label: Some("Dismiss"),
                }
                .show(ui, tokens, &mut fixture.note)?
            }
        }
        Widget::Pill => {
            let examples: [(&str, &[(u8, &str)]); 4] = [
                ("2 options · Input", &[(0, "Mono"), (1, "Stereo")]),
                ("3 options · View", &[(0, "List"), (1, "Grid"), (2, "Wave")]),
                (
                    "4 options · Bands",
                    &[(0, "Low"), (1, "Low mid"), (2, "High mid"), (3, "High")],
                ),
                (
                    "5 options · Rating",
                    &[(0, "1"), (1, "2"), (2, "3"), (3, "4"), (4, "5")],
                ),
            ];
            for (index, (name, options)) in examples.into_iter().enumerate() {
                if state == State::Disabled && index != 1 {
                    continue;
                }
                let label = ui.label(name);
                if index % 2 == 0 {
                    pill_segmented(
                        ui,
                        tokens,
                        &label,
                        &mut fixture.segment_examples[index],
                        options,
                    );
                } else {
                    orange_ui_controls::segmented(
                        ui,
                        Surface::Card,
                        &label,
                        &mut fixture.segment_examples[index],
                        options,
                    );
                }
            }
            return None;
        }
        Widget::Switch => {
            components::switch(ui, tokens, &mut fixture.checked, "Enable background sync")
        }
        Widget::Password => {
            let label = ui.label("Password");
            let response = components::password(
                ui,
                tokens,
                &mut fixture.password,
                &mut fixture.revealed,
                PasswordLabels {
                    field: "Password",
                    reveal: "Show password",
                    hide: "Hide password",
                },
                error.then_some("Enter a password"),
            )
            .labelled_by(label.id);
            if !error {
                ui.label("Always private");
                components::password_with_reveal(
                    ui,
                    tokens,
                    &mut fixture.masked_password,
                    None,
                    PasswordLabels {
                        field: "Always private",
                        reveal: "",
                        hide: "",
                    },
                    None,
                );
            }
            response
        }
        Widget::Files if !error => components::file_drop_list(
            ui,
            &mut fixture.files,
            components::FileDropLabels {
                prompt: "Drop files here or browse",
                browse: "Browse for files",
                remove: "Remove",
            },
            || rfd::FileDialog::new().pick_files(),
            |ui, path| {
                ui.weak(path.extension().unwrap_or_default().to_string_lossy());
            },
        ),
        Widget::File | Widget::Files | Widget::Folder => {
            let (name, initial) = match widget {
                Widget::File => ("Browse for a file", "C:/Projects/Audio/rehearsal.wav"),
                Widget::Files => ("Browse for files", ""),
                _ => ("Browse for a folder", "C:/Projects/Audio/Archive"),
            };
            let (display, full) = fixture
                .picked
                .as_ref()
                .map_or((initial, initial), |(display, full)| {
                    (display.as_str(), full.as_str())
                });
            let response = PathPicker {
                name,
                display,
                full_selection: full,
                error: error.then_some("Selection unavailable"),
            }
            .show(ui, tokens);
            if response.clicked() {
                let dialog = rfd::FileDialog::new().set_title(name);
                let path = if matches!(widget, Widget::Folder) {
                    dialog.pick_folder()
                } else {
                    dialog.pick_file()
                };
                if let Some(path) = path {
                    let full = path.to_string_lossy().into_owned();
                    let display = if matches!(widget, Widget::Folder) {
                        full.clone()
                    } else {
                        path.file_name()
                            .unwrap_or(path.as_os_str())
                            .to_string_lossy()
                            .into_owned()
                    };
                    fixture.picked = Some((display, full));
                }
            }
            response
        }
        Widget::Menu(kind) => {
            ui.checkbox(&mut fixture.extra_item, "Show Rename");
            let caption = match kind {
                MenuTrigger::Button => "Actions",
                MenuTrigger::Context => "Right-click or press Enter",
            };
            let trigger = ui
                .add(
                    Button::new(caption)
                        .truncate()
                        .min_size(egui::vec2(0.0, tokens.density.row_height())),
                )
                .on_hover_text(caption);
            let mut items = vec![
                MenuItem {
                    id: "copy",
                    label: "Copy",
                    icon: None,
                    shortcut: Some("Ctrl+C"),
                    enabled: true,
                },
                MenuItem {
                    id: "delete",
                    label: "Delete",
                    icon: None,
                    shortcut: None,
                    enabled: false,
                },
            ];
            if fixture.extra_item {
                items.push(MenuItem {
                    id: "rename",
                    label: "Rename",
                    icon: None,
                    shortcut: Some("F2"),
                    enabled: true,
                });
            }
            if components::menu_with_icons(
                ui,
                tokens,
                &trigger,
                kind,
                &items,
                |item, ui, rect, ink| {
                    use super::advanced::Glyph;
                    let icon = match item {
                        "copy" => Glyph::Copy,
                        "delete" => Glyph::Trash,
                        _ => Glyph::Edit,
                    };
                    icon.draw(ui, rect, ink);
                },
            )
            .is_some()
            {
                fixture.activated = !fixture.activated;
            }
            if fixture.activated {
                ui.add(Label::new("Action selected").wrap());
            }
            trigger
        }
        Widget::Modal => {
            let response = ui.button("Open modal");
            fixture.modal |= response.clicked();
            if fixture.modal {
                let modal = orange_ui_controls::patterns::dialog_with_close(
                    ui.ctx(),
                    Id::unique("gallery-modal").with(response.id),
                    tokens,
                    "Sync settings",
                    Some("Close dialog"),
                    |ui| {
                        ui.label("Changes sync when connected.");
                    },
                    |ui, _| ui.button("Done").clicked(),
                );
                if modal.inner.0 || modal.inner.1 || modal.should_close() {
                    fixture.modal = false;
                    response.request_focus();
                }
            }
            response
        }
    };
    Some(response)
}

fn buttons(ui: &mut Ui, fixture: &mut Fixture) {
    ui.horizontal_wrapped(|ui| {
        button_with(
            ui,
            Surface::Card,
            ButtonSpec::new(ButtonStyle::Tonal, ButtonTone::Primary).loading(true),
            Button::new("Loading"),
        );
        for (label, action) in [
            ("Primary", Action::Primary),
            ("Secondary", Action::Secondary),
            ("Tertiary", Action::Tertiary),
            ("Destructive", Action::Destructive),
            ("Menu", Action::Menu),
        ] {
            button(ui, Surface::Card, action, true, Button::new(label));
        }
        if button(
            ui,
            Surface::Card,
            Action::Toggle(fixture.checked),
            true,
            Button::new("Toggle"),
        )
        .clicked()
        {
            fixture.checked = !fixture.checked;
        }
        button(
            ui,
            Surface::Card,
            Action::Primary,
            false,
            Button::new("Disabled"),
        );
    });
    for (label, tone) in [
        ("Primary", ButtonTone::Primary),
        ("Secondary", ButtonTone::Secondary),
        ("Tertiary", ButtonTone::Tertiary),
        ("Cancel", ButtonTone::Cancel),
        ("Menu", ButtonTone::Menu),
        ("Info", ButtonTone::Info),
        ("Success", ButtonTone::Success),
        ("Warning", ButtonTone::Warning),
        ("Destructive", ButtonTone::Danger),
    ] {
        ui.horizontal_wrapped(|ui| {
            ui.label(label);
            for (name, style, geometry) in [
                ("Solid", ButtonStyle::Solid, ButtonGeometry::ROUNDED),
                ("Outline", ButtonStyle::Outline, ButtonGeometry::PILL),
                ("Ghost", ButtonStyle::Ghost, ButtonGeometry::SQUARE),
                ("Tonal", ButtonStyle::Tonal, ButtonGeometry::COMPACT),
                ("Link", ButtonStyle::Link, ButtonGeometry::NO_BORDER),
            ] {
                button_with(
                    ui,
                    Surface::Card,
                    ButtonSpec::new(style, tone).geometry(geometry),
                    Button::new(name),
                );
            }
        });
    }
}

fn sliders(ui: &mut Ui, fixture: &mut Fixture) {
    let label = ui.label(format!("Continuous · {:.0}%", fixture.continuous));
    guided_slider(
        ui,
        Surface::Card,
        &mut fixture.continuous,
        0.0..=100.0,
        SliderBehavior::Free,
        SliderMarks::Values,
        &[
            SliderGuide {
                fraction: 0.0,
                label: "0 min",
            },
            SliderGuide {
                fraction: 1.0,
                label: "100 max",
            },
        ],
    )
    .labelled_by(label.id);
    ui.add_space(ui.spacing().item_spacing.y);
    let label = ui.label(format!("With guides · {:.0}%", fixture.guided));
    guided_slider(
        ui,
        Surface::Card,
        &mut fixture.guided,
        0.0..=100.0,
        SliderBehavior::Free,
        SliderMarks::NotchesAndValues,
        &[
            SliderGuide {
                fraction: 0.0,
                label: "0",
            },
            SliderGuide {
                fraction: 0.5,
                label: "50",
            },
            SliderGuide {
                fraction: 1.0,
                label: "100",
            },
        ],
    )
    .labelled_by(label.id);
    let label = ui.label(format!("Stepped · {}%", fixture.stepped));
    stepped_slider(
        ui,
        Surface::Card,
        &mut fixture.stepped,
        0..=100,
        NonZeroU16::new(25).unwrap(),
        StepLabels::Values,
    )
    .labelled_by(label.id);
    ui.add_space(ui.spacing().item_spacing.y);
    let label = ui.label(format!(
        "Wide range · {:.1} kHz",
        fixture.large_range / 1000.0
    ));
    guided_slider(
        ui,
        Surface::Card,
        &mut fixture.large_range,
        0.0..=100_000.0,
        SliderBehavior::Free,
        SliderMarks::NotchesAndValues,
        &[
            SliderGuide {
                fraction: 0.0,
                label: "0",
            },
            SliderGuide {
                fraction: 0.25,
                label: "25k",
            },
            SliderGuide {
                fraction: 0.5,
                label: "50k",
            },
            SliderGuide {
                fraction: 0.75,
                label: "75k",
            },
            SliderGuide {
                fraction: 1.0,
                label: "100k",
            },
        ],
    )
    .labelled_by(label.id);
    let label = ui.label(format!("Log cutoff · {:.0} Hz", fixture.cutoff_hz));
    logarithmic_slider(ui, Surface::Card, &mut fixture.cutoff_hz, 20.0..=20_000.0)
        .labelled_by(label.id);
    let label = ui.label(format!("Dense steps · {} frames", fixture.dense_steps));
    stepped_slider(
        ui,
        Surface::Card,
        &mut fixture.dense_steps,
        0..=60_000,
        NonZeroU16::new(100).unwrap(),
        StepLabels::Values,
    )
    .labelled_by(label.id);
    ui.add_space(ui.spacing().item_spacing.y);
    super::card_grid(ui, 4, 85.0, 4, |ui, index| {
        ui.with_layout(
            egui::Layout::top_down(egui::Align::Center),
            |ui| match index {
                0 => {
                    let label = ui.label("Mix (%)");
                    knob(ui, Surface::Card, &mut fixture.knob, 0.0..=100.0, None, &[])
                        .labelled_by(label.id)
                        .on_hover_text("Drag up or right · Shift fine · Ctrl precise");
                }
                1 => {
                    let label = ui.label("Trim (dB)");
                    rotary(
                        ui,
                        Surface::Card,
                        &mut fixture.trim,
                        -12.0..=12.0,
                        Some(1.0),
                        &[0.0, 0.125, 0.25, 0.375, 0.5, 0.625, 0.75, 0.875, 1.0],
                        KnobStyle::Notched,
                    )
                    .labelled_by(label.id)
                    .on_hover_text("Drag up or right · 1 dB steps");
                }
                2 => {
                    let label = ui.label("Pan");
                    rotary(
                        ui,
                        Surface::Card,
                        &mut fixture.pan,
                        -50.0..=50.0,
                        Some(1.0),
                        &[0.0, 0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 1.0],
                        KnobStyle::Bipolar,
                    )
                    .labelled_by(label.id);
                }
                _ => {
                    let label = ui.label("Phase (°)");
                    rotary(
                        ui,
                        Surface::Card,
                        &mut fixture.phase,
                        0.0..=360.0,
                        Some(5.0),
                        &[0.0, 0.125, 0.25, 0.375, 0.5, 0.625, 0.75, 0.875],
                        KnobStyle::Loop,
                    )
                    .labelled_by(label.id)
                    .on_hover_text("Wraps in both directions · 5° per step");
                }
            },
        );
    });
    ui.add_space(ui.spacing().item_spacing.y);
    // The same stepped slider in each notch and thumb style.
    for (index, (name, notch, thumb)) in [
        ("Pill · Capsule", NotchStyle::Pill, ThumbStyle::Capsule),
        ("Tick · Bar", NotchStyle::Tick, ThumbStyle::Bar),
        ("Dot · Round", NotchStyle::Dot, ThumbStyle::Round),
        ("Diamond", NotchStyle::Tick, ThumbStyle::Diamond),
        ("Tick thumb", NotchStyle::Dot, ThumbStyle::Tick),
    ]
    .into_iter()
    .enumerate()
    {
        let label = ui.label(name);
        SliderStyle::scope(ui, SliderStyle { notch, thumb }, |ui| {
            stepped_slider(
                ui,
                Surface::Card,
                &mut fixture.styled[index],
                0..=100,
                NonZeroU16::new(25).unwrap(),
                StepLabels::Values,
            )
            .labelled_by(label.id)
        });
    }
    for (index, (label, track, range)) in [
        (
            "Bipolar",
            orange_ui_controls::TrackStyle::BipolarCenter,
            -1.0..=1.0,
        ),
        (
            "Audio",
            orange_ui_controls::TrackStyle::AudioGradient,
            0.0..=1.0,
        ),
        (
            "Percentage",
            orange_ui_controls::TrackStyle::Percentage,
            0.0..=1.0,
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let label = ui.label(label);
        track.scope(ui, |ui| {
            orange_ui_controls::continuous_slider(
                ui,
                Surface::Card,
                &mut fixture.track_showcase[index],
                range,
            )
            .labelled_by(label.id);
        });
    }
    // Dials name themselves, so a card can place them without a label row.
    super::card_grid(ui, 3, 85.0, 3, |ui, index| {
        ui.with_layout(egui::Layout::top_down(egui::Align::Center), |ui| {
            let _ = match index {
                0 => dial(
                    ui,
                    Surface::Card,
                    &mut fixture.hold,
                    0.0..=10_000.0,
                    Some(1.0),
                    DialFace {
                        caption: "Hold",
                        unit: "ms",
                        ..DialFace::default()
                    },
                ),
                1 => dial(
                    ui,
                    Surface::Card,
                    &mut fixture.reset,
                    0.0..=24.0,
                    None,
                    DialFace {
                        caption: "Reset",
                        unit: "dB",
                        ..DialFace::default()
                    },
                ),
                _ => dial(
                    ui,
                    Surface::Card,
                    &mut fixture.knob,
                    0.0..=100.0,
                    None,
                    DialFace {
                        caption: "Mix",
                        unit: "%",
                        ..DialFace::default()
                    },
                ),
            };
        });
    });
}
