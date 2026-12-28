use super::*;

pub(super) fn codex(reader: impl BufRead, file_id: &str) -> Result<Vec<Record>> {
    let mut events = Vec::new();
    let mut session = file_id.to_owned();
    let mut has_header = false;
    let mut fork_at = None;
    let mut model = String::new();
    let mut provider = None;
    let mut project = None;
    let mut cumulative = None;
    let mut prior_last = None;
    let mut speed = Speed::Standard;
    let mut ledger = false;
    let mut ledger_ids = HashSet::new();
    let mut pending = Vec::new();
    read_json_lines(
        reader,
        &[
            b"session_meta",
            b"turn_context",
            b"token_usage_record",
            b"token_count",
            b"thread_settings_applied",
        ],
        |row| {
            let payload = &row["payload"];
            let timestamp = time(&row["timestamp"]);
            match text(&row["type"]) {
                "session_meta" if !has_header => {
                    has_header = true;
                    provider = from_first(&[&payload["model_provider"]]).map(str::to_owned);
                    project = from_first(&[&payload["cwd"]]).map(Arc::from);
                    if let Some(id) = from_first(&[&payload["id"], &payload["session_id"]]) {
                        session = id.into();
                    }
                    if !text(&payload["forked_from_id"]).is_empty()
                        || !text(&payload["forked_from_thread_id"]).is_empty()
                    {
                        fork_at = timestamp;
                    }
                    return;
                }
                "turn_context" => {
                    if let Some(id) = from_first(&[&payload["model"]]) {
                        model = id.into();
                    }
                    if let Some(value) = from_first(&[&payload["model_provider"]]) {
                        provider = Some(value.into());
                    }
                    if let Some(cwd) = from_first(&[&payload["cwd"]]) {
                        project = Some(Arc::from(cwd));
                    }
                    ledger = false;
                    return;
                }
                _ => {}
            }
            if text(&payload["type"]) == "thread_settings_applied" {
                speed = match text(&payload["thread_settings"]["service_tier"]) {
                    "fast" | "priority" => Speed::Priority,
                    "ultrafast" => Speed::Ultrafast,
                    _ => Speed::Standard,
                };
                return;
            }
            let Some(timestamp) = timestamp else {
                return;
            };
            if model.is_empty() {
                return;
            }
            if text(&row["type"]) == "token_usage_record"
                && let Some(tokens) = codex_tokens(&payload["usage"])
            {
                if fork_at.is_some_and(|start| timestamp < start) || tokens.total() == 0 {
                    return;
                }
                let response = text(&payload["response_id"]);
                let mut record = Record::new(
                    Agent::Codex,
                    timestamp,
                    &session,
                    &model,
                    if response.is_empty() {
                        format!("{session}:{timestamp}:{}", tokens.total())
                    } else {
                        format!("response:{response}")
                    },
                    tokens,
                );
                record.speed = speed;
                record.source_provider = provider.clone();
                record.project = project.clone();
                if response.is_empty() {
                    pending.push(record);
                } else if ledger_ids.insert(response.to_owned()) {
                    // A response ID gives request-level accounting. Later snapshots for this turn are redundant.
                    events.append(&mut pending);
                    events.push(record);
                    ledger = true;
                }
                return;
            }
            if text(&payload["type"]) != "token_count" {
                return;
            }
            let info = &payload["info"];
            let total = codex_tokens(&info["total_token_usage"]);
            let last = codex_tokens(&info["last_token_usage"]);
            let previous = cumulative;
            if total.is_some() {
                cumulative = total;
            }
            let Some(last) = last else {
                return;
            };
            if ledger || fork_at.is_some_and(|start| timestamp < start) || last.total() == 0 {
                pending.clear();
                return;
            }
            if total.is_some() && total == previous || total.is_none() && prior_last == Some(last) {
                return;
            }
            if let (Some(total), Some(previous)) = (total, previous)
                && let Some(delta) = total.delta(previous)
                && delta != last
            {
                let mut uncovered = last;
                for record in &pending {
                    uncovered.merge(record.tokens);
                }
                if delta != uncovered {
                    return;
                }
                events.append(&mut pending);
            }
            pending.clear();
            prior_last = Some(last);
            let id = format!(
                "{session}:{timestamp}:{}:{}",
                last.total(),
                total.map_or(0, Tokens::total)
            );
            let mut record = Record::new(Agent::Codex, timestamp, &session, &model, id, last);
            record.speed = speed;
            record.source_provider = provider.clone();
            record.project = project.clone();
            events.push(record);
        },
    )?;
    events.append(&mut pending);
    Ok(events)
}

fn codex_tokens(value: &Value) -> Option<Tokens> {
    let input = value["input_tokens"].as_u64()?;
    let output = value["output_tokens"].as_u64()?;
    let read = count(&value["cached_input_tokens"]);
    let write = count(&value["cache_write_input_tokens"]);
    Some(Tokens {
        input: input.checked_sub(read.checked_add(write)?)?,
        read,
        write,
        output,
    })
}

pub(super) fn codex_file(path: &Path) -> Result<Vec<Record>> {
    let session = stem(path);
    if path.extension().is_some_and(|extension| extension == "zst") {
        let mut decoder = Command::new("zstd")
            .args(["-dcq", "--"])
            .arg(path)
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .context("Se necesita zstd para leer las sesiones comprimidas de Codex")?;
        let stdout = decoder
            .stdout
            .take()
            .context("No se pudo leer la salida de zstd")?;
        let rows = codex(BufReader::new(stdout), &session);
        let status = decoder.wait()?;
        anyhow::ensure!(
            status.success(),
            "No se pudo descomprimir una sesión de Codex"
        );
        rows
    } else {
        codex(BufReader::new(File::open(path)?), &session)
    }
}
