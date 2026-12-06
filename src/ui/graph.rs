use super::{
    drawing::{Rect, fill, text},
    *,
};
use fltk::draw;

const COLORS: [u32; 7] = [
    0x9bc6ff, 0xbfa4f5, 0x72d6bb, 0xff9e79, 0xf0bd82, 0xed9aac, 0xe4da90,
];
const RING_STEP: f64 = 78.0;
const HEADER: i32 = 66;
const FOOTER: i32 = 32;

struct Node {
    x: i32,
    y: i32,
    radius: i32,
    label: String,
    detail: String,
}

impl Node {
    fn contains(&self, (x, y): (i32, i32)) -> bool {
        (f64::from(x) - f64::from(self.x)).hypot(f64::from(y) - f64::from(self.y))
            <= f64::from(self.radius.max(9))
    }
}

#[derive(Clone, Copy)]
struct Canvas {
    zoom: f64,
    offset: (f64, f64),
    pointer: Option<(i32, i32)>,
    drag: Option<(i32, i32)>,
}

impl Default for Canvas {
    fn default() -> Self {
        Self {
            zoom: 1.0,
            offset: (0.0, 0.0),
            pointer: None,
            drag: None,
        }
    }
}

fn plot(frame: &Frame) -> Rect {
    Rect::new(
        frame.x() + 14,
        frame.y() + HEADER,
        (frame.w() - 28).max(1),
        (frame.h() - HEADER - FOOTER).max(1),
    )
}

pub(super) fn widget(state: &Rc<RefCell<State>>, by_agent: &Rc<Cell<bool>>) -> Frame {
    let mut frame = Frame::default();
    let canvas = Rc::new(RefCell::new(Canvas::default()));
    frame.draw({
        let (state, by_agent, canvas) = (state.clone(), by_agent.clone(), canvas.clone());
        move |frame| render(frame, &state.borrow(), by_agent.get(), &canvas.borrow())
    });
    frame.handle(move |frame, event| {
        let mut canvas = canvas.borrow_mut();
        let cursor = app::event_coords();
        let bounds = plot(frame);
        let inside = bounds.contains(cursor);
        match event {
            Event::Enter | Event::Move => canvas.pointer = inside.then_some(cursor),
            Event::Leave => canvas.pointer = None,
            Event::Push if inside && app::event_button() == 1 => canvas.drag = Some(cursor),
            Event::Push if inside && app::event_button() == 3 => *canvas = Canvas::default(),
            Event::Drag if canvas.drag.is_some() => {
                if let Some((x, y)) = canvas.drag.replace(cursor) {
                    canvas.offset.0 += f64::from(cursor.0 - x);
                    canvas.offset.1 += f64::from(cursor.1 - y);
                }
                canvas.pointer = None;
            }
            Event::Released if canvas.drag.take().is_some() => {
                canvas.pointer = inside.then_some(cursor)
            }
            Event::MouseWheel if inside => {
                let dy = app::event_dy_value().clamp(-8, 8);
                let zoom = (canvas.zoom * 1.15_f64.powi(-dy)).clamp(0.18, 4.0);
                let ratio = zoom / canvas.zoom;
                let (x, y) = (
                    f64::from(cursor.0 - bounds.x),
                    f64::from(cursor.1 - bounds.y),
                );
                canvas.offset = (
                    x - (x - canvas.offset.0) * ratio,
                    y - (y - canvas.offset.1) * ratio,
                );
                canvas.zoom = zoom;
                canvas.pointer = Some(cursor);
            }
            _ => return false,
        }
        frame.redraw();
        true
    });
    frame
}

fn render(frame: &Frame, state: &State, by_agent: bool, canvas: &Canvas) {
    let area = Rect::new(frame.x(), frame.y(), frame.w(), frame.h());
    let bounds = plot(frame);
    fill(area, BG);
    fill(bounds, PANEL);
    let metric = state.view.filters.metric;
    let total = state.report.total;
    let amount = match metric {
        Metric::Tokens => format!("{} tokens", usage::compact(total.tokens.total())),
        Metric::Cost if total.unpriced > 0 => format!(
            "Coste conocido: {} · {} registros sin tarifa",
            total.price_label(),
            total.unpriced
        ),
        Metric::Cost => format!("Coste conocido: {}", total.price_label()),
    };
    text(
        &format!("Mapa de modelos · {amount}"),
        Rect::new(bounds.x + 8, area.y, bounds.w - 16, 30),
        18,
        FG,
        Font::HelveticaBold,
        Align::Left,
    );
    text(
        "Arrastra para mover · Rueda para acercar o alejar · Clic derecho para restablecer",
        Rect::new(bounds.x + 8, area.y + 30, bounds.w - 16, 30),
        13,
        MUTED,
        Font::Helvetica,
        Align::Left,
    );

    let mut groups = state.report.model_groups(by_agent);
    if groups.is_empty() {
        text(
            "No hay modelos para los filtros actuales",
            bounds,
            15,
            MUTED,
            Font::Helvetica,
            Align::Center,
        );
        return;
    }
    groups.sort_by(|a, b| {
        metric
            .value(b.totals)
            .total_cmp(&metric.value(a.totals))
            .then_with(|| a.name.cmp(&b.name))
    });
    let max_value = groups
        .iter()
        .flat_map(|group| &group.models)
        .map(|(_, totals)| metric.value(*totals))
        .fold(0.0, f64::max);
    let columns = (bounds.w / 300).max(1) as usize;
    let layouts: Vec<_> = groups
        .chunks(columns)
        .map(|row| {
            let sizes: Vec<_> = row
                .iter()
                .map(|group| 2.0 * (RING_STEP * ring_slot(group.models.len() - 1).0 as f64 + 34.0))
                .collect();
            let height = sizes.iter().copied().fold(0.0, f64::max);
            let width = sizes.iter().sum::<f64>();
            (sizes, width, height)
        })
        .collect();
    let width = layouts.iter().map(|(_, w, _)| *w).fold(0.0, f64::max);
    let height = layouts.iter().map(|(_, _, h)| h).sum::<f64>();
    let fit = (f64::from(bounds.w) / width)
        .min(f64::from(bounds.h) / height)
        .min(1.0);
    let canvas = &Canvas {
        zoom: canvas.zoom * fit,
        ..*canvas
    };
    let mut top = 0.0;
    let mut hovered = None;
    draw::push_clip(bounds.x, bounds.y, bounds.w, bounds.h);
    for (row, (sizes, _, height)) in groups.chunks(columns).zip(layouts) {
        let mut left = 0.0;
        for (group, size) in row.iter().zip(sizes) {
            let center = (left + size / 2.0, top + height / 2.0);
            left += size;
            let tint = COLORS[group.name.bytes().fold(0usize, |acc, ch| {
                acc.wrapping_mul(31).wrapping_add(usize::from(ch))
            }) % COLORS.len()];
            let hub = node(
                bounds,
                canvas,
                center,
                24.0,
                &group.name,
                group.totals,
                total,
                metric,
            );
            let mut models: Vec<_> = group.models.iter().collect();
            models.sort_by(|a, b| {
                metric
                    .value(b.1)
                    .total_cmp(&metric.value(a.1))
                    .then_with(|| a.0.cmp(&b.0))
            });
            let nodes: Vec<_> = models
                .into_iter()
                .enumerate()
                .map(|(i, (name, totals))| {
                    let (ring, slot, count) = ring_slot(i);
                    let angle = std::f64::consts::TAU * slot as f64 / count as f64;
                    let distance = RING_STEP * ring as f64;
                    let position = (
                        center.0 + distance * angle.cos(),
                        center.1 + distance * angle.sin(),
                    );
                    let value = metric.value(*totals);
                    let radius = if value > 0.0 {
                        5.0 + 16.0 * (value / max_value).sqrt()
                    } else {
                        5.0
                    };
                    node(
                        bounds, canvas, position, radius, name, *totals, total, metric,
                    )
                })
                .collect();
            draw::set_draw_color(color(LINE));
            for child in &nodes {
                draw::draw_line(hub.x, hub.y, child.x, child.y);
            }
            for child in nodes.iter().chain(std::iter::once(&hub)) {
                let selected = canvas
                    .pointer
                    .is_some_and(|pointer| child.contains(pointer));
                if selected {
                    hovered = Some(child.detail.clone());
                }
                let r = child.radius;
                draw::set_draw_color(color(if selected { FG } else { tint }));
                draw::draw_pie(child.x - r, child.y - r, r * 2, r * 2, 0.0, 360.0);
                if canvas.zoom >= 0.65 || std::ptr::eq(child, &hub) {
                    let model = child.label.rsplit('/').next().unwrap_or(&child.label);
                    let label: String = model.chars().take(15).collect();
                    text(
                        &label,
                        Rect::new(child.x - 39, child.y + r + 1, 78, 16),
                        11,
                        FG,
                        Font::HelveticaBold,
                        Align::Center | Align::Clip,
                    );
                }
            }
        }
        top += height;
    }
    draw::pop_clip();
    if let Some(detail) = hovered {
        text(
            &detail,
            Rect::new(bounds.x + 8, bounds.y + bounds.h, bounds.w - 16, FOOTER),
            13,
            FG,
            Font::Helvetica,
            Align::Left | Align::Clip,
        );
    }
}

fn ring_slot(mut index: usize) -> (usize, usize, usize) {
    let mut ring = 1;
    while index >= ring * 8 {
        index -= ring * 8;
        ring += 1;
    }
    (ring, index, ring * 8)
}

fn node(
    bounds: Rect,
    canvas: &Canvas,
    position: (f64, f64),
    radius: f64,
    label: &str,
    totals: usage::Totals,
    total: usage::Totals,
    metric: Metric,
) -> Node {
    let value = metric.value(total);
    let share = if value > 0.0 {
        format!("{:.1} %", metric.value(totals) / value * 100.0)
    } else {
        "—".into()
    };
    let missing = if totals.unpriced > 0 {
        format!(" · {} sin tarifa", totals.unpriced)
    } else {
        String::new()
    };
    Node {
        x: bounds.x + (canvas.offset.0 + position.0 * canvas.zoom).round() as i32,
        y: bounds.y + (canvas.offset.1 + position.1 * canvas.zoom).round() as i32,
        radius: (radius * canvas.zoom).round().max(2.0) as i32,
        label: label.into(),
        detail: format!(
            "{label} · {} tokens · Coste: {}{missing} · {share} del total",
            usage::compact(totals.tokens.total()),
            totals.price_label()
        ),
    }
}
