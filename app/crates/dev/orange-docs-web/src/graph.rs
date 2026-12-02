//! A checked-in example graph shown with the editor's own canvas and panels.
//!
//! The browser host has no Wasm engine, threads or files: it opens and draws graphs,
//! and nothing runs or is saved. Readers can pan, zoom, select a card to read its
//! properties, and try changes; [`GraphView::reset`] puts the graph back.

use eframe::egui;
use eframe_web as eframe;
use orange_editor_ui::{Editor, i18n, icons};
use orange_host::{Host, HostOptions, NodeId};
use orange_ui_controls::apply_desktop_contrast;
use std::cell::RefCell;
use std::rc::Rc;
use wasm_bindgen::prelude::*;
use web_sys::HtmlCanvasElement;

/// The page's colour theme, as its theme picker names it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Appearance {
    Light,
    Dark,
    Contrast,
}

impl Appearance {
    fn named(name: &str) -> Self {
        match name {
            "dark" => Self::Dark,
            "contrast" => Self::Contrast,
            _ => Self::Light,
        }
    }

    /// Fixes egui's appearance, then installs the editor palette for it: the palette
    /// reads the preference, and the page, not the system, decides it.
    fn show(self, ctx: &egui::Context) {
        ctx.set_theme(match self {
            Self::Light => egui::Theme::Light,
            Self::Dark | Self::Contrast => egui::Theme::Dark,
        });
        apply_desktop_contrast(ctx, self == Self::Contrast);
    }
}

/// What the page asks of a running viewer between frames.
#[derive(Default)]
struct Requests {
    appearance: Option<Appearance>,
    reset: bool,
    /// The viewer's context once it has started, to wake it for a request.
    context: Option<egui::Context>,
}

impl Requests {
    fn wake(&self) {
        if let Some(context) = &self.context {
            context.request_repaint();
        }
    }
}

/// What a tutorial points at when the graph opens.
#[derive(Clone)]
struct Focus {
    /// The card selected, so Properties shows it.
    select: Option<NodeId>,
    /// The editor tab shown beside the canvas: nodes, variables, types or connections.
    panel: Option<String>,
}

/// Keeps one graph viewer alive while its canvas is on the page.
#[wasm_bindgen]
pub struct GraphView {
    runner: eframe::WebRunner,
    requests: Rc<RefCell<Requests>>,
}

#[wasm_bindgen]
impl GraphView {
    /// Opens `graph` (a graph document's JSON text) on `canvas`. `language` is the
    /// page's language tag and `appearance` its theme: `light`, `dark` or `contrast`.
    /// `select` is the ID of a node to select; `panel` names an editor tab to show.
    pub async fn start(
        canvas: HtmlCanvasElement,
        graph: String,
        language: String,
        appearance: String,
        select: Option<String>,
        panel: Option<String>,
    ) -> Result<GraphView, JsValue> {
        let (host, _events) = Host::new(HostOptions::default())
            .map_err(|error| JsValue::from_str(&error.to_string()))?;
        let focus = Focus {
            select: select.and_then(|id| id.parse().ok()),
            panel,
        };
        let requests = Rc::new(RefCell::new(Requests::default()));
        let shared = Rc::clone(&requests);
        let runner = eframe::WebRunner::new();
        let appearance = Appearance::named(&appearance);
        let started = runner
            .start(
                canvas,
                eframe::WebOptions::default(),
                Box::new(move |context| {
                    appearance.show(&context.egui_ctx);
                    icons::install(&context.egui_ctx);
                    shared.borrow_mut().context = Some(context.egui_ctx.clone());
                    Ok(Box::new(Viewer::new(host, graph, &language, focus, shared)))
                }),
            )
            .await;
        if let Err(error) = started {
            runner.destroy();
            return Err(error);
        }
        Ok(Self { runner, requests })
    }

    /// Follows the page's theme: `light`, `dark` or `contrast`.
    pub fn set_appearance(&self, appearance: &str) {
        let mut requests = self.requests.borrow_mut();
        requests.appearance = Some(Appearance::named(appearance));
        requests.wake();
    }

    /// Puts the graph back as it was opened.
    pub fn reset(&self) {
        let mut requests = self.requests.borrow_mut();
        requests.reset = true;
        requests.wake();
    }

    /// Releases the canvas, callbacks and renderer.
    pub fn stop(&self) {
        self.runner.destroy();
    }
}

impl std::fmt::Debug for GraphView {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("GraphView").finish_non_exhaustive()
    }
}

struct Viewer {
    host: Host,
    editor: Editor,
    graph: String,
    language: String,
    focus: Focus,
    requests: Rc<RefCell<Requests>>,
    /// Frames left in which the canvas fits the graph: the canvas learns its size
    /// from the frame it is drawn in, so the second fit uses the final layout.
    fit: u8,
}

impl Viewer {
    fn new(
        mut host: Host,
        graph: String,
        language: &str,
        focus: Focus,
        requests: Rc<RefCell<Requests>>,
    ) -> Self {
        i18n::set_language(language);
        i18n::set_port_names(host.port_names(language));
        let editor = open(&mut host, &graph, language, &focus);
        Self {
            host,
            editor,
            graph,
            language: language.to_owned(),
            focus,
            requests,
            fit: 2,
        }
    }
}

fn open(host: &mut Host, graph: &str, language: &str, focus: &Focus) -> Editor {
    let mut editor = Editor::new();
    // A page scrolls with the wheel, so the wheel pans here as well; Ctrl zooms.
    let mut preferences = editor.preferences();
    preferences["scroll_pans"] = true.into();
    if let Some(panel) = &focus.panel {
        preferences["tab"] = panel.as_str().into();
    }
    editor.restore_preferences(&preferences);
    editor.set_language(language);
    editor.open_untitled(host, graph.to_owned());
    editor.canvas().select(focus.select);
    // A reader explores the example; the graph never leaves the canvas.
    editor.canvas().set_bounded(true);
    editor
}

impl eframe::App for Viewer {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let (appearance, reset) = {
            let mut requests = self.requests.borrow_mut();
            (
                requests.appearance.take(),
                std::mem::take(&mut requests.reset),
            )
        };
        if let Some(appearance) = appearance {
            appearance.show(ui.ctx());
        }
        if reset {
            self.editor = open(&mut self.host, &self.graph, &self.language, &self.focus);
            self.fit = 2;
        }
        // Panels take room only where the canvas keeps enough to read the graph; a
        // selected card's Properties come first.
        let width = ui.available_width();
        let selected = !self.editor.canvas().selection().is_empty();
        let wide = width >= 640.0;
        if self.focus.panel.is_some() && (if selected { width >= 960.0 } else { wide }) {
            egui::Panel::left("graph-view-tabs")
                .resizable(true)
                .default_size(240.0)
                .show(ui, |ui| self.editor.nodes_panel(ui, &mut self.host));
        }
        if wide && selected {
            egui::Panel::right("graph-view-properties")
                .resizable(true)
                .default_size(260.0)
                .show(ui, |ui| self.editor.right_panel(ui, &mut self.host));
        }
        egui::CentralPanel::default().show(ui, |ui| {
            if self.fit > 0 {
                self.editor.canvas().fit();
                self.fit -= 1;
            }
            self.editor.canvas_panel(ui, &mut self.host);
        });
    }
}
