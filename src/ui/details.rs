use super::{ACCENT, BG, FG, LINE, MUTED, PANEL, SURFACE, button, choice, color, drawing};
use crate::usage::{
    Metric, PriceOrigin, RateDetail, SessionRow, Speed, Totals, compact, provider_label,
    sort_sessions,
};
use fltk::{
    app,
    enums::{Align, Event, Font, FrameType, Shortcut},
    frame::Frame,
    group::Flex,
    prelude::*,
    table::{Table, TableContext},
    text::{TextBuffer, TextDisplay, WrapMode},
    window::Window,
};
use std::{cell::RefCell, path::Path, rc::Rc};

pub(super) fn show(mut window: Window) {
    window.make_modal(true);
    window.show();
    while window.shown() && app::wait() {}
    app::delete_widget(window);
}

mod rates;
pub(super) use rates::pricing;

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
                PANEL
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
            rates::count(tokens.input), rates::count(tokens.output), rates::count(tokens.read), rates::count(tokens.write),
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
    display.set_text_font(Font::Helvetica);
    display.set_text_size(13);
    display.wrap_mode(wrap, 0);
    (display, buffer)
}
