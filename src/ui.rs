mod components;
mod controls;
mod details;
mod drawing;
mod filters;
mod graph;
mod icon_menu;
mod storage;

use controls::*;
use filters::*;

use crate::history::{self, History};
use crate::usage::{
    self, Agent, BreakdownColumn, BreakdownSort, Metric, Period, Pricing, ProjectFilter, Record,
    Report,
};
use chrono::{Local, NaiveDate};
use fltk::{
    app,
    button::Button,
    dialog,
    enums::{Align, Color, Event, Font, FrameType},
    frame::Frame,
    group::Flex,
    image::SvgImage,
    menu::Choice,
    prelude::*,
    table::{Table, TableContext},
    window::Window,
};
use icon_menu::{ALL_PROVIDERS, ProviderMenu, add_agent_choices, reload_agents};
use std::cell::{Cell, RefCell};
use std::path::Path;
use std::rc::Rc;
use std::thread;
use storage::{Layout, View};

const BG: u32 = 0x060606;
const BAR: u32 = 0x0b0b0b;
const PANEL: u32 = 0x101010;
const SURFACE: u32 = 0x151515;
const LINE: u32 = 0x242424;
const FG: u32 = 0xf3f3f3;
const MUTED: u32 = 0xa5a5a5;
const ACCENT: u32 = 0x89d8c2;
const APP_ID: &str = "app.tokenbroken.Tokenbroken";
const TOOLBAR_HEIGHT: i32 = 92;
const ALL_PROJECTS: &str = "Todos los proyectos";

#[derive(Clone)]
enum Message {
    Refresh,
    Project,
    Agent,
    Provider,
    Model,
    Period,
    Metric(Metric),
    ToggleLayout,
    ToggleMap,
    MapGroup,
    Breakdown(bool),
    Sort(BreakdownColumn),
    Unpriced,
    RateDetails(usize),
    Sessions(usize),
    Export,
}

struct State {
    view: View,
    pricing: Pricing,
    records: Vec<Record>,
    report: Report,
    error: String,
    loading: bool,
    warnings: usize,
    uncached: bool,
    unsaved: bool,
}

impl State {
    fn update(&mut self) {
        self.report = usage::summarize(
            &self.records,
            &self.view.filters,
            &self.pricing,
            Local::now(),
        );
        if let Some(sort) = self.view.sort {
            self.report.sort_breakdown(sort, self.view.filters.metric);
        }
    }

    fn pricing_dialog(&self, index: usize) -> Option<Window> {
        let row = self.report.row_labels.get(index)?;
        let groups =
            self.report
                .rate_details(row, &self.records, &self.view.filters, &self.pricing);
        Some(details::pricing(&row.name, row.totals, &groups))
    }

    fn sessions_dialog(&self, index: usize) -> Option<Window> {
        let title = self.report.bucket_title(index)?;
        let rows =
            self.report
                .bucket_sessions(index, &self.records, &self.view.filters, &self.pricing);
        Some(details::sessions(&title, rows, self.view.filters.metric))
    }

    fn active_sort(&self) -> Option<BreakdownSort> {
        self.view.sort.or_else(|| {
            (!self.view.filters.by_day).then(|| BreakdownSort::for_metric(self.view.filters.metric))
        })
    }

    fn sort_by(&mut self, column: BreakdownColumn) {
        let descending = match self.active_sort() {
            Some(sort) if sort.column == column => !sort.descending,
            _ => column != BreakdownColumn::Origin,
        };
        let sort = BreakdownSort { column, descending };
        self.view.sort = Some(sort);
        self.report.sort_breakdown(sort, self.view.filters.metric);
    }
}

// FLTK's sender crosses threads. Send the result over std's channel and wake the GUI.
fn scan_async(sender: std::sync::mpsc::Sender<Result<History, String>>) {
    thread::spawn(move || {
        let result = history::scan().map_err(|error| format!("{error:#}"));
        let _ = sender.send(result);
        app::awake();
    });
}

pub fn run() -> anyhow::Result<()> {
    let application = app::App::default().with_scheme(app::Scheme::Gtk);
    let (r, g, b) = color(BG).to_rgb();
    app::background(r, g, b);
    let (r, g, b) = color(SURFACE).to_rgb();
    app::background2(r, g, b);
    let (r, g, b) = color(FG).to_rgb();
    app::foreground(r, g, b);
    // Cairo/Pango uses a style suffix, Xft uses a prefix.
    if app::get_font(Font::HelveticaBold).ends_with(" Bold") {
        Font::set_font(Font::Helvetica, "Adwaita Sans,Inter,sans-serif");
        Font::set_font(Font::HelveticaBold, "Adwaita Sans,Inter,sans-serif Bold");
        Font::set_font(Font::Courier, "Adwaita Mono,monospace");
    } else {
        Font::set_font(Font::Helvetica, " Adwaita Sans");
        Font::set_font(Font::HelveticaBold, "BAdwaita Sans");
        Font::set_font(Font::Courier, " Adwaita Mono");
    }
    app::set_frame_type_cb(FrameType::RFlatBox, drawing::control_box, 1, 1, 2, 2);
    app::set_visible_focus(true);
    app::set_menu_linespacing(7);
    let (sender, receiver) = app::channel::<Message>();
    let (result_sender, result_receiver) = std::sync::mpsc::channel();
    let config_path = storage::config_path();
    let view = View::load(config_path.as_deref());
    let initial = view.filters.clone();
    let initial_layout = view.layout;
    let state = Rc::new(RefCell::new(State {
        view,
        pricing: Pricing::bundled(),
        records: Vec::new(),
        report: Report::default(),
        error: String::new(),
        loading: true,
        warnings: 0,
        uncached: false,
        unsaved: false,
    }));
    let icons = Rc::new(RefCell::new(drawing::Icons::new()));
    let hover = Rc::new(Cell::new(None));

    let mut window = Window::default()
        .with_size(1160, 850)
        .with_label("Tokenbroken");
    window.set_xclass(APP_ID);
    let mut app_icon = SvgImage::from_data(include_str!("../assets/tokenbroken.svg"))?;
    app_icon.normalize();
    window.set_icon(Some(app_icon.to_rgb()?));
    app_icon.scale(32, 32, true, true);
    let mut root = Flex::default_fill().column();
    root.set_frame(FrameType::FlatBox);
    root.set_pad(0);
    root.set_color(color(BG));
    let mut header = Frame::default();
    header.draw(move |frame| {
        drawing::header(frame.x(), frame.y(), frame.w(), frame.h(), &mut app_icon);
    });
    root.fixed(&header, 58);

    let components::Toolbar {
        mut project,
        mut agent,
        mut provider,
        provider_menu,
        mut model,
        mut period,
        mut tokens,
        mut cost,
        mut layout_button,
        mut map_button,
        mut map_group,
        mut refresh,
    } = components::build_toolbar(&mut root, sender, &icons, &initial, initial_layout);

    let pages = Flex::default().column();
    let mut body = Flex::default().column();
    // Clear the gaps left by the previous orientation, including table margins.
    body.set_frame(FrameType::FlatBox);
    body.set_color(color(BG));
    body.set_pad(0);
    let mut dashboard = components::dashboard(&state, &icons, &hover, sender);
    let mut breakdown = Flex::default().column();
    let mut table_bar = Flex::default().row();
    table_bar.set_margins(14, 0, 14, 8);
    table_bar.set_pad(7);
    let mut detail = Frame::default().with_label("Desglose");
    detail.set_align(Align::Left | Align::Inside);
    detail.set_label_color(color(FG));
    detail.set_label_font(Font::HelveticaBold);
    detail.set_label_size(15);
    let mut export = button("Exportar CSV");
    export.set_tooltip("Guardar el desglose con los filtros y el orden actuales");
    export.emit(sender, Message::Export);
    table_bar.fixed(&export, 115);
    let mut unpriced = button("Sin tarifa");
    unpriced.set_tooltip("Mostrar solo registros sin coste guardado ni tarifa aplicable");
    unpriced.emit(sender, Message::Unpriced);
    table_bar.fixed(&unpriced, 94);
    let breakdown_switch = segmented_control();
    let mut by_model = button("Modelo");
    by_model.emit(sender, Message::Breakdown(false));
    let mut by_day = button("Día");
    by_day.emit(sender, Message::Breakdown(true));
    breakdown_switch.end();
    table_bar.fixed(&breakdown_switch, 163);
    table_bar.end();
    breakdown.fixed(&table_bar, 42);
    let mut table = components::breakdown_table(&state, &icons, sender);
    breakdown.end();
    body.end();
    let by_agent = Rc::new(Cell::new(false));
    let mut map = graph::widget(&state, &by_agent);
    map.hide();
    pages.end();

    let mut status = Frame::default();
    status.set_align(Align::Left | Align::Inside);
    status.set_label_color(color(MUTED));
    status.set_label_size(12);
    status.set_frame(FrameType::FlatBox);
    status.set_color(color(BAR));
    root.fixed(&status, 30);
    root.end();
    window.end();
    window.resizable(&root);
    window.size_range(960, 692, 0, 0);
    root.recalc();
    components::arrange_body(&mut body, &dashboard, initial_layout);
    window.resize_callback({
        let mut body = body.clone();
        let dashboard = dashboard.clone();
        let mut table = table.clone();
        let state = state.clone();
        move |_, _, _, _, _| {
            components::arrange_body(&mut body, &dashboard, state.borrow().view.layout);
            table_widths(&mut table);
        }
    });
    window.show();
    table_widths(&mut table);

    select_button(&mut tokens, initial.metric == Metric::Tokens);
    select_button(&mut cost, initial.metric == Metric::Cost);
    select_button(&mut by_model, !initial.by_day);
    select_button(&mut by_day, initial.by_day);
    select_button(&mut unpriced, initial.unpriced_only);
    status.set_label("    Leyendo historial local…");
    refresh.deactivate();
    project.deactivate();
    agent.deactivate();
    provider.deactivate();
    model.deactivate();
    export.deactivate();
    let mut project_options = Vec::new();
    let mut model_names = Vec::new();
    scan_async(result_sender.clone());
    while application.wait() {
        if let Ok(result) = result_receiver.try_recv() {
            let mut live = state.borrow_mut();
            live.loading = false;
            match result {
                Ok(history) => {
                    live.records = history.records;
                    live.warnings = history.unreadable;
                    live.uncached = !history.cached;
                    live.error.clear();
                    project_options = reload_projects(&mut project, &mut live);
                    reload_agent_choices(&mut agent, &mut live);
                    reload_providers(&provider_menu, &mut provider, &mut live);
                    model_names = reload_models(&mut model, &mut live);
                    project.activate();
                    agent.activate();
                    provider.activate();
                    model.activate();
                    export.activate();
                }
                Err(error) => {
                    live.error = error;
                    project.activate();
                    agent.activate();
                    provider.activate();
                    model.activate();
                }
            }
            live.update();
            drop(live);
            repaint(&state.borrow(), &mut dashboard, &mut table, &mut status);
            refresh.activate();
            map.redraw();
        }
        if let Some(message) = receiver.recv() {
            match message {
                Message::ToggleMap => {
                    if map.visible() {
                        map.hide();
                        map_group.hide();
                        body.show();
                        layout_button.activate();
                        map_button.set_label("Mapa");
                    } else {
                        body.hide();
                        map.show();
                        map_group.show();
                        layout_button.deactivate();
                        map_button.set_label("Panel");
                    }
                    root.recalc();
                    pages.recalc();
                    components::arrange_body(&mut body, &dashboard, state.borrow().view.layout);
                    table_widths(&mut table);
                    window.redraw();
                    continue;
                }
                Message::MapGroup => {
                    by_agent.set(map_group.value() == 1);
                    map.redraw();
                    continue;
                }
                _ => {}
            }
            let custom = if matches!(message, Message::Period) && period.value() == 5 {
                let previous = state.borrow().view.filters.period;
                custom_dates(previous)
            } else {
                None
            };
            let mut live = state.borrow_mut();
            let previous = live.view.clone();
            let sorting = matches!(message, Message::Sort(_));
            let layout_changed = matches!(message, Message::ToggleLayout);
            match message {
                Message::Refresh if !live.loading => {
                    live.loading = true;
                    refresh.deactivate();
                    scan_async(result_sender.clone());
                }
                Message::Refresh | Message::ToggleMap | Message::MapGroup => {}
                Message::Project => {
                    live.view.filters.project =
                        selected_option(&project, &project_options).unwrap_or_default();
                    set_project_tooltip(&mut project, &live.view.filters.project);
                    reload_agent_choices(&mut agent, &mut live);
                    reload_providers(&provider_menu, &mut provider, &mut live);
                    model_names = reload_models(&mut model, &mut live);
                }
                Message::Agent => {
                    live.view.filters.agent = usize::try_from(agent.value() - 1)
                        .ok()
                        .and_then(|index| Agent::ALL.get(index).copied());
                    reload_providers(&provider_menu, &mut provider, &mut live);
                    model_names = reload_models(&mut model, &mut live);
                }
                Message::Provider => {
                    live.view.filters.provider = provider_menu
                        .borrow()
                        .selected(provider.value())
                        .map(str::to_owned);
                    model_names = reload_models(&mut model, &mut live);
                }
                Message::Model => {
                    live.view.filters.model = selected_option(&model, &model_names);
                }
                Message::Period => {
                    let before = live.view.filters.period;
                    live.view.filters.period = period_from_choice(period.value(), custom, before);
                    set_period(&mut period, live.view.filters.period);
                }
                Message::Metric(metric) => {
                    live.view.filters.metric = metric;
                    select_button(&mut tokens, metric == Metric::Tokens);
                    select_button(&mut cost, metric == Metric::Cost);
                }
                Message::ToggleLayout => {
                    live.view.layout = match live.view.layout {
                        Layout::Stacked => Layout::Columns,
                        Layout::Columns => Layout::Stacked,
                    };
                }
                Message::Breakdown(daily) => {
                    live.view.filters.by_day = daily;
                    select_button(&mut by_model, !daily);
                    select_button(&mut by_day, daily);
                }
                Message::Unpriced => {
                    live.view.filters.unpriced_only = !live.view.filters.unpriced_only;
                    select_button(&mut unpriced, live.view.filters.unpriced_only);
                }
                Message::RateDetails(index) => {
                    let Some(dialog) = live.pricing_dialog(index) else {
                        continue;
                    };
                    drop(live);
                    details::show(dialog);
                    continue;
                }
                Message::Sessions(index) => {
                    let Some(dialog) = live.sessions_dialog(index) else {
                        continue;
                    };
                    drop(live);
                    details::show(dialog);
                    continue;
                }
                Message::Export => {
                    let csv = storage::breakdown_csv(&live.report, &live.view.filters);
                    drop(live);
                    match storage::save_csv(&csv) {
                        Ok(Some(path)) => {
                            status.set_label(&format!("    CSV guardado en {}", path.display()))
                        }
                        Ok(None) => {}
                        Err(error) => dialog::alert_default(&format!("{error:#}")),
                    }
                    continue;
                }
                Message::Sort(column) => live.sort_by(column),
            }
            if live.view != previous {
                live.unsaved = if let Err(error) = live.view.save(config_path.as_deref()) {
                    eprintln!("Tokenbroken · Preferencias · {error:#}");
                    true
                } else {
                    false
                };
            }
            if layout_changed {
                let layout = live.view.layout;
                drop(live);
                hover.set(None);
                components::label_layout(&mut layout_button, layout);
                components::arrange_body(&mut body, &dashboard, layout);
                window.redraw();
                table_widths(&mut table);
                repaint(&state.borrow(), &mut dashboard, &mut table, &mut status);
                continue;
            }
            if sorting {
                if table.rows() > 0 {
                    table.set_row_position(0);
                }
            } else {
                live.update();
            }
            drop(live);
            repaint(&state.borrow(), &mut dashboard, &mut table, &mut status);
            map.redraw();
        }
    }
    Ok(())
}

fn repaint(state: &State, dashboard: &mut Frame, table: &mut Table, status: &mut Frame) {
    dashboard.redraw();
    table.set_rows(i32::try_from(state.report.row_labels.len()).unwrap_or(i32::MAX));
    table.set_row_height_all(42);
    table.redraw();
    let label = if state.loading {
        "Leyendo historial local…".into()
    } else if !state.error.is_empty() {
        format!("Error al leer el historial: {}", state.error)
    } else if state.records.is_empty() {
        "No se encontraron registros de uso en los directorios locales.".into()
    } else {
        let mut status = format!("{} registros locales · Costes en USD", state.records.len());
        if state.report.total.unpriced > 0 {
            status.push_str(&format!(
                " · {} registros sin tarifa en este periodo",
                state.report.total.unpriced
            ));
        }
        if state.warnings > 0 {
            status.push_str(&format!(" · {} archivos con errores", state.warnings));
        }
        if state.uncached {
            status.push_str(" · Índice local no disponible");
        }
        if state.unsaved {
            status.push_str(" · No se pudo guardar la vista");
        }
        status
    };
    status.set_label(&format!("    {label}"));
}

fn color(rgb: u32) -> Color {
    Color::from_hex(rgb)
}
