//! The gallery's one registry. Every control appears on exactly one page; similar
//! controls share a page and related pages share a section, so the sidebar tree, the
//! search and the scrolling view all come from this list.
use super::advanced::Demo;
use orange_ui_controls::tree::TreeNode;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Section {
    Foundations,
    Actions,
    Inputs,
    Selection,
    Navigation,
    Overlays,
    Data,
    Media,
    People,
}

impl Section {
    pub(super) const ALL: [Self; 9] = [
        Self::Foundations,
        Self::Actions,
        Self::Inputs,
        Self::Selection,
        Self::Navigation,
        Self::Overlays,
        Self::Data,
        Self::Media,
        Self::People,
    ];

    pub(super) const fn title(self) -> &'static str {
        match self {
            Self::Foundations => "Foundations",
            Self::Actions => "Actions",
            Self::Inputs => "Inputs and pickers",
            Self::Selection => "Selection",
            Self::Navigation => "Navigation",
            Self::Overlays => "Overlays and feedback",
            Self::Data => "Data",
            Self::Media => "Media",
            Self::People => "People",
        }
    }
}

/// One block on a page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Part {
    /// A catalog entry, by ID, shown in its normal and alternate states.
    Entry(&'static str),
    Demo(Demo),
    Palettes,
    Motion,
    Scrollbars,
    FilePicker,
    FolderTree,
    Equalizer,
    Player,
    Recorder,
    Video,
    Camera,
    Toolbar,
    Catalogue,
}

impl Part {
    /// Parts that sit side by side in a two-column grid rather than spanning the page.
    pub(super) const fn is_tile(self) -> bool {
        matches!(
            self,
            Self::FilePicker | Self::FolderTree | Self::Recorder | Self::Video | Self::Camera
        )
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Page {
    pub id: &'static str,
    pub title: &'static str,
    pub section: Section,
    /// What the page's controls are for, shown under its title.
    pub summary: &'static str,
    /// Search terms beyond the title and section.
    pub keywords: &'static str,
    pub parts: &'static [Part],
}

const fn page(
    id: &'static str,
    section: Section,
    title: &'static str,
    summary: &'static str,
    keywords: &'static str,
    parts: &'static [Part],
) -> Page {
    Page {
        id,
        title,
        section,
        summary,
        keywords,
        parts,
    }
}

use Part::{Demo as D, Entry as E};
use Section::{Actions, Data, Foundations, Inputs, Media, Navigation, Overlays, People, Selection};

pub(super) const PAGES: &[Page] = &[
    page(
        "theme",
        Foundations,
        "Theme and motion",
        "Palettes, density, corner radii and animation easing shared by every control.",
        "palette color colour light dark high contrast density radius corner motion animation easing",
        &[Part::Palettes, Part::Motion],
    ),
    page(
        "scrollbars",
        Foundations,
        "Scrollbars",
        "Reserved gutters, overlay thumbs and a stepped rail.",
        "scroll gutter overlay thumb rail",
        &[Part::Scrollbars],
    ),
    page(
        "surfaces",
        Foundations,
        "Cards and surfaces",
        "Island containers that group related content.",
        "card island container surface",
        &[E("1.1.1")],
    ),
    page(
        "buttons",
        Actions,
        "Buttons",
        "Roles and styles for commands, including loading, toggle and disabled states.",
        "button solid outline ghost tonal link loading toggle disabled",
        &[E("2.1.1")],
    ),
    page(
        "menus",
        Actions,
        "Menus",
        "Trigger and context menus, searchable dropdowns and multi-select menus.",
        "menu context right click dropdown searchable typeahead multiselect submenu shortcut",
        &[E("4.1.1"), E("4.1.2"), D(Demo::Menus)],
    ),
    page(
        "text",
        Inputs,
        "Text and password fields",
        "Single-line, multi-line and secret text with validation.",
        "text field input textarea password secret reveal validation counter",
        &[E("3.1.2"), E("3.1.1")],
    ),
    page(
        "color",
        Inputs,
        "Color picker",
        "Inline and popup colour selection with formats, favourites and an eyedropper.",
        "color colour picker swatch hex rgb hsv eyedropper",
        &[E("3.3.1")],
    ),
    page(
        "files",
        Inputs,
        "Files and folders",
        "Pickers, drop zones and a lazily loaded folder tree.",
        "file folder picker drop zone browse path tree directory",
        &[Part::FilePicker, Part::FolderTree],
    ),
    page(
        "datetime",
        Inputs,
        "Date and time",
        "Clock faces, time wheels, repeat intervals and calendars with ranges.",
        "date time clock timer interval calendar range month year",
        &[D(Demo::DateTime), D(Demo::Calendar)],
    ),
    page(
        "choices",
        Selection,
        "Checkboxes, radios and tabs",
        "Binary and single choices, switches and tab strips.",
        "checkbox radio switch toggle tabs notebook tonal pill bordered underline enclosed",
        &[E("2.2.3"), D(Demo::Selection)],
    ),
    page(
        "segmented",
        Selection,
        "Segmented controls",
        "A small set of mutually exclusive options shown together.",
        "segmented pill button group",
        &[E("2.2.1")],
    ),
    page(
        "sliders",
        Selection,
        "Sliders and knobs",
        "Continuous, stepped and logarithmic values, dials and rotary knobs.",
        "slider knob dial rotary range stepped logarithmic",
        &[E("2.3.1")],
    ),
    page(
        "paging",
        Navigation,
        "Pagination and steps",
        "Moving through long lists and multi-step flows.",
        "pagination page steps stepper wizard",
        &[D(Demo::Navigation)],
    ),
    page(
        "trees",
        Navigation,
        "Trees and catalogues",
        "Search, checkable rows, columns, drag and drop, and a virtualized tree.",
        "tree catalogue catalog search keyboard command branch",
        &[Part::Catalogue],
    ),
    page(
        "toolbars",
        Navigation,
        "Toolbars and reordering",
        "Workspace toolbars with overflow and drag-and-drop reordering.",
        "toolbar workspace drag drop reorder overflow",
        &[Part::Toolbar],
    ),
    page(
        "dialogs",
        Overlays,
        "Dialogs",
        "Modal confirmation, form and settings dialogs.",
        "dialog modal confirmation form settings",
        &[E("4.2.1"), D(Demo::Dialogs)],
    ),
    page(
        "notes",
        Overlays,
        "Notes",
        "Inline callouts for information, tips, warnings and danger.",
        "note callout admonition info tip warning danger",
        &[E("1.2.1"), E("1.2.2"), E("1.2.3"), E("1.2.4")],
    ),
    page(
        "feedback",
        Overlays,
        "Notices, progress and toasts",
        "Status messages, progress, loading skeletons and toasts.",
        "feedback notice progress loading skeleton toast badge",
        &[D(Demo::Feedback)],
    ),
    page(
        "services",
        Overlays,
        "Service status",
        "Connection state for external services.",
        "service connection status twitch youtube online offline",
        &[D(Demo::Services)],
    ),
    page(
        "table",
        Data,
        "Sortable table",
        "Sortable, filterable columns of data.",
        "table sort filter column row",
        &[D(Demo::SortableTable)],
    ),
    page(
        "equalizer",
        Media,
        "Equalizer and meters",
        "A parametric EQ over a live spectrum, with stereo peak and RMS meters.",
        "parametric eq equalizer fft analyzer spectrum meter rms peak dbfs",
        &[Part::Equalizer],
    ),
    page(
        "player",
        Media,
        "Audio player",
        "Waveform playback with a detail view and scrubber.",
        "audio player waveform wav sample scrubber playback",
        &[Part::Player],
    ),
    page(
        "capture",
        Media,
        "Recording, video and camera",
        "Hold-to-record voice messages, a video player with keyboard control and camera capture.",
        "voice message audio recorder record microphone hold lock waveform video player fullscreen speed camera webcam photo snapshot timer mirror",
        &[Part::Recorder, Part::Video, Part::Camera],
    ),
    page(
        "profiles",
        People,
        "Avatars and profiles",
        "Profile pictures, presence, personas and avatar groups.",
        "avatar profile picture photo user presence persona people group",
        &[D(Demo::Profiles)],
    ),
];

/// A row of the sidebar tree: a section branch or a page leaf, by index into [`PAGES`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Node {
    Section(Section),
    Page(usize),
}

/// The sidebar tree, by section, with pages in registry order or alphabetically.
pub(super) fn tree(alphabetical: bool) -> Vec<TreeNode<'static, Node>> {
    Section::ALL
        .into_iter()
        .map(|section| {
            let mut pages: Vec<_> = PAGES
                .iter()
                .enumerate()
                .filter(|(_, page)| page.section == section)
                .collect();
            if alphabetical {
                pages.sort_by_key(|(_, page)| page.title);
            }
            TreeNode::branch(
                Node::Section(section),
                section.title(),
                pages
                    .into_iter()
                    .map(|(index, page)| {
                        TreeNode::leaf(Node::Page(index), page.title).keywords(page.keywords)
                    })
                    .collect(),
            )
        })
        .collect()
}

pub(super) fn index_of(id: &str) -> usize {
    PAGES
        .iter()
        .position(|page| page.id == id)
        .unwrap_or_default()
}
