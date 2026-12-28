use super::*;

pub(super) fn plot(bounds: Rect, state: &State, hover: Option<i32>, icons: &mut Icons) {
    let metric = state.view.filters.metric;
    let report = &state.report;
    let peak = report
        .buckets
        .iter()
        .flat_map(|bucket| bucket.totals.values().copied())
        .map(|totals| metric.value(totals))
        .reduce(f64::max)
        .unwrap_or(0.0);
    let ceiling = nice_ceiling(peak);
    // Leave room for the 16 px labels even at the minimum window height.
    let divisions = match bounds.h {
        ..36 => 1,
        36..72 => 2,
        _ => 4,
    };
    for line in 0..=divisions {
        let y = bounds.y + bounds.h * line / divisions;
        hline(bounds.x, y, bounds.w, LINE);
        let value = ceiling * f64::from(divisions - line) / f64::from(divisions);
        let label = match metric {
            Metric::Tokens => compact(value as u64).replace(",00", ""),
            Metric::Cost => format!("${value:.2}").replace('.', ","),
        };
        text(
            &label,
            Rect::new(bounds.x - 64, y - 8, 58, 16),
            11,
            MUTED,
            Font::Helvetica,
            Align::Right,
        );
    }
    let count = report.buckets.len();
    if count == 0 {
        return;
    }
    let px = |index: usize| {
        if count <= 1 {
            bounds.x + bounds.w / 2
        } else {
            bounds.x + (index as i32 * bounds.w) / (count as i32 - 1)
        }
    };
    let py = |value: f64| bounds.bottom() - ((value / ceiling) * bounds.h as f64).round() as i32;
    let mut previous = None;
    for index in [0, (count - 1) / 2, count - 1] {
        if previous == Some(index) {
            continue;
        }
        previous = Some(index);
        let x = (px(index) - 35).clamp(bounds.x, bounds.right() - 70);
        text(
            &report.buckets[index].label,
            Rect::new(x, bounds.bottom() + 6, 70, 15),
            11,
            MUTED,
            Font::Helvetica,
            Align::Center,
        );
    }
    draw::push_clip(bounds.x - 2, bounds.y - 2, bounds.w + 4, bounds.h + 4);
    for row in report.agents.iter().rev() {
        let agent = row.agent;
        let values = report.buckets.iter().enumerate().map(|(index, bucket)| {
            let value = bucket
                .totals
                .get(&agent)
                .map_or(0.0, |value| metric.value(*value));
            (px(index), py(value))
        });
        draw::set_draw_color(color(series(agent)));
        draw::set_line_style(draw::LineStyle::Solid, 2);
        let mut prior = None;
        for (x, y) in values {
            if let Some((x0, y0)) = prior {
                if y0 != bounds.bottom() || y != bounds.bottom() {
                    // Horizontal tangents keep the curve between the sampled values.
                    if x - x0 < 4 {
                        draw::draw_line(x0, y0, x, y);
                    } else {
                        use draw::Coord;
                        let mid = f64::from(x0 + x) / 2.0;
                        draw::begin_line();
                        draw::draw_curve(
                            Coord(x0 as f64, y0 as f64),
                            Coord(mid, y0 as f64),
                            Coord(mid, y as f64),
                            Coord(x as f64, y as f64),
                        );
                        draw::end_line();
                    }
                }
            } else if count == 1 {
                draw::draw_circle_fill(x - 3, y - 3, 6, color(series(agent)));
            }
            prior = Some((x, y));
        }
        draw::set_line_style(draw::LineStyle::Solid, 0);
    }
    draw::pop_clip();
    if let Some(index) = hover.and_then(|x| bounds.bucket_at(x, count))
        && let Some(bucket) = report.buckets.get(index)
    {
        let x = px(index);
        vline(x, bounds.y, bounds.h, MUTED);
        for (&agent, totals) in &bucket.totals {
            let y = py(metric.value(*totals));
            draw::draw_circle_fill(x - 3, y - 3, 6, color(series(agent)));
        }
        let tip = tooltip_bounds(bounds, x, report.agents.len());
        panel(tip);
        let label = |value: &str, y, tint, font, align| {
            text(
                value,
                Rect::new(tip.x + 11, y, tip.w - 22, 18),
                12,
                tint,
                font,
                align,
            );
        };
        label(
            &bucket.label,
            tip.y + 7,
            MUTED,
            Font::Helvetica,
            Align::Left,
        );
        for (i, row) in report.agents.iter().enumerate() {
            let y = tip.y + 29 + i as i32 * 20;
            let totals = bucket.totals.get(&row.agent);
            let value = match metric {
                Metric::Tokens => compact(totals.map_or(0, |t| t.tokens.total())),
                Metric::Cost => totals.map_or_else(|| usd(0.0), |t| t.price_label()),
            };
            icons.draw_small(row.agent, tip.x + 10, y);
            text(
                row.agent.label(),
                Rect::new(tip.x + 35, y, 100, 18),
                12,
                series(row.agent),
                Font::Helvetica,
                Align::Left,
            );
            label(&value, y, FG, Font::Helvetica, Align::Right);
        }
        let total = match metric {
            Metric::Tokens => compact(bucket.totals.values().map(|t| t.tokens.total()).sum()),
            Metric::Cost
                if !bucket.totals.is_empty()
                    && bucket.totals.values().all(|t| t.cost().is_none()) =>
            {
                "—".into()
            }
            Metric::Cost => usd(bucket.totals.values().map(|t| t.dollars).sum()),
        };
        hline(tip.x + 10, tip.bottom() - 32, tip.w - 20, LINE);
        label(
            "Total",
            tip.bottom() - 26,
            MUTED,
            Font::Helvetica,
            Align::Left,
        );
        label(
            &total,
            tip.bottom() - 26,
            FG,
            Font::HelveticaBold,
            Align::Right,
        );
    }
}

pub(super) fn tooltip_bounds(plot: Rect, x: i32, agents: usize) -> Rect {
    let w = 220;
    let h = 64 + agents as i32 * 20;
    let left = if x + w + 12 <= plot.right() {
        x + 12
    } else {
        x - w - 12
    };
    Rect::new(
        left.max(plot.x - 60),
        plot.y.min(plot.bottom() + 20 - h),
        w,
        h,
    )
}

fn nice_ceiling(peak: f64) -> f64 {
    if peak <= 0.0 {
        return 1.0;
    }
    let step = 10f64.powf(peak.log10().floor());
    (peak / step).ceil() * step
}

pub(super) fn mix(bounds: Rect, tokens: crate::usage::Tokens, legend: bool) {
    let segments = [
        ("Entrada", tokens.input, 0x868686),
        ("Lectura de caché", tokens.read, 0x383838),
        ("Escritura de caché", tokens.write, 0xbdbdbd),
        ("Salida", tokens.output, 0xeeeeee),
    ];
    let bounds = if legend {
        text(
            "Tokens por tipo",
            Rect::new(bounds.x, bounds.y, bounds.w, 18),
            14,
            FG,
            Font::HelveticaBold,
            Align::Left,
        );
        Rect::new(bounds.x, bounds.y + 23, bounds.w.min(650), bounds.h)
    } else {
        bounds
    };
    let total = tokens.total();
    rounded(Rect::new(bounds.x, bounds.y, bounds.w, 6), 3, SURFACE);
    let mut consumed = 0u64;
    let mut prior = 0;
    for (_, n, tint) in segments {
        consumed += n;
        let next = if total > 0 {
            (consumed as f64 / total as f64 * bounds.w as f64).round() as i32
        } else {
            0
        };
        if next > prior {
            fill(Rect::new(bounds.x + prior, bounds.y, next - prior, 6), tint);
        }
        prior = next;
    }
    if !legend {
        return;
    }
    let mut x = bounds.x;
    for (label, n, tint) in segments {
        rounded(Rect::new(x, bounds.y + 17, 8, 8), 2, tint);
        let legend = format!("{label} {}", compact(n));
        draw::set_font(Font::Helvetica, 11);
        let (width, _) = draw::measure(&legend, false);
        text(
            &legend,
            Rect::new(x + 10, bounds.y + 12, width + 6, 18),
            11,
            MUTED,
            Font::Helvetica,
            Align::Left,
        );
        x += width + 25;
    }
}
