mod history;
mod ui;
mod usage;

use anyhow::{Result, bail};
use chrono::Local;
use usage::{Agent, Filters, Period, Pricing, compact, summarize};

fn main() -> Result<()> {
    match std::env::args().nth(1).as_deref() {
        None => ui::run(),
        Some("--summary") => summary(),
        Some("--version") => {
            println!("Tokenbroken {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        Some("--help" | "-h") => {
            println!(
                "Tokenbroken\n  tokenbroken             Abrir el panel\n  tokenbroken --summary   Resumir todo el historial local\n  tokenbroken --version   Mostrar la versión"
            );
            Ok(())
        }
        Some(other) => bail!("Opción desconocida: {other}"),
    }
}

fn summary() -> Result<()> {
    let history = history::scan()?;
    let pricing = Pricing::bundled();
    let filters = Filters {
        period: Period::All,
        ..Filters::default()
    };
    let report = summarize(&history.records, &filters, &pricing, Local::now());
    println!(
        "{} tokens · {} sesiones · {}",
        compact(report.total.tokens.total()),
        report.sessions,
        report.total.price_label()
    );
    for agent in Agent::ALL {
        if let Some(row) = report.agents.iter().find(|row| row.agent == agent) {
            println!(
                "{:<14} {:>10}  {:>4} sesiones  {:>12}  {}",
                agent.label(),
                compact(row.totals.tokens.total()),
                row.sessions,
                row.totals.price_label(),
                row.totals.price_source()
            );
        }
    }
    println!(
        "Archivos leídos: {} · reutilizados: {} · con errores: {}",
        history.parsed_files, history.reused_files, history.unreadable
    );
    Ok(())
}
