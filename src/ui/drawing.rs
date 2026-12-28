mod chart;
mod table;
use chart::{mix, plot};
pub(super) use table::table_cell;

use super::{
    ACCENT, BAR, BG, FG, LINE, Layout, MUTED, PANEL, SURFACE, State, breakdown_column, color,
};
use crate::usage::{Agent, BreakdownColumn, Metric, compact, usd};
use fltk::{
    draw,
    enums::{Align, Font},
    frame::Frame,
    image::{PngImage, RgbImage, SvgImage},
    menu::Choice,
    prelude::*,
    table::{Table, TableContext},
};

#[derive(Clone, Copy)]
pub struct Rect {
    pub(super) x: i32,
    pub(super) y: i32,
    pub(super) w: i32,
    pub(super) h: i32,
}

impl Rect {
    pub fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x, y, w, h }
    }
    fn right(self) -> i32 {
        self.x + self.w
    }
    fn bottom(self) -> i32 {
        self.y + self.h
    }
    pub fn contains(self, (x, y): (i32, i32)) -> bool {
        (self.x..=self.right()).contains(&x) && (self.y..=self.bottom()).contains(&y)
    }

    pub(super) fn bucket_at(self, x: i32, count: usize) -> Option<usize> {
        if count == 0 || self.w <= 0 {
            return None;
        }
        let fraction = f64::from((x - self.x).clamp(0, self.w)) / f64::from(self.w);
        Some((fraction * (count - 1) as f64).round() as usize)
    }
}

pub struct Icons(Vec<(Agent, PngImage)>);

impl Icons {
    pub fn new() -> Self {
        let images: [(Agent, &[u8]); 7] = [
            (Agent::Codex, include_bytes!("../../assets/codex.png")),
            (
                Agent::Antigravity,
                include_bytes!("../../assets/antigravity.png"),
            ),
            (Agent::Pi, include_bytes!("../../assets/pi.png")),
            (Agent::Omp, include_bytes!("../../assets/omp.png")),
            (Agent::OpenCode, include_bytes!("../../assets/opencode.png")),
            (
                Agent::CommandCode,
                include_bytes!("../../assets/commandcode.png"),
            ),
            (Agent::Hermes, include_bytes!("../../assets/hermes.png")),
        ];
        Self(
            images
                .into_iter()
                .filter_map(|(agent, bytes)| {
                    let mut image = PngImage::from_data(bytes).ok()?;
                    image.scale(19, 19, true, true);
                    Some((agent, image))
                })
                .collect(),
        )
    }

    pub(super) fn image(&self, agent: Agent) -> Option<&PngImage> {
        self.0
            .iter()
            .find(|(kind, _)| *kind == agent)
            .map(|(_, image)| image)
    }

    fn draw_small(&mut self, agent: Agent, x: i32, y: i32) {
        if let Some((_, image)) = self.0.iter_mut().find(|(kind, _)| *kind == agent) {
            image.draw(x, y, 19, 19);
        }
    }
}

pub fn header(x: i32, y: i32, w: i32, h: i32, icon: &mut SvgImage) {
    fill(Rect::new(x, y, w, h), BAR);
    hline(x, y + h - 1, w, LINE);
    icon.draw(x + 14, y + (h - 32) / 2, 32, 32);
    text(
        "Tokenbroken",
        Rect::new(x + 55, y + 8, 215, 42),
        20,
        FG,
        Font::HelveticaBold,
        Align::Left,
    );
    rounded(Rect::new(x + w - 148, y + 14, 132, 30), 15, SURFACE);
    text(
        "Historial local",
        Rect::new(x + w - 129, y + 8, 98, 42),
        13,
        MUTED,
        Font::Helvetica,
        Align::Right,
    );
    draw::draw_circle_fill(x + w - 135, y + 26, 6, color(0x66dfae));
}

pub(super) fn control_box(x: i32, y: i32, w: i32, h: i32, tint: fltk::enums::Color) {
    draw::set_draw_color(tint);
    draw::draw_rounded_rectf(x, y, w, h, 7);
    if tint == color(SURFACE) {
        draw::set_draw_color(color(LINE));
        draw::draw_rounded_rect(x, y, w, h, 7);
    }
}

fn panel(bounds: Rect) {
    rounded(bounds, 11, LINE);
    rounded(
        Rect::new(bounds.x + 1, bounds.y + 1, bounds.w - 2, bounds.h - 2),
        10,
        PANEL,
    );
}

pub(super) fn selector(control: &mut Choice) {
    let label = control.choice().unwrap_or_default().replace("&&", "&");
    selector_with_icon(control, &label, None);
}

pub(super) fn selector_with_icon(control: &mut Choice, label: &str, icon: Option<&mut RgbImage>) {
    let bounds = Rect::new(control.x(), control.y(), control.w(), control.h());
    if bounds.w <= 29 || bounds.h < 6 {
        return;
    }
    control_box(bounds.x, bounds.y, bounds.w, bounds.h, color(SURFACE));
    if control.has_focus() {
        draw::set_draw_color(color(ACCENT));
        draw::draw_rounded_rect(bounds.x + 1, bounds.y + 1, bounds.w - 2, bounds.h - 2, 6);
    }

    let mut left = bounds.x + 8;
    if let Some(icon) = icon {
        icon.draw(
            left,
            bounds.y + (bounds.h - icon.h()) / 2,
            icon.w(),
            icon.h(),
        );
        left += icon.w() + 6;
    }
    let available = bounds.right() - left - 21;
    let font = control.text_font();
    let size = control.text_size();
    draw::set_font(font, size);
    let shortened;
    let label = if draw::measure(label, false).0 > available {
        let budget = available - draw::measure("…", false).0;
        let prefix = label
            .char_indices()
            .rev()
            .map(|(index, _)| &label[..index])
            .find(|part| draw::measure(part, false).0 <= budget)
            .unwrap_or_default();
        shortened = format!("{prefix}…");
        &shortened
    } else {
        label
    };
    text(
        label,
        Rect::new(left, bounds.y, available, bounds.h),
        size,
        if control.active_r() { FG } else { MUTED },
        font,
        Align::Left,
    );

    let x = bounds.right() - 13;
    let y = bounds.y + bounds.h / 2;
    draw::set_draw_color(color(MUTED));
    draw::draw_line(x - 4, y - 2, x, y + 2);
    draw::draw_line(x, y + 2, x + 4, y - 2);
}

fn panels(area: Rect, layout: Layout, agents: usize) -> (Rect, Rect, Rect) {
    let x = area.x + 14;
    let y = area.y;
    let width = area.w - 28;
    if layout == Layout::Columns {
        let summary_height = (78 + agents as i32 * 52).clamp(137, (area.h - 265).max(247));
        let metrics_y = area.bottom() - 110;
        let chart_y = y + summary_height + 10;
        return (
            Rect::new(x, y, width, summary_height),
            Rect::new(x, chart_y, width, metrics_y - chart_y - 10),
            Rect::new(x, metrics_y, width, 88),
        );
    }
    let summary = (width * 29 / 100).clamp(241, 329);
    let spacing = ((area.h - 360) / 3).clamp(0, 28);
    let height = area.h - 140 - spacing;
    (
        Rect::new(x, y, summary, height),
        Rect::new(x + summary + 12, y, width - summary - 12, height),
        Rect::new(x, y + height + 12, width, 70 + spacing / 2),
    )
}

fn chart_bounds(panel: Rect) -> Rect {
    Rect::new(panel.x + 67, panel.y + 45, panel.w - 88, panel.h - 77)
}

pub(super) fn plot_bounds(frame: &Frame, state: &State) -> Rect {
    let area = Rect::new(frame.x(), frame.y(), frame.w(), frame.h());
    chart_bounds(panels(area, state.view.layout, state.report.agents.len()).1)
}

pub(super) fn dashboard(frame: &Frame, state: &State, icons: &mut Icons, hover: Option<i32>) {
    let area = Rect::new(frame.x(), frame.y(), frame.w(), frame.h());
    let layout = state.view.layout;
    let (summary, chart, metrics) = panels(area, layout, state.report.agents.len());
    draw::push_clip(area.x, area.y, area.w, area.h);
    fill(area, BG);
    draw_summary(summary, state, icons);
    draw_metrics(metrics, state);
    draw_chart(chart, state, hover, icons);
    draw::pop_clip();
}

fn draw_summary(left: Rect, state: &State, icons: &mut Icons) {
    let report = &state.report;
    let metric = state.view.filters.metric;
    let count = report.agents.len() as i32;
    let gap = ((left.h - 70) / count.max(1)).min(58);
    let dense = gap < 36;
    let headline = match metric {
        Metric::Tokens => compact(report.total.tokens.total()),
        Metric::Cost => report.total.price_label(),
    };
    draw::set_font(Font::HelveticaBold, 36);
    let size = (36 * left.w / draw::measure(&headline, false).0.max(1)).clamp(21, 36);
    text(
        &headline,
        Rect::new(left.x, left.y, left.w, 43),
        size,
        FG,
        Font::HelveticaBold,
        Align::Left,
    );
    text(
        &format!("{} sesiones", report.sessions),
        Rect::new(left.x, left.y + 43, left.w, 17),
        12,
        MUTED,
        Font::Helvetica,
        Align::Left,
    );
    for (index, row) in report.agents.iter().enumerate() {
        let y = left.y + 70 + index as i32 * gap;
        let tokens = compact(row.totals.tokens.total());
        let cost = row.totals.price_label();
        let (amount, extra) = match metric {
            Metric::Tokens => (tokens, cost),
            Metric::Cost => (cost, format!("{tokens} tokens")),
        };
        let share = report.proportion(row.totals, metric) * 100.0;
        let pct = if share > 0.0 && share < 0.1 {
            "<0,1%".into()
        } else {
            format!("{share:.1}%").replace('.', ",")
        };
        draw::draw_circle_fill(left.x, y + 6, 8, color(series(row.agent)));
        icons.draw_small(row.agent, left.x + 14, y + 1);
        let x = left.x + 38;
        let amount_w = if metric == Metric::Tokens { 66 } else { 100 };
        let name = row.agent.label();
        draw::set_font(Font::Helvetica, 14);
        let sessions_x = x + draw::measure(name, false).0 + 7;
        let available = left.right() - amount_w - sessions_x;
        text(
            name,
            Rect::new(x, y, left.w - 38 - amount_w, 20),
            14,
            FG,
            Font::Helvetica,
            Align::Left,
        );
        text(
            &amount,
            Rect::new(left.right() - amount_w, y, amount_w, 20),
            14,
            FG,
            Font::HelveticaBold,
            Align::Right,
        );
        let sessions = if available >= 93 {
            format!("{} sesiones", row.sessions)
        } else {
            format!("{} ses.", row.sessions)
        };
        if available >= 56 {
            text(
                &sessions,
                Rect::new(sessions_x, y, available, 20),
                11,
                MUTED,
                Font::Helvetica,
                Align::Left,
            );
        }
        if !dense {
            let unit = if metric == Metric::Tokens {
                "de los tokens"
            } else {
                "del coste"
            };
            let detail = if available >= 56 {
                format!("{pct} {unit} · {extra}")
            } else {
                format!("{sessions} · {pct} · {extra}")
            };
            text(
                &detail,
                Rect::new(left.x, y + 19, left.w, 16),
                12,
                MUTED,
                Font::Helvetica,
                Align::Left,
            );
        }
    }
    if count == 0 {
        let message = if state.loading {
            "Leyendo registros…"
        } else {
            "Sin actividad en este periodo"
        };
        text(
            message,
            Rect::new(left.x, left.y + 78, left.w, 21),
            13,
            MUTED,
            Font::Helvetica,
            Align::Left,
        );
    }
}

fn draw_chart(right: Rect, state: &State, hover: Option<i32>, icons: &mut Icons) {
    let title = match state.view.filters.metric {
        Metric::Tokens => "Tokens procesados",
        Metric::Cost => "Coste equivalente",
    };
    text(
        &format!("{title} {}", state.report.grouping),
        Rect::new(right.x + 4, right.y + 4, right.w - 8, 23),
        15,
        FG,
        Font::HelveticaBold,
        Align::Left,
    );
    plot(chart_bounds(right), state, hover, icons);
}

fn draw_metrics(bounds: Rect, state: &State) {
    let total = state.report.total;
    let columns = state.view.layout == Layout::Columns;
    let metrics = [
        ("Entrada sin caché", compact(total.tokens.input)),
        ("Caché leída", compact(total.tokens.read)),
        ("Caché escrita", compact(total.tokens.write)),
        ("Salida", compact(total.tokens.output)),
        (
            "Ahorro estimado",
            if total.savings_count == 0 {
                "—".into()
            } else {
                usd(total.saved)
            },
        ),
    ];
    if !columns {
        text(
            "Totales",
            Rect::new(bounds.x, bounds.y, bounds.w, 20),
            15,
            FG,
            Font::HelveticaBold,
            Align::Left,
        );
    }
    let per_row = if columns { 3 } else { 5 };
    let metric_width = bounds.w / per_row;
    for (index, (name, value)) in metrics.into_iter().enumerate() {
        let index = index as i32;
        let left = bounds.x + index % per_row * metric_width;
        let y = bounds.y + if columns { index / per_row * 42 } else { 23 };
        text(
            name,
            Rect::new(left, y + 4, metric_width - 5, 18),
            11,
            MUTED,
            Font::Helvetica,
            Align::Left,
        );
        text(
            &value,
            Rect::new(left, y + 21, metric_width - 5, 24),
            if columns { 16 } else { 18 },
            FG,
            Font::HelveticaBold,
            Align::Left,
        );
    }
    mix(
        Rect::new(bounds.x, bounds.bottom() + 6, bounds.w, 33),
        total.tokens,
        !columns,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dashboard_fits_at_minimum_window_size_in_both_layouts() {
        // The body begins below the header and toolbar and ends above the status bar.
        for (layout, width, height) in [(Layout::Stacked, 960, 360), (Layout::Columns, 384, 512)] {
            let area = Rect::new(0, 150, width, height);
            let (summary, chart, metrics) = panels(area, layout, Agent::ALL.len());
            let plot = chart_bounds(chart);
            for x in [plot.x, plot.x + plot.w / 2, plot.right()] {
                let tip = chart::tooltip_bounds(plot, x, Agent::ALL.len());
                assert!(tip.x >= chart.x && tip.right() <= chart.right());
                assert!(tip.y >= area.y && tip.bottom() <= chart.bottom());
            }
            assert!(plot.w >= 70 && plot.h > 0);
            assert!(plot.bottom() + 32 <= chart.bottom());
            assert!(metrics.y > chart.bottom());
            assert!(metrics.bottom() + 18 <= area.bottom());
            if layout == Layout::Columns {
                assert_eq!(summary.w, chart.w);
                assert!(chart.y > summary.bottom());
            } else {
                assert!(chart.x > summary.right());
            }
        }
    }
}

fn series(agent: Agent) -> u32 {
    match agent {
        Agent::Codex => 0xf1f1f1,
        Agent::Antigravity => 0xa48bf5,
        Agent::Pi => 0x50b69e,
        Agent::Omp => 0xff9e79,
        Agent::OpenCode => 0x64b2da,
        Agent::CommandCode => 0xed9aac,
        Agent::Hermes => 0xe4da90,
    }
}

pub(super) fn text(value: &str, bounds: Rect, size: i32, tint: u32, font: Font, alignment: Align) {
    draw::set_draw_color(color(tint));
    draw::set_font(font, size);
    draw::draw_text2(
        value,
        bounds.x,
        bounds.y,
        bounds.w,
        bounds.h,
        alignment | Align::Inside | Align::Clip,
    );
}

pub(super) fn fill(bounds: Rect, tint: u32) {
    draw::draw_rect_fill(bounds.x, bounds.y, bounds.w, bounds.h, color(tint));
}
fn rounded(bounds: Rect, radius: i32, tint: u32) {
    if bounds.w <= 0 || bounds.h <= 0 {
        return;
    }
    draw::set_draw_color(color(tint));
    draw::draw_rounded_rectf(
        bounds.x,
        bounds.y,
        bounds.w,
        bounds.h,
        radius.min(bounds.w / 2).min(bounds.h / 2),
    );
}
fn hline(x: i32, y: i32, w: i32, tint: u32) {
    fill(Rect::new(x, y, w, 1), tint);
}
fn vline(x: i32, y: i32, h: i32, tint: u32) {
    fill(Rect::new(x, y, 1, h), tint);
}
