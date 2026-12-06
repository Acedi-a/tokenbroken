use super::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Period {
    Hours24,
    Days7,
    Days30,
    #[default]
    Days90,
    All,
    Custom(NaiveDate, NaiveDate),
}

impl Period {
    pub fn custom(from: NaiveDate, to: NaiveDate) -> Option<Self> {
        (from <= to && (to - from).num_days() <= 36_525).then_some(Self::Custom(from, to))
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Metric {
    #[default]
    Tokens,
    Cost,
}

impl Metric {
    pub fn value(self, totals: Totals) -> f64 {
        match self {
            Self::Tokens => totals.tokens.total() as f64,
            Self::Cost => totals.dollars,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BreakdownColumn {
    Tokens,
    Proportion,
    Cost,
    Origin,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BreakdownSort {
    pub column: BreakdownColumn,
    pub descending: bool,
}

impl BreakdownSort {
    pub fn for_metric(metric: Metric) -> Self {
        Self {
            column: match metric {
                Metric::Tokens => BreakdownColumn::Tokens,
                Metric::Cost => BreakdownColumn::Cost,
            },
            descending: true,
        }
    }
}

#[derive(Clone, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProjectFilter {
    #[default]
    All,
    Path(String),
    Missing,
}

impl ProjectFilter {
    pub(super) fn matches(&self, record: &Record) -> bool {
        match self {
            Self::All => true,
            Self::Path(path) => record.project.as_deref() == Some(path),
            Self::Missing => record.project.is_none(),
        }
    }
}

#[derive(Clone, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Filters {
    pub project: ProjectFilter,
    pub agent: Option<Agent>,
    pub provider: Option<String>,
    pub model: Option<String>,
    pub period: Period,
    pub metric: Metric,
    pub by_day: bool,
    pub unpriced_only: bool,
}
