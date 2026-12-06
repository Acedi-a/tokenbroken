use super::*;

pub(super) fn hermes(path: &Path) -> Result<Vec<Record>> {
    let db = open_readonly(path)?;
    let model_history = table_exists(&db, "session_model_usage")?;
    let columns = table_columns(&db, "sessions")?;
    let project = match (columns.contains("git_repo_root"), columns.contains("cwd")) {
        (true, true) => "coalesce(nullif(s.git_repo_root,''),nullif(s.cwd,''))",
        (true, false) => "nullif(s.git_repo_root,'')",
        (false, true) => "nullif(s.cwd,'')",
        (false, false) => "NULL",
    };
    let fallback = format!("SELECT id,started_at,model,input_tokens,cache_read_tokens,cache_write_tokens,output_tokens,
        actual_cost_usd,estimated_cost_usd,billing_provider,NULL,{project} FROM sessions s
        WHERE (input_tokens>0 OR output_tokens>0 OR cache_read_tokens>0 OR cache_write_tokens>0)");
    let sql = if model_history {
        format!("{fallback} AND NOT EXISTS (SELECT 1 FROM session_model_usage m WHERE m.session_id = s.id)
            UNION ALL SELECT m.session_id,coalesce(nullif(m.first_seen,0),s.started_at),m.model,m.input_tokens,
                m.cache_read_tokens,m.cache_write_tokens,m.output_tokens,
                CASE WHEN m.actual_cost_usd>0 OR m.cost_status='actual' THEN m.actual_cost_usd END,
                m.estimated_cost_usd,m.billing_provider,m.rowid,{project}
            FROM session_model_usage m JOIN sessions s ON s.id=m.session_id
            WHERE m.input_tokens>0 OR m.output_tokens>0 OR m.cache_read_tokens>0 OR m.cache_write_tokens>0")
    } else {
        fallback
    };
    let mut query = db.prepare(&sql)?;
    let mut rows = query.query([])?;
    let mut records = Vec::new();
    while let Some(row) = rows.next()? {
        let id: String = row.get(0)?;
        let timestamp = (row.get::<_, f64>(1)? * 1000.0) as i64;
        let model = row
            .get::<_, Option<String>>(2)?
            .unwrap_or_else(|| "Desconocido".into());
        let tokens = Tokens {
            input: nonnegative(row.get(3)?),
            read: nonnegative(row.get(4)?),
            write: nonnegative(row.get(5)?),
            output: nonnegative(row.get(6)?),
        };
        let provider = row.get::<_, Option<String>>(9)?.unwrap_or_default();
        let qualified = if provider.is_empty() || model.contains('/') {
            model
        } else {
            format!("{provider}/{model}")
        };
        let key = row
            .get::<_, Option<i64>>(10)?
            .map_or_else(|| id.clone(), |model_row| format!("{id}:{model_row}"));
        let mut record = Record::new(Agent::Hermes, timestamp, &id, &qualified, key, tokens);
        record.project = row.get::<_, Option<String>>(11)?.map(Arc::from);
        record.reported = row
            .get::<_, Option<f64>>(7)?
            .filter(|cost| cost.is_finite() && *cost >= 0.0);
        record.estimated = row
            .get::<_, Option<f64>>(8)?
            .filter(|cost| cost.is_finite() && *cost > 0.0);
        records.push(record);
    }
    Ok(records)
}
