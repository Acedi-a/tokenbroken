use crate::usage::{BreakdownSort, Filters, Period, Report, provider_label};
use anyhow::{Context, Result};
use fltk::dialog::{FileDialogAction, FileDialogOptions, FileDialogType, NativeFileChooser};
use serde::{Deserialize, Serialize};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Layout {
    #[default]
    Stacked,
    Columns,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct View {
    pub filters: Filters,
    pub sort: Option<BreakdownSort>,
    pub layout: Layout,
}

pub(super) fn config_path() -> Option<PathBuf> {
    let root = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| std::env::home_dir().map(|home| home.join(".config")))?;
    Some(root.join("tokenbroken/view.json"))
}

impl View {
    pub fn load(path: Option<&Path>) -> Self {
        let mut view: Self = path
            .and_then(|path| fs::read(path).ok())
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        if let Period::Custom(from, to) = view.filters.period
            && Period::custom(from, to).is_none()
        {
            view.filters.period = Period::default();
        }
        view
    }

    pub fn save(&self, path: Option<&Path>) -> Result<()> {
        let path = path.context("No se encontró el directorio de configuración")?;
        fs::create_dir_all(path.parent().context("Ruta de configuración inválida")?)?;
        write_atomic(path, &serde_json::to_vec_pretty(self)?)?;
        Ok(())
    }
}

pub(super) fn save_csv(csv: &str) -> Result<Option<PathBuf>> {
    let mut chooser = NativeFileChooser::new(FileDialogType::BrowseSaveFile);
    chooser.set_title("Exportar desglose a CSV");
    chooser.set_filter("Archivo CSV\t*.csv");
    chooser.set_option(FileDialogOptions::SaveAsConfirm);
    chooser.set_preset_file("tokenbroken-desglose.csv");
    if matches!(chooser.try_show()?, FileDialogAction::Cancelled) {
        return Ok(None);
    }
    let path = chooser.filename();
    write_atomic(&path, csv.as_bytes()).context("No se pudo escribir el archivo CSV")?;
    Ok(Some(path))
}

pub(super) fn breakdown_csv(report: &Report, filters: &Filters) -> String {
    let mut csv = String::new();
    let headers: &[_] = if filters.by_day {
        &["Fecha", "Tokens", "Proporción (%)", "Coste (USD)", "Origen"]
    } else {
        &[
            "Modelo",
            "Agente",
            "Proveedor",
            "Tokens",
            "Proporción (%)",
            "Coste (USD)",
            "Origen",
        ]
    };
    csv_row(&mut csv, headers.iter().copied());
    for row in &report.row_labels {
        let date = row.date.map(|date| date.format("%Y-%m-%d").to_string());
        let tokens = row.totals.tokens.total().to_string();
        let share = format!(
            "{:.1}",
            report.proportion(row.totals, filters.metric) * 100.0
        );
        let cost = row
            .totals
            .cost()
            .map(|cost| cost.to_string())
            .unwrap_or_default();
        let metrics = [tokens.as_str(), &share, &cost, row.totals.price_source()];
        if let Some(date) = &date {
            csv_row(&mut csv, [date.as_str()].into_iter().chain(metrics));
        } else {
            let data = [
                row.name.as_str(),
                row.agent.map_or("", |agent| agent.label()),
                row.provider.as_deref().map_or("", provider_label),
            ];
            csv_row(&mut csv, data.into_iter().chain(metrics));
        }
    }
    csv
}

fn csv_row<'a>(csv: &mut String, fields: impl IntoIterator<Item = &'a str>) {
    for (index, field) in fields.into_iter().enumerate() {
        if index > 0 {
            csv.push(',');
        }
        let quote = field.contains([',', '"', '\r', '\n']);
        if quote {
            csv.push('"');
        }
        // Agent-supplied names are text, including when opened by a spreadsheet.
        if field.trim_start().starts_with(['=', '+', '-', '@']) {
            csv.push('\'');
        }
        for character in field.chars() {
            if character == '"' {
                csv.push('"');
            }
            csv.push(character);
        }
        if quote {
            csv.push('"');
        }
    }
    csv.push_str("\r\n");
}

fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let temporary = path.with_file_name(format!(
        ".tokenbroken-{}-{timestamp}.tmp",
        std::process::id()
    ));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&temporary)?;
    let result = (|| {
        file.write_all(bytes)?;
        file.sync_all()?;
        fs::rename(&temporary, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::usage::{
        Agent, BreakdownColumn, Metric, Pricing, ProjectFilter, Record, Tokens, summarize,
    };
    use chrono::{Local, NaiveDate};

    #[test]
    fn saved_view_restores_a_custom_period_filters_and_sort() {
        let from = NaiveDate::from_ymd_opt(2026, 11, 1).unwrap();
        let to = NaiveDate::from_ymd_opt(2026, 11, 25).unwrap();
        let view = View {
            filters: Filters {
                project: ProjectFilter::Path("/work/one/project".into()),
                agent: Some(Agent::Pi),
                provider: Some("openai".into()),
                model: Some("gpt-6.2-sol".into()),
                period: Period::Custom(from, to),
                metric: Metric::Cost,
                by_day: true,
                unpriced_only: true,
            },
            layout: Layout::Columns,
            sort: Some(BreakdownSort {
                column: BreakdownColumn::Origin,
                descending: true,
            }),
        };
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let directory = std::env::temp_dir().join(format!(
            "tokenbroken-view-{}-{timestamp}",
            std::process::id()
        ));
        let path = directory.join("view.json");
        assert_eq!(View::load(Some(&path)), View::default());
        view.save(Some(&path)).unwrap();
        assert_eq!(View::load(Some(&path)), view);

        let mut invalid = view.clone();
        invalid.filters.period = Period::Custom(to, from);
        invalid.save(Some(&path)).unwrap();
        let mut recovered = view;
        recovered.filters.period = Period::default();
        assert_eq!(View::load(Some(&path)), recovered);
        fs::remove_file(path).unwrap();
        fs::remove_dir(directory).unwrap();
    }

    #[test]
    fn csv_preserves_the_current_order_and_distinguishes_zero_from_unknown() {
        let now = Local::now();
        let record = |name: &str, input, reported| {
            let mut row = Record::new(
                Agent::Pi,
                now.timestamp_millis(),
                name,
                name,
                name.into(),
                Tokens {
                    input,
                    ..Tokens::default()
                },
            );
            row.reported = reported;
            row
        };
        let records = [
            record("other/unknown", 90, None),
            record("foo/nombre, \"demo\"", 10, Some(0.0)),
        ];
        let pricing = Pricing::bundled();
        let mut filters = Filters::default();
        let mut report = summarize(&records, &filters, &pricing, now);
        report.sort_breakdown(
            BreakdownSort {
                column: BreakdownColumn::Tokens,
                descending: false,
            },
            filters.metric,
        );

        let csv = breakdown_csv(&report, &filters);
        assert_eq!(
            csv,
            "Modelo,Agente,Proveedor,Tokens,Proporción (%),Coste (USD),Origen\r\n\
            \"foo/nombre, \"\"demo\"\"\",Pi,foo,10,10.0,0,Registrado\r\n\
            other/unknown,Pi,other,90,90.0,,Sin tarifa\r\n"
        );

        filters.by_day = true;
        filters.unpriced_only = true;
        let report = summarize(&records, &filters, &pricing, now);
        assert_eq!(
            breakdown_csv(&report, &filters),
            format!(
                "Fecha,Tokens,Proporción (%),Coste (USD),Origen\r\n{},90,100.0,,Sin tarifa\r\n",
                now.format("%Y-%m-%d")
            )
        );
    }
}
