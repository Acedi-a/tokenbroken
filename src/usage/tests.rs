use super::report::HOUR_MS;
use super::*;

#[test]
fn antigravity_routing_alias_uses_the_gemini_tariff() {
    let pricing = Pricing::bundled();
    let tokens = Tokens {
        input: 1_000_000,
        read: 1_000_000,
        output: 100_000,
        write: 0,
    };
    let make = |model: &str| Record::new(Agent::Antigravity, 0, "s", model, "r".into(), tokens);
    let rated = pricing.price(&make("gemini-pro-orchestrator-neon")).totals;
    assert_eq!(rated.unpriced, 0);
    assert!((rated.dollars - 4.65).abs() < 1e-12);
    assert_eq!(
        rated.dollars,
        pricing.price(&make("gemini-4-neon")).totals.dollars
    );

    let mut reported = make("gemini-pro-orchestrator-neon");
    reported.reported = Some(2.0);
    assert_eq!(pricing.price(&reported).totals.dollars, 2.0);
}

#[test]
fn historical_model_aliases_use_the_published_api_rates() {
    let pricing = Pricing::bundled();
    let tokens = Tokens {
        input: 600_000,
        read: 200_000,
        output: 100_000,
        write: 0,
    };
    for (agent, model, expected) in [
        (Agent::Antigravity, "gemini-3.1-pro-low", 4.28),
        (Agent::Antigravity, "gemini-3.1-pro-high", 4.28),
        (Agent::Pi, "z-ai/glm-5.2", 1.332),
        (Agent::Hermes, "minimaxai/minimax-m3", 0.312),
        (Agent::OpenCode, "minimaxai/minimax-m3", 0.624),
    ] {
        let mut record = Record::new(agent, 0, "s", model, "r".into(), tokens);
        let rated = pricing.price(&record).totals;
        assert_eq!(rated.estimated, 1, "{model}");
        assert!((rated.dollars - expected).abs() < 1e-12, "{model}");
        record.reported = Some(0.0);
        let reported = pricing.price(&record).totals;
        assert_eq!(reported.reported, 1, "{model}");
        assert_eq!(reported.dollars, 0.0, "{model}");
    }
}

#[test]
fn codex_uses_the_context_specific_rates_for_each_speed() {
    let pricing = Pricing::bundled();
    let mut record = Record::new(
        Agent::Codex,
        0,
        "s",
        "gpt-6.1-sol",
        "r".into(),
        Tokens {
            input: 300_000,
            read: 10_000,
            output: 1_000,
            write: 200,
        },
    );
    for (speed, expected) in [
        (Speed::Standard, 1.218),
        (Speed::Priority, 2.436),
        (Speed::Ultrafast, 7.308),
    ] {
        record.speed = speed;
        assert!((pricing.price(&record).totals.dollars - expected).abs() < 1e-12);
    }
}

#[test]
fn provider_and_model_filters_use_the_same_records_as_the_breakdown() {
    let now = Local::now();
    let record = |agent, model: &str, input| {
        Record::new(
            agent,
            now.timestamp_millis(),
            model,
            model,
            model.into(),
            Tokens {
                input,
                ..Tokens::default()
            },
        )
    };
    let records = [
        record(Agent::Codex, "gpt-6.1-sol", 15),
        record(Agent::Pi, "openai-codex/gpt-6.2-sol", 20),
        record(Agent::Pi, "z-ai/glm-5.3-flash", 30),
        record(Agent::Antigravity, "gemini-3.8-flash", 40),
    ];
    assert_eq!(
        providers(&records, &ProjectFilter::All, Some(Agent::Pi)),
        ["openai", "z-ai"]
    );
    let mut filters = Filters {
        provider: Some("openai".into()),
        ..Filters::default()
    };
    assert_eq!(
        models(&records, &filters),
        ["gpt-6.1-sol", "openai-codex/gpt-6.2-sol"]
    );
    filters.agent = Some(Agent::Pi);
    assert_eq!(models(&records, &filters), ["openai-codex/gpt-6.2-sol"]);
    filters.agent = None;

    let pricing = Pricing::bundled();
    let report = summarize(&records, &filters, &pricing, now);
    assert_eq!(report.total.tokens.total(), 35);
    assert!(
        report
            .row_labels
            .iter()
            .all(|row| row.provider.as_deref() == Some("openai"))
    );
    filters.model = Some("openai-codex/gpt-6.2-sol".into());
    assert_eq!(
        summarize(&records, &filters, &pricing, now)
            .total
            .tokens
            .total(),
        20
    );
}

#[test]
fn graph_groups_shared_models_by_provider_or_agent_even_in_daily_breakdown() {
    let now = Local::now();
    let record = |agent, model: &str, input| {
        Record::new(
            agent,
            now.timestamp_millis(),
            model,
            model,
            model.into(),
            Tokens {
                input,
                ..Tokens::default()
            },
        )
    };
    let records = [
        record(Agent::Codex, "gpt-6.1-sol", 15),
        record(Agent::Pi, "gpt-6.1-sol", 20),
        record(Agent::Pi, "gemini-3.8-flash", 40),
    ];
    let filters = Filters {
        by_day: true,
        provider: Some("openai".into()),
        ..Filters::default()
    };
    let report = summarize(&records, &filters, &Pricing::bundled(), now);
    assert_eq!(report.row_labels.len(), 1);
    assert!(report.row_labels[0].date.is_some());
    let providers = report.model_groups(false);
    assert_eq!(providers.len(), 1);
    assert_eq!(providers[0].name, provider_label("openai"));
    assert_eq!(providers[0].totals.tokens.total(), 35);
    assert_eq!(providers[0].models.len(), 1);
    assert_eq!(providers[0].models[0].1.tokens.total(), 35);
    let agents = report.model_groups(true);
    assert_eq!(agents.len(), 2);
    assert_eq!(
        agents
            .iter()
            .map(|g| g.models[0].1.tokens.total())
            .collect::<Vec<_>>(),
        [15, 20]
    );
}

#[test]
fn project_selection_scopes_the_chart_details_and_model_menu() {
    let now = Local::now();
    let make = |agent, model: &str, path, input| {
        let mut record = Record::new(
            agent,
            now.timestamp_millis(),
            model,
            model,
            model.into(),
            Tokens {
                input,
                ..Tokens::default()
            },
        );
        record.project = path;
        record
    };
    let records = [
        make(
            Agent::Codex,
            "openai/gpt-6.1-sol",
            Some("/work/example".into()),
            100,
        ),
        make(
            Agent::Pi,
            "google/gemini-3.8-flash",
            Some("/work/other/example".into()),
            200,
        ),
        make(Agent::Pi, "z-ai/glm-5.2", None, 300),
    ];
    let mut filters = Filters {
        project: ProjectFilter::Path("/work/example".into()),
        period: Period::Hours24,
        ..Filters::default()
    };
    let pricing = Pricing::bundled();
    assert_eq!(projects(&records), ["/work/example", "/work/other/example"]);
    assert_eq!(
        project_agents(&records, &filters.project),
        BTreeSet::from([Agent::Codex])
    );
    assert_eq!(providers(&records, &filters.project, None), ["openai"]);
    assert_eq!(models(&records, &filters), ["openai/gpt-6.1-sol"]);
    let report = summarize(&records, &filters, &pricing, now);
    assert_eq!(report.total.tokens.total(), 100);
    let bucket = report.buckets.len() - 1;
    let sessions = report.bucket_sessions(bucket, &records, &filters, &pricing);
    assert_eq!(sessions.len(), 1);
    assert_eq!(sessions[0].project.as_deref(), Some("/work/example"));
    let groups = report.rate_details(&report.row_labels[0], &records, &filters, &pricing);
    assert_eq!(groups[0].amounts.totals.tokens.total(), 100);

    filters.project = ProjectFilter::Missing;
    assert_eq!(
        summarize(&records, &filters, &pricing, now)
            .total
            .tokens
            .total(),
        300
    );
}

#[test]
fn tariff_details_keep_reported_costs_and_show_the_effective_catalog_tier() {
    let now = Local::now();
    let stamp = now.timestamp_millis();
    let tokens = Tokens {
        input: 210_000,
        read: 100,
        output: 2_000,
        write: 0,
    };
    let mut estimated = Record::new(
        Agent::Antigravity,
        stamp,
        "s",
        "gemini-3.1-pro-low",
        "1".into(),
        tokens,
    );
    let mut registered = estimated.clone();
    registered.reported = Some(1.0);
    registered.reported_parts = Some([0.25, 0.5, 0.25, 0.0]);
    estimated.id = "2".into();
    let mut imported = estimated.clone();
    imported.estimated = Some(0.5);
    imported.id = "3".into();
    let records = [estimated, registered, imported];
    let pricing = Pricing::bundled();
    let filters = Filters::default();
    let report = summarize(&records, &filters, &pricing, now);
    let row = &report.row_labels[0];
    let groups = report.rate_details(row, &records, &filters, &pricing);
    assert_eq!(groups.len(), 3);
    assert_eq!(groups[0].origin, PriceOrigin::Reported);
    assert_eq!(groups[0].amounts.charges, Some([0.25, 0.5, 0.25, 0.0]));
    assert_eq!(groups[1].origin, PriceOrigin::AgentEstimate);
    assert_eq!(groups[1].amounts.without_breakdown, Some(0.5));
    assert_eq!(
        groups[2].origin,
        PriceOrigin::Catalog {
            key: "gemini-3.1-pro-preview",
            above_input: Some(200_000),
            speed: Speed::Standard,
        }
    );
    let catalog = &groups[2].amounts;
    let split = catalog.charges.unwrap();
    assert!(split[0] > 0.0 && split[1] > 0.0 && split[2] > 0.0 && split[3] == 0.0);
    assert!((split.iter().sum::<f64>() - catalog.totals.dollars).abs() < 1e-12);
    assert!(
        (groups
            .iter()
            .map(|group| group.amounts.totals.dollars)
            .sum::<f64>()
            - row.totals.dollars)
            .abs()
            < 1e-12
    );
}

#[test]
fn session_drilldown_uses_the_same_time_window_and_unpriced_filter_as_the_chart() {
    let now = Local::now();
    let stamp = now.timestamp_millis();
    let make = |agent, model, id: &str, time, input| {
        Record::new(
            agent,
            time,
            "s",
            model,
            id.into(),
            Tokens {
                input,
                ..Tokens::default()
            },
        )
    };
    let mut unknown = make(Agent::Codex, "model-without-rate", "1", stamp, 10);
    unknown.project = Some("/tmp/example".into());
    let mut second = make(Agent::Codex, "another-model-without-rate", "2", stamp, 30);
    second.source_provider = Some("openai".into());
    unknown.source_provider = second.source_provider.clone();
    let mut zero = make(Agent::Codex, "model-without-rate", "3", stamp, 20);
    zero.source_provider = second.source_provider.clone();
    zero.reported = Some(0.0);
    let mut outside = make(
        Agent::Codex,
        "model-without-rate",
        "4",
        stamp - 24 * HOUR_MS - 1,
        100,
    );
    outside.source_provider = second.source_provider.clone();
    let other = make(Agent::Pi, "google/model-without-rate", "5", stamp, 90);
    let records = [unknown, second, zero, outside, other];
    let filters = Filters {
        period: Period::Hours24,
        unpriced_only: true,
        provider: Some("openai".into()),
        ..Filters::default()
    };
    let pricing = Pricing::bundled();
    let report = summarize(&records, &filters, &pricing, now);
    let index = report.buckets.len() - 1;
    assert_eq!(report.total.tokens.total(), 40);
    assert_eq!(report.total.unpriced, 2);
    let sessions = report.bucket_sessions(index, &records, &filters, &pricing);
    assert_eq!(sessions.len(), 1);
    assert_eq!(sessions[0].totals.tokens.total(), 40);
    assert_eq!(sessions[0].project.as_deref(), Some("/tmp/example"));
    assert_eq!(
        sessions[0].models,
        "another-model-without-rate, model-without-rate"
    );
    assert_eq!(
        report.rate_details(&report.row_labels[1], &records, &filters, &pricing)[0].origin,
        PriceOrigin::Unpriced
    );
    assert!(
        report
            .bucket_sessions(0, &records, &filters, &pricing)
            .is_empty()
    );
}

#[test]
fn breakdown_sorts_numeric_values_and_cost_sources_in_both_directions() {
    let mut report = Report {
        total: Totals {
            dollars: 12.0,
            ..Totals::default()
        },
        row_labels: [
            ("unknown", 30, 0.0, 0, 0, 1),
            ("zero", 2_000, 0.0, 1, 0, 0),
            ("estimate", 200, 2.0, 0, 1, 0),
            ("mixed", 9, 10.0, 1, 1, 0),
        ]
        .map(
            |(name, input, dollars, reported, estimated, unpriced)| Row {
                name: name.into(),
                agent: None,
                provider: None,
                date: None,
                totals: Totals {
                    tokens: Tokens {
                        input,
                        ..Tokens::default()
                    },
                    dollars,
                    reported,
                    estimated,
                    unpriced,
                    ..Totals::default()
                },
            },
        )
        .into(),
        ..Report::default()
    };
    for (column, metric, ascending, descending) in [
        (
            BreakdownColumn::Tokens,
            Metric::Cost,
            ["mixed", "unknown", "estimate", "zero"],
            ["zero", "estimate", "unknown", "mixed"],
        ),
        (
            BreakdownColumn::Proportion,
            Metric::Tokens,
            ["mixed", "unknown", "estimate", "zero"],
            ["zero", "estimate", "unknown", "mixed"],
        ),
        (
            BreakdownColumn::Proportion,
            Metric::Cost,
            ["zero", "unknown", "estimate", "mixed"],
            ["mixed", "estimate", "zero", "unknown"],
        ),
        (
            BreakdownColumn::Cost,
            Metric::Tokens,
            ["zero", "estimate", "mixed", "unknown"],
            ["mixed", "estimate", "zero", "unknown"],
        ),
        (
            BreakdownColumn::Origin,
            Metric::Tokens,
            ["estimate", "mixed", "zero", "unknown"],
            ["unknown", "zero", "mixed", "estimate"],
        ),
    ] {
        for (descending, expected) in [(false, ascending), (true, descending)] {
            report.sort_breakdown(BreakdownSort { column, descending }, metric);
            let names: Vec<_> = report
                .row_labels
                .iter()
                .map(|row| row.name.as_str())
                .collect();
            assert_eq!(names, expected, "{column:?}, {metric:?}, {descending}");
        }
    }
}
