//! One count per distinct (blob, language), even across worktrees. Never hold a
//! statement or a transaction while obtaining bytes or invoking tree-sitter.
use super::{Entry, Id, Pass, Read, Round, meta::Meta};
use crate::count::{Language, count_file};
use rusqlite::Result;
use squeal_keys::files::blob_hash;
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

fn groups(entries: &[Entry]) -> Vec<Vec<usize>> {
    let mut groups = Vec::<Vec<usize>>::new();
    let mut known = HashMap::new();
    for (i, e) in entries.iter().enumerate() {
        let Some(file) = &e.file else { continue };
        if file.too_big {
            continue;
        }
        let group = known
            .entry((&file.blob, &file.language))
            .or_insert_with(|| {
                groups.push(Vec::new());
                groups.len() - 1
            });
        groups[*group].push(i);
    }
    groups
}
pub(super) fn count_missing(
    p: &Pass,
    r: &Round,
    entries: &mut [Entry],
    meta: &mut Meta,
    retry: &mut HashSet<Id>,
    mut read: impl FnMut(&str) -> Read,
) -> Result<usize> {
    let mut counted = 0;
    for batch in groups(entries).chunks(200) {
        let mut fresh = Vec::new();
        for group in batch {
            let file = entries[group[0]].file.as_ref().unwrap();
            let blob = &file.blob;
            let count = if let Some(c) = r.db.count(file)? {
                Arc::new(c)
            } else {
                let due: Vec<_> = group
                    .iter()
                    .map(|&i| entries[i].id)
                    .filter(|&id| meta.may_count(id, blob, r.at))
                    .collect();
                let result = if due.is_empty() {
                    None
                } else {
                    Some(read(&file.path))
                };
                match result {
                    Some(Read::Bytes(bytes)) if blob_hash(&bytes, p.format) == *blob => {
                        let text = String::from_utf8_lossy(&bytes);
                        let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
                        let lang = Language::of(&file.path).unwrap();
                        let c = Arc::new(count_file(text, lang, Some(blob)));
                        fresh.push(c.clone());
                        c
                    }
                    Some(Read::Link) => {
                        for &i in group {
                            entries[i].file = None;
                        }
                        continue;
                    }
                    other => {
                        match other {
                            Some(Read::Failed(error)) => {
                                for id in due {
                                    meta.fail(p, r, id, blob, &error);
                                }
                            }
                            Some(_) => retry.extend(group.iter().map(|&i| entries[i].id)),
                            None => (),
                        }
                        for &i in group {
                            entries[i].skipped = true;
                        }
                        continue;
                    }
                }
            };
            for &i in group {
                entries[i].count = Some(count.clone());
            }
        }
        r.db.write(|_| {
            for c in &fresh {
                r.db.put_count(c, r.at)?;
            }
            meta.save_failures(p, r)
        })?;
        counted += fresh.len();
    }
    Ok(counted)
}
