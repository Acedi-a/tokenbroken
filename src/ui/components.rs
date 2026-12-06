use super::*;
use fltk::group::FlexType;

pub(super) struct Toolbar {
    pub(super) project: Choice,
    pub(super) agent: Choice,
    pub(super) provider: Choice,
    pub(super) provider_menu: Rc<RefCell<ProviderMenu>>,
    pub(super) model: Choice,
    pub(super) period: Choice,
    pub(super) tokens: Button,
    pub(super) cost: Button,
    pub(super) layout_button: Button,
    pub(super) map_button: Button,
    pub(super) map_group: Choice,
    pub(super) refresh: Button,
}

pub(super) fn build_toolbar(
    root: &mut Flex,
    sender: app::Sender<Message>,
    icons: &Rc<RefCell<drawing::Icons>>,
    initial: &usage::Filters,
    initial_layout: Layout,
) -> Toolbar {
    let mut toolbar = Flex::default().column();
    toolbar.set_margins(14, 8, 14, 8);
    toolbar.set_pad(8);
    let mut filter_bar = Flex::default().row();
    filter_bar.set_pad(8);
    let mut project = choice("Filtrar por el proyecto guardado en el historial");
    project.add_choice(ALL_PROJECTS);
    project.set_value(0);
    project.emit(sender, Message::Project);
    filter_bar.fixed(&project, 230);
    let mut agent = choice("Filtrar por agente");
    add_agent_choices(&mut agent, &icons.borrow());
    agent.set_value(0);
    agent.emit(sender, Message::Agent);
    filter_bar.fixed(&agent, 142);
    let mut provider = choice("Elige el proveedor para limitar la lista de modelos");
    let provider_menu = Rc::new(RefCell::new(ProviderMenu::new()));
    provider.draw({
        let menu = provider_menu.clone();
        move |choice| {
            if let Ok(mut menu) = menu.try_borrow_mut() {
                menu.draw(choice);
            }
        }
    });
    provider.add_choice(ALL_PROVIDERS);
    provider.set_value(0);
    provider.emit(sender, Message::Provider);
    filter_bar.fixed(&provider, 171);
    let mut model = choice("Filtrar por modelo");
    model.add_choice("Todos los modelos");
    model.set_value(0);
    model.emit(sender, Message::Model);
    filter_bar.end();

    let mut controls = Flex::default().row();
    controls.set_pad(8);
    let mut period = choice("Periodo del historial");
    period.add_choice("Últimas 24 h|7 días|30 días|90 días|Todo el historial|Rango personalizado…");
    set_period(&mut period, initial.period);
    period.emit(sender, Message::Period);
    controls.fixed(&period, 162);
    Frame::default();
    let metric_switch = segmented_control();
    let mut tokens = button("Tokens");
    tokens.emit(sender, Message::Metric(Metric::Tokens));
    let mut cost = button("Coste");
    cost.emit(sender, Message::Metric(Metric::Cost));
    metric_switch.end();
    controls.fixed(&metric_switch, 148);
    let mut layout_button = button("");
    components::label_layout(&mut layout_button, initial_layout);
    layout_button.emit(sender, Message::ToggleLayout);
    controls.fixed(&layout_button, 126);
    let mut map_button = button("Mapa");
    map_button.set_tooltip("Abrir el mapa de modelos");
    map_button.emit(sender, Message::ToggleMap);
    controls.fixed(&map_button, 84);
    let mut map_group = choice("Agrupar los modelos en el mapa");
    map_group.add_choice("Por proveedor|Por agente");
    map_group.set_value(0);
    map_group.emit(sender, Message::MapGroup);
    controls.fixed(&map_group, 136);
    map_group.hide();
    let mut refresh = button("Actualizar");
    refresh.set_tooltip("Volver a leer los historiales locales (Ctrl+R)");
    refresh.set_shortcut(fltk::enums::Shortcut::Ctrl | 'r');
    refresh.emit(sender, Message::Refresh);
    controls.fixed(&refresh, 98);
    controls.end();
    toolbar.end();
    root.fixed(&toolbar, TOOLBAR_HEIGHT);

    Toolbar {
        project,
        agent,
        provider,
        provider_menu,
        model,
        period,
        tokens,
        cost,
        layout_button,
        map_button,
        map_group,
        refresh,
    }
}

fn columns_dashboard_width(width: i32) -> i32 {
    width * 2 / 5
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn horizontal_layout_keeps_two_fifths_at_various_widths() {
        for width in [960, 1160, 1279, 1920, 3840] {
            let dashboard = columns_dashboard_width(width);
            assert!((dashboard * 5 - width * 2).abs() < 5);
            assert_eq!(dashboard + (width - dashboard), width);
        }
    }
}

pub(super) fn arrange_body(body: &mut Flex, dashboard: &Frame, layout: Layout) {
    let (direction, size) = match layout {
        Layout::Stacked => (FlexType::Column, (body.h() - 188).clamp(360, 424)),
        Layout::Columns => (FlexType::Row, columns_dashboard_width(body.w())),
    };
    body.set_type(direction);
    body.fixed(dashboard, size);
    body.recalc();
}

pub(super) fn label_layout(button: &mut Button, layout: Layout) {
    let (label, tooltip) = match layout {
        Layout::Stacked => ("Vista: horizontal", "Colocar el desglose a la derecha"),
        Layout::Columns => (
            "Vista: vertical",
            "Colocar el desglose debajo de las métricas",
        ),
    };
    button.set_label(label);
    button.set_tooltip(tooltip);
}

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
                let plot = drawing::plot_bounds(frame, state.borrow().view.layout);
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
                let state = state.borrow();
                let bounds = drawing::plot_bounds(frame, state.view.layout);
                if bounds.contains((app::event_x(), app::event_y()))
                    && let Some(index) =
                        bounds.bucket_at(app::event_x(), state.report.buckets.len())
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
