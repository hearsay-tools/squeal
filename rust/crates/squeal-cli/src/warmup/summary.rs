//! Read durations without marking a cache hit. The clone's checkpoints have no
//! ignored-read identity: never attribute a previous TS daemon's reads to this run.
use super::*;
use squeal_store::{
    StoreKind,
    layout::{self, StorePaths},
    repos,
};
use std::collections::BTreeSet;

const DURATION: &str = "SELECT max(
    coalesce(max(CASE WHEN c.kind='file' THEN r.duration_ms END),0),
    coalesce(sum(CASE WHEN c.kind!='file' THEN r.duration_ms END),0))
    FROM results r JOIN checks c ON c.id=r.check_id
    WHERE r.key=?1 AND c.project=?2 AND c.test_path=?3";

pub(super) fn print(root: &Path, io: &mut Io<'_>, setup: bool) -> Result<(), String> {
    let id = layout::worktree_id_for(root).map_err(|e| e.to_string())?;
    let common = layout::resolve_common_dir(root)
        .map_err(|e| e.to_string())?
        .ok_or("no common directory")?;
    let facts =
        PolicyFacts::of(root, &load_policy(root)).map_err(|e| e.to_string_lossy().into_owned())?;
    let (mut candidates, slow) =
        squeal_store::read(&StorePaths::of(&common).store, StoreKind::Main, |db| {
            let mut candidates = vec![];
            let mut slow = BTreeSet::new();
            let mut duration = db.connection().prepare(DURATION).map_err(|e| db.error(e))?;
            for row in repos::test_file_keys(db, &id)? {
                let file = row.test_file;
                let path = file.path;
                if facts.is_slow(&file.project, &path.encode_utf16().collect::<Vec<_>>()) {
                    slow.insert(path);
                } else if let Some(key) = row.key {
                    let ms: f64 = duration
                        .query_row([&key, &file.project, &path], |r| r.get(0))
                        .map_err(|e| db.error(e))?;
                    if ms > 30_000.0 {
                        slow.insert(path.clone());
                        candidates.push((path, ms));
                    }
                }
            }
            Ok((candidates, slow))
        })
        .map_err(|e| format!("{e:?}"))?;
    candidates.sort_by(|a, b| b.1.total_cmp(&a.1));
    if !setup && !candidates.is_empty() {
        let _ = writeln!(io.stdout, "\nSuggestions; squeal warmup applies none:");
    }
    for (path, ms) in candidates {
        let prefix = if setup { "squeal setup: " } else { "  " };
        let over = if setup { ";" } else { ", over 30 s:" };
        let _ = writeln!(
            io.stdout,
            "{prefix}{path} ran {} s{over} squeal setup --slow {path} runs it in the slow tier",
            (ms / 1_000.0).round()
        );
    }
    if !slow.is_empty() {
        let cmd = if setup { "setup" } else { "warmup" };
        let _ = writeln!(
            io.stdout,
            "squeal {cmd}: no ignored read recorded for {}: not observed by this warm-up",
            slow.into_iter().collect::<Vec<_>>().join(", ")
        );
    }
    Ok(())
}
