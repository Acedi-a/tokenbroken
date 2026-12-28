use super::*;
use crate::ui::{
    drawing::{Rect, fill, text},
    fill_choice,
    icon_menu::provider_logo,
};
use fltk::{draw, image::RgbImage};
use std::{cell::Cell, fmt::Write};

const TYPES: [(&str, u32); 4] = [
    ("Entrada sin caché", 0x8ab6ff),
    ("Salida", 0xf2b47e),
    ("Lectura de caché", 0x68d5b6),
    ("Escritura de caché", 0xbb9af7),
];

fn grouped(digits: &str) -> String {
    let mut result = String::new();
    let digits = if let Some(rest) = digits.strip_prefix('-') {
        result.push('-');
        rest
    } else {
        digits
    };
    for (i, ch) in digits.char_indices() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            result.push('.');
        }
        result.push(ch);
    }
    result
}

pub(super) fn count(n: u64) -> String {
    grouped(&n.to_string())
}

fn amount(value: Option<f64>, currency: bool) -> String {
    let Some(value) = value else {
        return "—".into();
    };
    if value > 0.0 && value < 0.000001 {
        return format!("{value:.2e}").replace('.', ",");
    }
    let formatted = if currency {
        format!("{value:.2}")
    } else {
        format!("{value:.6}")
    };
    let Some((integer, decimal)) = formatted.split_once('.') else {
        return formatted;
    };
    let mut result = grouped(integer);
    let decimal = if currency {
        decimal
    } else {
        decimal.trim_end_matches('0')
    };
    if !decimal.is_empty() {
        result.push(',');
        result.push_str(decimal);
    }
    result
}

fn percentage(fraction: f64) -> String {
    let pct = fraction * 100.0;
    if pct > 0.0 && pct < 0.1 {
        "<0,1 %".into()
    } else {
        format!("{pct:.1} %").replace('.', ",")
    }
}

fn price(totals: Totals) -> String {
    totals.cost().map_or_else(
        || "Sin tarifa".into(),
        |cost| format!("{} US$", amount(Some(cost), true)),
    )
}

struct Page {
    model: String,
    subtitle: String,
    note: String,
    logo: Option<RgbImage>,
    totals: Totals,
    counts: [u64; 4],
    rates: [String; 4],
    charges: Option<[f64; 4]>,
}

impl Page {
    fn new(group: &RateDetail<'_>) -> Self {
        let data = &group.amounts;
        let t = data.totals.tokens;
        let note = match group.origin {
            PriceOrigin::Catalog {
                key, above_input, ..
            } => {
                let tier = above_input
                    .map(|n| format!(" · Más de {} tokens de entrada por solicitud", count(n)))
                    .unwrap_or_default();
                format!("Tarifa aplicada · {}{tier}", single_line(key))
            }
            PriceOrigin::Unpriced => {
                "Sin coste registrado ni tarifa disponible en el catálogo.".into()
            }
            _ => data
                .without_breakdown
                .map(|n| {
                    format!(
                        "Importe registrado sin desglose · {} US$",
                        amount(Some(n), false)
                    )
                })
                .unwrap_or_else(|| origin_label(group.origin)),
        };
        Self {
            model: single_line(group.model),
            subtitle: format!(
                "{}   ·   {}   ·   {}",
                single_line(provider_label(&group.provider)),
                group.agent.label(),
                origin_label(group.origin)
            ),
            note,
            logo: provider_logo(&group.provider, 34).or_else(|| provider_logo("generic", 34)),
            totals: data.totals,
            counts: [t.input, t.output, t.read, t.write],
            rates: std::array::from_fn(|i| amount(data.rates.map(|v| v[i] * 1e6), false)),
            charges: data.charges,
        }
    }

    fn records(&self) -> String {
        count(self.totals.reported + self.totals.estimated + self.totals.unpriced)
    }

    fn charge(&self, i: usize) -> String {
        amount(self.charges.map(|values| values[i]), false)
    }

    fn cost_percent(&self, i: usize) -> Option<String> {
        let total = self.totals.cost()?;
        let charge = self.charges?[i];
        (total > 0.0).then(|| format!("{} del coste", percentage(charge / total)))
    }

    fn share(&self, i: usize) -> f64 {
        self.counts[i] as f64 / self.totals.tokens.total().max(1) as f64
    }

    fn copy_text(&self) -> String {
        let mut result = format!(
            "{} · {}\n{} · {} tokens · {} registros\n{}\n\nConcepto\tTokens\tUS$/1M tokens\tImporte (US$)\n",
            self.model,
            self.subtitle,
            price(self.totals),
            count(self.totals.tokens.total()),
            self.records(),
            self.note
        );
        for (i, (name, _)) in TYPES.iter().enumerate() {
            let _ = writeln!(
                result,
                "{name}\t{}\t{}\t{}",
                count(self.counts[i]),
                self.rates[i],
                self.charge(i)
            );
        }
        result
    }
}

pub(in crate::ui) fn pricing(title: &str, totals: Totals, groups: &[RateDetail<'_>]) -> Window {
    let multiple = groups.len() > 1;
    let mut window = dialog("Detalle de tarifas", 935, if multiple { 620 } else { 565 });
    let mut root = layout();
    let mut bar = Flex::default().row();
    let heading = if multiple {
        format!(
            "{}  ·  {} tarifas  ·  {} en total",
            single_line(title),
            groups.len(),
            price(totals)
        )
    } else {
        if groups.first().is_some_and(|group| group.model != title) {
            format!("Detalle de tarifas  ·  {}", single_line(title))
        } else {
            "Detalle de tarifas".into()
        }
    };
    caption(&heading, 15);
    let mut copy = button("Copiar detalle");
    copy.set_shortcut(Shortcut::Ctrl | 'c');
    copy.set_tooltip("Copiar el desglose de esta tarifa (Ctrl+C)");
    bar.fixed(&copy, 130);
    bar.end();
    root.fixed(&bar, 34);

    let selected = Rc::new(Cell::new(0usize));
    let pages: Vec<_> = groups.iter().map(Page::new).collect();
    let mut selector = multiple.then(|| {
        let mut menu = choice("Seleccionar modelo y tarifa");
        fill_choice(&mut menu, "Tarifas", &pages, |p| {
            format!("{} · {} · {}", p.model, p.subtitle, price(p.totals))
        });
        menu.remove(0);
        menu.set_value(0);
        root.fixed(&menu, 36);
        menu
    });
    let mut canvas = Frame::default();
    if let Some(menu) = selector.as_mut() {
        let selected = selected.clone();
        let mut canvas = canvas.clone();
        let mut copy = copy.clone();
        menu.set_callback(move |m| {
            selected.set(m.value().max(0) as usize);
            copy.set_label("Copiar detalle");
            canvas.redraw();
        });
    }
    if pages.is_empty() {
        copy.deactivate();
    }
    let pages = Rc::new(RefCell::new(pages));
    copy.set_callback({
        let pages = pages.clone();
        let selected = selected.clone();
        move |btn| {
            if let Some(page) = pages.borrow().get(selected.get()) {
                app::copy(&page.copy_text());
                btn.set_label("Copiado");
            }
        }
    });
    let hover = Rc::new(Cell::new(None));
    canvas.handle({
        let hover = hover.clone();
        move |frame, event| {
            let next = match event {
                Event::Move | Event::Enter => row_at(frame, app::event_y()),
                Event::Leave => None,
                _ => return false,
            };
            if hover.replace(next) != next {
                frame.redraw();
            }
            true
        }
    });
    canvas.draw(move |f| {
        fill(Rect::new(f.x(), f.y(), f.w(), f.h()), BG);
        if let Some(page) = pages.borrow_mut().get_mut(selected.get()) {
            draw_page(f, page, hover.get());
        } else {
            text(
                "No hay registros para este detalle.",
                Rect::new(f.x(), f.y(), f.w(), f.h()),
                14,
                MUTED,
                Font::Helvetica,
                Align::Center,
            );
        }
    });
    finish(&mut window, &mut root);
    window.size_range(800, if multiple { 565 } else { 520 }, 0, 0);
    window
}

fn row_height(f: &Frame) -> i32 {
    ((f.h() - 225) / 4).clamp(36, 72)
}
fn row_at(f: &Frame, y: i32) -> Option<usize> {
    let row = (y - f.y() - 185).div_euclid(row_height(f));
    (0..4).contains(&row).then_some(row as usize)
}

fn draw_page(f: &Frame, page: &mut Page, hover: Option<usize>) {
    let x = f.x() + 14;
    let y = f.y();
    let w = f.w() - 28;
    let right = x + w;
    let normal = Font::Helvetica;
    let bold = Font::HelveticaBold;
    let left = Align::Left;
    let end = Align::Right;
    let totals = page.totals;
    let total = totals.tokens.total();
    if let Some(logo) = page.logo.as_mut() {
        logo.draw(x, y + 18, 34, 34);
    }
    text(
        &page.model,
        Rect::new(x + 49, y + 5, w - 280, 34),
        23,
        FG,
        bold,
        left,
    );
    text(
        &page.subtitle,
        Rect::new(x + 49, y + 39, w - 280, 20),
        13,
        MUTED,
        normal,
        left,
    );
    text(
        match totals.price_source() {
            "Estimado" => "Coste estimado",
            "Registrado" => "Coste registrado",
            _ => "Coste total",
        },
        Rect::new(right - 228, y + 4, 228, 18),
        13,
        MUTED,
        normal,
        end,
    );
    let cost = price(totals);
    draw::set_font(bold, 30);
    let size = (30 * 226 / draw::measure(&cost, false).0.max(1)).clamp(16, 30);
    text(
        &cost,
        Rect::new(right - 228, y + 22, 228, 40),
        size,
        if totals.cost().is_some() {
            ACCENT
        } else {
            MUTED
        },
        bold,
        end,
    );
    fill(Rect::new(x, y + 73, w, 1), LINE);
    text(
        &format!("{} tokens", count(total)),
        Rect::new(x, y + 85, w / 2, 30),
        19,
        FG,
        bold,
        left,
    );
    let detail = hover.and_then(|i| page.cost_percent(i));
    let tint = if let (Some(i), Some(_)) = (hover, &detail) {
        TYPES[i].1
    } else {
        MUTED
    };
    text(
        &detail.unwrap_or_else(|| format!("{} registros", page.records())),
        Rect::new(x + w / 2, y + 85, w / 2, 30),
        14,
        tint,
        normal,
        end,
    );
    let mut start = x;
    let mut cumulative = 0;
    fill(Rect::new(x, y + 122, w, 8), SURFACE);
    for (i, (_, tint)) in TYPES.iter().enumerate() {
        cumulative += page.counts[i];
        let next = x + (w as f64 * cumulative as f64 / total.max(1) as f64).round() as i32;
        if next > start {
            let color = if hover.is_some_and(|j| j != i) {
                LINE
            } else {
                *tint
            };
            fill(
                Rect::new(start, y + 122, (next - start - 2).max(1), 8),
                color,
            );
        }
        start = next;
    }
    let columns = [(0, 27), (27, 48), (48, 60), (60, 81), (81, 100)];
    let cell = |col: usize, top, height| {
        let (a, b) = columns[col];
        Rect::new(x + w * a / 100, top, w * b / 100 - w * a / 100, height)
    };
    for (col, label) in [
        "Concepto",
        "Tokens",
        "% tokens",
        "US$ / 1 M tokens",
        "Importe (US$)",
    ]
    .iter()
    .enumerate()
    {
        text(
            label,
            cell(col, y + 147, 37),
            12,
            MUTED,
            normal,
            if col == 0 { left } else { end },
        );
    }
    let h = row_height(f);
    for (i, (name, tint)) in TYPES.iter().enumerate() {
        let top = y + 185 + i as i32 * h;
        if hover == Some(i) {
            fill(Rect::new(x - 10, top, w + 20, h), SURFACE);
        }
        fill(Rect::new(x, top, w, 1), LINE);
        draw::draw_circle_fill(x, top + h / 2 - 4, 9, color(*tint));
        text(
            name,
            Rect::new(x + 20, top, w * 27 / 100 - 20, h),
            14,
            FG,
            normal,
            left,
        );
        text(&count(page.counts[i]), cell(1, top, h), 15, FG, bold, end);
        let share = percentage(page.share(i));
        text(&share, cell(2, top, h), 13, *tint, normal, end);
        text(&page.rates[i], cell(3, top, h), 14, MUTED, normal, end);
        text(&page.charge(i), cell(4, top, h), 15, FG, normal, end);
    }
    let bottom = y + 185 + 4 * h;
    fill(Rect::new(x, bottom, w, 1), LINE);
    text(
        &page.note,
        Rect::new(x, bottom + 7, w, 26),
        13,
        MUTED,
        normal,
        left,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_integer_digits_and_preserves_decimals() {
        assert_eq!(count(0), "0");
        assert_eq!(count(999), "999");
        assert_eq!(count(1762), "1.762");
        assert_eq!(count(141120896), "141.120.896");
        assert_eq!(amount(Some(12345.67891), false), "12.345,67891");
        assert_eq!(amount(Some(12345.6), true), "12.345,60");
        assert_eq!(amount(Some(127.866488), true), "127,87");
        assert_eq!(amount(Some(0.0), false), "0");
        assert_eq!(amount(None, false), "—");
    }

    #[test]
    fn distinguishes_small_shares_from_zero() {
        assert_eq!(percentage(0.0), "0,0 %");
        assert_eq!(percentage(0.0001), "<0,1 %");
        assert_eq!(percentage(0.949), "94,9 %");
    }
}
