use super::*;

pub(super) fn opencode_db(path: &Path) -> Result<Vec<Record>> {
    let db = open_readonly(path)?;
    let mut projects = HashMap::new();
    if table_columns(&db, "session")?.contains("directory") {
        let mut query = db.prepare("SELECT id, directory FROM session WHERE directory <> ''")?;
        let rows = query.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                Arc::<str>::from(row.get::<_, String>(1)?),
            ))
        })?;
        for row in rows {
            let (id, project) = row?;
            projects.insert(id, project);
        }
    }
    let mut records = Vec::new();
    for table in ["message", "session_message"] {
        if !table_exists(&db, table)? {
            continue;
        }
        let has_time = table_columns(&db, table)?.contains("time_created");
        let time = if has_time { "time_created" } else { "NULL" };
        let kind = if table == "session_message" {
            "AND type IN ('assistant','compaction')"
        } else {
            ""
        };
        let mut statement = db.prepare(&format!("SELECT id, session_id, {time}, json_object(
            'tokens',data -> '$.tokens','cost',data -> '$.cost','model',data -> '$.model',
            'modelID',data -> '$.modelID','providerID',data -> '$.providerID','time',data -> '$.time',
            'path',data -> '$.path')
            FROM {table} WHERE CASE WHEN json_valid(data) THEN
            (data ->> '$.role' IS NULL OR data ->> '$.role' = 'assistant') AND json_type(data,'$.tokens') = 'object' END {kind}"))?;
        let mut rows = statement.query([])?;
        while let Some(row) = rows.next()? {
            let raw: String = row.get(3)?;
            if let Ok(value) = serde_json::from_str(&raw)
                && let Some(mut record) = opencode_message(
                    &value,
                    row.get_ref(0)?.as_str()?,
                    row.get_ref(1)?.as_str()?,
                    row.get(2)?,
                )
            {
                record.project = projects.get(&record.session).cloned().or(record.project);
                records.push(record);
            }
        }
    }
    Ok(records)
}

pub(super) fn opencode_message(
    value: &Value,
    id: &str,
    session: &str,
    at: Option<i64>,
) -> Option<Record> {
    if !matches!(text(&value["role"]), "assistant" | "") {
        return None;
    }
    let model = from_first(&[
        &value["model"]["id"],
        &value["model"]["modelID"],
        &value["modelID"],
        &value["model"],
    ])?;
    let provider =
        from_first(&[&value["model"]["providerID"], &value["providerID"]]).unwrap_or_default();
    let timestamp = time(&value["time"]["created"]).or(at)?;
    let usage = &value["tokens"];
    let tokens = Tokens {
        input: count(&usage["input"]),
        read: count(&usage["cache"]["read"]),
        write: count(&usage["cache"]["write"]),
        output: count(&usage["output"]) + count(&usage["reasoning"]),
    };
    if tokens.total() == 0 {
        return None;
    }
    let id = if id.is_empty() {
        text(&value["id"])
    } else {
        id
    };
    let session = if session.is_empty() {
        text(&value["sessionID"])
    } else {
        session
    };
    let qualified = if provider.is_empty() || model.contains('/') {
        model.to_owned()
    } else {
        format!("{provider}/{model}")
    };
    let mut record = Record::new(
        Agent::OpenCode,
        timestamp,
        session,
        &qualified,
        id.into(),
        tokens,
    );
    record.project = from_first(&[&value["path"]["cwd"]]).map(Arc::from);
    record.reported = money(&value["cost"]).filter(|cost| {
        *cost > 0.0 || (matches!(provider, "opencode" | "opencode-go") && model.ends_with("-free"))
    });
    Some(record)
}
