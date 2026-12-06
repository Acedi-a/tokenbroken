use super::*;

pub(super) fn cache(home: &Path) -> Result<Connection> {
    let root = env_path("XDG_CACHE_HOME", home).unwrap_or_else(|| home.join(".cache"));
    let dir = root.join("tokenbroken");
    fs::create_dir_all(&dir)?;
    let db = Connection::open(dir.join("history-v1.sqlite"))?;
    db.busy_timeout(Duration::from_millis(250))?;
    db.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL;
        CREATE TABLE IF NOT EXISTS files(path TEXT PRIMARY KEY,stamp TEXT NOT NULL,usage BLOB NOT NULL);")?;
    Ok(db)
}

pub(super) fn fingerprint(path: &Path, format: Format) -> Option<String> {
    fn stamp(path: &Path) -> Option<String> {
        let meta = fs::metadata(path).ok()?;
        let time = meta
            .modified()
            .ok()?
            .duration_since(UNIX_EPOCH)
            .ok()?
            .as_nanos();
        Some(format!("{}:{time}", meta.len()))
    }
    let main = stamp(path)?;
    let mut wal = path.as_os_str().to_os_string();
    wal.push("-wal");
    let journal = stamp(&PathBuf::from(wal)).unwrap_or_default();
    Some(format!("{format:?}/3/{main}/{journal}"))
}
