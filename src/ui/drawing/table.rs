use super::*;

pub(in crate::ui) fn table_cell(
    table: &mut Table,
    context: TableContext,
    row: i32,
    column: i32,
    bounds: Rect,
    state: &State,
    icons: &mut Icons,
) {
    let r = bounds;
    match context {
        TableContext::StartPage => {
            draw::set_font(Font::Helvetica, 13);
        }
        TableContext::ColHeader => {
            table_header(r, breakdown_column(column), state);
        }
        TableContext::Cell => {
            let Some(row_data) = state.report.row_labels.get(row as usize) else {
                return;
            };
            let selected = table.is_selected(row, column);
            fill(r, if selected { SURFACE } else { BG });
            hline(r.x, r.bottom() - 1, r.w, LINE);
            draw::push_clip(r.x, r.y, r.w, r.h);
            let totals = row_data.totals;
            match column {
                0 => {
                    let mut x = r.x + 8;
                    if r.w > 240 {
                        text(
                            &(row + 1).to_string(),
                            Rect::new(x, r.y, 30, r.h),
                            12,
                            MUTED,
                            Font::Helvetica,
                            Align::Left,
                        );
                        x += 30;
                    }
                    if let Some(agent) = row_data.agent {
                        icons.draw_small(agent, x, r.y + 11);
                        x += 27;
                        text(
                            &row_data.name,
                            Rect::new(x, r.y + 4, r.right() - x - 8, 17),
                            13,
                            FG,
                            Font::Helvetica,
                            Align::Left,
                        );
                        text(
                            &match row_data.provider.as_deref() {
                                Some(key) if crate::usage::provider_label(key) != agent.label() => {
                                    format!(
                                        "{} · {}",
                                        agent.label(),
                                        crate::usage::provider_label(key)
                                    )
                                }
                                _ => agent.label().to_owned(),
                            },
                            Rect::new(x, r.y + 21, r.right() - x - 8, 14),
                            11,
                            MUTED,
                            Font::Helvetica,
                            Align::Left,
                        );
                    } else {
                        text(
                            &row_data.name,
                            Rect::new(x, r.y, r.right() - x - 8, r.h),
                            13,
                            FG,
                            Font::Helvetica,
                            Align::Left,
                        );
                    }
                }
                1 => text(
                    &compact(totals.tokens.total()),
                    Rect::new(r.x + 8, r.y, r.w - 18, r.h),
                    13,
                    FG,
                    Font::Helvetica,
                    Align::Right,
                ),
                2 => {
                    let ratio = state.report.proportion(totals, state.view.filters.metric);
                    let percent = format!("{:.1}%", ratio * 100.0).replace('.', ",");
                    text(
                        &percent,
                        Rect::new(r.x + 8, r.y + 5, r.w - 18, 19),
                        12,
                        MUTED,
                        Font::Helvetica,
                        Align::Right,
                    );
                    let w = r.w - 21;
                    rounded(Rect::new(r.x + 11, r.y + 29, w, 2), 1, LINE);
                    if ratio > 0.0 {
                        rounded(
                            Rect::new(r.x + 11, r.y + 29, (w as f64 * ratio).round() as i32, 2),
                            1,
                            row_data.agent.map_or(ACCENT, series),
                        );
                    }
                }
                3 => text(
                    &totals.price_label(),
                    Rect::new(r.x + 8, r.y, r.w - 18, r.h),
                    13,
                    FG,
                    Font::Helvetica,
                    Align::Right,
                ),
                _ => text(
                    totals.price_source(),
                    Rect::new(r.x + 10, r.y, r.w - 18, r.h),
                    11,
                    MUTED,
                    Font::Helvetica,
                    Align::Left,
                ),
            }
            draw::pop_clip();
        }
        _ => {}
    }
}

fn table_header(r: Rect, column: Option<BreakdownColumn>, state: &State) {
    let label = match column {
        None if state.view.filters.by_day => "Fecha",
        None => "Modelo / agente",
        Some(BreakdownColumn::Tokens) => "Tokens",
        Some(BreakdownColumn::Proportion) => "Proporción",
        Some(BreakdownColumn::Cost) => "Coste",
        Some(BreakdownColumn::Origin) => "Origen",
    };
    let alignment = match column {
        None | Some(BreakdownColumn::Origin) => Align::Left,
        _ => Align::Right,
    };
    let sort = state
        .active_sort()
        .filter(|sort| Some(sort.column) == column);
    let tint = if sort.is_some() { ACCENT } else { MUTED };
    let arrow_width = if column.is_some() { 15 } else { 0 };
    fill(r, BG);
    hline(r.x, r.bottom() - 1, r.w, LINE);
    let inset = if column.is_none() && r.w > 240 {
        text(
            "#",
            Rect::new(r.x + 8, r.y, 30, r.h),
            12,
            MUTED,
            Font::Helvetica,
            Align::Left,
        );
        30
    } else {
        0
    };
    text(
        label,
        Rect::new(r.x + 10 + inset, r.y, r.w - 20 - arrow_width - inset, r.h),
        12,
        tint,
        Font::HelveticaBold,
        alignment,
    );
    if column.is_some() {
        let x = r.right() - 15;
        let y = r.y + r.h / 2;
        let arrow = |edge, tip| {
            draw::draw_line(x - 3, edge, x, tip);
            draw::draw_line(x, tip, x + 3, edge);
        };
        draw::set_draw_color(color(tint));
        match sort.map(|sort| sort.descending) {
            Some(false) => arrow(y + 2, y - 2),
            Some(true) => arrow(y - 2, y + 2),
            None => {
                arrow(y - 2, y - 5);
                arrow(y + 2, y + 5);
            }
        }
    }
}
