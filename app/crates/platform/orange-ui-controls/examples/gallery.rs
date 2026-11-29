#[path = "gallery/advanced.rs"]
mod advanced;
#[path = "gallery/audio.rs"]
mod audio;
#[path = "gallery/catalog.rs"]
mod catalog;
#[path = "gallery/color_history.rs"]
mod color_history;
#[path = "gallery/desktop_media.rs"]
mod desktop_media;
#[path = "gallery/files.rs"]
mod files;
#[path = "gallery/media.rs"]
mod media;
#[path = "gallery/playback.rs"]
mod playback;
#[path = "gallery/recording.rs"]
mod recording;
#[cfg(test)]
#[path = "gallery/tests.rs"]
mod tests;
#[path = "gallery/workspace.rs"]
mod workspace;

use catalog::{ENTRIES, Fixture, State};
use eframe::egui::{self, Frame, Ui};
use orange_ui_controls::{
    BorderPolicy, Density, SurfaceLayer, ThemeMode, UiTokens, components, theme::Theme,
};

const PALETTES: [(&str, Theme); 9] = [
    ("Light", Theme::LIGHT),
    ("Dark", Theme::DARK),
    ("Monokai", Theme::MONOKAI),
    ("Bubblegum", Theme::BUBBLEGUM),
    ("High Contrast Light", Theme::high_contrast_light()),
    ("High Contrast Dark", Theme::high_contrast_dark()),
    ("Spruce", Theme::SPRUCE),
    ("Parchment", Theme::PARCHMENT),
    ("Midnight Contrast", Theme::MIDNIGHT_CONTRAST),
];

/// Keeps the scroll extent stable while its measured content is outside the clip.
#[derive(Default, Clone, Copy)]
struct PreviewHeight(Option<(u32, Density, f32)>);

impl PreviewHeight {
    fn show(&mut self, ui: &mut Ui, tokens: UiTokens, contents: impl FnOnce(&mut Ui)) -> bool {
        let width = ui.available_width();
        let key = (width.to_bits(), tokens.density);
        if let Some((measured_width, density, height)) = self.0
            && (measured_width, density) == key
            && !ui.is_rect_visible(egui::Rect::from_min_size(
                ui.next_widget_position(),
                egui::vec2(width, height),
            ))
        {
            ui.allocate_space(egui::vec2(width, height));
            return false;
        }
        let bounds = ui.scope(contents).response.rect;
        self.0 = Some((key.0, key.1, bounds.height()));
        true
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Section {
    Appearance,
    Actions,
    Inputs,
    Selection,
    Data,
    Workspace,
    Media,
}

impl Section {
    const ALL: [Self; 7] = [
        Self::Appearance,
        Self::Actions,
        Self::Inputs,
        Self::Selection,
        Self::Data,
        Self::Workspace,
        Self::Media,
    ];

    fn names(self) -> (&'static str, &'static str) {
        match self {
            Self::Appearance => ("Appearance", "Appearance & layout foundations"),
            Self::Actions => ("Buttons & menus", "Buttons, menus & status"),
            Self::Inputs => ("Inputs & pickers", "Inputs, pickers & notes"),
            Self::Selection => ("Selection", "Selection, sliders & navigation"),
            Self::Data => ("Date & tables", "Date, time & data tables"),
            Self::Workspace => ("Workspace", "Workspace and catalogue"),
            Self::Media => ("Media", "Audio, video & camera media"),
        }
    }

    fn contains(self, entry: catalog::Entry) -> bool {
        use catalog::Widget;
        self == match entry.widget {
            Widget::Card => Self::Appearance,
            Widget::Buttons | Widget::Menu(_) => Self::Actions,
            Widget::Text | Widget::Color | Widget::Note(_) | Widget::Password => Self::Inputs,
            Widget::Sliders | Widget::Choices | Widget::Pill => Self::Selection,
            Widget::Modal => Self::Data,
        }
    }

    fn demos(self) -> &'static [(&'static str, advanced::Demo)] {
        use advanced::Demo;
        match self {
            Self::Actions => &[
                (
                    "Menus searchable dropdowns typeahead multiselect toolbar",
                    Demo::Menus,
                ),
                ("Feedback notices progress status loading", Demo::Feedback),
                ("Service connections status Twitch YouTube", Demo::Services),
            ],
            Self::Selection => &[
                (
                    "Selection controls checkboxes radio switches tabs tonal pill bordered underline enclosed",
                    Demo::Selection,
                ),
                ("Pagination and steps", Demo::Navigation),
            ],
            Self::Data => &[
                ("Time clock timer interval", Demo::DateTime),
                ("Calendar date range year month", Demo::Calendar),
                ("Dialogs confirmation form settings", Demo::Dialogs),
                ("Sortable track table filters", Demo::SortableTable),
            ],
            Self::Appearance | Self::Inputs | Self::Workspace | Self::Media => &[],
        }
    }
}

struct Gallery {
    fixtures: Vec<[Fixture; 2]>,
    entry_heights: Vec<PreviewHeight>,
    audio_height: PreviewHeight,
    folder_height: PreviewHeight,
    player_height: PreviewHeight,
    media_heights: [PreviewHeight; 3],
    media: media::Media,
    demo_heights: [PreviewHeight; Section::ALL.len()],
    catalogue: orange_ui_controls::catalogue::CatalogueState,
    catalogue_mode: u8,
    catalogue_arrows: bool,
    catalogue_guides: bool,
    selected_command: Option<&'static str>,
    palette: usize,
    density: Density,
    filter: String,
    alphabetical: bool,
    audio: audio::Preview,
    section: Option<Section>,
    outlines: Option<BorderPolicy>,
    easing: orange_ui_controls::Easing,
    animate: bool,
    rail_position: f32,
    patterns: advanced::Catalog,
    files: files::Files,
    shot: Option<Shot>,
    swatch_path: Option<std::path::PathBuf>,
    swatches: orange_ui_controls::color_picker::PaletteHistory,
}

/// With `ORANGE_GALLERY_SHOT=<file.bmp>` the gallery saves one picture of its window once
/// it has settled, then closes, so the controls can be checked without someone watching.
/// `ORANGE_GALLERY_SIZE=<width>x<height>` sets the window size for it.
struct Shot {
    path: String,
    frames: u32,
    asked: bool,
    written: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

impl Shot {
    fn from_env() -> Option<Self> {
        Some(Self {
            path: std::env::var("ORANGE_GALLERY_SHOT").ok()?,
            frames: 0,
            asked: false,
            written: std::sync::Arc::default(),
        })
    }

    fn take(&mut self, ui: &Ui) {
        use std::sync::atomic::Ordering;
        self.frames += 1;
        if self.written.load(Ordering::Acquire) {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        } else if self.frames >= 30 && !self.asked {
            self.asked = true;
            let (path, written) = (self.path.clone(), std::sync::Arc::clone(&self.written));
            ui.ctx().request_screenshot(move |image| {
                let [width, height] = image.size;
                if let Err(error) = std::fs::write(&path, bmp(width, height, &image.pixels)) {
                    eprintln!("{path}: {error}");
                }
                written.store(true, Ordering::Release);
            });
        }
        ui.ctx().request_repaint();
    }
}

/// A top-down 32-bit BMP, which needs no image library.
fn bmp(width: usize, height: usize, pixels: &[egui::Color32]) -> Vec<u8> {
    let size = 54 + pixels.len() * 4;
    let le32 = |value: usize| u32::try_from(value).unwrap_or(u32::MAX).to_le_bytes();
    let mut out = Vec::with_capacity(size);
    out.extend_from_slice(b"BM");
    out.extend_from_slice(&le32(size));
    out.extend_from_slice(&[0; 4]);
    out.extend_from_slice(&le32(54));
    out.extend_from_slice(&le32(40));
    out.extend_from_slice(&le32(width));
    out.extend_from_slice(&(-i32::try_from(height).unwrap_or(i32::MAX)).to_le_bytes());
    out.extend_from_slice(&[1, 0, 32, 0]);
    out.extend_from_slice(&[0; 24]);
    for pixel in pixels {
        let [r, g, b, a] = pixel.to_array();
        out.extend_from_slice(&[b, g, r, a]);
    }
    out
}

impl Default for Gallery {
    fn default() -> Self {
        Self {
            fixtures: (0..ENTRIES.len())
                .map(|_| std::array::from_fn(|_| Fixture::sample()))
                .collect(),
            entry_heights: vec![PreviewHeight::default(); ENTRIES.len()],
            audio_height: PreviewHeight::default(),
            folder_height: PreviewHeight::default(),
            player_height: PreviewHeight::default(),
            media_heights: Default::default(),
            media: media::Media::new(),
            demo_heights: [PreviewHeight::default(); Section::ALL.len()],
            catalogue: Default::default(),
            catalogue_mode: 2,
            catalogue_arrows: true,
            catalogue_guides: true,
            selected_command: None,
            palette: 0,
            density: Density::Compact,
            filter: String::new(),
            alphabetical: false,
            audio: audio::Preview::default(),
            section: None,
            outlines: None,
            easing: Default::default(),
            animate: true,
            rail_position: 0.0,
            patterns: advanced::Catalog::default(),
            files: files::Files::default(),
            shot: Shot::from_env(),
            swatch_path: None,
            swatches: Default::default(),
        }
    }
}

impl eframe::App for Gallery {
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        self.canvas(ui);
        if let Some(path) = &self.swatch_path {
            let history = orange_ui_controls::color_picker::PaletteHistory::read(ui.ctx());
            if self.swatches != history {
                if let Err(error) = color_history::save(path, &history) {
                    eprintln!("Gallery swatches: {error}");
                }
                self.swatches = history;
            }
        }
        if let Some(shot) = &mut self.shot {
            shot.take(ui);
        }
    }
}

impl Gallery {
    fn canvas(&mut self, ui: &mut Ui) {
        let tokens = UiTokens::resolve(ui.ctx());
        ui.visuals_mut().panel_fill = tokens.theme.layer(SurfaceLayer::Base);
        tokens.scope(ui, None, |ui, tokens| {
            egui::Panel::top("gallery-header")
                .show_separator_line(false)
                .frame(
                    Frame::new()
                        .fill(tokens.theme.layer(SurfaceLayer::Elevated))
                        .stroke(tokens.theme.container_border())
                        .corner_radius(tokens.theme.radii().radius_lg)
                        .outer_margin(tokens.density.spacing().xs)
                        .inner_margin(tokens.density.spacing().md),
                )
                .show(ui, |ui| self.toolbar(ui, tokens));
            self.media.update(ui.ctx());
            egui::ScrollArea::vertical()
                .id_salt(("gallery-content", self.section, self.filter.is_empty()))
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    Frame::new()
                        .fill(tokens.theme.layer(SurfaceLayer::Base))
                        .inner_margin(tokens.density.spacing().lg)
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            self.sections(ui, tokens);
                        });
                });
            if let Some(seconds) = self.patterns.take_timestamp() {
                self.files.seek_to(seconds);
                self.filter.clear();
                self.section = Some(Section::Media);
                ui.ctx().request_repaint();
            }
            self.media.fullscreen_video(ui);
            self.patterns.show_modal(ui, tokens);
            self.patterns.toasts(ui, tokens);
        });
    }

    fn toolbar(&mut self, ui: &mut Ui, tokens: UiTokens) {
        use orange_ui_controls::{Action, Surface, button, overlay};

        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new("Component gallery").size(18.0).strong());
            let shortcut = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::K);
            let focus = ui.input_mut(|input| input.consume_shortcut(&shortcut));
            let search = advanced::search_field(
                ui,
                "component-search",
                &mut self.filter,
                "Find a component",
                150.0,
            );
            if focus {
                search.request_focus();
            }
            let appearance = button(
                ui,
                Surface::Panel,
                Action::Secondary,
                true,
                egui::Button::new("Appearance options"),
            );
            overlay::show(
                ui,
                &appearance,
                appearance.id.with("appearance-options"),
                None,
                |ui| {
                    self.appearance_options(ui, tokens);
                },
            );
        });
        ui.horizontal(|ui| {
            if ui.available_width() >= 900.0 {
                for section in std::iter::once(None).chain(Section::ALL.into_iter().map(Some)) {
                    let label = section.map_or("All components", |section| section.names().0);
                    if button(
                        ui,
                        Surface::Panel,
                        Action::Toggle(self.section == section && self.filter.is_empty()),
                        true,
                        egui::Button::new(label),
                    )
                    .clicked()
                    {
                        self.section = section;
                        self.filter.clear();
                    }
                }
            } else {
                let label = if self.filter.trim().is_empty() {
                    self.section
                        .map_or("All components", |section| section.names().0)
                } else {
                    "Search results"
                };
                let section_menu = button(
                    ui,
                    Surface::Panel,
                    Action::Secondary,
                    true,
                    egui::Button::new(label),
                )
                .accessible_name(format!("Gallery section: {label}"));
                overlay::show(
                    ui,
                    &section_menu,
                    section_menu.id.with("sections"),
                    None,
                    |ui| {
                        for section in
                            std::iter::once(None).chain(Section::ALL.into_iter().map(Some))
                        {
                            let label =
                                section.map_or("All components", |section| section.names().0);
                            if ui
                                .selectable_label(
                                    self.section == section && self.filter.is_empty(),
                                    label,
                                )
                                .clicked()
                            {
                                self.section = section;
                                self.filter.clear();
                                overlay::close(ui, overlay::MenuCloseBehavior::CloseSelf);
                            }
                        }
                    },
                );
            }
        });
    }

    fn appearance_options(&mut self, ui: &mut Ui, tokens: UiTokens) {
        let width = (ui.ctx().content_rect().width() - 32.0).clamp(120.0, 254.0);
        ui.set_width(width);
        ui.checkbox(&mut self.alphabetical, "Sort A-Z");
        let density = ui.strong("Density");
        if orange_ui_controls::pill_segmented(
            ui,
            tokens,
            &density,
            &mut self.density,
            &[(Density::Compact, "Compact"), (Density::Comfy, "Comfy")],
        )
        .changed()
        {
            self.install_palette(ui);
        }
        let mut outlined = tokens.theme.container_policy() == BorderPolicy::HighContrast;
        if components::switch(ui, tokens, &mut outlined, "Container outlines").changed() {
            self.outlines = Some(if outlined {
                BorderPolicy::HighContrast
            } else {
                BorderPolicy::TonalIslands
            });
            UiTokens::set_container_outlines(ui.ctx(), self.outlines);
        }
        let mut controls = tokens.theme.control_outline() != egui::Stroke::NONE;
        let adjustable = tokens.theme.border_policy != BorderPolicy::HighContrast;
        if ui
            .add_enabled_ui(adjustable, |ui| {
                components::switch(ui, tokens, &mut controls, "Control outlines")
            })
            .inner
            .changed()
        {
            UiTokens::set_control_outlines(ui.ctx(), Some(controls));
        }
        let current = self
            .palette
            .checked_sub(1)
            .map_or("System", |index| PALETTES[index].0);
        let chooser = orange_ui_controls::button(
            ui,
            orange_ui_controls::Surface::Panel,
            orange_ui_controls::Action::Secondary,
            true,
            egui::Button::new(current).corner_radius(u8::MAX),
        )
        .accessible_name("Theme palettes")
        .on_hover_text("Theme palettes");
        orange_ui_controls::overlay::show(ui, &chooser, chooser.id.with("palettes"), None, |ui| {
            ui.set_width((ui.ctx().content_rect().width() - 30.0).clamp(180.0, 550.0));
            if self.palette_tiles(ui, tokens, 3) {
                orange_ui_controls::overlay::close(
                    ui,
                    orange_ui_controls::overlay::MenuCloseBehavior::CloseSelf,
                );
            }
        });
    }

    fn sections(&mut self, ui: &mut Ui, tokens: UiTokens) {
        let query = self.filter.to_lowercase();
        let matches = |label: &str| {
            let label = label.to_lowercase();
            query.split_whitespace().all(|term| label.contains(term))
        };
        let mut found = false;
        let section_filter = self.section.filter(|_| query.trim().is_empty());
        if section_filter.is_some_and(|section| section != Section::Media) {
            self.audio.suspend_preview();
        }
        for (group, section) in Section::ALL.into_iter().enumerate() {
            if section_filter.is_some_and(|selected| section != selected) {
                continue;
            }
            let whole = matches(section.names().1);
            let mut entries: Vec<_> = ENTRIES
                .iter()
                .enumerate()
                .filter(|(_, entry)| section.contains(**entry) && (whole || matches(entry.title)))
                .map(|(index, _)| index)
                .collect();
            let mut demos: Vec<_> = section
                .demos()
                .iter()
                .filter(|(label, _)| whole || matches(label))
                .copied()
                .collect();
            if self.alphabetical {
                entries.sort_by_key(|&index| ENTRIES[index].title);
                demos.sort_by_key(|&(label, _)| label);
            }
            let palettes = section == Section::Appearance
                && (whole || matches("Theme palettes density scrollbars responsive grid"));
            let file_picker = section == Section::Inputs
                && (whole
                    || matches("File and folder selection multiple browse drop zone path picker"));
            let folder_tree = section == Section::Inputs
                && (whole || matches("Project folder tree file browser"));
            let audio = section == Section::Media
                && (whole || matches("Parametric EQ FFT analyzer stereo peak RMS meters"));
            let workspace = section == Section::Workspace
                && (whole
                    || matches("Workspace toolbar drag and drop reorder catalogue tree search"));
            let player = section == Section::Media
                && (whole || matches("Audio player waveform WAV sample detail scrubber"));
            let media = [
                matches("Audio recorder input dBFS record microphone"),
                matches("Video player playback fullscreen"),
                matches("Camera preview mirror snapshot"),
            ]
            .map(|matched| section == Section::Media && (whole || matched));
            if !audio && section == Section::Media {
                self.audio.suspend_preview();
            }
            if entries.is_empty()
                && demos.is_empty()
                && !(palettes
                    || file_picker
                    || folder_tree
                    || audio
                    || player
                    || workspace
                    || media.contains(&true))
            {
                continue;
            }
            if found {
                ui.add_space(tokens.density.spacing().lg);
            }
            found = true;
            ui.push_id(section, |ui| {
                ui.label(egui::RichText::new(section.names().1).size(17.0).strong());
                if palettes {
                    self.appearance(ui, tokens);
                }
                card_grid(ui, entries.len(), 300.0, 2, |ui, i| {
                    self.entry(ui, tokens, entries[i])
                });
                if !demos.is_empty() {
                    ui.push_id(&query, |ui| {
                        self.demo_heights[group].show(ui, tokens, |ui| {
                            let demos: Vec<_> = demos.iter().map(|&(_, demo)| demo).collect();
                            self.patterns.show(ui, tokens, &demos);
                        })
                    });
                }
                if workspace {
                    workspace::show(ui, tokens);
                    components::card(ui, tokens, |ui| self.catalogue_example(ui, tokens));
                }
                if file_picker || folder_tree {
                    self.folder_height.show(ui, tokens, |ui| {
                        let count = usize::from(file_picker) + usize::from(folder_tree);
                        card_grid(ui, count, 295.0, 2, |ui, index| {
                            components::card(ui, tokens, |ui| {
                                if file_picker && index == 0 {
                                    self.files.picker(ui, tokens);
                                } else {
                                    self.files.folder(ui, tokens);
                                }
                            });
                        });
                    });
                }
                if audio
                    && !self.audio_height.show(ui, tokens, |ui| {
                        components::card(ui, tokens, |ui| self.audio.show(ui, tokens));
                    })
                {
                    self.audio.suspend_preview();
                }
                if player {
                    self.player_height.show(ui, tokens, |ui| {
                        components::card(ui, tokens, |ui| self.files.show(ui, tokens));
                    });
                }
                let visible: Vec<_> = media
                    .into_iter()
                    .enumerate()
                    .filter_map(|(index, show)| show.then_some(index))
                    .collect();
                card_grid(ui, visible.len(), 295.0, 2, |ui, item| {
                    let index = visible[item];
                    ui.push_id(("media", index), |ui| {
                        self.media_heights[index].show(ui, tokens, |ui| {
                            components::card(ui, tokens, |ui| match index {
                                0 => self.media.recorder(ui, tokens),
                                1 => self.media.video(ui, tokens),
                                _ => self.media.camera(ui),
                            });
                        });
                    });
                });
            });
        }
        if !found {
            ui.weak("No matching components");
        }
    }

    fn catalogue_example(&mut self, ui: &mut Ui, tokens: UiTokens) {
        use orange_ui_controls::{CheckStyle, Surface, TreeStyle, catalogue, checkbox, layout};

        const SEARCH: &str = "workspace-catalogue";
        const GROUPS: [(&str, &str, &[&str]); 4] = [
            ("Audio", "Effects", &["Noise Gate", "Gain"]),
            ("Audio", "Devices", &["Audio Output"]),
            ("Workspace", "Panels", &["Show Properties", "Show Problems"]),
            ("Workspace", "Canvas", &["Fit canvas"]),
        ];

        let heading = ui.heading("Command catalogue");
        let mode = orange_ui_controls::pill_segmented(
            ui,
            tokens,
            &heading,
            &mut self.catalogue_mode,
            &[(0, "Tree"), (1, "A–Z"), (2, "Search")],
        );
        if self.catalogue_mode != 1 {
            ui.horizontal_wrapped(|ui| {
                for (value, label) in [
                    (&mut self.catalogue_arrows, "Disclosure arrows"),
                    (&mut self.catalogue_guides, "Vertical guides"),
                ] {
                    checkbox(ui, Surface::Card, CheckStyle::Simple, value, label);
                }
            });
        }
        let field = (self.catalogue_mode == 2).then(|| {
            let search_id = ui.make_persistent_id(SEARCH);
            if mode.changed() {
                ui.memory_mut(|memory| memory.request_focus(search_id));
            }
            let input = self.catalogue.search_input(ui, search_id);
            let field = advanced::search_field(
                ui,
                SEARCH,
                self.catalogue.query_mut(),
                "Find a command",
                ui.available_width(),
            );
            (input, field)
        });
        if field.is_none() {
            self.catalogue.clear_search();
        }
        let query = self.catalogue.query().trim().to_lowercase();
        let searching = !query.is_empty();
        let matches = |title: &str| title.to_lowercase().contains(&query);
        let rows: Vec<_> = GROUPS
            .iter()
            .filter_map(|&(group, subgroup, titles)| {
                let titles: Vec<_> = titles
                    .iter()
                    .copied()
                    .filter(|title| matches(group) || matches(subgroup) || matches(title))
                    .collect();
                (!titles.is_empty()).then_some((group, subgroup, titles))
            })
            .collect();
        let visible_count = rows.iter().map(|(_, _, titles)| titles.len()).sum();
        let navigation = field
            .map_or_else(catalogue::SearchNavigation::default, |(input, field)| {
                self.catalogue.update(input, &field, visible_count)
            });
        if visible_count == 0 {
            ui.weak("No matching commands");
        }
        let mut index = 0;
        let mut draw_row = |ui: &mut Ui, title: &'static str, glyph: advanced::Glyph| {
            let current = navigation.is_current(index) || self.selected_command == Some(title);
            let row = catalogue::result_row(
                ui,
                Surface::Card,
                tokens.density.row_height(),
                title,
                current,
                egui::Sense::click(),
            );
            let start = row.rect.left_center() + egui::vec2(tokens.density.spacing().md, 0.0);
            glyph.draw(
                ui,
                egui::Rect::from_center_size(start + egui::vec2(8.0, 0.0), egui::Vec2::splat(16.0)),
                tokens.theme.text_muted,
            );
            ui.painter_at(row.rect).text(
                start + egui::vec2(24.0, 0.0),
                egui::Align2::LEFT_CENTER,
                title,
                egui::TextStyle::Body.resolve(ui.style()),
                tokens.theme.text,
            );
            if navigation.reveal(index) {
                row.scroll_to_me(None);
            }
            if row.clicked() || navigation.activate(index) {
                self.selected_command = Some(title);
            }
            index += 1;
        };
        if self.catalogue_mode == 1 {
            let mut commands: Vec<_> = rows
                .iter()
                .flat_map(|(group, _, titles)| {
                    titles.iter().map(|&title| (title, catalogue_glyph(group)))
                })
                .collect();
            commands.sort_unstable_by_key(|&(title, _)| title);
            for (title, glyph) in commands {
                draw_row(ui, title, glyph);
            }
            return;
        }
        let tree = TreeStyle {
            guides: self.catalogue_guides,
            arrows: self.catalogue_arrows,
            branch_background: true,
        };
        for group_rows in rows.chunk_by(|a, b| a.0 == b.0) {
            let group = group_rows[0].0;
            layout::island(tokens, tokens.theme.radii().radius_lg)
                .fill(tokens.theme.nested_surface(1))
                .stroke(egui::Stroke::new(1.0, tokens.theme.border_subtle().color))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    catalogue::branch(
                        ui,
                        Surface::Card,
                        group,
                        group,
                        true,
                        searching,
                        tree,
                        |ui| {
                            for &(_, subgroup, ref titles) in group_rows {
                                catalogue::branch(
                                    ui,
                                    Surface::Card,
                                    (group, subgroup),
                                    subgroup,
                                    true,
                                    searching,
                                    tree,
                                    |ui| {
                                        for &title in titles {
                                            draw_row(ui, title, catalogue_glyph(group));
                                        }
                                    },
                                );
                            }
                        },
                    );
                });
        }
        if let Some(command) = self.selected_command {
            ui.weak(format!("Selected: {command}"));
        }
    }

    fn entry(&mut self, ui: &mut Ui, tokens: UiTokens, index: usize) {
        let entry = ENTRIES[index];
        ui.push_id(entry.id, |ui| {
            self.entry_heights[index].show(ui, tokens, |ui| {
                let mut contents = |ui: &mut Ui| {
                    ui.set_min_width(ui.available_width());
                    ui.heading(entry.title);
                    let width = ui.available_width();
                    let [normal, alternate] = &mut self.fixtures[index];
                    catalog::preview(ui, tokens, entry, State::Normal, width, normal);
                    if let Some((label, state)) = entry.alternate() {
                        ui.add_space(tokens.density.spacing().sm);
                        ui.weak(label);
                        catalog::preview(ui, tokens, entry, state, width, alternate);
                    }
                };
                if matches!(entry.widget, catalog::Widget::Note(_)) {
                    contents(ui);
                } else {
                    components::card(ui, tokens, contents);
                }
            })
        });
    }

    fn appearance(&mut self, ui: &mut Ui, tokens: UiTokens) {
        self.palette_tiles(ui, tokens, 5);
        ui.add_space(tokens.density.spacing().md);
        let before = (self.animate, self.easing);
        ui.horizontal_wrapped(|ui| {
            components::switch(ui, tokens, &mut self.animate, "Motion");
            egui::ComboBox::from_id_salt("gallery-motion")
                .selected_text(easing_label(self.easing))
                .show_ui(ui, |ui| {
                    use orange_ui_controls::Easing;
                    for preset in [
                        Easing::Linear,
                        Easing::EaseInOut,
                        Easing::EaseOutCubic,
                        Easing::SpringSnappy,
                    ] {
                        ui.selectable_value(&mut self.easing, preset, easing_label(preset));
                    }
                });
        });
        if (self.animate, self.easing) != before {
            orange_ui_controls::AnimationConfig::set_enabled(ui.ctx(), self.animate);
            orange_ui_controls::AnimationConfig::install(
                ui.ctx(),
                orange_ui_controls::AnimationConfig {
                    easing: self.easing,
                    ..Default::default()
                },
            );
        }
        let mut radii = tokens.theme.radii();
        ui.horizontal_wrapped(|ui| {
            for (value, label) in [
                (&mut radii.radius_sm, "Small"),
                (&mut radii.radius_md, "Medium"),
                (&mut radii.radius_lg, "Large"),
                (&mut radii.radius_pill, "Pill"),
            ] {
                ui.label(label);
                ui.add(egui::DragValue::new(value)).accessible_name(label);
            }
            if ui.button("Reset radii").clicked() {
                UiTokens::set_radii(ui.ctx(), None);
            } else if radii != tokens.theme.radii() {
                UiTokens::set_radii(ui.ctx(), Some(radii));
            }
        });
        components::card(ui, tokens, |ui| {
            use orange_ui_controls::scroll_view::{Layout, RailStyle, ScrollView, ThumbShape};
            ui.heading("Scrollbars");
            card_grid(ui, 2, 260.0, 2, |ui, index| {
                if index == 0 {
                    ui.strong("Reserved gutters");
                    ScrollView {
                        layout: Layout::ReservedGutter,
                        thumb: ThumbShape::Square,
                        rail: RailStyle::SubtleTonal,
                    }
                    .show(
                        ui,
                        tokens,
                        egui::ScrollArea::both()
                            .id_salt("classic-scroll")
                            .max_height(100.0)
                            .auto_shrink([false; 2]),
                        |ui| {
                            ui.set_min_width(640.0);
                            for name in [
                                "Lead vocal",
                                "Room microphones",
                                "Bass guitar",
                                "Acoustic guitar",
                                "Floor tom",
                                "Snare",
                                "Overheads",
                            ] {
                                ui.label(name);
                            }
                        },
                    );
                } else {
                    ui.strong("Overlay thumb");
                    ScrollView {
                        thumb: ThumbShape::ThinLine,
                        ..Default::default()
                    }
                    .show(
                        ui,
                        tokens,
                        egui::ScrollArea::both()
                            .id_salt("overlay-scroll")
                            .max_height(100.0)
                            .auto_shrink([false; 2]),
                        |ui| {
                            ui.set_min_width(640.0);
                            for label in [
                                "00:00   Room tone",
                                "00:32   First take",
                                "01:06   Bridge",
                                "01:20   Pickup",
                                "01:48   Outro",
                                "02:04   End marker",
                            ] {
                                ui.monospace(label);
                            }
                        },
                    );
                }
            });
            ui.add_space(tokens.density.spacing().sm);
            ui.strong("Stepped rail");
            use orange_ui_controls::scroll_view::{Orientation, Scrollbar, StepButtons};
            Scrollbar {
                orientation: Orientation::Horizontal,
                thumb: ThumbShape::GripPattern,
                rail: RailStyle::TickMarks,
                buttons: Some(StepButtons {
                    previous: "Scroll left",
                    next: "Scroll right",
                    fraction: 0.12,
                }),
            }
            .show(
                ui,
                tokens,
                &mut self.rail_position,
                0.33,
                ui.available_width().min(480.0),
                "Rail position",
            );
            ui.weak(format!("{:.0}%", self.rail_position * 100.0));
        });
    }

    fn palette_tiles(&mut self, ui: &mut Ui, tokens: UiTokens, max_columns: usize) -> bool {
        let previous = self.palette;
        ui.strong("Theme palettes");
        card_grid(ui, PALETTES.len() + 1, 106.0, max_columns, |ui, index| {
            let (label, palette) = index
                .checked_sub(1)
                .map_or(("System", None), |i| (PALETTES[i].0, Some(PALETTES[i].1)));
            if theme_tile(ui, tokens, label, palette, index == self.palette).clicked() {
                self.palette = index;
            }
        });
        if previous == self.palette {
            return false;
        }
        self.install_palette(ui);
        true
    }

    fn install_palette(&self, ui: &Ui) {
        let mode = self
            .palette
            .checked_sub(1)
            .map_or(ThemeMode::System, |i| ThemeMode::Custom(PALETTES[i].1));
        UiTokens::install(ui.ctx(), mode, self.density);
    }
}

fn easing_label(preset: orange_ui_controls::Easing) -> &'static str {
    use orange_ui_controls::Easing;
    match preset {
        Easing::None => "Reduced motion",
        Easing::Linear => "Linear",
        Easing::EaseInOut => "Ease in-out",
        Easing::EaseOutCubic => "Ease out cubic",
        Easing::SpringSnappy => "Snappy spring",
    }
}

fn theme_tile(
    ui: &mut Ui,
    tokens: UiTokens,
    label: &str,
    palette: Option<Theme>,
    selected: bool,
) -> egui::Response {
    use egui::{Rect, Role, Sense, Stroke, StrokeKind, WidgetInfo, pos2, vec2};
    let theme = tokens.theme;
    let height = tokens.density.row_height() + 65.0;
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
    response.widget_info(|| {
        WidgetInfo::selected(Role::RadioButton, response.enabled(), selected, label)
    });
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let painter = ui.painter_at(rect);
    let border = if response.has_focus() || selected {
        theme.focus_ring
    } else if response.hovered() {
        theme.border_strong
    } else {
        theme.control_outline()
    };
    painter.rect(
        rect,
        theme.radius,
        theme.surface_elevated,
        border,
        StrokeKind::Inside,
    );
    let sample = Rect::from_min_max(
        rect.min + vec2(5.0, 5.0),
        pos2(rect.right() - 5.0, rect.top() + 58.0),
    );
    let light = orange_ui_controls::Theme::from_palette(Theme::LIGHT);
    let dark = orange_ui_controls::Theme::from_palette(Theme::DARK);
    let (first, split) = palette.map_or((light, Some(dark)), |theme| {
        (orange_ui_controls::Theme::from_palette(theme), None)
    });
    orange_ui_controls::paint_theme_preview(&painter, sample, first, split);
    let available = rect.width() - 10.0;
    let font = egui::TextStyle::Body.resolve(ui.style());
    let galley = painter.layout(label.to_owned(), font, theme.text, available);
    painter.galley(
        pos2(
            rect.center().x - galley.size().x / 2.0,
            rect.top() + 59.0 + (height - 59.0 - galley.size().y) / 2.0,
        ),
        galley,
        theme.text,
    );
    if selected {
        let y = rect.bottom() - 3.0;
        painter.hline(
            rect.center().x - 6.0..=rect.center().x + 6.0,
            y,
            Stroke::new(1.5, theme.primary),
        );
    }
    response.on_hover_text("Preview of the canvas, panels, slider and buttons.")
}

fn catalogue_glyph(group: &str) -> advanced::Glyph {
    if group == "Audio" {
        advanced::Glyph::Wave
    } else {
        advanced::Glyph::Files
    }
}

fn card_grid(
    ui: &mut Ui,
    count: usize,
    min_width: f32,
    max_columns: usize,
    show: impl FnMut(&mut Ui, usize),
) {
    orange_ui_controls::layout::ResponsiveGrid {
        min_cell_width: min_width,
        max_columns,
    }
    .show(ui, count, show);
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size(
                std::env::var("ORANGE_GALLERY_SIZE")
                    .ok()
                    .and_then(|size| {
                        let (width, height) = size.split_once('x')?;
                        Some([width.parse().ok()?, height.parse().ok()?])
                    })
                    .unwrap_or([920.0, 760.0]),
            )
            .with_min_inner_size([240.0, 320.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Orange UI gallery",
        options,
        Box::new(|creation| {
            UiTokens::install(&creation.egui_ctx, ThemeMode::System, Density::Compact);
            #[cfg(feature = "icons")]
            orange_ui_controls::icons::install(&creation.egui_ctx);
            let mut gallery = Gallery::default();
            if gallery.shot.is_none()
                && let Some(path) = color_history::path()
            {
                color_history::read(&path).restore(&creation.egui_ctx);
                gallery.swatches =
                    orange_ui_controls::color_picker::PaletteHistory::read(&creation.egui_ctx);
                gallery.swatch_path = Some(path);
            }
            Ok(Box::new(gallery))
        }),
    )
}
