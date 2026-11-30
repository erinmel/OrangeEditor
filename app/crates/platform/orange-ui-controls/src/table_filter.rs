//! Typed conditions and distinct-value filtering for table columns.
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub enum Condition {
    #[default]
    Any,
    Contains,
    DoesNotContain,
    Equals,
    StartsWith,
    GreaterThan,
    LessThan,
    Between,
}

#[derive(Clone, Debug, Default)]
pub struct ColumnFilter {
    pub condition: Condition,
    pub first: String,
    pub last: String,
    pub excluded: BTreeSet<usize>,
}

impl ColumnFilter {
    pub fn active(&self) -> bool {
        self.condition != Condition::Any && !self.first.trim().is_empty()
            || !self.excluded.is_empty()
    }

    pub fn matches(&self, index: usize, label: &str, numeric: Option<f64>) -> bool {
        self.matches_with(index, label, numeric, finite_number)
    }

    /// Compares a duration using seconds or a clock value (M:SS or H:MM:SS).
    pub fn matches_duration(&self, index: usize, label: &str, seconds: f64) -> bool {
        self.matches_with(index, label, Some(seconds), duration_seconds)
    }

    fn matches_with(
        &self,
        index: usize,
        label: &str,
        numeric: Option<f64>,
        number: impl Fn(&str) -> Option<f64>,
    ) -> bool {
        if self.excluded.contains(&index) {
            return false;
        }
        let query = self.first.trim();
        if query.is_empty() || self.condition == Condition::Any {
            return true;
        }
        match self.condition {
            Condition::Any => true,
            Condition::Contains => label.to_lowercase().contains(&query.to_lowercase()),
            Condition::DoesNotContain => !label.to_lowercase().contains(&query.to_lowercase()),
            Condition::StartsWith => label.to_lowercase().starts_with(&query.to_lowercase()),
            Condition::Equals => numeric.map_or_else(
                || label.to_lowercase() == query.to_lowercase(),
                |value| number(query) == Some(value),
            ),
            Condition::GreaterThan => numeric
                .zip(number(query))
                .is_some_and(|(value, limit)| value > limit),
            Condition::LessThan => numeric
                .zip(number(query))
                .is_some_and(|(value, limit)| value < limit),
            Condition::Between => numeric
                .zip(number(query))
                .zip(number(&self.last))
                .is_some_and(|((value, first), last)| {
                    (first.min(last)..=first.max(last)).contains(&value)
                }),
        }
    }
}

/// The kind of value a table column holds. It decides which filter conditions are
/// valid and how their operands are parsed.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ColumnKind {
    Text,
    Number,
    Duration,
}

impl ColumnKind {
    pub const fn conditions(self) -> &'static [Condition] {
        match self {
            Self::Text => &[
                Condition::Any,
                Condition::Equals,
                Condition::Contains,
                Condition::DoesNotContain,
                Condition::StartsWith,
            ],
            Self::Number | Self::Duration => &[
                Condition::Any,
                Condition::Equals,
                Condition::GreaterThan,
                Condition::LessThan,
                Condition::Between,
            ],
        }
    }

    fn parse(self, text: &str) -> Option<f64> {
        match self {
            Self::Text => None,
            Self::Number => finite_number(text),
            Self::Duration => duration_seconds(text),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FilterError {
    UnsupportedCondition,
    MissingFirst,
    InvalidFirst,
    MissingLast,
    InvalidLast,
    ReversedBounds,
}

#[derive(Clone, Debug)]
pub struct ColumnFilterDraft<K> {
    pub condition: Condition,
    pub first: String,
    pub last: String,
    /// Distinct value keys owned by the host. Keys must survive row sorting and replacement.
    pub excluded: BTreeSet<K>,
}

impl<K> Default for ColumnFilterDraft<K> {
    fn default() -> Self {
        Self {
            condition: Condition::Any,
            first: String::new(),
            last: String::new(),
            excluded: BTreeSet::new(),
        }
    }
}

#[derive(Clone, Debug)]
enum FilterRule {
    Any,
    Text(Condition, String),
    Numeric(Condition, f64, f64),
}

#[derive(Clone, Debug)]
pub struct AppliedColumnFilter<K> {
    draft: ColumnFilterDraft<K>,
    rule: FilterRule,
}

impl<K> Default for AppliedColumnFilter<K> {
    fn default() -> Self {
        Self {
            draft: ColumnFilterDraft::default(),
            rule: FilterRule::Any,
        }
    }
}

impl<K: Clone + Ord> ColumnFilterDraft<K> {
    /// Changes inclusion for only the supplied distinct values.
    /// A host can pass the keys currently visible after a value search.
    pub fn set_included<'a>(&mut self, keys: impl IntoIterator<Item = &'a K>, included: bool)
    where
        K: 'a,
    {
        if included {
            for key in keys {
                self.excluded.remove(key);
            }
        } else {
            self.excluded.extend(keys.into_iter().cloned());
        }
    }

    pub fn apply(&self, kind: ColumnKind) -> Result<AppliedColumnFilter<K>, FilterError> {
        if !kind.conditions().contains(&self.condition) {
            return Err(FilterError::UnsupportedCondition);
        }
        let first = self.first.trim();
        let last = self.last.trim();
        let rule = match self.condition {
            Condition::Any => FilterRule::Any,
            _ if first.is_empty() => return Err(FilterError::MissingFirst),
            condition if kind == ColumnKind::Text => {
                FilterRule::Text(condition, first.to_lowercase())
            }
            condition => {
                let first = kind.parse(first).ok_or(FilterError::InvalidFirst)?;
                let last = if condition == Condition::Between {
                    if last.is_empty() {
                        return Err(FilterError::MissingLast);
                    }
                    let last = kind.parse(last).ok_or(FilterError::InvalidLast)?;
                    if last < first {
                        return Err(FilterError::ReversedBounds);
                    }
                    last
                } else {
                    first
                };
                FilterRule::Numeric(condition, first, last)
            }
        };
        Ok(AppliedColumnFilter {
            draft: self.clone(),
            rule,
        })
    }
}

impl<K: Ord> AppliedColumnFilter<K> {
    pub fn draft(&self) -> &ColumnFilterDraft<K> {
        &self.draft
    }

    pub fn active(&self) -> bool {
        !matches!(self.rule, FilterRule::Any) || !self.draft.excluded.is_empty()
    }

    pub fn matches_text(&self, key: &K, text: &str) -> bool {
        if self.draft.excluded.contains(key) {
            return false;
        }
        match &self.rule {
            FilterRule::Any => true,
            FilterRule::Text(condition, query) => {
                let value = text.to_lowercase();
                match condition {
                    Condition::Equals => value == *query,
                    Condition::Contains => value.contains(query),
                    Condition::DoesNotContain => !value.contains(query),
                    Condition::StartsWith => value.starts_with(query),
                    _ => false,
                }
            }
            FilterRule::Numeric(..) => false,
        }
    }

    /// Matches a number or duration in seconds.
    pub fn matches_number(&self, key: &K, value: f64) -> bool {
        if self.draft.excluded.contains(key) {
            return false;
        }
        match self.rule {
            FilterRule::Any => true,
            FilterRule::Text(..) => false,
            FilterRule::Numeric(condition, first, last) => {
                value.is_finite()
                    && match condition {
                        Condition::Equals => value == first,
                        Condition::GreaterThan => value > first,
                        Condition::LessThan => value < first,
                        Condition::Between => (first..=last).contains(&value),
                        _ => false,
                    }
            }
        }
    }
}

fn finite_number(text: &str) -> Option<f64> {
    text.trim().parse::<f64>().ok().filter(|n| n.is_finite())
}

fn duration_seconds(text: &str) -> Option<f64> {
    let text = text.trim();
    if !text.contains(':') {
        return finite_number(text).filter(|value| *value >= 0.0);
    }
    let mut parts = text.rsplit(':');
    let seconds = finite_number(parts.next()?).filter(|v| (0.0..60.0).contains(v))?;
    let minutes = f64::from(parts.next()?.parse::<u32>().ok()?);
    let hours = if let Some(hours) = parts.next() {
        if minutes >= 60.0 || parts.next().is_some() {
            return None;
        }
        f64::from(hours.parse::<u32>().ok()?)
    } else {
        0.0
    };
    Some(hours * 3600.0 + minutes * 60.0 + seconds)
}

#[cfg(test)]
#[test]
fn duration_conditions_compare_clock_values_as_seconds() {
    let filter = ColumnFilter {
        condition: Condition::Between,
        first: "0:45".into(),
        last: "1:15".into(),
        ..Default::default()
    };
    assert!(filter.matches_duration(0, "1:10", 70.0));
    assert!(!filter.matches_duration(1, "0:40", 40.0));
    assert_eq!(duration_seconds("1:02:03.5"), Some(3723.5));
    assert_eq!(duration_seconds("1:60"), None);
    assert_eq!(duration_seconds("1:70:00"), None);
}

#[cfg(test)]
#[test]
fn matches_text_and_number_rules_and_excludes_values_independently() {
    let mut filter = ColumnFilter {
        condition: Condition::StartsWith,
        first: "br".into(),
        ..Default::default()
    };
    assert!(filter.matches(0, "Brass", None));
    assert!(!filter.matches(1, "Room", None));
    filter.condition = Condition::Between;
    filter.first = "106".into();
    filter.last = "60".into();
    assert!(filter.matches(0, "1:12", Some(72.0)));
    assert!(!filter.matches(1, "0:42", Some(42.0)));
    filter.excluded.insert(0);
    assert!(!filter.matches(0, "1:12", Some(72.0)));
    filter.last = "NaN".into();
    assert!(!filter.matches(1, "1:12", Some(72.0)));
}

#[cfg(test)]
#[test]
fn invalid_filter_drafts_leave_applied_state_unchanged() {
    let mut draft = ColumnFilterDraft::<u16> {
        condition: Condition::Between,
        first: "1:00".into(),
        last: "2:00".into(),
        excluded: BTreeSet::from([72]),
    };
    let applied = draft.apply(ColumnKind::Duration).unwrap();
    assert!(applied.matches_number(&61, 61.0));
    assert!(!applied.matches_number(&72, 72.0));
    assert!(!applied.matches_number(&42, 42.0));
    draft.last = "0:30".into();
    assert!(matches!(
        draft.apply(ColumnKind::Duration),
        Err(FilterError::ReversedBounds)
    ));
    draft.last = "1:60".into();
    assert!(matches!(
        draft.apply(ColumnKind::Duration),
        Err(FilterError::InvalidLast)
    ));
    assert_eq!(applied.draft().last, "2:00");
}

#[cfg(test)]
#[test]
fn distinct_keys_exclude_equal_values_across_order_and_labels() {
    let draft = ColumnFilterDraft {
        excluded: BTreeSet::from([61_u16]),
        ..ColumnFilterDraft::default()
    };
    let filter = draft.apply(ColumnKind::Duration).unwrap();
    let mut rows = [(61_u16, "1:01"), (72, "1:12"), (61, "00:01:01")];
    rows.reverse();
    let retained: Vec<_> = rows
        .iter()
        .filter(|(key, _)| filter.matches_number(key, f64::from(*key)))
        .collect();
    assert_eq!(retained, vec![&(72, "1:12")]);
}

#[cfg(test)]
#[test]
fn bulk_inclusion_leaves_hidden_distinct_values_unchanged() {
    let mut draft = ColumnFilterDraft {
        excluded: BTreeSet::from([42_u16, 61]),
        ..ColumnFilterDraft::default()
    };
    draft.set_included(&[61], true);
    draft.set_included(&[72, 106], false);
    assert_eq!(draft.excluded, BTreeSet::from([42, 72, 106]));
}
