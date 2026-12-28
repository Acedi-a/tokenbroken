use super::*;

#[derive(Clone, Copy, Debug, Default)]
pub struct Totals {
    pub tokens: Tokens,
    pub dollars: f64,
    pub saved: f64,
    pub savings_count: u64,
    pub reported: u64,
    pub estimated: u64,
    pub unpriced: u64,
}

impl Totals {
    fn add(&mut self, other: Self) {
        self.tokens.merge(other.tokens);
        self.dollars += other.dollars;
        self.saved += other.saved;
        self.savings_count += other.savings_count;
        self.reported += other.reported;
        self.estimated += other.estimated;
        self.unpriced += other.unpriced;
    }

    pub fn cost(self) -> Option<f64> {
        (self.reported > 0 || self.estimated > 0).then_some(self.dollars)
    }

    fn compare_cost(self, other: Self, descending: bool) -> Ordering {
        match (self.cost(), other.cost()) {
            (Some(a), Some(b)) if descending => b.total_cmp(&a),
            (Some(a), Some(b)) => a.total_cmp(&b),
            (a, b) => a.is_none().cmp(&b.is_none()),
        }
    }

    pub fn price_label(self) -> String {
        self.cost().map_or_else(|| "—".into(), usd)
    }

    pub fn price_source(self) -> &'static str {
        match (self.reported > 0, self.estimated > 0, self.unpriced > 0) {
            (true, false, false) => "Registrado",
            (false, true, false) => "Estimado",
            (true, true, false) => "Mixto",
            (false, false, _) => "Sin tarifa",
            (_, _, true) => "Parcial",
        }
    }
}

#[derive(Default)]
pub struct Report {
    pub total: Totals,
    pub sessions: usize,
    pub agents: Vec<AgentRow>,
    pub buckets: Vec<Bucket>,
    pub row_labels: Vec<Row>,
    pub grouping: &'static str,
    pub(super) model_rows: Vec<Row>,
    pub(super) range: Option<ReportRange>,
}

pub struct ModelGroup {
    pub name: String,
    pub totals: Totals,
    pub models: Vec<(String, Totals)>,
}

impl Report {
    pub fn model_groups(&self, by_agent: bool) -> Vec<ModelGroup> {
        let rows = if self.model_rows.is_empty() {
            &self.row_labels
        } else {
            &self.model_rows
        };
        let mut groups = BTreeMap::<&str, (Totals, BTreeMap<&str, Totals>)>::new();
        for row in rows {
            let key = if by_agent {
                row.agent.map(Agent::label)
            } else {
                row.provider.as_deref()
            };
            let Some(key) = key else { continue };
            let (total, models) = groups.entry(key).or_default();
            total.add(row.totals);
            models.entry(&row.name).or_default().add(row.totals);
        }
        groups
            .into_iter()
            .map(|(key, (totals, models))| ModelGroup {
                name: if by_agent { key } else { provider_label(key) }.into(),
                totals,
                models: models
                    .into_iter()
                    .map(|(name, totals)| (name.into(), totals))
                    .collect(),
            })
            .collect()
    }

    pub fn proportion(&self, totals: Totals, metric: Metric) -> f64 {
        let denominator = metric.value(self.total);
        if denominator > 0.0 {
            metric.value(totals) / denominator
        } else {
            0.0
        }
    }

    pub fn sort_breakdown(&mut self, sort: BreakdownSort, metric: Metric) {
        self.row_labels.sort_by(|a, b| {
            let left = a.totals;
            let right = b.totals;
            let order = match (sort.column, metric) {
                (BreakdownColumn::Tokens, _) | (BreakdownColumn::Proportion, Metric::Tokens) => {
                    left.tokens.total().cmp(&right.tokens.total())
                }
                (BreakdownColumn::Proportion, Metric::Cost) => {
                    if self.total.dollars > 0.0 {
                        left.dollars.total_cmp(&right.dollars)
                    } else {
                        Ordering::Equal
                    }
                }
                (BreakdownColumn::Cost, _) => left.compare_cost(right, sort.descending),
                (BreakdownColumn::Origin, _) => left.price_source().cmp(right.price_source()),
            };
            let order = if sort.descending && sort.column != BreakdownColumn::Cost {
                order.reverse()
            } else {
                order
            };
            order
                .then_with(|| b.date.cmp(&a.date))
                .then_with(|| right.tokens.total().cmp(&left.tokens.total()))
                .then_with(|| (a.agent, &a.provider, &a.name).cmp(&(b.agent, &b.provider, &b.name)))
        });
    }
}

pub struct AgentRow {
    pub agent: Agent,
    pub totals: Totals,
    pub sessions: usize,
}

pub struct Bucket {
    pub label: String,
    pub totals: BTreeMap<Agent, Totals>,
}

pub struct Row {
    pub name: String,
    pub agent: Option<Agent>,
    pub provider: Option<String>,
    pub date: Option<NaiveDate>,
    pub totals: Totals,
}

pub struct RateDetail<'a> {
    pub agent: Agent,
    pub provider: Cow<'a, str>,
    pub model: &'a str,
    pub origin: PriceOrigin<'a>,
    pub amounts: RateAmounts,
}

#[derive(Default)]
pub struct RateAmounts {
    pub totals: Totals,
    pub rates: Option<[f64; 4]>,
    pub charges: Option<[f64; 4]>,
    pub without_breakdown: Option<f64>,
}

pub struct SessionRow {
    pub agent: Agent,
    pub id: String,
    pub project: Option<Arc<str>>,
    pub models: String,
    pub totals: Totals,
}

pub fn sort_sessions(rows: &mut [SessionRow], metric: Metric, descending: bool) {
    rows.sort_by(|a, b| match metric {
        Metric::Cost => a.totals.compare_cost(b.totals, descending),
        Metric::Tokens => {
            let order = a.totals.tokens.total().cmp(&b.totals.tokens.total());
            if descending { order.reverse() } else { order }
        }
    });
}

#[derive(Clone, Copy)]
pub(super) struct ReportRange {
    start: NaiveDate,
    end: NaiveDate,
    stride: usize,
    hours: Option<(i64, i64)>,
}

pub(super) const HOUR_MS: i64 = 3_600_000;

impl ReportRange {
    fn hour(self, index: usize) -> Option<DateTime<Local>> {
        let (from, _) = self.hours?;
        let start = (from.div_euclid(HOUR_MS) + index as i64) * HOUR_MS;
        DateTime::from_timestamp_millis(start).map(|date| date.with_timezone(&Local))
    }

    fn date(self, index: usize) -> NaiveDate {
        self.start + Days::new((index * self.stride) as u64)
    }

    fn records<'a>(
        self,
        records: &'a [Record],
        filters: &'a Filters,
    ) -> impl Iterator<Item = (&'a Record, NaiveDate, usize, Cow<'a, str>)> + 'a {
        records.iter().filter_map(move |record| {
            if !filters.project.matches(record)
                || filters.agent.is_some_and(|agent| record.agent != agent)
                || filters
                    .model
                    .as_ref()
                    .is_some_and(|model| &record.model != model)
            {
                return None;
            }
            let date = day(record.timestamp)?;
            if date < self.start || date > self.end {
                return None;
            }
            let index = if let Some((from, to)) = self.hours {
                if !(from..=to).contains(&record.timestamp) {
                    return None;
                }
                (record.timestamp.div_euclid(HOUR_MS) - from.div_euclid(HOUR_MS)) as usize
            } else {
                (date - self.start).num_days() as usize / self.stride
            };
            let provider = record.provider();
            if filters
                .provider
                .as_deref()
                .is_some_and(|key| key != provider)
            {
                return None;
            }
            Some((record, date, index, provider))
        })
    }
}

impl Report {
    pub fn rate_details<'a>(
        &self,
        row: &Row,
        records: &'a [Record],
        filters: &'a Filters,
        pricing: &'a Pricing,
    ) -> Vec<RateDetail<'a>> {
        let Some(range) = self.range else {
            return Vec::new();
        };
        let mut groups = BTreeMap::new();
        for (record, date, _, provider) in range.records(records, filters) {
            if let Some(row_date) = row.date {
                if row_date != date {
                    continue;
                }
            } else if row.agent != Some(record.agent)
                || row.provider.as_deref() != Some(provider.as_ref())
                || row.name != record.model
            {
                continue;
            }
            let priced = pricing.price(record);
            if filters.unpriced_only && priced.totals.unpriced == 0 {
                continue;
            }
            let amounts: &mut RateAmounts = groups
                .entry((record.agent, provider, record.model.as_str(), priced.origin))
                .or_default();
            amounts.totals.add(priced.totals);
            amounts.rates = priced.rates;
            if let Some(charges) = priced.charges {
                for (total, charge) in amounts
                    .charges
                    .get_or_insert([0.0; 4])
                    .iter_mut()
                    .zip(charges)
                {
                    *total += charge;
                }
            } else if let Some(cost) = priced.totals.cost() {
                *amounts.without_breakdown.get_or_insert(0.0) += cost;
            }
        }
        groups
            .into_iter()
            .map(|((agent, provider, model, origin), amounts)| RateDetail {
                agent,
                provider,
                model,
                origin,
                amounts,
            })
            .collect()
    }

    pub fn bucket_title(&self, index: usize) -> Option<String> {
        self.buckets.get(index)?;
        let range = self.range?;
        if let Some(hour) = range.hour(index) {
            return Some(hour.format("%d/%m/%Y · %H:%M").to_string());
        }
        let start = range.date(index);
        let end = (start + Days::new((range.stride - 1) as u64)).min(range.end);
        Some(if start == end {
            start.format("%d/%m/%Y").to_string()
        } else {
            format!("{} a {}", start.format("%d/%m/%Y"), end.format("%d/%m/%Y"))
        })
    }

    pub fn bucket_sessions(
        &self,
        index: usize,
        records: &[Record],
        filters: &Filters,
        pricing: &Pricing,
    ) -> Vec<SessionRow> {
        let Some(range) = self.range else {
            return Vec::new();
        };
        let mut sessions = BTreeMap::new();
        for (record, _, bucket, _) in range.records(records, filters) {
            if bucket != index {
                continue;
            }
            let totals = pricing.price(record).totals;
            if filters.unpriced_only && totals.unpriced == 0 {
                continue;
            }
            let (usage, models, project): &mut (Totals, BTreeSet<&str>, Option<Arc<str>>) =
                sessions
                    .entry((record.agent, record.session_id()))
                    .or_default();
            usage.add(totals);
            models.insert(&record.model);
            if project.is_none() {
                *project = record.project.clone();
            }
        }
        sessions
            .into_iter()
            .map(|((agent, id), (totals, models, project))| SessionRow {
                agent,
                id: id.into(),
                project,
                models: models.into_iter().collect::<Vec<_>>().join(", "),
                totals,
            })
            .collect()
    }
}

impl Record {
    fn session_id(&self) -> &str {
        if self.session.is_empty() {
            &self.id
        } else {
            &self.session
        }
    }
}

pub fn day(timestamp: i64) -> Option<NaiveDate> {
    Some(
        DateTime::from_timestamp_millis(timestamp)?
            .with_timezone(&Local)
            .date_naive(),
    )
}

fn report_range(
    records: &[Record],
    period: Period,
    now: DateTime<Local>,
) -> (ReportRange, usize, &'static str) {
    let today = now.date_naive();
    let (start, end) = match period {
        Period::Hours24 => (today - Days::new(1), today),
        Period::Days7 => (today - Days::new(6), today),
        Period::Days30 => (today - Days::new(29), today),
        Period::Days90 => (today - Days::new(89), today),
        Period::All => (
            records
                .iter()
                .filter_map(|record| day(record.timestamp))
                .min()
                .unwrap_or(today),
            today,
        ),
        Period::Custom(a, b) => (a.min(b), a.max(b)),
    };
    let day_count = (end - start).num_days().max(0) as usize + 1;
    let stride = if day_count > 730 {
        30
    } else if day_count > 100 {
        7
    } else {
        1
    };
    let grouped_hours = period == Period::Hours24;
    let range = ReportRange {
        start,
        end,
        stride,
        hours: grouped_hours.then(|| {
            (
                now.timestamp_millis() - 24 * HOUR_MS,
                now.timestamp_millis(),
            )
        }),
    };
    let (slots, grouping) = if grouped_hours {
        (25, "por hora")
    } else {
        (
            day_count.div_ceil(stride),
            match stride {
                7 => "por semana",
                30 => "cada 30 días",
                _ => "por día",
            },
        )
    };
    (range, slots, grouping)
}

pub fn summarize(
    records: &[Record],
    filters: &Filters,
    pricing: &Pricing,
    now: DateTime<Local>,
) -> Report {
    let (range, slots, grouping) = report_range(records, filters.period, now);
    let mut report = Report {
        grouping,
        range: Some(range),
        buckets: (0..slots)
            .map(|index| {
                let label = if let Some(hour) = range.hour(index) {
                    hour.format("%H:%M").to_string()
                } else {
                    range.date(index).format("%d/%m/%y").to_string()
                };
                Bucket {
                    label,
                    totals: BTreeMap::new(),
                }
            })
            .collect(),
        ..Report::default()
    };
    let mut sessions: HashSet<(Agent, &str)> = HashSet::new();
    let mut agents: BTreeMap<Agent, (Totals, HashSet<&str>)> = BTreeMap::new();
    let mut models = BTreeMap::new();
    let mut dates: BTreeMap<NaiveDate, Totals> = BTreeMap::new();
    for (record, date, index, provider) in range.records(records, filters) {
        let totals = pricing.price(record).totals;
        if filters.unpriced_only && totals.unpriced == 0 {
            continue;
        }
        report.total.add(totals);
        report.buckets[index]
            .totals
            .entry(record.agent)
            .or_default()
            .add(totals);
        sessions.insert((record.agent, record.session_id()));
        let (agent_total, agent_sessions) = agents.entry(record.agent).or_default();
        agent_total.add(totals);
        agent_sessions.insert(record.session_id());
        if filters.by_day {
            dates.entry(date).or_default().add(totals);
        }
        models
            .entry((record.agent, provider, &record.model))
            .or_insert_with(Totals::default)
            .add(totals);
    }
    let metric = filters.metric;
    report.sessions = sessions.len();
    report.agents = agents
        .into_iter()
        .map(|(agent, (totals, sessions))| AgentRow {
            agent,
            totals,
            sessions: sessions.len(),
        })
        .collect();
    report
        .agents
        .sort_by(|a, b| metric.value(b.totals).total_cmp(&metric.value(a.totals)));
    let model_rows: Vec<_> = models
        .into_iter()
        .map(|((agent, provider, model), totals)| Row {
            name: model.into(),
            agent: Some(agent),
            provider: Some(provider.into_owned()),
            date: None,
            totals,
        })
        .collect();
    report.row_labels = if filters.by_day {
        report.model_rows = model_rows;
        dates
            .into_iter()
            .rev()
            .map(|(date, totals)| Row {
                name: date.format("%d/%m/%Y").to_string(),
                agent: None,
                provider: None,
                date: Some(date),
                totals,
            })
            .collect()
    } else {
        model_rows
    };
    if !filters.by_day {
        report.sort_breakdown(BreakdownSort::for_metric(metric), metric);
    }
    report
}

pub fn projects(records: &[Record]) -> Vec<String> {
    records
        .iter()
        .filter_map(|record| record.project.as_deref())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .map(str::to_owned)
        .collect()
}

pub fn project_agents(records: &[Record], project: &ProjectFilter) -> BTreeSet<Agent> {
    records
        .iter()
        .filter(|record| project.matches(record))
        .map(|record| record.agent)
        .collect()
}

pub fn provider_sort_key(key: &str) -> (bool, String) {
    (key == "unknown", provider_label(key).to_ascii_lowercase())
}

pub fn providers(records: &[Record], project: &ProjectFilter, agent: Option<Agent>) -> Vec<String> {
    let mut keys: Vec<_> = records
        .iter()
        .filter(|record| project.matches(record) && agent.is_none_or(|agent| agent == record.agent))
        .map(Record::provider)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .map(Cow::into_owned)
        .collect();
    keys.sort_by_key(|key| provider_sort_key(key));
    keys
}

pub fn models(records: &[Record], filters: &Filters) -> Vec<String> {
    records
        .iter()
        .filter(|record| {
            filters.project.matches(record)
                && filters.agent.is_none_or(|agent| agent == record.agent)
                && filters
                    .provider
                    .as_deref()
                    .is_none_or(|key| key == record.provider())
        })
        .map(|record| &record.model)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .cloned()
        .collect()
}

pub fn compact(n: u64) -> String {
    for (threshold, suffix) in [(1_000_000_000, "B"), (1_000_000, "M"), (1_000, "k")] {
        if n >= threshold {
            let value = n as f64 / threshold as f64;
            return format!("{value:.2}{suffix}").replace('.', ",");
        }
    }
    n.to_string()
}

pub fn usd(n: f64) -> String {
    format!("{n:.2} US$").replace('.', ",")
}
