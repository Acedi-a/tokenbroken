use super::*;

pub(super) fn env_path(key: &str, home: &Path) -> Option<PathBuf> {
    let value = std::env::var(key).ok()?;
    if value.trim().is_empty() {
        return None;
    }
    if let Some(relative) = value.strip_prefix("~/") {
        return Some(home.join(relative));
    }
    Some(PathBuf::from(value))
}

fn env_roots(key: &str, home: &Path, defaults: Vec<PathBuf>) -> Vec<PathBuf> {
    let Ok(value) = std::env::var(key) else {
        return defaults;
    };
    let paths: Vec<_> = value
        .split(',')
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(|value| {
            value
                .strip_prefix("~/")
                .map_or_else(|| value.into(), |relative| home.join(relative))
        })
        .collect();
    if paths.is_empty() { defaults } else { paths }
}

pub(super) fn discover(home: &Path) -> Vec<(PathBuf, Format)> {
    let mut files = BTreeMap::new();
    let codex = env_path("CODEX_HOME", home).unwrap_or_else(|| home.join(".codex"));
    for dir in ["sessions", "archived_sessions"] {
        walk(&codex.join(dir), Format::Codex, &mut files, |name| {
            name.ends_with(".jsonl") || name.ends_with(".jsonl.zst")
        });
    }
    let omp = home.join(".omp");
    let omp_extra = env_path("TOKENBROKEN_OMP_SESSION_DIR", home);
    let pi_default = home.join(".pi/agent/sessions");
    let pi = env_path("PI_CODING_AGENT_SESSION_DIR", home)
        .or_else(|| env_path("PI_CODING_AGENT_DIR", home).map(|dir| dir.join("sessions")))
        .unwrap_or_else(|| pi_default.clone());
    // Pi and OMP share the PI_CODING_AGENT_* variables. Don't let an OMP
    // override hide the default Pi history or classify OMP's sessions as Pi.
    let canonical = pi.canonicalize().unwrap_or_else(|_| pi.clone());
    let in_omp = |root: &Path| {
        pi.starts_with(root)
            || root
                .canonicalize()
                .is_ok_and(|root| canonical.starts_with(root))
    };
    let mut omp_dirs = vec![omp.join("agent/sessions")];
    if let Ok(profiles) = fs::read_dir(omp.join("profiles")) {
        omp_dirs.extend(
            profiles
                .flatten()
                .map(|profile| profile.path().join("agent/sessions")),
        );
    }
    if in_omp(&omp) || omp_extra.as_deref().is_some_and(in_omp) {
        omp_dirs.push(pi);
        walk(&pi_default, Format::Pi, &mut files, |name| {
            name.ends_with(".jsonl")
        });
    } else {
        walk(&pi, Format::Pi, &mut files, |name| name.ends_with(".jsonl"));
    }
    omp_dirs.extend(omp_extra);
    for dir in omp_dirs {
        walk(&dir, Format::Omp, &mut files, |name| {
            name.ends_with(".jsonl")
        });
    }
    for dir in ["projects", "sessions"] {
        walk(
            &home.join(".commandcode").join(dir),
            Format::Command,
            &mut files,
            |name| {
                name.ends_with(".jsonl")
                    && !name.ends_with(".checkpoints.jsonl")
                    && !name.ends_with(".prompts.jsonl")
            },
        );
    }
    let data = env_path("XDG_DATA_HOME", home).unwrap_or_else(|| home.join(".local/share"));
    for dir in env_roots("OPENCODE_DATA_DIR", home, vec![data.join("opencode")]) {
        direct(&dir, Format::OpenCode, &mut files, |name| {
            name.starts_with("opencode") && name.ends_with(".db")
        });
        walk(
            &dir.join("storage/message"),
            Format::OpenCodeJson,
            &mut files,
            |name| name.ends_with(".json"),
        );
    }
    let gemini = home.join(".gemini");
    let mut agy = env_roots(
        "ANTIGRAVITY_DATA_DIR",
        home,
        vec![
            gemini.join("antigravity"),
            gemini.join("antigravity-cli"),
            gemini.join("antigravity-ide"),
            gemini.join("antigravity-acp"),
            gemini.join("antigravity-backup"),
            home.join(".config/antigravity"),
        ],
    );
    let t3 = env_path("T3CODE_HOME", home).unwrap_or_else(|| home.join(".t3"));
    for base in [
        t3.clone(),
        t3.join("userdata"),
        home.join(".config/t3code-v2"),
    ] {
        if let Ok(profiles) = fs::read_dir(base.join("providers/antigravity")) {
            agy.extend(
                profiles
                    .flatten()
                    .map(|entry| entry.path().join("antigravity-acp")),
            );
        }
    }
    for dir in agy {
        let conversations = dir.join("conversations");
        let root = if conversations.is_dir() {
            &conversations
        } else {
            &dir
        };
        walk(root, Format::Antigravity, &mut files, |name| {
            name.ends_with(".db") && name != "conversation_summaries.db"
        });
    }
    let hermes = env_path("HERMES_HOME", home).unwrap_or_else(|| home.join(".hermes"));
    direct(&hermes, Format::Hermes, &mut files, |name| {
        name == "state.db"
    });
    if let Ok(profiles) = fs::read_dir(hermes.join("profiles")) {
        for profile in profiles.flatten() {
            direct(&profile.path(), Format::Hermes, &mut files, |name| {
                name == "state.db"
            });
        }
    }
    files.into_iter().collect()
}

fn direct(
    dir: &Path,
    format: Format,
    found: &mut BTreeMap<PathBuf, Format>,
    matches: impl Fn(&str) -> bool,
) {
    if let Ok(entries) = fs::read_dir(dir) {
        for item in entries
            .flatten()
            .filter(|item| matches(&item.file_name().to_string_lossy()))
        {
            if item.path().is_file() {
                found.insert(item.path(), format);
            }
        }
    }
}

fn walk(
    dir: &Path,
    format: Format,
    found: &mut BTreeMap<PathBuf, Format>,
    matches: impl Fn(&str) -> bool + Copy,
) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for item in entries.flatten() {
        let Ok(kind) = item.file_type() else {
            continue;
        };
        if kind.is_dir() {
            walk(&item.path(), format, found, matches);
        } else if (kind.is_file() || kind.is_symlink() && item.path().is_file())
            && matches(&item.file_name().to_string_lossy())
        {
            found.insert(item.path(), format);
        }
    }
}
