use super::*;

pub(super) fn plot(bounds: Rect, state: &State, hover: Option<i32>) {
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
    for line in 0..=4 {
        let y = bounds.y + bounds.h * line / 4;
        hline(bounds.x, y, bounds.w, LINE);
        let value = ceiling * (4 - line) as f64 / 4.0;
        let label = match metric {
            Metric::Tokens => compact(value as u64),
            Metric::Cost => format!("${value:.2}").replace('.', ","),
        };
        text(
            &label,
            Rect::new(bounds.x - 64, y - 8, 58, 16),
            10,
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
            10,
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
                    draw::draw_line(x0, y0, x, y);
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
        let note = match metric {
            Metric::Tokens => format!(
                "{} tokens",
                compact(bucket.totals.values().map(|row| row.tokens.total()).sum())
            ),
            Metric::Cost => {
                if bucket
                    .totals
                    .values()
                    .any(|row| row.reported + row.estimated > 0)
                {
                    usd(bucket.totals.values().map(|row| row.dollars).sum())
                } else {
                    "Sin coste registrado".into()
                }
            }
        };
        text(
            &format!("{}  ·  {note}", bucket.label),
            Rect::new(bounds.x, bounds.bottom() + 28, bounds.w, 20),
            11,
            ACCENT,
            Font::Helvetica,
            Align::Left,
        );
    }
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
        ("Entrada", tokens.input, 0xa2b4b7),
        ("Lectura de caché", tokens.read, ACCENT),
        ("Escritura de caché", tokens.write, 0xe6b884),
        ("Salida", tokens.output, 0x8ebfea),
    ];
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
        draw::draw_circle_fill(x, bounds.y + 18, 6, color(tint));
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
