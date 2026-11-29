//! The searchable settings shell: a sidebar with a search field and section navigation,
//! an independently scrolling page, and an optional footer for the closing action. Below
//! [`Shell::compact_below`] the sidebar becomes a strip above the page.
//!
//! The host owns its sections, search ranking and page contents; this module owns the
//! geometry, the clipped panes and the label-and-control rows inside a page.
use crate::{CONTROL_HEIGHT, ControlColors, SPACE_LARGE, SPACE_MEDIUM, SPACE_SMALL};
use egui::{Rect, Response, Ui, pos2, vec2};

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
        let compact = content.width() < self.compact_below;
        let strip = CONTROL_HEIGHT + SPACE_MEDIUM * 2.0;
        let footer_y = content.bottom() - if self.footer { strip } else { 0.0 };
        let width =
            (content.width() * self.sidebar_fraction).clamp(self.sidebar_min, self.sidebar_max);
        let sidebar = Rect::from_min_max(
            content.min,
            if compact {
                pos2(content.right(), content.top() + strip)
            } else {
                pos2(content.left() + width, content.bottom())
            },
        );
        let search = Rect::from_min_max(
            sidebar.min + vec2(SPACE_MEDIUM, SPACE_MEDIUM),
            pos2(
                if compact {
                    sidebar.center().x + 18.0
                } else {
                    sidebar.right() - SPACE_MEDIUM
                },
                sidebar.top() + SPACE_MEDIUM + CONTROL_HEIGHT,
            ),
        );
        let navigation = if compact {
            Rect::from_min_max(
                pos2(sidebar.center().x + 24.0, sidebar.top() + SPACE_MEDIUM),
                pos2(
                    sidebar.right() - SPACE_MEDIUM,
                    sidebar.bottom() - SPACE_SMALL,
                ),
            )
        } else {
            Rect::from_min_max(
                sidebar.min + vec2(SPACE_MEDIUM, strip),
                pos2(sidebar.right() - SPACE_MEDIUM, footer_y - SPACE_SMALL),
            )
        };
        let page = Rect::from_min_max(
            if compact {
                pos2(
                    content.left() + SPACE_MEDIUM,
                    sidebar.bottom() + SPACE_MEDIUM,
                )
            } else {
                pos2(sidebar.right() + SPACE_LARGE, content.top() + SPACE_MEDIUM)
            },
            pos2(
                content.right() - SPACE_MEDIUM,
                if compact { footer_y } else { content.bottom() } - SPACE_MEDIUM,
            ),
        );
        let footer = self.footer.then(|| {
            Rect::from_min_max(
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
        let layout = self.layout(content);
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
    if ui.available_size_before_wrap().x
        >= LABEL_WIDTH + ui.spacing().item_spacing.x + control_width
    {
        ui.horizontal_top(|ui| {
            let label = crate::layout::slot(
                ui,
                vec2(LABEL_WIDTH, CONTROL_HEIGHT),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| ui.add(egui::Label::new(title).truncate()),
            )
            .inner;
            crate::layout::bounded_width(ui, control_width, |ui| contents(ui, &label));
        });
    } else {
        let label = ui.label(title);
        crate::layout::bounded_width(ui, control_width, |ui| contents(ui, &label));
    }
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
