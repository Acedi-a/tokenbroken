use super::{ACCENT, BG, FG, LINE, MUTED, SURFACE, button, choice, color, drawing};
use crate::usage::{
    Metric, PriceOrigin, RateDetail, SessionRow, Speed, Totals, compact, provider_label,
    sort_sessions,
};
use fltk::{
    app,
    browser::HoldBrowser,
    enums::{Align, Event, Font, FrameType, Shortcut},
    frame::Frame,
    group::Flex,
    prelude::*,
    table::{Table, TableContext},
    text::{TextBuffer, TextDisplay, WrapMode},
    window::Window,
};
use std::{cell::RefCell, fmt::Write, path::Path, rc::Rc};

pub(super) fn show(mut window: Window) {
    window.make_modal(true);
    window.show();
    while window.shown() && app::wait() {}
    app::delete_widget(window);
}

pub(super) fn pricing(title: &str, totals: Totals, groups: &[RateDetail<'_>]) -> Window {
    let mut window = dialog("Detalle de tarifas", 975, 460);
    let mut root = layout();
    let heading = caption(
        &format!(
            "{}  ·  {}  ·  {}",
            single_line(title),
            totals.price_label(),
            totals.price_source()
        ),
        16,
    );
    root.fixed(&heading, 30);

    let mut body = Flex::default().row();
    body.set_pad(12);
    let mut sources = HoldBrowser::default();
    sources.set_frame(FrameType::FlatBox);
    sources.set_color(color(SURFACE));
    sources.set_selection_color(color(ACCENT));
    sources.set_text_size(13);
    sources.set_format_char('\0');
    body.fixed(&sources, 325);
    let (_, mut text) = display(WrapMode::None);
    body.end();

    let pages: Vec<String> = groups
        .iter()
        .map(|group| {
            sources.add(&single_line(&format!(
                "{}  ·  {}  ·  {}",
                group.model,
                group.agent.label(),
                origin_label(group.origin)
            )));
            rate_text(group)
        })
        .collect();
    if let Some(first) = pages.first() {
        text.set_text(first);
        sources.select(1);
    } else {
        text.set_text("No hay registros para este detalle.");
    }
    sources.set_callback(move |browser| {
        if let Some(page) = pages.get((browser.value() - 1) as usize) {
            text.set_text(page);
        }
    });
    finish(&mut window, &mut root);
    window
}

fn rate_text(group: &RateDetail<'_>) -> String {
    let amounts = &group.amounts;
    let totals = amounts.totals;
    let mut value = format!(
        "Modelo: {}\nAgente: {}  ·  Proveedor: {}\nOrigen: {}\n",
        single_line(group.model),
        group.agent.label(),
        single_line(provider_label(&group.provider)),
        origin_label(group.origin)
    );
    if let PriceOrigin::Catalog {
        key, above_input, ..
    } = group.origin
    {
        let _ = writeln!(value, "Tarifa aplicada: {key}");
        if let Some(threshold) = above_input {
            let _ = writeln!(
                value,
                "Tramo: más de {threshold} tokens de entrada por solicitud"
            );
        }
    }
    let records = totals.reported + totals.estimated + totals.unpriced;
    let _ = writeln!(
        value,
        "Total: {}  ·  {records} registros\n",
        totals.price_label()
    );
    let _ = writeln!(
        value,
        "{:<19} {:>13} {:>15} {:>14}",
        "Concepto", "Tokens", "US$/1M tokens", "Importe (US$)"
    );
    let tokens = totals.tokens;
    for (index, name, count) in [
        (0, "Entrada sin caché", tokens.input),
        (1, "Salida", tokens.output),
        (2, "Lectura de caché", tokens.read),
        (3, "Escritura de caché", tokens.write),
    ] {
        let rate = amounts.rates.map(|values| values[index] * 1_000_000.0);
        let charge = amounts.charges.map(|values| values[index]);
        let _ = writeln!(
            value,
            "{name:<19} {count:>13} {:>15} {:>14}",
            amount(rate),
            amount(charge)
        );
    }
    if let Some(value_without_breakdown) = amounts.without_breakdown {
        let _ = writeln!(
            value,
            "\nImporte guardado sin desglose: {} US$",
            amount(Some(value_without_breakdown))
        );
    }
    if group.origin == PriceOrigin::Unpriced {
        value.push_str("\nEste registro carece de coste guardado y de tarifa en el catálogo.");
    }
    value
}

fn origin_label(origin: PriceOrigin<'_>) -> String {
    match origin {
        PriceOrigin::Reported => "Registrado por el agente".into(),
        PriceOrigin::AgentEstimate => "Estimado por el agente".into(),
        PriceOrigin::Catalog {
            above_input, speed, ..
        } => {
            let speed = match speed {
                Speed::Standard => "",
                Speed::Priority => " · Prioridad",
                Speed::Ultrafast => " · Ultrafast",
            };
            let context = above_input
                .map(|tokens| format!(" · >{}", compact(tokens)))
                .unwrap_or_default();
            format!("LiteLLM{speed}{context}")
        }
        PriceOrigin::Unpriced => "Sin tarifa".into(),
    }
}

fn amount(value: Option<f64>) -> String {
    value.map_or_else(
        || "—".into(),
        |value| {
            if value > 0.0 && value < 0.000_001 {
                format!("{value:.2e}").replace('.', ",")
            } else {
                format!("{value:.6}")
                    .trim_end_matches('0')
                    .trim_end_matches('.')
                    .replace('.', ",")
            }
        },
    )
}

pub(super) fn sessions(title: &str, mut rows: Vec<SessionRow>, metric: Metric) -> Window {
    let mut window = dialog("Sesiones", 1000, 555);
    let mut root = layout();
    let mut bar = Flex::default().row();
    bar.set_pad(8);
    caption(&format!("{title}  ·  {} sesiones", rows.len()), 16);
    let mut order = choice("Orden de las sesiones");
    order.add_choice("Tokens ↓|Tokens ↑|Coste ↓|Coste ↑");
    order.set_value(if metric == Metric::Cost { 2 } else { 0 });
    bar.fixed(&order, 137);
    bar.end();
    root.fixed(&bar, 36);

    sort_sessions(&mut rows, metric, true);
    let rows = Rc::new(RefCell::new(rows));
    let mut table = Table::default();
    table.set_frame(FrameType::NoBox);
    table.set_color(color(BG));
    table.set_col_header(true);
    table.set_col_header_height(28);
    table.set_cols(4);
    table.set_rows(rows.borrow().len().try_into().unwrap_or(i32::MAX));
    table.set_row_height_all(34);
    table.end();
    table.resize_callback(|table, _, _, _, _| size_columns(table));
    if !rows.borrow().is_empty() {
        table.set_selection(0, 0, 0, 3);
    }

    let (preview, mut info) = display(WrapMode::AtBounds);
    root.fixed(&preview, 98);
    describe_session(&mut info, rows.borrow().first());
    table.draw_cell({
        let rows = rows.clone();
        move |table, context, row, col, x, y, w, h| {
            let label = match context {
                TableContext::ColHeader => {
                    ["Proyecto / sesión", "Agente / modelos", "Tokens", "Coste"][col as usize]
                        .into()
                }
                TableContext::Cell => {
                    let rows = rows.borrow();
                    let Some(session) = rows.get(row as usize) else {
                        return;
                    };
                    match col {
                        0 => session
                            .project
                            .as_deref()
                            .map(|path| {
                                Path::new(path)
                                    .file_name()
                                    .and_then(|name| name.to_str())
                                    .unwrap_or(path)
                            })
                            .map(single_line)
                            .unwrap_or_else(|| single_line(&session.id)),
                        1 => format!(
                            "{}  ·  {}",
                            session.agent.label(),
                            single_line(&session.models)
                        ),
                        2 => compact(session.totals.tokens.total()),
                        _ => session.totals.price_label(),
                    }
                }
                _ => return,
            };
            let header = context == TableContext::ColHeader;
            let background = if header || table.is_selected(row, col) {
                SURFACE
            } else if row % 2 == 0 {
                BG
            } else {
                0x151c21
            };
            drawing::fill(drawing::Rect::new(x, y, w, h), background);
            drawing::text(
                &label,
                drawing::Rect::new(x + 10, y, w - 20, h),
                12,
                if header { MUTED } else { FG },
                if header {
                    Font::HelveticaBold
                } else {
                    Font::Helvetica
                },
                if col < 2 { Align::Left } else { Align::Right },
            );
        }
    });
    table.handle({
        let rows = rows.clone();
        let mut info = info.clone();
        move |table, event| {
            if event == Event::Push
                && app::event_button() == 1
                && let Some((TableContext::Cell, row, _, _)) = table.cursor2rowcol()
            {
                describe_session(&mut info, rows.borrow().get(row as usize));
            }
            false
        }
    });
    order.set_callback(move |choice| {
        let mut rows = rows.borrow_mut();
        let selection = choice.value();
        let metric = if selection >= 2 {
            Metric::Cost
        } else {
            Metric::Tokens
        };
        sort_sessions(&mut rows, metric, selection % 2 == 0);
        if !rows.is_empty() {
            table.set_row_position(0);
            table.set_selection(0, 0, 0, 3);
        }
        describe_session(&mut info, rows.first());
        table.redraw();
    });
    finish(&mut window, &mut root);
    window
}

fn size_columns(table: &mut Table) {
    let width = table.w().max(550) - 20;
    let project = (width - 220) * 36 / 100;
    for (index, width) in [project, width - project - 220, 100, 120]
        .into_iter()
        .enumerate()
    {
        table.set_col_width(index as i32, width);
    }
}

fn describe_session(buffer: &mut TextBuffer, row: Option<&SessionRow>) {
    if let Some(row) = row {
        let tokens = row.totals.tokens;
        buffer.set_text(&format!(
            "Sesión: {}\nProyecto: {}\nAgente: {}  ·  Modelos: {}\nEntrada: {}  ·  Salida: {}  ·  Caché leída: {}  ·  Caché escrita: {}  ·  {}",
            single_line(&row.id),
            row.project.as_deref().map(single_line).unwrap_or_else(|| "Sin proyecto en el historial".into()),
            row.agent.label(),
            single_line(&row.models),
            compact(tokens.input), compact(tokens.output), compact(tokens.read), compact(tokens.write),
            row.totals.price_source()
        ));
    } else {
        buffer.set_text("No hay sesiones en este tramo con los filtros actuales.");
    }
}

fn single_line(text: &str) -> String {
    text.replace(char::is_control, " ")
}

fn dialog(title: &str, width: i32, height: i32) -> Window {
    let mut window = Window::default().with_size(width, height).with_label(title);
    window.set_color(color(BG));
    window.set_xclass(super::APP_ID);
    window
}

fn layout() -> Flex {
    let mut root = Flex::default_fill().column();
    root.set_margin(14);
    root.set_pad(9);
    root
}

fn finish(window: &mut Window, root: &mut Flex) {
    let mut footer = Flex::default().row();
    Frame::default();
    let mut close = button("Cerrar");
    close.set_shortcut(Shortcut::None | fltk::enums::Key::Escape);
    close.set_callback({
        let mut window = window.clone();
        move |_| window.hide()
    });
    footer.fixed(&close, 99);
    footer.end();
    root.fixed(&footer, 34);
    root.end();
    window.end();
    window.resizable(root);
    window.size_range(800, 370, 0, 0);
    root.recalc();
}

fn caption(label: &str, size: i32) -> Frame {
    let mut frame = Frame::default().with_label(label);
    frame.set_align(Align::Left | Align::Inside | Align::Clip);
    frame.set_label_size(size);
    frame.set_label_color(color(FG));
    frame.set_label_font(Font::HelveticaBold);
    frame
}

fn display(wrap: WrapMode) -> (TextDisplay, TextBuffer) {
    let mut display = TextDisplay::default();
    let buffer = TextBuffer::default();
    display.set_buffer(buffer.clone());
    display.set_color(color(SURFACE));
    display.set_frame(FrameType::FlatBox);
    display.set_text_color(color(FG));
    display.set_selection_color(color(LINE));
    display.set_text_font(Font::Courier);
    display.set_text_size(13);
    display.wrap_mode(wrap, 0);
    (display, buffer)
}
