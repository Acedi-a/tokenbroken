use super::{open_readonly, stem, table_exists};
use crate::usage::{Agent, Record, Tokens};
use anyhow::Result;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use std::time::UNIX_EPOCH;

enum Field<'a> {
    Number(u64),
    Bytes(&'a [u8]),
}

#[derive(Default)]
struct Proto<'a>(Vec<(u64, Field<'a>)>);

impl<'a> Proto<'a> {
    fn read(mut bytes: &'a [u8]) -> Option<Self> {
        let mut values = Vec::new();
        while !bytes.is_empty() {
            let tag = varint(&mut bytes)?;
            let key = tag >> 3;
            if key == 0 {
                return None;
            }
            match tag & 7 {
                0 => values.push((key, Field::Number(varint(&mut bytes)?))),
                1 => bytes = bytes.get(8..)?,
                2 => {
                    let size = usize::try_from(varint(&mut bytes)?).ok()?;
                    let (data, tail) = bytes.split_at_checked(size)?;
                    bytes = tail;
                    values.push((key, Field::Bytes(data)));
                }
                5 => bytes = bytes.get(4..)?,
                _ => return None,
            }
        }
        Some(Self(values))
    }

    fn number(&self, key: u64) -> u64 {
        self.0
            .iter()
            .find_map(|(tag, value)| match value {
                Field::Number(number) if *tag == key => Some(*number),
                _ => None,
            })
            .unwrap_or_default()
    }

    fn bytes(&self, key: u64) -> impl Iterator<Item = &'a [u8]> + '_ {
        self.0.iter().filter_map(move |(tag, value)| match value {
            Field::Bytes(bytes) if *tag == key => Some(*bytes),
            _ => None,
        })
    }

    fn nested(&self, key: u64) -> Self {
        self.bytes(key)
            .next()
            .and_then(Self::read)
            .unwrap_or_default()
    }
    fn text(&self, key: u64) -> &str {
        self.bytes(key)
            .next()
            .and_then(|value| std::str::from_utf8(value).ok())
            .unwrap_or_default()
            .trim()
    }

    fn timestamp(&self) -> Option<i64> {
        let seconds = self.number(1);
        (946_684_800..4_102_444_800)
            .contains(&seconds)
            .then(|| seconds as i64 * 1000 + (self.number(2).min(999_999_999) / 1_000_000) as i64)
    }
}

fn varint(bytes: &mut &[u8]) -> Option<u64> {
    let mut value = 0;
    for shift in (0..70).step_by(7) {
        let (&byte, rest) = bytes.split_first()?;
        *bytes = rest;
        if shift == 63 && byte > 1 {
            return None;
        }
        value |= u64::from(byte & 0x7f) << shift;
        if byte & 0x80 == 0 {
            return Some(value);
        }
    }
    None
}

pub fn parse(path: &Path) -> Result<Vec<Record>> {
    let db = open_readonly(path)?;
    let fallback = path
        .metadata()?
        .modified()?
        .duration_since(UNIX_EPOCH)?
        .as_millis() as i64;
    let (fallback, project): (_, Option<Arc<str>>) =
        if table_exists(&db, "trajectory_metadata_blob")? {
            let mut query = db.prepare("SELECT data FROM trajectory_metadata_blob LIMIT 1")?;
            let mut rows = query.query([])?;
            rows.next()?
                .and_then(|row| row.get_ref(0).ok()?.as_blob().ok())
                .and_then(Proto::read)
                .map_or((fallback, None), |proto| {
                    let workspace = proto.text(7);
                    let path = workspace.strip_prefix("file://").unwrap_or(workspace);
                    (
                        proto.nested(2).timestamp().unwrap_or(fallback),
                        path.starts_with('/').then(|| Arc::from(path)),
                    )
                })
        } else {
            (fallback, None)
        };
    let session = stem(path);
    let mut records = Vec::new();
    let mut generations = HashMap::new();
    for (table, column, step) in [("gen_metadata", "data", false), ("steps", "metadata", true)] {
        if !table_exists(&db, table)? {
            continue;
        }
        let mut query = db.prepare(&format!(
            "SELECT idx,{column} FROM {table} WHERE {column} IS NOT NULL ORDER BY idx"
        ))?;
        let mut rows = query.query([])?;
        while let Some(row) = rows.next()? {
            let index: i64 = row.get(0)?;
            let Ok(bytes) = row.get_ref(1)?.as_blob() else {
                continue;
            };
            let Some(root) = Proto::read(bytes) else {
                continue;
            };
            let data = if step { root } else { root.nested(1) };
            let step_model = step.then(|| data.nested(24));
            let model_metadata = step_model.as_ref().unwrap_or(&data);
            let primary = data
                .bytes(if step { 9 } else { 4 })
                .next()
                .and_then(Proto::read);
            let model_id = nonzero(model_metadata.number(if step { 1 } else { 3 }))
                .or_else(|| primary.as_ref().and_then(|usage| nonzero(usage.number(1))));
            let names = if step { [12, 8] } else { [19, 21] };
            let model = names
                .map(|key| normalize(model_metadata.text(key)))
                .into_iter()
                .filter(|model| !model.is_empty() && !model.starts_with("model-"))
                .max_by_key(|model| quality(model))
                .unwrap_or_default();
            if !step {
                generations.insert(index, (model_id, model.clone()));
            }
            let timestamp = if step {
                data.nested(8)
                    .timestamp()
                    .or_else(|| data.nested(1).timestamp())
            } else {
                data.nested(9).nested(4).timestamp()
            };
            let retries = data
                .bytes(if step { 28 } else { 17 })
                .filter_map(Proto::read)
                .map(|retry| retry.nested(2));
            for (position, usage) in primary.into_iter().chain(retries).enumerate() {
                let id = nonzero(usage.number(1)).or(model_id);
                let record_model = if id == model_id && !model.is_empty() {
                    model.as_str()
                } else if let Some((generation_id, generation_model)) = generations.get(&index)
                    && *generation_id == id
                {
                    generation_model.as_str()
                } else {
                    ""
                };
                let count = |key| usage.number(key).min(1_000_000_000_000);
                let tokens = Tokens {
                    input: count(2),
                    read: count(5),
                    write: count(4),
                    output: count(3).max(count(9) + count(10)),
                };
                if tokens.total() == 0 {
                    continue;
                }
                let key = format!("{session}:{table}:{index}:{position}");
                let mut record = Record::new(
                    Agent::Antigravity,
                    timestamp.unwrap_or(fallback),
                    &session,
                    record_model,
                    key,
                    tokens,
                );
                record.model_id = id;
                record.project = project.clone();
                record.aliases = [11, 12, 7]
                    .into_iter()
                    .filter_map(|key| {
                        let id = usage.text(key);
                        (!id.is_empty()).then(|| format!("request:{key}:{id}"))
                    })
                    .collect();
                records.push(record);
            }
        }
    }
    Ok(records)
}

fn nonzero(number: u64) -> Option<u64> {
    (number != 0).then_some(number)
}

fn normalize(name: &str) -> String {
    name.to_ascii_lowercase()
        .replace(" (", "-")
        .replace(')', "")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join("-")
}

fn quality(model: &str) -> u8 {
    if ["gemini-", "claude-", "gpt-"]
        .iter()
        .any(|prefix| model.starts_with(prefix))
    {
        2
    } else {
        u8::from(!model.is_empty())
    }
}

pub fn resolve_models(records: &mut [Record]) {
    let mut names = HashMap::new();
    for record in records
        .iter()
        .filter(|record| record.agent == Agent::Antigravity && quality(&record.model) == 2)
    {
        let Some(id) = record.model_id else {
            continue;
        };
        names
            .entry(id)
            .and_modify(|known: &mut Option<String>| {
                if known.as_ref().is_some_and(|name| name != &record.model) {
                    *known = None;
                }
            })
            .or_insert_with(|| Some(record.model.clone()));
    }
    for record in records
        .iter_mut()
        .filter(|record| record.agent == Agent::Antigravity)
    {
        if quality(&record.model) == 2 {
            continue;
        }
        if let Some(id) = record.model_id {
            let learned = names.get(&id).and_then(Option::as_deref);
            let fallback = (!names.get(&id).is_some_and(Option::is_none))
                .then(|| known_model(id))
                .flatten();
            if let Some(model) = learned.or(fallback) {
                record.model = model.into();
            } else if record.model.is_empty() {
                record.model = format!("antigravity-model-{id}");
            }
        }
        if record.model.is_empty() {
            record.model = "Desconocido".into();
        }
    }
}

fn known_model(id: u64) -> Option<&'static str> {
    Some(match id {
        246 => "gemini-2.5-pro",
        312 => "gemini-2.5-flash",
        313 | 329 => "gemini-2.5-flash-thinking",
        330 => "gemini-2.5-flash-lite",
        281 | 282 => "claude-sonnet-4",
        290 | 291 => "claude-opus-4",
        333 | 334 => "claude-sonnet-4-5",
        340 | 341 => "claude-haiku-4-5",
        342 => "gpt-oss-120b-medium",
        1026 => "claude-opus-4-6",
        1035 => "claude-sonnet-4-6",
        1016 | 1036 | 1037 => "gemini-3.1-pro",
        1018 | 1047 | 1084 => "gemini-3-flash-preview",
        1020 | 1132 | 1133 | 1187 => "gemini-3.5-flash",
        1021 => "gemini-3.1-flash-image",
        1050 => "gemini-3.1-flash-lite",
        1071..=1073 | 1196 | 1266 => "gemini-3.6-flash",
        1298..=1301 => "gemini-3.7-flash",
        1318..=1322 => "gemini-3.8-flash",
        1402 => "claude-opus-5-5",
        1417..=1419 => "gemini-4-argon",
        1427 | 1437 | 1667 => "gemini-4-carbon",
        1525..=1527 | 1669 => "gemini-4-hydrogen",
        1532 | 1533 | 1537 => "gemini-4-neon",
        _ => return None,
    })
}
