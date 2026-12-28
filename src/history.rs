mod antigravity;
mod cache;
mod codex;
mod dedup;
mod discovery;
mod hermes;
mod messages;
mod opencode;

use cache::{cache, fingerprint};
#[cfg(test)]
use codex::codex;
use codex::codex_file;
use dedup::deduplicate;
use discovery::{discover, env_path};
use hermes::hermes;
use messages::messages;
use opencode::{opencode_db, opencode_message};

use crate::usage::{Agent, Record, Speed, Tokens};
use anyhow::{Context, Result};
use chrono::DateTime;
use rusqlite::{Connection, OpenFlags, OptionalExtension, params};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, UNIX_EPOCH};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Format {
    Codex,
    Pi,
    Omp,
    Command,
    OpenCode,
    OpenCodeJson,
    Antigravity,
    Hermes,
}

#[derive(Default)]
pub struct History {
    pub records: Vec<Record>,
    pub unreadable: usize,
    pub parsed_files: usize,
    pub reused_files: usize,
    pub cached: bool,
}

pub fn scan() -> Result<History> {
    let home = std::env::home_dir().context("No se encontró el directorio personal")?;
    let sources = discover(&home);
    let mut cache = cache(&home).ok();
    let mut history = History {
        cached: cache.is_some(),
        ..History::default()
    };
    let mut used = HashSet::new();
    let mut known = HashSet::new();
    if let Some(db) = cache.as_mut() {
        let _ = db.execute_batch("BEGIN IMMEDIATE");
    }
    for (file, format) in sources {
        let canonical = file.canonicalize().unwrap_or(file);
        if !known.insert(canonical.clone()) {
            continue;
        }
        let key = canonical.to_string_lossy().into_owned();
        used.insert(key.clone());
        let fingerprint = fingerprint(&canonical, format);
        let cached = cache.as_ref().and_then(|db| {
            db.query_row(
                "SELECT stamp, usage FROM files WHERE path = ?",
                [&key],
                |row| Ok((row.get::<_, String>(0)?, row.get::<_, Vec<u8>>(1)?)),
            )
            .optional()
            .ok()
            .flatten()
        });
        if let Some((stamp, bytes)) = &cached
            && fingerprint.as_ref() == Some(stamp)
            && let Ok(rows) = serde_json::from_slice::<Vec<Record>>(bytes)
        {
            history.records.extend(rows);
            history.reused_files += 1;
            continue;
        }
        match parse(&canonical, format) {
            Ok(records) => {
                if let (Some(db), Some(stamp), Ok(bytes)) =
                    (&mut cache, fingerprint, serde_json::to_vec(&records))
                {
                    let _ = db.execute("INSERT INTO files(path,stamp,usage) VALUES(?,?,?) ON CONFLICT(path) DO UPDATE SET stamp=excluded.stamp, usage=excluded.usage", params![key,stamp,bytes]);
                }
                history.records.extend(records);
                history.parsed_files += 1;
            }
            Err(error) => {
                history.unreadable += 1;
                eprintln!("Tokenbroken · {format:?} · {error:#}");
                if let Some((_, bytes)) = cached
                    && let Ok(records) = serde_json::from_slice::<Vec<Record>>(&bytes)
                {
                    history.records.extend(records);
                }
            }
        }
    }
    if let Some(db) = cache.as_mut() {
        let saved = db
            .prepare("SELECT path FROM files")
            .and_then(|mut statement| {
                statement
                    .query_map([], |row| row.get::<_, String>(0))?
                    .collect::<rusqlite::Result<Vec<_>>>()
            })
            .unwrap_or_default();
        for key in saved.into_iter().filter(|key| !used.contains(key)) {
            let _ = db.execute("DELETE FROM files WHERE path = ?", [&key]);
        }
        let _ = db.execute_batch("COMMIT");
    }
    antigravity::resolve_models(&mut history.records);
    history.records = deduplicate(history.records);
    history
        .records
        .sort_unstable_by_key(|record| record.timestamp);
    Ok(history)
}

fn parse(path: &Path, format: Format) -> Result<Vec<Record>> {
    match format {
        Format::Codex => codex_file(path),
        Format::Pi | Format::Omp | Format::Command => messages(path, format),
        Format::OpenCode => opencode_db(path),
        Format::OpenCodeJson => Ok(opencode_message(
            &serde_json::from_reader(BufReader::new(File::open(path)?))?,
            "",
            "",
            None,
        )
        .into_iter()
        .collect()),
        Format::Antigravity => antigravity::parse(path),
        Format::Hermes => hermes(path),
    }
}

fn read_json_lines(
    reader: impl BufRead,
    contains: &[&[u8]],
    mut on_record: impl FnMut(Value),
) -> Result<()> {
    let markers: Vec<_> = contains
        .iter()
        .map(|pattern| {
            let mut marker = Vec::with_capacity(pattern.len() + 2);
            marker.push(b'"');
            marker.extend_from_slice(pattern);
            marker.push(b'"');
            memchr::memmem::Finder::new(&marker).into_owned()
        })
        .collect();
    let mut reader = reader;
    let mut line = Vec::new();
    loop {
        line.clear();
        // Conversation histories sometimes contain large tool output. Keep the scanner bounded.
        let count = reader
            .by_ref()
            .take(16 * 1024 * 1024)
            .read_until(b'\n', &mut line)?;
        if count == 0 {
            break;
        }
        if line.len() == 16 * 1024 * 1024 && !line.ends_with(b"\n") {
            reader.skip_until(b'\n')?;
            continue;
        }
        if markers.iter().any(|pattern| pattern.find(&line).is_some())
            && let Ok(value) = serde_json::from_slice(&line)
        {
            on_record(value);
        }
    }
    Ok(())
}

pub(super) fn open_readonly(path: &Path) -> Result<Connection> {
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let open = || -> Result<Connection> {
        let conn = Connection::open_with_flags(path, flags)?;
        conn.busy_timeout(Duration::from_millis(150))?;
        conn.query_row("PRAGMA schema_version", [], |_| Ok(()))?;
        Ok(conn)
    };
    match open() {
        Ok(conn) => Ok(conn),
        Err(error) => {
            let mut wal = path.as_os_str().to_os_string();
            wal.push("-wal");
            // A read-only viewer cannot create SQLite's sidecar in protected directories.
            // Only use an immutable snapshot when there are no uncheckpointed changes.
            if fs::metadata(wal).is_ok_and(|meta| meta.len() > 0) {
                return Err(error);
            }
            let mut uri = String::from("file:");
            for byte in path.as_os_str().as_encoded_bytes() {
                if byte.is_ascii_alphanumeric() || b"/._-".contains(byte) {
                    uri.push(*byte as char);
                } else {
                    use std::fmt::Write;
                    write!(&mut uri, "%{byte:02X}")?;
                }
            }
            uri.push_str("?mode=ro&immutable=1");
            Ok(Connection::open_with_flags(
                uri,
                flags | OpenFlags::SQLITE_OPEN_URI,
            )?)
        }
    }
}

pub(super) fn table_exists(db: &Connection, table: &str) -> Result<bool> {
    Ok(db
        .query_row(
            "SELECT 1 FROM sqlite_master WHERE type='table' AND name=?",
            [table],
            |_| Ok(()),
        )
        .optional()?
        .is_some())
}

fn table_columns(db: &Connection, table: &str) -> Result<HashSet<String>> {
    let mut statement = db.prepare(&format!("PRAGMA table_info({table})"))?;
    Ok(statement
        .query_map([], |row| row.get(1))?
        .collect::<rusqlite::Result<_>>()?)
}

pub(super) fn stem(path: &Path) -> String {
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .trim_end_matches(".zst")
        .trim_end_matches(".jsonl")
        .trim_end_matches(".db")
        .to_owned()
}

fn time(value: &Value) -> Option<i64> {
    if let Some(time) = value.as_i64() {
        return Some(if time.unsigned_abs() < 10_000_000_000 {
            time * 1000
        } else {
            time
        });
    }
    Some(
        DateTime::parse_from_rfc3339(value.as_str()?)
            .ok()?
            .timestamp_millis(),
    )
}

fn from_first<'a>(values: &[&'a Value]) -> Option<&'a str> {
    values
        .iter()
        .map(|value| text(value))
        .find(|text| !text.is_empty())
}

fn text(value: &Value) -> &str {
    value.as_str().unwrap_or_default().trim()
}
fn count(value: &Value) -> u64 {
    value
        .as_u64()
        .filter(|count| *count < 1_000_000_000_000)
        .unwrap_or_default()
}
fn nonnegative(value: Option<i64>) -> u64 {
    value
        .filter(|n| (0..1_000_000_000_000).contains(n))
        .unwrap_or_default() as u64
}
fn money(value: &Value) -> Option<f64> {
    value
        .as_f64()
        .filter(|cost| cost.is_finite() && *cost >= 0.0)
}

#[cfg(test)]
mod tests;
