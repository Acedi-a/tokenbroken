use super::*;

pub(super) fn dashboard(
    state: &Rc<RefCell<State>>,
    icons: &Rc<RefCell<drawing::Icons>>,
    hover: &Rc<Cell<Option<i32>>>,
    sender: app::Sender<Message>,
) -> Frame {
    let mut dashboard = Frame::default();
    dashboard.draw({
        let state = state.clone();
        let icons = icons.clone();
        let hover = hover.clone();
        move |frame| {
            let state = state.borrow();
            let mut icons = icons.borrow_mut();
            drawing::dashboard(frame, &state, &mut icons, hover.get());
        }
    });
    dashboard.handle({
        let hover = hover.clone();
        let state = state.clone();
        move |frame, event| match event {
            Event::Move | Event::Enter => {
                let coordinates = (app::event_x(), app::event_y());
                let plot = drawing::plot_bounds(frame);
                let next = plot.contains(coordinates).then_some(coordinates.0);
                if hover.replace(next) != next {
                    frame.redraw();
                }
                true
            }
            Event::Leave => {
                hover.set(None);
                frame.redraw();
                true
            }
            Event::Push if app::event_button() == 1 => {
                let bounds = drawing::plot_bounds(frame);
                if bounds.contains((app::event_x(), app::event_y()))
                    && let Some(index) =
                        bounds.bucket_at(app::event_x(), state.borrow().report.buckets.len())
                {
                    sender.send(Message::Sessions(index));
                    true
                } else {
                    false
                }
            }
            _ => false,
        }
    });
    dashboard
}

pub(super) fn breakdown_table(
    state: &Rc<RefCell<State>>,
    icons: &Rc<RefCell<drawing::Icons>>,
    sender: app::Sender<Message>,
) -> Table {
    let mut table_wrap = Flex::default().row();
    table_wrap.set_margin(14);
    let mut table = Table::default();
    table.set_frame(FrameType::NoBox);
    table.set_color(color(BG));
    table.set_row_header(false);
    table.set_col_header(true);
    table.set_col_header_height(29);
    table.set_tooltip("Pulsa un encabezado para ordenar o un importe para ver su tarifa");
    table.set_cols(5);
    table.set_rows(0);
    table.set_row_height_all(37);
    table.end();
    table_wrap.end();
    table.draw_cell({
        let state = state.clone();
        let icons = icons.clone();
        move |table, context, row, column, x, y, width, height| {
            let mut icons = icons.borrow_mut();
            drawing::table_cell(
                table,
                context,
                row,
                column,
                drawing::Rect::new(x, y, width, height),
                &state.borrow(),
                &mut icons,
            );
        }
    });
    table.handle(move |table, event| {
        if event == Event::Resize {
            table_widths(table);
        }
        if event == Event::Push && app::event_button() == 1 {
            match table.cursor2rowcol() {
                Some((TableContext::ColHeader, _, index, _)) => {
                    if let Some(column) = breakdown_column(index) {
                        sender.send(Message::Sort(column));
                        return true;
                    }
                }
                Some((TableContext::Cell, row, 3, _)) if row >= 0 => {
                    sender.send(Message::RateDetails(row as usize));
                    return true;
                }
                _ => {}
            }
        }
        false
    });

    table
}
