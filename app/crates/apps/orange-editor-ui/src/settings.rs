//! Searchable preferences with sidebar navigation and independently scrollable pages.
use super::*;

#[derive(Debug)]
pub(super) struct Bars {
    pub(super) status: bool,
    pub(super) zoom: bool,
    pub(super) graph_state: bool,
    pub(super) cpu: bool,
    pub(super) network: bool,
}

impl Default for Bars {
    fn default() -> Self {
        Self {
            status: true,
            zoom: true,
            graph_state: true,
            cpu: false,
            network: false,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Corners {
    pub(super) docks: u8,
    pub(super) windows: Option<u8>,
    pub(super) menus: Option<u8>,
    pub(super) controls: Option<u8>,
}

impl Default for Corners {
    fn default() -> Self {
        Self {
            docks: 8,
            windows: None,
            menus: None,
            controls: None,
        }
    }
}

impl Corners {
    pub(super) fn apply(self, visuals: &mut egui::Visuals) {
        if let Some(radius) = self.windows {
            visuals.window_corner_radius = radius.into();
        }
        if let Some(radius) = self.menus {
            visuals.menu_corner_radius = radius.into();
        }
        let Some(radius) = self.controls else {
            return;
        };
        let widgets = &mut visuals.widgets;
        for state in [
            &mut widgets.noninteractive,
            &mut widgets.inactive,
            &mut widgets.hovered,
            &mut widgets.active,
            &mut widgets.open,
        ] {
            state.corner_radius = radius.into();
        }
    }
}

use crate::canvas::{GRID_STEPS, GridStyle};
use crate::controls::{Action, Dropdown as _, Surface};
use orange_ui_controls::{CONTROL_HEIGHT, ControlSize, SPACE_LARGE, SPACE_MEDIUM, SPACE_SMALL};

const GRID_STYLES: [GridStyle; 3] = [GridStyle::Dots, GridStyle::Lines, GridStyle::Hidden];
const CHOICE_WIDTH: f32 = 280.0;

fn grid_style_label(style: GridStyle) -> &'static str {
    t(match style {
        GridStyle::Dots => "grid-dots",
        GridStyle::Lines => "grid-lines",
        GridStyle::Hidden => "grid-hidden",
    })
}

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Section {
    #[default]
    Search,
    NodeSearch,
    Display,
    Panels,
    Toolbar,
    Canvas,
    Shortcuts,
    Extensions,
    Plugins,
}

impl Section {
    const ALL: [Self; 9] = [
        Self::Search,
        Self::NodeSearch,
        Self::Display,
        Self::Panels,
        Self::Toolbar,
        Self::Canvas,
        Self::Shortcuts,
        Self::Extensions,
        Self::Plugins,
    ];

    fn title_key(self) -> &'static str {
        match self {
            Self::Search => "settings-language",
            Self::NodeSearch => "settings-node-search",
            Self::Display => "general-display",
            Self::Panels => "settings-panels",
            Self::Toolbar => "toolbar-visibility",
            Self::Canvas => "settings-canvas",
            Self::Shortcuts => "shortcuts-heading",
            Self::Extensions => "packages",
            Self::Plugins => "native-plugins",
        }
    }

    fn title(self) -> &'static str {
        t(self.title_key())
    }

    fn relevance(self, query: &orange_host::SearchQuery) -> Option<orange_host::SearchRank> {
        if query.is_empty() {
            return Some(orange_host::SearchRank::BEST);
        }
        let mut labels = vec![self.title_key()];
        labels.extend_from_slice(match self {
            Self::Search => &["search-section-words", "settings-language-help"],
            Self::NodeSearch => &[
                "settings-node-search",
                "preview-node-cards",
                "preview-names-only",
                "preview-node-cards-hint",
            ],
            Self::Display => &[
                "display-heading",
                "display-section-words",
                "interface-scale",
                "appearance",
                "appearance-palette",
                "appearance-system",
                "appearance-light",
                "appearance-dark",
                "appearance-high-contrast",
                "corner-radius",
                "radius-docks",
                "radius-windows",
                "radius-menus",
                "radius-controls",
            ],
            Self::Panels => &[
                "dock-show-names",
                "show-left-panel",
                "show-right-panel",
                "status-visibility",
                "status-cpu",
                "status-network",
                "tree-appearance",
                "tree-guides",
                "tree-arrows",
                "tree-background",
            ],
            Self::Toolbar => &[
                "customize-toolbar",
                "toolbar-reset",
                "toolbar-flex-spacer",
                "toolbar-fixed-spacer",
                "toolbar-divider",
                "toolbar-add-spacing",
                "toolbar-edge-top",
                "toolbar-edge-bottom",
                "toolbar-edge-left",
                "toolbar-edge-right",
            ],
            Self::Canvas => &[
                "wheel-pans",
                "snap-grid",
                "grid-type",
                "grid-dots",
                "grid-lines",
                "grid-hidden",
                "grid-spacing",
                "wireless-opacity",
            ],
            Self::Plugins => &[
                "settings-extensions",
                "native-plugins-hint",
                "manage-native-plugins",
            ],
            Self::Shortcuts => &["shortcuts-section-words", "restore-default-shortcuts"],
            Self::Extensions => &[
                "packages",
                "import-package",
                "settings-extensions",
                "graph-bundles",
                "open-shared-graph",
                "share-with-packages",
            ],
        });
        i18n::message_relevance(query, &labels, &[])
    }
}

impl Editor {
    /// Opens the native plugin management page for hosts that supply it.
    pub fn open_native_plugin_settings(&mut self) {
        self.settings_open = true;
        self.settings_tab = Section::Plugins;
        self.settings_search.clear();
    }

    #[cfg(test)]
    pub(crate) fn settings_window(
        &mut self,
        ctx: &egui::Context,
        host: &mut Host,
    ) -> Option<egui::Rect> {
        self.settings_window_with_plugins(ctx, host, &mut |_| {})
    }

    pub(crate) fn settings_window_with_plugins(
        &mut self,
        ctx: &egui::Context,
        host: &mut Host,
        plugins: &mut dyn FnMut(&mut egui::Ui),
    ) -> Option<egui::Rect> {
        let mut open = self.settings_open;
        if !open {
            return None;
        }
        icons::install(ctx);
        let viewport =
            (ctx.content_rect().size() - egui::vec2(32.0, 56.0)).max(egui::vec2(240.0, 200.0));
        let min_size = egui::vec2(680.0, 380.0).min(viewport);
        let max_size = egui::vec2(1050.0, 720.0).min(viewport);
        let theme = ctx.style_of(ctx.theme());
        let title = egui::RichText::new(t("settings-title"))
            .strong()
            .color(theme.visuals.strong_text_color());
        let shown = orange_ui_controls::dialog_window(ctx, title)
            .id(egui::Id::unique("orange-settings"))
            .open(&mut open)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .default_size(egui::vec2(840.0, 640.0).min(viewport))
            .min_size(min_size)
            .max_size(max_size)
            .collapsible(false)
            .resizable(true)
            .show(ctx, |ui| {
                let size = ui.available_size().clamp(min_size, max_size);
                let (content, _) = ui.allocate_exact_size(size, egui::Sense::hover());
                self.settings_content(ui, ctx, content, host, plugins)
            });
        self.settings_open = open
            && !shown
                .as_ref()
                .is_some_and(|window| window.inner == Some(true));
        if !self.settings_open {
            self.shortcut_edit = None;
            self.shortcut_reset_open = false;
        }
        shown.map(|window| window.response.rect)
    }

    fn settings_content(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        content: egui::Rect,
        host: &mut Host,
        plugins: &mut dyn FnMut(&mut egui::Ui),
    ) -> bool {
        let orange_ui_controls::settings::ShellPanes {
            layout,
            search: mut header,
            navigation: mut nav,
            mut page,
            footer,
        } = orange_ui_controls::settings::Shell::default().show(ui, content, self.corners.docks);
        let compact = layout.compact;
        let changed = self.settings_search_ui(&mut header);

        let previous = self.settings_tab;
        let query = self.settings_search.trim().to_owned();
        let prepared = orange_host::SearchQuery::new(&query);
        let ranks = Section::ALL.map(|section| {
            if section == Section::Plugins && !self.native_plugins {
                return None;
            }
            let rank = section.relevance(&prepared);
            let page_rank = match section {
                Section::Shortcuts => self.shortcut_search_rank(&query),
                Section::Toolbar => self.toolbar_search_rank(&prepared),
                _ => None,
            };
            rank.into_iter().chain(page_rank).min()
        });
        let current = Section::ALL
            .iter()
            .zip(ranks)
            .find_map(|(&section, rank)| (section == self.settings_tab).then_some(rank).flatten());
        if let Some((best, rank)) = Section::ALL
            .iter()
            .copied()
            .zip(ranks)
            .filter_map(|(section, rank)| rank.map(|rank| (section, rank)))
            .min_by_key(|&(_, rank)| rank)
            && current.is_none_or(|current| changed && rank < current)
        {
            self.settings_tab = best;
        }
        let matches = ranks.map(|rank| rank.is_some());

        self.settings_navigation(&mut nav, matches, compact, !query.is_empty());
        if previous != self.settings_tab || !matches.iter().any(|&found| found) {
            self.shortcut_edit = None;
        }

        page.style_mut().spacing.scroll = dock::workspace_scroll();
        if matches.iter().any(|&found| found) {
            if self.settings_tab != Section::Shortcuts {
                page.label(
                    egui::RichText::new(self.settings_tab.title())
                        .size(16.0)
                        .strong(),
                );
                page.add_space(SPACE_MEDIUM);
            }
            match self.settings_tab {
                Section::Extensions => {
                    self.graph_bundle_menu(&mut page, host);
                    self.package_manager(&mut page, host);
                }
                Section::Plugins => {
                    egui::ScrollArea::vertical()
                        .id_salt("native-plugins")
                        .show(&mut page, plugins);
                }
                Section::Shortcuts => self.keybindings_ui(
                    &mut page,
                    if self.settings_tab.relevance(&prepared).is_some() {
                        ""
                    } else {
                        &query
                    },
                ),
                Section::Search
                | Section::NodeSearch
                | Section::Display
                | Section::Panels
                | Section::Toolbar
                | Section::Canvas => {
                    egui::ScrollArea::vertical()
                        .id_salt("settings-fields")
                        .show(&mut page, |ui| match self.settings_tab {
                            Section::Search => {
                                self.language_choice(ui);
                                ui.weak(t("settings-language-help"));
                            }
                            Section::NodeSearch => self.node_search_settings(ui, host),
                            _ => self.display_settings(ui, ctx),
                        });
                }
            }
        } else {
            page.label(egui::RichText::new(t("settings-empty")).strong());
        }
        let Some(mut actions) = footer else {
            return false;
        };
        let area = layout.footer.unwrap_or(actions.max_rect());
        ControlSize::Standard.apply(actions.spacing_mut());
        controls::button(
            &mut actions,
            Surface::Panel,
            Action::Primary,
            true,
            egui::Button::new((egui::Atom::grow(), t("settings-done"), egui::Atom::grow()))
                .gap(0.0)
                .min_size(area.size()),
        )
        .clicked()
    }

    fn node_search_settings(&mut self, ui: &mut egui::Ui, host: &Host) {
        ui.scope(|ui| {
            ui.set_max_width(ui.available_width().min(CHOICE_WIDTH));
            let label = ui.label(t("preview-node-cards-hint"));
            orange_ui_controls::segmented(
                ui,
                Surface::Dialog,
                &label,
                &mut self.node_search_previews,
                &[
                    (false, t("preview-names-only")),
                    (true, t("preview-node-cards")),
                ],
            );
            ui.add_space(SPACE_MEDIUM);
            let preview = if self.node_search_previews {
                palette::ResultPreview::Comment
            } else {
                palette::ResultPreview::None
            };
            palette::result_row(
                ui,
                t("canvas-comment"),
                "",
                None,
                false,
                preview,
                Some(comments::DEFINITION),
            );
            let definition = intrinsic::BRANCH;
            if let Some(card) = self.previews.card(host, None, definition) {
                let preview = if self.node_search_previews {
                    palette::ResultPreview::Node(card)
                } else {
                    palette::ResultPreview::None
                };
                let name = host
                    .nodes()
                    .find(|node| node.definition.definition.id.as_str() == definition)
                    .map_or_else(
                        || card.name.clone(),
                        |node| host.label_in(&node, &self.language),
                    );
                palette::result_row(ui, &name, "", None, false, preview, Some(definition));
            }
        });
    }

    fn settings_search_ui(&mut self, header: &mut egui::Ui) -> bool {
        let search_id = header.make_persistent_id("field");
        if self.shortcut_edit.is_none()
            && header.input_mut(|input| input.consume_key(egui::Modifiers::COMMAND, egui::Key::F))
        {
            header.memory_mut(|memory| memory.request_focus(search_id));
        }
        controls::search(
            header,
            "field",
            &mut self.settings_search,
            t("settings-search-hint"),
        )
        .on_hover_text(t("settings-search-all"))
        .changed()
    }

    fn settings_navigation(
        &mut self,
        nav: &mut egui::Ui,
        matches: [bool; Section::ALL.len()],
        compact: bool,
        searching: bool,
    ) {
        if !matches.iter().any(|&found| found) {
            return;
        }
        if compact {
            egui::ComboBox::from_id_salt("section")
                .width(nav.available_width())
                .selected_text(self.settings_tab.title())
                .show_select(nav, Surface::Dialog, |ui| {
                    for (section, found) in Section::ALL.into_iter().zip(matches) {
                        if found {
                            ui.selectable_value(&mut self.settings_tab, section, section.title());
                        }
                    }
                });
            return;
        }
        let section_before_navigation = self.settings_tab;
        let found = |section| {
            Section::ALL
                .iter()
                .zip(matches)
                .any(|(&page, matched)| page == section && matched)
        };
        egui::ScrollArea::vertical()
            .id_salt("settings-tree")
            .show(nav, |ui| {
                let display = [
                    Section::Display,
                    Section::Panels,
                    Section::Toolbar,
                    Section::Canvas,
                ];
                for (title, glyph, pages) in [
                    (
                        "search-heading",
                        icons::SETTINGS,
                        [Section::Search, Section::NodeSearch].as_slice(),
                    ),
                    ("display-heading", icons::DISPLAY, display.as_slice()),
                    (
                        "shortcuts-heading",
                        icons::KEYBOARD,
                        [Section::Shortcuts].as_slice(),
                    ),
                    (
                        "settings-extensions",
                        icons::PACKAGES,
                        [Section::Extensions, Section::Plugins].as_slice(),
                    ),
                ] {
                    if !pages.iter().copied().any(found) {
                        continue;
                    }
                    let id = ui.make_persistent_id(title);
                    let stored = ui
                        .ctx()
                        .data(|data| data.get_temp::<bool>(id))
                        .unwrap_or_else(|| pages.contains(&self.settings_tab));
                    let mut expanded = stored
                        || searching
                        || (pages.contains(&self.settings_tab)
                            && self.settings_tab != self.last_settings_tab);
                    if title == "shortcuts-heading" {
                        self.settings_tree_row(ui, Section::Shortcuts, glyph);
                        continue;
                    }
                    if orange_ui_controls::navigation::sidebar_row(
                        ui,
                        t(title),
                        pages.contains(&self.settings_tab),
                        Some(expanded),
                        |ui, rect, ink| {
                            icons::paint_centered(ui.painter(), rect.center(), glyph, 15.0, ink)
                        },
                    )
                    .clicked()
                        && !searching
                    {
                        expanded = !expanded;
                        ui.ctx().data_mut(|data| data.insert_temp(id, expanded));
                        if expanded && !pages.contains(&self.settings_tab) {
                            self.settings_tab = pages[0];
                        }
                    }
                    if expanded {
                        if !searching {
                            ui.ctx().data_mut(|data| data.insert_temp(id, true));
                        }
                        ui.horizontal(|ui| {
                            ui.add_space(9.0);
                            ui.vertical(|ui| {
                                for &section in pages {
                                    if found(section) {
                                        let icon = match section {
                                            Section::Search => icons::SETTINGS,
                                            Section::NodeSearch => icons::SEARCH,
                                            Section::Display => icons::DISPLAY,
                                            Section::Panels => icons::PROPERTIES,
                                            Section::Toolbar => icons::SETTINGS,
                                            Section::Canvas => icons::GRID,
                                            Section::Extensions => icons::PACKAGES,
                                            _ => icons::FULL_ACCESS,
                                        };
                                        self.settings_tree_row(ui, section, icon);
                                    }
                                }
                            });
                        });
                    }
                }
            });
        if self.settings_tab == section_before_navigation {
            self.last_settings_tab = self.settings_tab;
        }
    }

    fn settings_tree_row(&mut self, ui: &mut egui::Ui, section: Section, glyph: char) {
        if orange_ui_controls::navigation::sidebar_row(
            ui,
            section.title(),
            self.settings_tab == section,
            None,
            |ui, rect, ink| icons::paint_centered(ui.painter(), rect.center(), glyph, 15.0, ink),
        )
        .clicked()
        {
            self.settings_tab = section;
        }
    }

    fn display_settings(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        if self.settings_tab == Section::Display {
            self.appearance_picker(ui, ctx);
            self.interface_scale_picker(ui, ctx);
            self.corner_settings(ui, ctx);
        }
        if self.settings_tab == Section::Panels {
            ui.add_space(SPACE_LARGE);
            orange_ui_controls::settings::group(ui, t("settings-panels"), |ui| {
                orange_ui_controls::settings::switch_row(
                    ui,
                    &mut self.dock.names,
                    t("dock-show-names"),
                );
                orange_ui_controls::settings::switch_row(
                    ui,
                    &mut self.panels.nodes,
                    t("show-left-panel"),
                );
                orange_ui_controls::settings::switch_row(
                    ui,
                    &mut self.panels.properties,
                    t("show-right-panel"),
                );
            });
            ui.add_space(SPACE_LARGE);
            orange_ui_controls::settings::group(ui, t("tree-appearance"), |ui| {
                orange_ui_controls::settings::switch_row(
                    ui,
                    &mut self.tree_style.guides,
                    t("tree-guides"),
                );
                orange_ui_controls::settings::switch_row(
                    ui,
                    &mut self.tree_style.arrows,
                    t("tree-arrows"),
                );
                orange_ui_controls::settings::switch_row(
                    ui,
                    &mut self.tree_style.branch_background,
                    t("tree-background"),
                );
            });
        }
        if self.settings_tab == Section::Toolbar {
            self.toolbar_options(ui, true);
        }
        if self.settings_tab == Section::Panels {
            orange_ui_controls::settings::group(ui, t("status-visibility"), |ui| {
                orange_ui_controls::settings::switch_row(
                    ui,
                    &mut self.bars.status,
                    t("status-show"),
                );
                orange_ui_controls::settings::switch_row(
                    ui,
                    &mut self.bars.zoom,
                    t("zoom-controls"),
                );
                orange_ui_controls::settings::switch_row(
                    ui,
                    &mut self.bars.graph_state,
                    t("toolbar-unsaved-indicator"),
                );
                orange_ui_controls::settings::switch_row(ui, &mut self.bars.cpu, t("status-cpu"));
                orange_ui_controls::settings::switch_row(
                    ui,
                    &mut self.bars.network,
                    t("status-network"),
                );
            });
        }
        if self.settings_tab == Section::Canvas {
            ui.add_space(SPACE_LARGE);
            orange_ui_controls::settings::group(ui, t("settings-canvas"), |ui| {
                setting_row(ui, t("grid-type"), |ui, label| {
                    self.grid_type_choice(ui, label)
                });
                setting_row(ui, t("grid-spacing"), |ui, label| {
                    let _ = self.grid_spacing_input(ui, label);
                });
                setting_row(ui, t("wireless-opacity"), |ui, label| {
                    ui.set_max_width(CHOICE_WIDTH);
                    let mut percent = f32::from(self.canvas.wireless_opacity);
                    let response = orange_ui_controls::guided_slider(
                        ui,
                        Surface::Dialog,
                        &mut percent,
                        0.0..=100.0,
                        orange_ui_controls::SliderBehavior::Step(1.0),
                        orange_ui_controls::SliderMarks::NotchesAndValues,
                        &[
                            orange_ui_controls::SliderGuide {
                                fraction: 0.0,
                                label: "0%",
                            },
                            orange_ui_controls::SliderGuide {
                                fraction: 0.1,
                                label: "10%",
                            },
                            orange_ui_controls::SliderGuide {
                                fraction: 0.5,
                                label: "50%",
                            },
                            orange_ui_controls::SliderGuide {
                                fraction: 1.0,
                                label: "100%",
                            },
                        ],
                    )
                    .labelled_by(label.id)
                    .on_hover_text(t("wireless-opacity-help"));
                    if response.changed() {
                        #[expect(
                            clippy::cast_possible_truncation,
                            clippy::cast_sign_loss,
                            reason = "a percentage"
                        )]
                        let percent = percent.round().clamp(0.0, 100.0) as u8;
                        self.canvas.wireless_opacity = percent;
                    }
                });
                ui.add_space(SPACE_SMALL);
                orange_ui_controls::settings::switch_row(ui, &mut self.canvas.snap, t("snap-grid"));
                orange_ui_controls::settings::switch_row(
                    ui,
                    &mut self.canvas.scroll_pans,
                    t("wheel-pans"),
                );
            });
        }
    }

    fn corner_settings(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let visuals = &ctx.style_of(ctx.theme()).visuals;
        orange_ui_controls::settings::group(ui, t("corner-radius"), |ui| {
            radius_slider(ui, t("radius-docks"), &mut self.corners.docks);
            for (radius, default, label) in [
                (
                    &mut self.corners.windows,
                    visuals.window_corner_radius.nw.min(16),
                    "radius-windows",
                ),
                (
                    &mut self.corners.menus,
                    visuals.menu_corner_radius.nw.min(16),
                    "radius-menus",
                ),
                (
                    &mut self.corners.controls,
                    orange_ui_controls::CONTROL_RADIUS,
                    "radius-controls",
                ),
            ] {
                let mut value = radius.unwrap_or(default);
                if radius_slider(ui, t(label), &mut value) {
                    *radius = Some(value);
                }
            }
        });
    }

    fn appearance_picker(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        use egui::ThemePreference::{Dark, Light, System};
        setting_row(ui, t("appearance"), |ui, label| {
            let preference = ctx.options(|options| options.theme_preference);
            let (light, dark) = if self.high_contrast {
                (
                    orange_ui_controls::theme::Theme::high_contrast_light(),
                    orange_ui_controls::theme::Theme::high_contrast_dark(),
                )
            } else {
                (
                    orange_ui_controls::theme::Theme::LIGHT,
                    orange_ui_controls::theme::Theme::DARK,
                )
            };
            let light = orange_ui_controls::ControlColors::from_palette(light);
            let dark = orange_ui_controls::ControlColors::from_palette(dark);
            let previews = [
                (System, t("appearance-system")),
                (Light, t("appearance-light")),
                (Dark, t("appearance-dark")),
            ];
            let gap = ui.spacing().item_spacing;
            orange_ui_controls::layout::ResponsiveGrid {
                min_cell_width: 76.0,
                max_columns: 3,
            }
            .show_with_gap(ui, previews.len(), gap, |ui, index| {
                let (choice, name) = previews[index];
                let width = ui.available_width();
                let selected = self.theme_preset.is_none() && preference == choice;
                let response = controls::button(
                    ui,
                    Surface::Dialog,
                    Action::Toggle(selected),
                    true,
                    egui::Button::new(()).min_size(egui::vec2(width, 96.0)),
                )
                .labelled_by(label.id);
                if !ui.is_rect_visible(response.rect) {
                    return;
                }
                let sample = egui::Rect::from_min_max(
                    response.rect.min + egui::vec2(5.0, 5.0),
                    response.rect.max - egui::vec2(5.0, 30.0),
                );
                let painter = ui.painter_at(response.rect);
                let (first, split) = match choice {
                    Light => (light, None),
                    Dark => (dark, None),
                    System => (light, Some(dark)),
                };
                orange_ui_controls::paint_theme_preview(&painter, sample, first, split);
                response.widget_info(|| {
                    egui::WidgetInfo::selected(
                        egui::Role::RadioButton,
                        ui.is_enabled(),
                        selected,
                        name,
                    )
                });
                painter.text(
                    response.rect.center_bottom() - egui::vec2(0.0, 11.0),
                    egui::Align2::CENTER_CENTER,
                    name,
                    egui::TextStyle::Body.resolve(ui.style()),
                    ui.visuals().text_color(),
                );
                if response.clicked() {
                    self.preferred_theme = Some(choice);
                    self.theme_preset = None;
                    self.apply_appearance(ctx);
                }
            });
        });
        setting_row(ui, t("appearance-palette"), |ui, label| {
            use orange_ui_controls::theme::ThemePreset;
            let before = self.theme_preset;
            let mut options = vec![(None, t("appearance-default-palette"))];
            options.extend(ThemePreset::named().map(|preset| (Some(preset), preset.name())));
            let caption = before.map_or(t("appearance-default-palette"), ThemePreset::name);
            let id = ui.make_persistent_id("appearance-palette");
            orange_ui_controls::select(
                ui,
                Surface::Dialog,
                id,
                &mut self.theme_preset,
                caption,
                &options,
            )
            .labelled_by(label.id);
            if self.theme_preset != before {
                self.preferred_theme
                    .get_or_insert_with(|| ctx.options(|options| options.theme_preference));
                self.apply_appearance(ctx);
            }
            if self.theme_preset.is_some() {
                let width = ui.available_width();
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(width, 65.0), egui::Sense::hover());
                if ui.is_rect_visible(rect) {
                    let colors = orange_ui_controls::ControlColors::from_palette(
                        orange_ui_controls::UiTokens::resolve(ctx).theme,
                    );
                    orange_ui_controls::paint_theme_preview(
                        &ui.painter_at(rect),
                        rect,
                        colors,
                        None,
                    );
                }
            }
        });
        let previous = self.high_contrast;
        orange_ui_controls::settings::switch_row(
            ui,
            &mut self.high_contrast,
            t("appearance-high-contrast"),
        );
        if self.high_contrast != previous {
            self.apply_appearance(ctx);
        }
    }

    fn interface_scale_picker(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        setting_row(ui, t("interface-scale"), |ui, label| {
            let mut scale = ctx.zoom_factor();
            let options = [
                (0.75, "75%"),
                (0.90, "90%"),
                (1.00, "100%"),
                (1.10, "110%"),
                (1.25, "125%"),
                (1.50, "150%"),
                (1.75, "175%"),
                (2.00, "200%"),
            ];
            let selected_label = options
                .iter()
                .find(|(value, _)| (*value - scale).abs() < f32::EPSILON)
                .map_or_else(
                    || format!("{:.0}%", scale * 100.0),
                    |(_, label)| (*label).to_owned(),
                );
            let response = orange_ui_controls::select(
                ui,
                Surface::Dialog,
                ui.make_persistent_id("interface-scale"),
                &mut scale,
                &selected_label,
                &options,
            )
            .labelled_by(label.id);
            if response.changed() {
                self.preferred_scale = Some(scale);
                ctx.set_zoom_factor(scale);
            }
        });
    }

    pub(crate) fn grid_menu(&mut self, ui: &mut egui::Ui) {
        ui.scope(|ui| {
            ui.set_max_width(ui.available_width().min(CHOICE_WIDTH));
            let kind = ui.label(t("grid-type"));
            self.grid_type_choice(ui, &kind);
            ui.add_space(SPACE_SMALL);
            self.grid_spacing_slider(ui);
        });
    }

    fn grid_type_choice(&mut self, ui: &mut egui::Ui, label: &egui::Response) {
        let options = GRID_STYLES.map(|style| (style, grid_style_label(style)));
        let _ = orange_ui_controls::segmented(
            ui,
            Surface::Dialog,
            label,
            &mut self.canvas.grid_style,
            &options,
        );
    }

    fn grid_spacing_slider(&mut self, ui: &mut egui::Ui) -> egui::Response {
        let label = ui
            .horizontal(|ui| {
                let label = ui.strong(t("grid-spacing"));
                ui.monospace(self.canvas.grid_step.to_string());
                label
            })
            .inner;
        self.grid_spacing_input(ui, &label)
    }

    fn grid_spacing_input(&mut self, ui: &mut egui::Ui, label: &egui::Response) -> egui::Response {
        let [small, next, .., large] = GRID_STEPS;
        orange_ui_controls::stepped_slider(
            ui,
            Surface::Dialog,
            &mut self.canvas.grid_step,
            small..=large,
            std::num::NonZeroU16::new(next - small).unwrap_or(std::num::NonZeroU16::MIN),
            orange_ui_controls::StepLabels::Values,
        )
        .labelled_by(label.id)
    }
}

fn radius_slider(ui: &mut egui::Ui, title: &str, value: &mut u8) -> bool {
    let mut radius = u16::from(*value);
    setting_row(ui, title, |ui, label| {
        ui.horizontal(|ui| {
            let width = (ui.available_width() - 32.0).max(1.0);
            ui.allocate_ui(egui::vec2(width, CONTROL_HEIGHT), |ui| {
                orange_ui_controls::stepped_slider(
                    ui,
                    Surface::Dialog,
                    &mut radius,
                    0..=16,
                    std::num::NonZeroU16::MIN,
                    orange_ui_controls::StepLabels::Hidden,
                )
                .labelled_by(label.id);
            });
            ui.monospace(radius.to_string());
        });
    });
    let updated = u8::try_from(radius).unwrap_or(16);
    let changed = updated != *value;
    *value = updated;
    changed
}

fn setting_row(
    ui: &mut egui::Ui,
    title: &str,
    contents: impl FnOnce(&mut egui::Ui, &egui::Response),
) {
    let id = ui.make_persistent_id(("setting", title));
    orange_ui_controls::settings::row_with_id(ui, id, title, CHOICE_WIDTH, contents);
}
