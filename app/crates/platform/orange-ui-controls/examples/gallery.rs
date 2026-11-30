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
#[path = "gallery/pages.rs"]
mod pages;
#[path = "gallery/playback.rs"]
mod playback;
#[path = "gallery/profiles.rs"]
mod profiles;
#[path = "gallery/recording.rs"]
mod recording;
#[cfg(test)]
#[path = "gallery/tests.rs"]
mod tests;
#[path = "gallery/tree_examples.rs"]
mod tree_examples;
#[path = "gallery/workspace.rs"]
mod workspace;

use catalog::{ENTRIES, Fixture, State};
use eframe::egui::{self, Frame, Ui};
use orange_ui_controls::catalogue::CatalogueState;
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

#[derive(Clone, Copy, PartialEq, Eq)]
enum TreePreview {
    Tree,
    Alphabetical,
    Search,
    Variant(tree_examples::Variant),
}

struct Gallery {
    fixtures: Vec<[Fixture; 2]>,
    entry_heights: Vec<PreviewHeight>,
    media: media::Media,
    /// The sidebar search; its navigation drives the tree and previews the current match.
    search: CatalogueState,
    /// The page at the top of the view, by index into [`pages::PAGES`].
    page: usize,
    /// A page to bring to the top of the view on the next frame.
    scroll_to: Option<usize>,
    /// Frames spent bringing `scroll_to` to the top.
    scroll_frames: u8,
    /// Whether the tree should scroll its selected row into view.
    reveal_in_tree: bool,
    page_heights: Vec<PreviewHeight>,
    /// Where each page started in the scrolled content last frame.
    page_offsets: Vec<Option<f32>>,
    catalogue: CatalogueState,
    catalogue_mode: TreePreview,
    catalogue_arrows: bool,
    catalogue_guides: bool,
    catalogue_branch_background: bool,
    selected_command: Option<&'static str>,
    palette: usize,
    density: Density,
    alphabetical: bool,
    audio: audio::Preview,
    outlines: Option<BorderPolicy>,
    easing: orange_ui_controls::Easing,
    animate: bool,
    rail_position: f32,
    patterns: advanced::Catalog,
    files: files::Files,
    workspace: workspace::Workspace,
    shot: Option<Shot>,
    swatch_path: Option<std::path::PathBuf>,
    swatches: orange_ui_controls::color_picker::PaletteHistory,
}

/// With `ORANGE_GALLERY_SHOT=<file.bmp>` the gallery saves one picture of its window once
/// it has settled, then closes, so the controls can be checked without someone watching.
/// `ORANGE_GALLERY_SIZE=<width>x<height>` sets the window size for it, and
/// `ORANGE_GALLERY_PAGE=<page id>` opens a page from `pages::PAGES` first.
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
            media: media::Media::new(),
            search: CatalogueState::default(),
            page: std::env::var("ORANGE_GALLERY_PAGE").map_or(0, |id| pages::index_of(&id)),
            scroll_to: std::env::var("ORANGE_GALLERY_PAGE")
                .ok()
                .map(|id| pages::index_of(&id)),
            reveal_in_tree: true,
            scroll_frames: 0,
            page_heights: vec![PreviewHeight::default(); pages::PAGES.len()],
            page_offsets: vec![None; pages::PAGES.len()],
            catalogue: CatalogueState::default(),
            catalogue_mode: TreePreview::Search,
            catalogue_arrows: true,
            catalogue_guides: true,
            catalogue_branch_background: true,
            selected_command: None,
            palette: 0,
            density: Density::Compact,
            alphabetical: false,
            audio: audio::Preview::default(),
            outlines: None,
            easing: Default::default(),
            animate: true,
            rail_position: 0.0,
            patterns: advanced::Catalog::default(),
            files: files::Files::default(),
            workspace: workspace::Workspace::default(),
            shot: Shot::from_env(),
            swatch_path: None,
            swatches: Default::default(),
        }
    }
}

impl eframe::App for Gallery {
    #[cfg(windows)]
    fn raw_input_hook(&mut self, ctx: &egui::Context, input: &mut egui::RawInput) {
        if input.viewport_id == egui::ViewportId::ROOT {
            files::update_native_drop_pointer(ctx, input);
        }
    }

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
            self.media.update(ui.ctx());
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
                .show(ui, |ui| self.header(ui, tokens));
            let content = ui
                .available_rect_before_wrap()
                .shrink(tokens.density.spacing().xs);
            ui.allocate_rect(content, egui::Sense::hover());
            self.shell(ui, tokens, content);
            if let Some(seconds) = self.patterns.take_timestamp() {
                self.files.seek_to(seconds);
                self.open(pages::index_of("player"));
                ui.ctx().request_repaint();
            }
            self.media.fullscreen_video(ui);
            self.patterns.show_modal(ui, tokens);
            self.patterns.toasts(ui, tokens);
        });
    }

    fn header(&mut self, ui: &mut Ui, tokens: UiTokens) {
        use orange_ui_controls::{Action, Surface, button, overlay};

        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new("Component gallery").size(18.0).strong());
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
                |ui| self.appearance_options(ui, tokens),
            );
            self.media.capture_status(ui);
        });
    }

    /// Jumps to a page in the full view and returns to browsing.
    fn open(&mut self, page: usize) {
        self.page = page;
        self.scroll_to = Some(page);
        self.scroll_frames = 0;
        self.search.clear_search();
    }

    fn shell(&mut self, ui: &mut Ui, tokens: UiTokens, content: egui::Rect) {
        use orange_ui_controls::settings::{Shell, ShellPanes};
        use orange_ui_controls::tree::TreeView;

        const SEARCH: &str = "component-search";
        let ShellPanes {
            layout,
            search: mut header,
            mut navigation,
            mut page,
            ..
        } = Shell {
            footer: false,
            sidebar_fraction: 0.26,
            sidebar_min: 180.0,
            sidebar_max: 250.0,
            ..Shell::default()
        }
        .show(ui, content, tokens.theme.radii().radius_lg);

        // The search behaves like a menu: typing filters the tree and the pages,
        // Up and Down preview a match, Enter jumps to it and Escape clears.
        let search_id = header.make_persistent_id(SEARCH);
        let shortcut = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::K);
        if header.input_mut(|input| input.consume_shortcut(&shortcut)) {
            header.memory_mut(|memory| memory.request_focus(search_id));
        }
        if self.search.is_searching()
            && header.memory(|memory| memory.has_focus(search_id))
            && header.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
        {
            self.search.clear_search();
            self.scroll_to = Some(self.page);
        }
        let input = self.search.search_input(&mut header, search_id);
        let width = header.available_width();
        let field = advanced::search_field(
            &mut header,
            SEARCH,
            self.search.query_mut(),
            "Find a component  (Ctrl+K)",
            width,
        );
        let nodes = pages::tree(self.alphabetical);
        let query = self.search.query().trim().to_owned();
        let searching = !query.is_empty();
        let shown: Vec<usize> = TreeView::matching_keys(&nodes, &query)
            .into_iter()
            .filter_map(|node| match node {
                pages::Node::Page(index) => Some(index),
                pages::Node::Section(_) => None,
            })
            .collect();
        let search = self.search.update(input, &field, shown.len());
        if searching && let Some(current) = (0..shown.len()).find(|&i| search.is_current(i)) {
            if search.reveal(current) {
                self.scroll_to = Some(shown[current]);
                self.scroll_frames = 0;
            }
            self.page = shown[current];
        }

        let mut opened = None;
        if layout.compact {
            let options: Vec<_> = shown
                .iter()
                .map(|&index| (index, pages::PAGES[index].title))
                .collect();
            let mut chosen = self.page;
            orange_ui_controls::select(
                &mut navigation,
                orange_ui_controls::Surface::Panel,
                egui::Id::unique("gallery-page-select"),
                &mut chosen,
                pages::PAGES[self.page].title,
                &options,
            );
            if chosen != self.page {
                opened = Some(chosen);
            }
        } else {
            let reveal = std::mem::take(&mut self.reveal_in_tree);
            let selected = self.page;
            egui::ScrollArea::vertical()
                .id_salt("gallery-navigation")
                .auto_shrink([false, false])
                .show(&mut navigation, |ui| {
                    if shown.is_empty() {
                        ui.weak("No matching components");
                        return;
                    }
                    let response = TreeView {
                        surface: orange_ui_controls::Surface::Panel,
                        ..TreeView::new("gallery-pages")
                    }
                    .show_with(
                        ui,
                        &nodes,
                        Some(pages::Node::Page(selected)),
                        &query,
                        &search,
                        |ui, row| {
                            let leaf = orange_ui_controls::tree::label_leaf(
                                ui,
                                row.surface,
                                row.height,
                                row.node.label,
                                row.current,
                            );
                            if reveal && row.node.key == pages::Node::Page(selected) {
                                leaf.scroll_to_me(None);
                            }
                            leaf
                        },
                    );
                    if let Some(pages::Node::Page(index)) = response.activated {
                        opened = Some(index);
                    }
                });
        }
        if let Some(index) = opened {
            self.open(index);
        }

        // A jump sets the scroll offset from where the page started last frame. It
        // repeats for a few frames because earlier pages may still settle their heights.
        let scroll_to = self.scroll_to;
        let mut area = egui::ScrollArea::vertical()
            .id_salt(("gallery-content", searching))
            .auto_shrink([false, false]);
        if let Some(offset) = scroll_to.and_then(|index| self.page_offsets[index]) {
            area = area.vertical_scroll_offset(offset);
        }
        let mut in_view = None;
        let mut equalizer_shown = false;
        let equalizer = pages::index_of("equalizer");
        area.show(&mut page, |ui| {
            ui.set_width(ui.available_width());
            let origin = ui.min_rect().top();
            let top = ui.clip_rect().top() + 48.0;
            if shown.is_empty() {
                ui.weak("No matching components");
            }
            for (position, &index) in shown.iter().enumerate() {
                if position > 0 {
                    ui.add_space(tokens.density.spacing().xl);
                }
                let start = ui.cursor().top();
                self.page_offsets[index] = Some(start - origin);
                let visible = ui
                    .push_id(("page", index), |ui| self.show_page(ui, tokens, index))
                    .inner;
                if start <= top || in_view.is_none() {
                    in_view = Some(index);
                }
                equalizer_shown |= index == equalizer && visible;
            }
        });
        if scroll_to.is_some() {
            self.scroll_frames += 1;
            if self.scroll_frames >= 3 {
                self.scroll_to = None;
                self.scroll_frames = 0;
            } else {
                page.ctx().request_repaint();
            }
        }
        if !equalizer_shown {
            self.audio.suspend_preview();
        }
        // Scroll-spy: while browsing, the tree follows the page at the top of the view.
        if !searching
            && scroll_to.is_none()
            && let Some(index) = in_view
            && index != self.page
        {
            self.page = index;
            self.reveal_in_tree = true;
        }
    }

    /// Draws one page and returns whether its body was drawn.
    fn show_page(&mut self, ui: &mut Ui, tokens: UiTokens, index: usize) -> bool {
        let page = pages::PAGES[index];
        ui.weak(page.section.title());
        ui.label(egui::RichText::new(page.title).size(20.0).strong());
        ui.label(page.summary);
        ui.add_space(tokens.density.spacing().md);
        let mut heights = std::mem::take(&mut self.page_heights);
        let visible = heights[index].show(ui, tokens, |ui| self.page_body(ui, tokens, index));
        self.page_heights = heights;
        visible
    }

    fn page_body(&mut self, ui: &mut Ui, tokens: UiTokens, index: usize) {
        use pages::Part;

        let page = pages::PAGES[index];
        let entries: Vec<_> = page
            .parts
            .iter()
            .filter_map(|part| match part {
                Part::Entry(id) => ENTRIES.iter().position(|entry| entry.id == *id),
                _ => None,
            })
            .collect();
        card_grid(ui, entries.len(), 300.0, 2, |ui, i| {
            self.entry(ui, tokens, entries[i]);
        });
        let demos: Vec<_> = page
            .parts
            .iter()
            .filter_map(|part| match part {
                Part::Demo(demo) => Some(*demo),
                _ => None,
            })
            .collect();
        if !demos.is_empty() {
            self.patterns.show(ui, tokens, &demos);
        }
        let tiles: Vec<_> = page
            .parts
            .iter()
            .copied()
            .filter(|part| part.is_tile())
            .collect();
        card_grid(ui, tiles.len(), 295.0, 2, |ui, i| {
            ui.push_id(tiles[i], |ui| {
                components::card(ui, tokens, |ui| self.part(ui, tokens, tiles[i]));
            });
        });
        for &part in page.parts {
            if !part.is_tile() && !matches!(part, Part::Entry(_) | Part::Demo(_)) {
                ui.push_id(part, |ui| self.part(ui, tokens, part));
            }
        }
    }

    fn part(&mut self, ui: &mut Ui, tokens: UiTokens, part: pages::Part) {
        use pages::Part;

        match part {
            Part::Entry(_) | Part::Demo(_) => {}
            Part::Palettes => {
                self.palette_tiles(ui, tokens, 5);
            }
            Part::Motion => components::card(ui, tokens, |ui| self.motion(ui, tokens)).inner,
            Part::Scrollbars => self.scrollbars(ui, tokens),
            Part::FilePicker => self.files.picker(ui, tokens),
            Part::FolderTree => self.files.folder(ui, tokens),
            Part::Equalizer => {
                components::card(ui, tokens, |ui| self.audio.show(ui, tokens));
            }
            Part::Player => {
                components::card(ui, tokens, |ui| self.files.show(ui, tokens));
            }
            Part::Recorder => self.media.recorder(ui, tokens),
            Part::Video => self.media.video(ui, tokens),
            Part::Camera => self.media.camera(ui),
            Part::Toolbar => workspace::show(ui, tokens, &mut self.workspace),
            Part::Catalogue => {
                components::card(ui, tokens, |ui| self.catalogue_example(ui, tokens));
            }
        }
    }

    fn appearance_options(&mut self, ui: &mut Ui, tokens: UiTokens) {
        let width = (ui.ctx().content_rect().width() - 32.0).clamp(120.0, 254.0);
        ui.set_width(width);
        orange_ui_controls::checkbox(
            ui,
            orange_ui_controls::Surface::Dialog,
            orange_ui_controls::CheckStyle::Simple,
            &mut self.alphabetical,
            "Sort pages A-Z",
        );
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

    fn catalogue_example(&mut self, ui: &mut Ui, tokens: UiTokens) {
        use orange_ui_controls::{CheckStyle, Surface, TreeStyle, checkbox};

        use tree_examples::Variant;

        let heading = ui.heading("Tree preview");
        let mode = orange_ui_controls::pill_segmented(
            ui,
            tokens,
            &heading,
            &mut self.catalogue_mode,
            &[
                (TreePreview::Tree, "Tree"),
                (TreePreview::Alphabetical, "A–Z"),
                (TreePreview::Search, "Search"),
                (TreePreview::Variant(Variant::Checkable), "Checkable"),
                (TreePreview::Variant(Variant::Columns), "Columns"),
                (TreePreview::Variant(Variant::Large), "Large tree"),
            ],
        );
        ui.horizontal_wrapped(|ui| {
            for (value, label) in [
                (&mut self.catalogue_arrows, "Disclosure arrows"),
                (&mut self.catalogue_guides, "Vertical guides"),
                (&mut self.catalogue_branch_background, "Branch background"),
            ] {
                checkbox(ui, Surface::Card, CheckStyle::Simple, value, label);
            }
        });
        let style = TreeStyle {
            guides: self.catalogue_guides,
            arrows: self.catalogue_arrows,
            branch_background: self.catalogue_branch_background,
        };
        let height = 12.0 * (tokens.density.row_height() + ui.spacing().item_spacing.y);
        let variant_id = ui.make_persistent_id("tree-variants");
        ui.allocate_ui_with_layout(
            egui::vec2(ui.available_width(), height),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.set_min_size(egui::vec2(ui.available_width(), height));
                match self.catalogue_mode {
                    TreePreview::Variant(variant) => {
                        self.catalogue.clear_search();
                        tree_examples::show(ui, tokens, style, variant, variant_id, height);
                    }
                    _ => self.catalogue_tree(ui, tokens, style, mode.changed()),
                }
            },
        );
    }

    fn catalogue_tree(
        &mut self,
        ui: &mut Ui,
        tokens: UiTokens,
        style: orange_ui_controls::TreeStyle,
        mode_changed: bool,
    ) {
        use orange_ui_controls::{Surface, catalogue, tree};
        use tree::{TreeNode, TreeView};

        const SEARCH: &str = "workspace-catalogue";
        const GROUPS: [(&str, &str, &[&str]); 4] = [
            ("Audio", "Effects", &["Noise Gate", "Gain"]),
            ("Audio", "Devices", &["Audio Output"]),
            ("Workspace", "Panels", &["Show Properties", "Show Problems"]),
            ("Workspace", "Canvas", &["Fit canvas"]),
        ];

        let field = (self.catalogue_mode == TreePreview::Search).then(|| {
            let search_id = ui.make_persistent_id(SEARCH);
            if mode_changed {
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
        let group_of = |title: &str| {
            GROUPS
                .iter()
                .find(|(_, _, titles)| titles.contains(&title))
                .map_or("", |(group, _, _)| *group)
        };
        let nodes: Vec<TreeNode<'static, &'static str>> =
            if self.catalogue_mode == TreePreview::Alphabetical {
                let mut titles: Vec<_> = GROUPS
                    .iter()
                    .flat_map(|(_, _, titles)| titles.iter().copied())
                    .collect();
                titles.sort_unstable();
                let letters = titles.chunk_by(|a, b| a.chars().next() == b.chars().next());
                vec![TreeNode::branch(
                    "Commands",
                    "Commands",
                    letters
                        .map(|titles| {
                            let first = titles[0];
                            let length = first.chars().next().map_or(0, char::len_utf8);
                            let letter = &first[..length];
                            TreeNode::branch(
                                letter,
                                letter,
                                titles
                                    .iter()
                                    .map(|&title| TreeNode::leaf(title, title))
                                    .collect(),
                            )
                        })
                        .collect(),
                )]
            } else {
                GROUPS
                    .chunk_by(|a, b| a.0 == b.0)
                    .map(|rows| {
                        TreeNode::branch(
                            rows[0].0,
                            rows[0].0,
                            rows.iter()
                                .map(|&(_, subgroup, titles)| {
                                    TreeNode::branch(
                                        subgroup,
                                        subgroup,
                                        titles
                                            .iter()
                                            .map(|&title| TreeNode::leaf(title, title))
                                            .collect(),
                                    )
                                })
                                .collect(),
                        )
                    })
                    .collect()
            };
        let query = self.catalogue.query().trim().to_owned();
        let count = TreeView::match_count(&nodes, &query);
        let navigation = field
            .map_or_else(catalogue::SearchNavigation::default, |(input, field)| {
                self.catalogue.update(input, &field, count)
            });
        if count == 0 {
            ui.weak("No matching commands");
        }
        let view = TreeView {
            surface: Surface::Card,
            style,
            ..TreeView::new("command-catalogue")
        };
        let height = ui.available_height();
        tree_examples::scroll(ui, "catalogue-rows", height, |ui| {
            let response = view.show_with(
                ui,
                &nodes,
                self.selected_command,
                &query,
                &navigation,
                |ui, row| {
                    let title = row.node.label;
                    let leaf = tree::leaf(
                        ui,
                        row.surface,
                        row.height,
                        title,
                        row.current,
                        egui::Sense::click(),
                    );
                    let start =
                        leaf.rect.left_center() + egui::vec2(tokens.density.spacing().md, 0.0);
                    catalogue_glyph(group_of(title)).draw(
                        ui,
                        egui::Rect::from_center_size(
                            start + egui::vec2(8.0, 0.0),
                            egui::Vec2::splat(16.0),
                        ),
                        tokens.theme.text_muted,
                    );
                    ui.painter_at(leaf.rect).text(
                        start + egui::vec2(24.0, 0.0),
                        egui::Align2::LEFT_CENTER,
                        title,
                        egui::TextStyle::Body.resolve(ui.style()),
                        tokens.theme.text,
                    );
                    leaf
                },
            );
            if let Some(command) = response.activated {
                self.selected_command = Some(command);
            }
            if let Some(command) = self.selected_command {
                ui.weak(format!("Selected: {command}"));
            }
        });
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

    fn motion(&mut self, ui: &mut Ui, tokens: UiTokens) {
        use orange_ui_controls::{Action, Easing, Surface};

        ui.heading("Motion and corners");
        let before = (self.animate, self.easing);
        ui.horizontal_wrapped(|ui| {
            components::switch(ui, tokens, &mut self.animate, "Motion");
            let presets = [
                Easing::Linear,
                Easing::EaseInOut,
                Easing::EaseOutCubic,
                Easing::SpringSnappy,
            ]
            .map(|preset| (preset, easing_label(preset)));
            let current = easing_label(self.easing);
            orange_ui_controls::select(
                ui,
                Surface::Card,
                egui::Id::unique("gallery-motion"),
                &mut self.easing,
                current,
                &presets,
            );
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
        for (value, label) in [
            (&mut radii.radius_sm, "Small radius"),
            (&mut radii.radius_md, "Medium radius"),
            (&mut radii.radius_lg, "Large radius"),
            (&mut radii.radius_pill, "Pill radius"),
        ] {
            let mut number = f64::from(*value);
            orange_ui_controls::fields::NumberField {
                label,
                range: 0.0..=255.0,
                step: 1.0,
                step_labels: ["Decrease", "Increase"],
            }
            .show(ui, &mut number);
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "the stepper clamps to the u8 range"
            )]
            {
                *value = number.round() as u8;
            }
        }
        if orange_ui_controls::button(
            ui,
            Surface::Card,
            Action::Secondary,
            true,
            egui::Button::new("Reset radii"),
        )
        .clicked()
        {
            UiTokens::set_radii(ui.ctx(), None);
        } else if radii != tokens.theme.radii() {
            UiTokens::set_radii(ui.ctx(), Some(radii));
        }
    }

    fn scrollbars(&mut self, ui: &mut Ui, tokens: UiTokens) {
        components::card(ui, tokens, |ui| {
            use orange_ui_controls::scroll_view::{
                Layout, RailStyle, ScrollView, ScrollViewOptions, ThumbShape, Visibility,
            };
            ui.heading("Scrollbars");
            ui.weak("Middle-click inside a sample. Move away from the marker to scroll. Click again or press Esc to stop.");
            let examples = [
                (
                    "Fixed gutter",
                    Layout::ReservedGutter,
                    Visibility::Always,
                    ThumbShape::Square,
                    RailStyle::RecessedTrack,
                ),
                (
                    "Persistent overlay",
                    Layout::Overlay,
                    Visibility::Always,
                    ThumbShape::WidePill,
                    RailStyle::SubtleTonal,
                ),
                (
                    "Fading gutter",
                    Layout::ReservedGutter,
                    Visibility::OnHover,
                    ThumbShape::RoundedPill,
                    RailStyle::AccentTrack,
                ),
                (
                    "Fading overlay",
                    Layout::Overlay,
                    Visibility::OnHover,
                    ThumbShape::RoundedPill,
                    RailStyle::AccentTrack,
                ),
                (
                    "Gutter on scroll",
                    Layout::ReservedGutter,
                    Visibility::OnScroll,
                    ThumbShape::WidePill,
                    RailStyle::RecessedTrack,
                ),
                (
                    "Minimal overlay on scroll",
                    Layout::Overlay,
                    Visibility::OnScroll,
                    ThumbShape::ThinLine,
                    RailStyle::Hidden,
                ),
            ];
            card_grid(ui, examples.len(), 240.0, 2, |ui, index| {
                let (title, layout, visibility, thumb, rail) = examples[index];
                ui.strong(title);
                ScrollView {
                    layout,
                    thumb,
                    rail,
                }
                .show_with_options(
                    ui,
                    tokens,
                    egui::ScrollArea::both()
                        .id_salt(("scrollbar-demo", index))
                        .max_height(142.0)
                        .auto_shrink([false; 2]),
                    ScrollViewOptions {
                        visibility,
                        ..Default::default()
                    },
                    |ui| {
                        for (time, track, detail) in [
                            ("00:00", "Room tone", "Stereo ambience"),
                            ("00:32", "Lead vocal", "Comped takes"),
                            ("01:06", "Acoustic guitar", "Bridge overdubs"),
                            ("01:20", "Bass guitar", "Pickup take"),
                            ("01:48", "Floor tom", "Outro"),
                            ("02:04", "Snare", "Center mic"),
                            ("02:22", "Overheads", "Stereo pair"),
                            ("03:08", "Room microphones", "Alternate take"),
                            ("03:52", "Room reverb", "Fade out"),
                            ("04:12", "Mix bus", "Master print"),
                            ("04:34", "Reference", "Level matched"),
                        ] {
                            ui.horizontal(|ui| {
                                ui.monospace(time);
                                ui.allocate_ui_with_layout(
                                    egui::vec2(310.0, 0.0),
                                    egui::Layout::left_to_right(egui::Align::Center),
                                    |ui| {
                                        ui.set_min_width(310.0);
                                        ui.label(track);
                                    },
                                );
                                ui.weak(detail);
                            });
                        }
                    },
                );
            });
            ui.add_space(tokens.density.spacing().sm);
            ui.strong("Stepped rail");
            use orange_ui_controls::scroll_view::{Orientation, ScrollButtons, Scrollbar};
            Scrollbar {
                orientation: Orientation::Horizontal,
                thumb: ThumbShape::GripPattern,
                rail: RailStyle::TickMarks,
                buttons: Some(ScrollButtons {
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
    let light = orange_ui_controls::ControlColors::from_palette(Theme::LIGHT);
    let dark = orange_ui_controls::ControlColors::from_palette(Theme::DARK);
    let (first, split) = palette.map_or((light, Some(dark)), |theme| {
        (orange_ui_controls::ControlColors::from_palette(theme), None)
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
                && let Some(path) = color_history::state_path("gallery-toolbar.txt")
            {
                gallery.workspace = workspace::Workspace::load(path);
            }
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

/// A secondary command on a card, so demo chrome uses the controls it demonstrates.
fn action<'a>(ui: &mut Ui, text: impl egui::IntoAtoms<'a>) -> egui::Response {
    use orange_ui_controls::{Action, Surface};
    orange_ui_controls::button(
        ui,
        Surface::Card,
        Action::Secondary,
        true,
        egui::Button::new(text),
    )
}

/// A secondary command in a dialog footer.
fn dialog_action<'a>(ui: &mut Ui, text: impl egui::IntoAtoms<'a>) -> egui::Response {
    use orange_ui_controls::{Action, Surface};
    orange_ui_controls::button(
        ui,
        Surface::Dialog,
        Action::Secondary,
        true,
        egui::Button::new(text),
    )
}

/// A command row inside a popup menu.
fn menu_action<'a>(ui: &mut Ui, text: impl egui::IntoAtoms<'a>) -> egui::Response {
    use orange_ui_controls::{Action, Surface};
    orange_ui_controls::button(
        ui,
        Surface::Dialog,
        Action::Menu,
        true,
        egui::Button::new(text),
    )
}

/// A themed checkbox on a card.
fn check(ui: &mut Ui, value: &mut bool, label: &str) -> egui::Response {
    use orange_ui_controls::{CheckStyle, Surface};
    orange_ui_controls::checkbox(ui, Surface::Card, CheckStyle::Simple, value, label)
}
