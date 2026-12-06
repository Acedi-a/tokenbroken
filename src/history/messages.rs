use super::*;

pub(super) fn messages(path: &Path, format: Format) -> Result<Vec<Record>> {
    read_messages(BufReader::new(File::open(path)?), stem(path), format)
}

pub(super) fn read_messages(
    reader: impl BufRead,
    mut session: String,
    format: Format,
) -> Result<Vec<Record>> {
    let mut result = Vec::new();
    let mut project = None;
    read_json_lines(reader, &[b"session", b"usage"], |row| {
        if text(&row["type"]) == "session" {
            if let Some(id) = from_first(&[&row["id"], &row["sessionId"]]) {
                session = id.into();
            }
            project = from_first(&[&row["cwd"], &row["projectPath"]]).map(Arc::from);
            return;
        }
        let message = &row["message"];
        let Some(timestamp) = time(&row["timestamp"]) else {
            return;
        };
        let (agent, source, usage) = if format == Format::Omp {
            // OMP writes auxiliary calls separately from conversation replies.
            let source = match text(&row["type"]) {
                "message" if text(&message["role"]) == "assistant" => message,
                "model_usage" => &row,
                _ => return,
            };
            if !source["usage"].is_object() {
                return;
            }
            (Agent::Omp, source, &source["usage"])
        } else if format == Format::Pi {
            let source = if message["usage"].is_object() {
                message
            } else {
                &row
            };
            if !source["usage"].is_object() {
                return;
            }
            (Agent::Pi, source, &source["usage"])
        } else {
            if !matches!(text(&message["role"]), "assistant" | "") || !row["usage"].is_object() {
                return;
            }
            (Agent::CommandCode, &row, &row["usage"])
        };
        let model = from_first(&[&source["responseModel"], &source["model"], &row["model"]])
            .unwrap_or("Desconocido");
        let provider = text(&source["provider"]);
        let model = if !provider.is_empty() && !model.contains('/') {
            format!("{provider}/{model}")
        } else {
            model.into()
        };
        let pi_usage = matches!(agent, Agent::Pi | Agent::Omp);
        let tokens = if pi_usage {
            Tokens {
                input: count(&usage["input"]),
                read: count(&usage["cacheRead"]),
                write: count(&usage["cacheWrite"]),
                output: count(&usage["output"]),
            }
        } else {
            let read = count(&usage["cacheReadTokens"]);
            let write = count(&usage["cacheWriteTokens"]);
            Tokens {
                input: count(&usage["inputTokens"]).saturating_sub(read + write),
                read,
                write,
                output: count(&usage["outputTokens"]),
            }
        };
        if tokens.total() == 0 {
            return;
        }
        let id = if let Some(id) = from_first(&[&message["meta"]["messageId"]]) {
            format!("response:{id}")
        } else {
            format!(
                "{}:{timestamp}:{model}:{}",
                text(&row["id"]),
                tokens.total()
            )
        };
        let mut record = Record::new(agent, timestamp, &session, &model, id, tokens);
        record.project = project
            .clone()
            .or_else(|| from_first(&[&row["cwd"], &row["projectPath"]]).map(Arc::from));
        if agent == Agent::Omp && !provider.is_empty() {
            record.source_provider = Some(provider.into());
        }
        record.reported = if pi_usage {
            money(&usage["cost"]["total"]).filter(|cost| *cost > 0.0)
        } else {
            money(&usage["costUsd"]).or_else(|| money(&row["costUsd"]))
        };
        if pi_usage && let Some(total) = record.reported {
            let cost = &usage["cost"];
            if let [Some(input), Some(output), Some(read), Some(write)] =
                ["input", "output", "cacheRead", "cacheWrite"].map(|name| money(&cost[name]))
                && (input + output + read + write - total).abs() <= 1e-8
            {
                record.reported_parts = Some([input, output, read, write]);
            }
        }
        result.push(record);
    })?;
    Ok(result)
}
