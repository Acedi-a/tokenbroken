use super::*;

pub(super) fn reload_providers(
    menu: &RefCell<ProviderMenu>,
    choice: &mut Choice,
    live: &mut State,
) {
    menu.borrow_mut()
        .reload(choice, &live.records, &mut live.view.filters);
}

pub(super) fn reload_projects(choice: &mut Choice, live: &mut State) -> Vec<ProjectFilter> {
    let mut paths = usage::projects(&live.records);
    paths.sort_by_cached_key(|path| (project_name(path).to_lowercase(), path.clone()));
    let mut counts = std::collections::HashMap::new();
    for path in &paths {
        *counts.entry(project_name(path).to_owned()).or_insert(0) += 1;
    }
    let projects: Vec<_> = std::iter::once(ProjectFilter::Missing)
        .chain(paths.into_iter().map(ProjectFilter::Path))
        .collect();
    fill_choice(choice, ALL_PROJECTS, &projects, |project| match project {
        ProjectFilter::Path(path) => {
            let name = project_name(path);
            if counts[name] > 1 {
                format!("{name} · {path}")
            } else {
                name.to_owned()
            }
        }
        ProjectFilter::Missing => "Sin proyecto".to_owned(),
        ProjectFilter::All => ALL_PROJECTS.to_owned(),
    });
    let selected = projects
        .iter()
        .position(|project| *project == live.view.filters.project);
    if selected.is_none() {
        live.view.filters.project = ProjectFilter::All;
    }
    choice.set_value(selected.map_or(0, |index| index as i32 + 1));
    set_project_tooltip(choice, &live.view.filters.project);
    choice.redraw();
    projects
}

pub(super) fn project_name(path: &str) -> &str {
    Path::new(path)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(path)
}

pub(super) fn set_project_tooltip(choice: &mut Choice, project: &ProjectFilter) {
    choice.set_tooltip(match project {
        ProjectFilter::Path(path) => path,
        ProjectFilter::All => "Filtrar por el proyecto guardado en el historial",
        ProjectFilter::Missing => "Registros sin proyecto en el historial",
    });
}

pub(super) fn reload_agent_choices(choice: &mut Choice, live: &mut State) {
    reload_agents(choice, &live.records, &mut live.view.filters);
}

pub(super) fn reload_models(choice: &mut Choice, live: &mut State) -> Vec<String> {
    let names = usage::models(&live.records, &live.view.filters);
    fill_choice(choice, "Todos los modelos", &names, Clone::clone);
    let selected = live
        .view
        .filters
        .model
        .as_ref()
        .and_then(|current| names.iter().position(|key| key == current));
    if selected.is_none() {
        live.view.filters.model = None;
    }
    choice.set_value(selected.map_or(0, |index| index as i32 + 1));
    choice.redraw();
    names
}

pub(super) fn fill_choice<T>(
    choice: &mut Choice,
    all: &str,
    options: &[T],
    label: impl Fn(&T) -> String,
) {
    choice.clear();
    choice.add_choice(all);
    let mut labels = std::collections::HashSet::from([all.to_owned()]);
    for (index, key) in options.iter().enumerate() {
        // Choice parses its input as a menu. Keep provider/model identifiers flat.
        let label = label(key)
            .chars()
            .take(120)
            .collect::<String>()
            .replace('|', "¦")
            .replace(char::is_control, " ")
            .replace('\\', "\\\\")
            .replace('/', "\\/")
            .replace('&', "&&");
        let mut label = if label.starts_with('_') {
            format!("\\{label}")
        } else {
            label
        };
        while !labels.insert(label.clone()) {
            label.push_str(&format!(" ({})", index + 1));
        }
        choice.add_choice(&label);
    }
}

pub(super) const PERIOD_CHOICES: &str =
    "Últimas 24 h|7 días|30 días|90 días|Todo el historial|Rango personalizado…";

pub(super) fn period_from_choice(value: i32, custom: Option<Period>, previous: Period) -> Period {
    match value {
        0 => Period::Hours24,
        1 => Period::Days7,
        3 => Period::Days90,
        4 => Period::All,
        5 => custom.unwrap_or(previous),
        _ => Period::Days30,
    }
}

pub(super) fn period_index(period: Period) -> i32 {
    match period {
        Period::Hours24 => 0,
        Period::Days7 => 1,
        Period::Days30 => 2,
        Period::Days90 => 3,
        Period::All => 4,
        Period::Custom(_, _) => 5,
    }
}

pub(super) fn set_period(choice: &mut Choice, period: Period) {
    choice.set_value(period_index(period));
    let tooltip = match period {
        Period::Custom(from, to) => {
            format!("{} a {}", from.format("%d/%m/%Y"), to.format("%d/%m/%Y"))
        }
        _ => "Periodo del historial".to_owned(),
    };
    choice.set_tooltip(&tooltip);
}

pub(super) fn custom_dates(before: Period) -> Option<Period> {
    let today = Local::now().date_naive();
    let (from, to) = if let Period::Custom(from, to) = before {
        (from, to)
    } else {
        (today - chrono::Days::new(29), today)
    };
    let default = format!("{from} a {to}");
    let value = dialog::input_default("Rango de fechas (AAAA-MM-DD a AAAA-MM-DD)", &default)?;
    let dates = value.split_once(" a ").and_then(|(from, to)| {
        Some((
            NaiveDate::parse_from_str(from.trim(), "%Y-%m-%d").ok()?,
            NaiveDate::parse_from_str(to.trim(), "%Y-%m-%d").ok()?,
        ))
    });
    if let Some(period) = dates.and_then(|(from, to)| Period::custom(from, to)) {
        return Some(period);
    }
    dialog::alert_default(
        "Escribe dos fechas válidas en orden. Por ejemplo: 2026-09-01 a 2026-11-27.",
    );
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn period_choices_round_trip() {
        for period in [
            Period::Hours24,
            Period::Days7,
            Period::Days30,
            Period::Days90,
            Period::All,
        ] {
            assert_eq!(
                period_from_choice(period_index(period), None, Period::Days30),
                period
            );
        }
        let custom = Period::custom(
            NaiveDate::from_ymd_opt(2026, 1, 1).unwrap(),
            NaiveDate::from_ymd_opt(2026, 1, 31).unwrap(),
        )
        .unwrap();
        assert_eq!(
            period_from_choice(period_index(custom), Some(custom), Period::Days30),
            custom
        );
        assert_eq!(period_from_choice(5, None, Period::Days7), Period::Days7);
    }
}
