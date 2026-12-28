use super::*;

pub(super) fn deduplicate(records: Vec<Record>) -> Vec<Record> {
    let mut ids = HashMap::new();
    let mut entries: Vec<Option<Record>> = Vec::new();
    let mut redirects = Vec::new();
    for record in records {
        let mut slot = entries.len();
        let keys: Vec<_> = std::iter::once(&record.id)
            .chain(&record.aliases)
            .filter(|id| !id.is_empty())
            .cloned()
            .collect();
        for key in &keys {
            if let Some(&index) = ids.get(&(record.agent, key.clone())) {
                let mut root = index;
                while redirects[root] != root {
                    root = redirects[root];
                }
                if slot == entries.len() {
                    slot = root;
                } else if slot != root {
                    if let (Some(duplicate), Some(target)) =
                        (entries[root].take(), entries[slot].as_mut())
                    {
                        merge_record(target, duplicate);
                    }
                    redirects[root] = slot;
                }
            }
        }
        let agent = record.agent;
        if slot == entries.len() {
            entries.push(Some(record));
            redirects.push(slot);
        } else {
            match entries[slot].as_mut() {
                Some(old) => merge_record(old, record),
                None => entries[slot] = Some(record),
            }
        }
        for key in keys {
            ids.insert((agent, key), slot);
        }
    }
    entries.into_iter().flatten().collect()
}

fn merge_record(old: &mut Record, new: Record) {
    if (old.model.starts_with("antigravity-model-") || old.model == "Desconocido")
        && new.model != "Desconocido"
    {
        old.model = new.model;
    }
    old.tokens = Tokens {
        input: old.tokens.input.max(new.tokens.input),
        read: old.tokens.read.max(new.tokens.read),
        write: old.tokens.write.max(new.tokens.write),
        output: old.tokens.output.max(new.tokens.output),
    };
    if old.reported.is_none() || old.reported == new.reported && old.reported_parts.is_none() {
        old.reported = new.reported;
        old.reported_parts = new.reported_parts;
    }
    old.estimated = old.estimated.or(new.estimated);
    old.source_provider = old.source_provider.take().or(new.source_provider);
    old.project = old.project.take().or(new.project);
    old.timestamp = old.timestamp.min(new.timestamp);
}
