//! The searchable settings shell: a sidebar with a search field and section navigation,
//! an independently scrolling page, and an optional footer for the closing action. Below
//! [`Shell::compact_below`] the sidebar becomes a strip above the page.
//!
//! The host owns its sections, search ranking and page contents; this module owns the
//! geometry, the clipped panes and the label-and-control rows inside a page.
use crate::{CONTROL_HEIGHT, ControlColors, SPACE_LARGE, SPACE_MEDIUM, SPACE_SMALL};
use egui::{Id, Rect, Response, Ui, UiBuilder, pos2, vec2};

/// Sizes of the settings shell.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shell {
    /// Content narrower than this stacks the sidebar above the page.
    pub compact_below: f32,
    /// Sidebar width as a fraction of the content, clamped to `sidebar_min..=sidebar_max`.
    pub sidebar_fraction: f32,
    pub sidebar_min: f32,
    pub sidebar_max: f32,
    /// Whether a footer slot is reserved under the sidebar (or the page when compact).
    pub footer: bool,
}

impl Default for Shell {
    fn default() -> Self {
        Self {
            compact_below: 540.0,
            sidebar_fraction: 0.23,
            sidebar_min: 152.0,
            sidebar_max: 195.0,
            footer: true,
        }
    }
}

/// Where each part of the shell goes inside the content rectangle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShellLayout {
    pub compact: bool,
    /// The painted sidebar background.
    pub sidebar: Rect,
    pub search: Rect,
    pub navigation: Rect,
    pub page: Rect,
    pub footer: Option<Rect>,
}

/// The clipped child panes of a shell, ready to draw into.
pub struct ShellPanes {
    pub layout: ShellLayout,
    pub search: Ui,
    pub navigation: Ui,
    pub page: Ui,
    pub footer: Option<Ui>,
}

impl std::fmt::Debug for ShellPanes {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ShellPanes")
            .field("layout", &self.layout)
            .finish_non_exhaustive()
    }
}

impl Shell {
    pub fn layout(&self, content: Rect) -> ShellLayout {
        self.layout_with_row_height(content, CONTROL_HEIGHT)
    }

    fn layout_with_row_height(&self, content: Rect, row_height: f32) -> ShellLayout {
        let compact = content.width() < self.compact_below;
        let strip = row_height + SPACE_MEDIUM * 2.0;
        let header_bottom = (content.top() + strip).min(content.bottom());
        let footer_y = if self.footer {
            (content.bottom() - strip).max(header_bottom)
        } else {
            content.bottom()
        };
        let min = self.sidebar_min.max(0.0);
        let max = self.sidebar_max.max(min);
        let width = (content.width() * self.sidebar_fraction)
            .max(min)
            .min(max)
            .min(content.width());
        let pane = |bounds: Rect, start: egui::Pos2, end: egui::Pos2| {
            let start = bounds.clamp(start);
            Rect::from_min_max(start, bounds.clamp(end).max(start))
        };
        let sidebar = Rect::from_min_max(
            content.min,
            if compact {
                pos2(content.right(), header_bottom)
            } else {
                pos2(content.left() + width, content.bottom())
            },
        );
        let left = sidebar.left() + SPACE_MEDIUM;
        let right = (sidebar.right() - SPACE_MEDIUM).max(left);
        let split = left + (right - left) * 0.55;
        let search = pane(
            sidebar,
            sidebar.min + vec2(SPACE_MEDIUM, SPACE_MEDIUM),
            pos2(
                if compact { split } else { right },
                (sidebar.top() + SPACE_MEDIUM + row_height).min(header_bottom),
            ),
        );
        let navigation = if compact {
            pane(
                sidebar,
                pos2(
                    (split + SPACE_SMALL).min(right),
                    sidebar.top() + SPACE_MEDIUM,
                ),
                pos2(right, sidebar.bottom() - SPACE_SMALL),
            )
        } else {
            pane(
                sidebar,
                pos2(left, header_bottom),
                pos2(right, footer_y - SPACE_SMALL),
            )
        };
        let page_bottom = if compact { footer_y } else { content.bottom() };
        let page = pane(
            Rect::from_min_max(content.min, pos2(content.right(), page_bottom)),
            if compact {
                pos2(
                    content.left() + SPACE_MEDIUM,
                    sidebar.bottom() + SPACE_MEDIUM,
                )
            } else {
                pos2(sidebar.right() + SPACE_LARGE, content.top() + SPACE_MEDIUM)
            },
            pos2(content.right() - SPACE_MEDIUM, page_bottom - SPACE_MEDIUM),
        );
        let footer = self.footer.then(|| {
            pane(
                Rect::from_min_max(
                    pos2(sidebar.left(), footer_y),
                    pos2(sidebar.right(), content.bottom()),
                ),
                pos2(content.left() + SPACE_MEDIUM, footer_y + SPACE_MEDIUM),
                pos2(
                    sidebar.right() - SPACE_MEDIUM,
                    content.bottom() - SPACE_MEDIUM,
                ),
            )
        });
        ShellLayout {
            compact,
            sidebar,
            search,
            navigation,
            page,
            footer,
        }
    }

    /// Paints the sidebar with the panel fill and returns its clipped panes.
    pub fn show(&self, ui: &mut Ui, content: Rect, sidebar_radius: u8) -> ShellPanes {
        let row_height = CONTROL_HEIGHT.max(crate::single_line_height(ui));
        let layout = self.layout_with_row_height(content, row_height);
        ui.painter()
            .rect_filled(layout.sidebar, sidebar_radius, ControlColors::of(ui).panel);
        ShellPanes {
            layout,
            search: pane(ui, "settings-search-sidebar", layout.search),
            navigation: pane(ui, "settings-navigation", layout.navigation),
            page: pane(ui, "settings-page", layout.page),
            footer: layout
                .footer
                .map(|footer| pane(ui, "settings-footer", footer)),
        }
    }
}

/// A child UI confined and clipped to `rect`.
pub fn pane(ui: &mut Ui, id: &str, rect: Rect) -> Ui {
    crate::layout::clipped_child(ui, egui::UiBuilder::new().id_salt(id), rect, rect)
}

/// A titled group of settings on a page.
pub fn group(ui: &mut Ui, title: &str, contents: impl FnOnce(&mut Ui)) {
    ui.label(egui::RichText::new(title).size(14.0).strong());
    ui.scope(contents);
}

/// The width of a setting's label column when label and control share a line.
pub const LABEL_WIDTH: f32 = 124.0;

/// A label and its control on one line, or stacked when the page is too narrow for the
/// label column and a control of `control_width`. The control receives the label's
/// response so it can be labelled by it.
pub fn row(
    ui: &mut Ui,
    title: &str,
    control_width: f32,
    contents: impl FnOnce(&mut Ui, &Response),
) {
    row_with_id(ui, ui.next_auto_id(), title, control_width, contents);
}

/// A settings row with a host-owned ID. This preserves the control's widget IDs
/// when the row moves or switches between horizontal and stacked layouts.
pub fn row_with_id(
    ui: &mut Ui,
    id: Id,
    title: &str,
    control_width: f32,
    contents: impl FnOnce(&mut Ui, &Response),
) {
    let control_width = if control_width.is_finite() {
        control_width.max(0.0)
    } else {
        crate::layout::fill_width(ui, None)
    };
    let inline = ui.available_size_before_wrap().x
        >= LABEL_WIDTH + ui.spacing().item_spacing.x + control_width;
    ui.scope(|ui| {
        let control = |ui: &mut Ui, label: &Response| {
            crate::layout::bounded_column(
                ui,
                control_width,
                UiBuilder::new().scope_id(id.with("control")),
                |ui| contents(ui, label),
            );
        };
        if inline {
            ui.horizontal_top(|ui| {
                let label = crate::layout::slot(
                    ui,
                    vec2(
                        LABEL_WIDTH,
                        CONTROL_HEIGHT.max(ui.spacing().interact_size.y),
                    ),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| ui.add(egui::Label::new(title).truncate()),
                )
                .inner;
                control(ui, &label);
            });
        } else {
            let label = ui.add(egui::Label::new(title).wrap());
            control(ui, &label);
        }
    });
}

/// A setting that turns on or off: its label, then a switch at the row's end that
/// takes the label as its accessible name.
pub fn switch_row(ui: &mut Ui, value: &mut bool, label: &str) {
    crate::navigation::settings_row(
        ui,
        32.0,
        48.0,
        |ui| {
            ui.add(egui::Label::new(label).truncate());
        },
        |ui| {
            crate::checkbox(
                ui,
                crate::Surface::Dialog,
                crate::CheckStyle::Toggle,
                value,
                "",
            )
            .accessible_name(label);
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_controls_keep_their_width_in_inline_and_stacked_rows() {
        let ctx = egui::Context::default();
        ctx.run_ui(egui::RawInput::default(), |ui| {
            for width in [300.0, 101.0] {
                ui.scope(|ui| {
                    ui.set_width(width);
                    let right = ui.available_rect_before_wrap().right();
                    row(ui, "Control", 120.0, |ui, label| {
                        let bounds = ui.available_rect_before_wrap();
                        assert!((bounds.width() - width.min(120.0)).abs() < 0.5);
                        if width > 120.0 {
                            assert!(bounds.left() >= label.rect.right());
                        } else {
                            assert!(bounds.top() >= label.rect.bottom());
                        }
                        ui.allocate_exact_size(vec2(900.0, 40.0), egui::Sense::hover());
                    });
                    assert!(ui.min_rect().right() <= right + 0.5);
                });
            }
        })
        .drop_without_applying_deltas();
    }

    #[test]
    fn moving_a_settings_row_across_the_breakpoint_preserves_control_focus() {
        let ctx = egui::Context::default();
        let id = Id::unique("stable-setting");
        let mut first = None;
        for width in [320.0, 125.0, 320.0] {
            ctx.run_ui(Default::default(), |ui| {
                ui.set_width(width);
                if width < 200.0 {
                    ui.label("Other setting");
                }
                row_with_id(ui, id, "Ajuste de la vista previa", 100.0, |ui, _| {
                    let response = ui.button("Preview");
                    if let Some(first) = first {
                        assert_eq!(response.id, first);
                        assert!(response.has_focus());
                    } else {
                        first = Some(response.id);
                        response.request_focus();
                    }
                });
            })
            .drop_without_applying_deltas();
        }
    }

    #[test]
    fn settings_panes_fit_even_when_the_viewport_is_smaller_than_the_chrome() {
        for size in [vec2(0.0, 0.0), vec2(23.0, 42.0), vec2(610.0, 48.0)] {
            let content = Rect::from_min_size(pos2(17.0, 19.0), size);
            let layout = Shell::default().layout(content);
            let footer = layout.footer.unwrap();
            for pane in [
                layout.sidebar,
                layout.search,
                layout.navigation,
                layout.page,
                footer,
            ] {
                assert!(pane.width() >= 0.0 && pane.height() >= 0.0);
                assert!(content.contains_rect(pane));
            }
            assert!(layout.navigation.bottom() <= footer.top());
            if layout.compact {
                assert!(layout.search.right() <= layout.navigation.left());
                assert!(layout.page.bottom() <= footer.top());
            }
        }
    }

    #[test]
    fn wide_content_places_the_sidebar_beside_the_page_with_its_footer() {
        let content = Rect::from_min_size(pos2(0.0, 0.0), vec2(840.0, 600.0));
        let layout = Shell::default().layout(content);
        assert!(!layout.compact);
        assert!(layout.sidebar.right() <= layout.page.left());
        let footer = layout.footer.expect("footer slot");
        assert!(footer.right() <= layout.sidebar.right());
        assert!(layout.navigation.bottom() < footer.top());
    }

    #[test]
    fn settings_shell_reserves_the_host_control_height() {
        let ctx = egui::Context::default();
        ctx.run_ui(Default::default(), |ui| {
            ui.spacing_mut().interact_size.y = 40.0;
            let content = Rect::from_min_size(ui.next_widget_position(), vec2(420.0, 300.0));
            let panes = Shell::default().show(ui, content, 6);
            assert_eq!(panes.layout.search.height(), 40.0);
            assert_eq!(panes.layout.footer.unwrap().height(), 40.0);
            assert!(panes.layout.page.top() > panes.layout.search.bottom());
        })
        .drop_without_applying_deltas();
    }

    #[test]
    fn narrow_content_stacks_the_sidebar_above_the_page() {
        let content = Rect::from_min_size(pos2(0.0, 0.0), vec2(420.0, 600.0));
        let layout = Shell::default().layout(content);
        assert!(layout.compact);
        assert!(layout.sidebar.bottom() <= layout.page.top());
        assert_eq!(layout.sidebar.width(), content.width());
    }

    #[test]
    fn without_a_footer_navigation_and_page_reach_the_bottom() {
        let content = Rect::from_min_size(pos2(0.0, 0.0), vec2(840.0, 600.0));
        let layout = Shell {
            footer: false,
            ..Shell::default()
        }
        .layout(content);
        assert_eq!(layout.footer, None);
        assert_eq!(layout.navigation.bottom(), content.bottom() - SPACE_SMALL);
        assert_eq!(layout.page.bottom(), content.bottom() - SPACE_MEDIUM);
    }
}
