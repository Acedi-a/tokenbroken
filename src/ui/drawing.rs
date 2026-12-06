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

    fn draw(&mut self, agent: Agent, x: i32, y: i32) {
        rounded(Rect::new(x, y, 25, 25), 5, SURFACE);
        if let Some((_, image)) = self.0.iter_mut().find(|(kind, _)| *kind == agent) {
            image.draw(x + 3, y + 3, 19, 19);
        } else {
            let name = agent.label();
            text(
                &name[..1],
                Rect::new(x, y, 25, 25),
                13,
                series(agent),
                Font::HelveticaBold,
                Align::Center,
            );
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
    text(
        "Historial local",
        Rect::new(x + w - 170, y + 8, 153, 42),
        13,
        MUTED,
        Font::Helvetica,
        Align::Right,
    );
    draw::draw_circle_fill(x + w - 116, y + 26, 6, color(ACCENT));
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
    rounded(bounds, bounds.h / 2, SURFACE);
    if control.has_focus() {
        draw::set_draw_color(color(ACCENT));
        draw::draw_rounded_rect(
            bounds.x + 1,
            bounds.y + 1,
            bounds.w - 2,
            bounds.h - 2,
            (bounds.h - 2) / 2,
        );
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

fn panels(area: Rect, layout: Layout) -> (Rect, Rect, Rect) {
    let x = area.x + 14;
    let y = area.y;
    let width = area.w - 28;
    if layout == Layout::Columns {
        let summary_height = 247;
        let metrics_y = area.bottom() - 110;
        let chart_y = y + summary_height + 10;
        return (
            Rect::new(x, y, width, summary_height),
            Rect::new(x, chart_y, width, metrics_y - chart_y - 10),
            Rect::new(x, metrics_y, width, 88),
        );
    }
    let summary = (width * 29 / 100).clamp(241, 329);
    let height = area.h - 113;
    (
        Rect::new(x, y, summary, height),
        Rect::new(x + summary + 12, y, width - summary - 12, height),
        Rect::new(x, y + height + 12, width, 56),
    )
}

fn chart_bounds(panel: Rect, layout: Layout) -> Rect {
    let padding = if layout == Layout::Columns { 108 } else { 124 };
    Rect::new(panel.x + 67, panel.y + 60, panel.w - 88, panel.h - padding)
}

pub(super) fn plot_bounds(frame: &Frame, layout: Layout) -> Rect {
    let area = Rect::new(frame.x(), frame.y(), frame.w(), frame.h());
    chart_bounds(panels(area, layout).1, layout)
}

pub(super) fn dashboard(frame: &Frame, state: &State, icons: &mut Icons, hover: Option<i32>) {
    let area = Rect::new(frame.x(), frame.y(), frame.w(), frame.h());
    let layout = state.view.layout;
    let (summary, chart, metrics) = panels(area, layout);
    fill(area, BG);
    draw_summary(summary, state, icons);
    draw_chart(chart, state, hover);
    draw_metrics(metrics, state);
}

fn draw_summary(left: Rect, state: &State, icons: &mut Icons) {
    rounded(left, 10, PANEL);
    let report = &state.report;
    let total = report.total;
    let metric = state.view.filters.metric;
    let headline = match metric {
        Metric::Tokens => compact(total.tokens.total()),
        Metric::Cost => total.price_label(),
    };
    let x = left.x + 14;
    let small = left.h < (116 + report.agents.len() as i32 * 31 + 2).max(295);
    let (amount_y, amount_size, divider, first_row, row_gap) = if small {
        (24, 28, 61, 67, 25)
    } else {
        (31, 37, 105, 116, 31)
    };
    text(
        match metric {
            Metric::Tokens => "Tokens procesados",
            Metric::Cost => "Coste equivalente de API",
        },
        Rect::new(x, left.y + 12, left.w - if small { 106 } else { 28 }, 16),
        12,
        MUTED,
        Font::Helvetica,
        Align::Left,
    );
    text(
        &headline,
        Rect::new(
            x,
            left.y + amount_y,
            left.w - 27,
            if small { 35 } else { 43 },
        ),
        amount_size,
        FG,
        Font::HelveticaBold,
        Align::Left,
    );
    text(
        &format!("{} sesiones", report.sessions),
        if small {
            Rect::new(left.right() - 91, left.y + 11, 77, 18)
        } else {
            Rect::new(x, left.y + 77, left.w - 28, 18)
        },
        if small { 11 } else { 12 },
        MUTED,
        Font::Helvetica,
        if small { Align::Right } else { Align::Left },
    );
    hline(x, left.y + divider, left.w - 28, LINE);
    for (index, row) in report.agents.iter().enumerate() {
        let y = left.y + first_row + index as i32 * row_gap;
        icons.draw(row.agent, x, y + if small { 0 } else { 2 });
        let amount = match metric {
            Metric::Tokens => compact(row.totals.tokens.total()),
            Metric::Cost => row.totals.price_label(),
        };
        let extra = match metric {
            Metric::Tokens => row.totals.price_label(),
            Metric::Cost => compact(row.totals.tokens.total()) + " tokens",
        };
        let label_height = if small { 13 } else { 15 };
        text(
            row.agent.label(),
            Rect::new(x + 33, y, left.w - 126, label_height),
            12,
            FG,
            Font::HelveticaBold,
            Align::Left,
        );
        text(
            &format!("{} ses. · {extra}", row.sessions),
            Rect::new(x + 33, y + label_height, left.w - 105, label_height),
            11,
            MUTED,
            Font::Helvetica,
            Align::Left,
        );
        text(
            &amount,
            Rect::new(left.right() - 94, y, 80, 16),
            12,
            series(row.agent),
            Font::HelveticaBold,
            Align::Right,
        );
    }
    if report.agents.is_empty() {
        let message = if state.loading {
            "Leyendo registros…"
        } else {
            "Sin actividad en este periodo"
        };
        text(
            message,
            Rect::new(x, left.y + first_row + 8, left.w - 28, 21),
            12,
            MUTED,
            Font::Helvetica,
            Align::Left,
        );
    }
}

fn draw_chart(right: Rect, state: &State, hover: Option<i32>) {
    rounded(right, 10, PANEL);
    let metric = state.view.filters.metric;
    let title = match metric {
        Metric::Tokens => "Consumo",
        Metric::Cost => "Coste",
    };
    text(
        &format!("{title} {}", state.report.grouping),
        Rect::new(right.x + 15, right.y + 11, right.w - 30, 23),
        17,
        FG,
        Font::HelveticaBold,
        Align::Left,
    );
    text(
        match (metric, state.view.layout) {
            (Metric::Tokens, Layout::Columns) => "Tokens por agente · Pulsa para ver sesiones",
            (Metric::Cost, Layout::Columns) => "USD por agente · Pulsa para ver sesiones",
            (Metric::Tokens, Layout::Stacked) => {
                "Tokens por agente · Haz clic en la gráfica para ver sesiones"
            }
            (Metric::Cost, Layout::Stacked) => {
                "USD por agente · Haz clic en la gráfica para ver sesiones"
            }
        },
        Rect::new(right.x + 15, right.y + 35, right.w - 30, 17),
        11,
        MUTED,
        Font::Helvetica,
        Align::Left,
    );
    plot(chart_bounds(right, state.view.layout), state, hover);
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
    rounded(bounds, 8, PANEL);
    let per_row = if columns { 3 } else { 5 };
    let metric_width = bounds.w / per_row;
    for (index, (name, value)) in metrics.into_iter().enumerate() {
        let index = index as i32;
        let left = bounds.x + index % per_row * metric_width;
        let y = bounds.y + index / per_row * 42;
        if index % per_row > 0 {
            vline(left, y + 10, if columns { 28 } else { 36 }, LINE);
        }
        text(
            name,
            Rect::new(left + 10, y + 4, metric_width - 16, 18),
            11,
            MUTED,
            Font::Helvetica,
            Align::Left,
        );
        text(
            &value,
            Rect::new(left + 10, y + 21, metric_width - 16, 24),
            if columns { 16 } else { 18 },
            FG,
            Font::HelveticaBold,
            Align::Left,
        );
    }
    mix(
        Rect::new(bounds.x, bounds.bottom() + 12, bounds.w, 33),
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
            let (summary, chart, metrics) = panels(area, layout);
            let plot = chart_bounds(chart, layout);
            assert!(plot.w >= 70 && plot.h > 0);
            assert!(plot.bottom() + 48 <= chart.bottom());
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
        Agent::Codex => 0x9bc6ff,
        Agent::Antigravity => 0xbfa4f5,
        Agent::Pi => 0x72d6bb,
        Agent::Omp => 0xff9e79,
        Agent::OpenCode => 0xf0bd82,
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
