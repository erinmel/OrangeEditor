//! Editor labels and persisted names for shared bar spacing items.

pub(super) use orange_ui_controls::toolbar::Spacing;

pub(super) trait SpacingLabels {
    fn key(self) -> &'static str;
    fn add_key(self) -> &'static str;
    fn read(key: &str) -> Option<Self>
    where
        Self: Sized;
}

impl SpacingLabels for Spacing {
    fn key(self) -> &'static str {
        match self {
            Self::Fixed => "toolbar-fixed-spacer",
            Self::Flexible => "toolbar-flex-spacer",
            Self::Divider => "toolbar-divider",
        }
    }

    fn add_key(self) -> &'static str {
        match self {
            Self::Fixed => "bar-add-fixed-spacer",
            Self::Flexible => "bar-add-flexible-spacer",
            Self::Divider => "bar-add-separator",
        }
    }

    fn read(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.key() == key)
    }
}
