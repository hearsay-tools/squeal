//! Only this warm-up's checkpoint can supply ignored reads.
use super::*;
use squeal_store::{
    StoreKind,
    layout::{self, StorePaths},
    repos,
};
use std::collections::{BTreeMap, BTreeSet, HashMap};

const DURATION: &str = "SELECT max(
    coalesce(max(CASE WHEN c.kind='file' THEN r.duration_ms END),0),
    coalesce(sum(CASE WHEN c.kind!='file' THEN r.duration_ms END),0))
    FROM results r JOIN checks c ON c.id=r.check_id
    WHERE r.key=?1 AND c.project=?2 AND c.test_path=?3";

pub(super) fn print(
    root: &Path,
    io: &mut Io<'_>,
    setup: bool,
    checkpoint: Option<&str>,
) -> Result<(), String> {
    let id = layout::worktree_id_for(root).map_err(|e| e.to_string())?;
    let common = layout::resolve_common_dir(root)
        .map_err(|e| e.to_string())?
        .ok_or("no common directory")?;
    let facts =
        PolicyFacts::of(root, &load_policy(root)).map_err(|e| e.to_string_lossy().into_owned())?;
    let (mut candidates, slow, reads) =
        squeal_store::read(&StorePaths::of(&common).store, StoreKind::Main, |db| {
            let record = db
                .meta(&format!("ignored-reads:{id}"))?
                .and_then(|s| squeal_json::parse(&s).ok())
                .filter(|v| checkpoint.is_some() && v["checkpoint"].as_str() == checkpoint);
            let observed: HashMap<_, _> = record
                .as_ref()
                .and_then(|r| r["files"].as_object())
                .into_iter()
                .flat_map(|o| o.iter())
                .filter_map(|(name, data)| Some((name.as_str()?, data)))
                .collect();
            let mut reads = BTreeMap::<String, Read>::new();
            let mut candidates = vec![];
            let mut slow = BTreeSet::new();
            let mut duration = db.connection().prepare(DURATION).map_err(|e| db.error(e))?;
            let mut listed = Vec::new();
            for row in repos::test_file_keys(db, &id)? {
                let file = row.test_file;
                let path = file.path;
                let in_tier =
                    facts.is_slow(&file.project, &path.encode_utf16().collect::<Vec<_>>());
                if !in_tier && let Some(key) = row.key {
                    let ms: f64 = duration
                        .query_row([&key, &file.project, &path], |r| r.get(0))
                        .map_err(|e| db.error(e))?;
                    if ms > 30_000.0 {
                        candidates.push((path.clone(), ms));
                    }
                }
                listed.push((file.project, path, in_tier));
            }
            // A newly slow candidate reaches every pool of that path. An
            // explicit slow selection applies only to its own project.
            let longer: BTreeSet<_> = candidates.iter().map(|(p, _)| p.as_str()).collect();
            for (project, path, in_tier) in listed {
                if !in_tier && !longer.contains(path.as_str()) {
                    continue;
                }
                slow.insert(path.clone());
                let name = format!("{project}\0{path}");
                if let Some(data) = observed.get(name.as_str())
                    && let Some(paths) = data["paths"].as_array()
                    && paths.iter().all(|p| p.as_str().is_some())
                    && let Some(more) = data["more"].as_i64().and_then(|n| usize::try_from(n).ok())
                    && (more == 0 || !paths.is_empty())
                {
                    reads.entry(path).or_default().merge(paths, more);
                }
            }
            Ok((candidates, slow, reads))
        })
        .map_err(|e| format!("{e:?}"))?;
    candidates.sort_by(|a, b| b.1.total_cmp(&a.1));
    let mut clean = vec![];
    let mut unobserved = vec![];
    let mut suggestions = vec![];
    for path in slow {
        match reads.get(&path) {
            None => unobserved.push(path),
            Some(r) if r.paths.is_empty() => clean.push(path),
            Some(r) => suggestions.push(r.text(&path)),
        }
    }
    if !setup && (!candidates.is_empty() || !suggestions.is_empty()) {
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
    for text in suggestions {
        let prefix = if setup { "squeal setup: " } else { "  " };
        let _ = writeln!(io.stdout, "{prefix}{text}");
    }
    let cmd = if setup { "setup" } else { "warmup" };
    if !clean.is_empty() {
        let _ = writeln!(
            io.stdout,
            "squeal {cmd}: {} read no ignored path outside its declared inputs",
            clean.join(", ")
        );
    }
    if !unobserved.is_empty() {
        let _ = writeln!(
            io.stdout,
            "squeal {cmd}: no ignored read recorded for {}: not observed by this warm-up",
            unobserved.join(", ")
        );
    }
    Ok(())
}

#[derive(Default)]
struct Read {
    paths: BTreeSet<squeal_json::JsString>,
    more: usize,
    pools: usize,
}
impl Read {
    fn merge(&mut self, paths: &[Value], more: usize) {
        self.pools += 1;
        self.paths
            .extend(paths.iter().filter_map(Value::as_js_str).cloned());
        self.more = self.more.saturating_add(more);
    }
    fn text(&self, path: &str) -> String {
        let bounded = self.more > 0 && self.pools > 1;
        let count = self.paths.len() + if bounded { 0 } else { self.more };
        let noun = plural(count as f64, "gitignored path");
        let how = if bounded { "at least " } else { "" };
        let which = if count == 1 { "it" } else { "them" };
        let mut text = format!(
            "{path} read {how}{noun}, unkeyed: a change to {which} re-runs nothing; a test of build output Squeal does not produce belongs in its runner's exclude (vitest.exclude, or its project's exclude), for you or CI to run"
        );
        for p in &self.paths {
            use squeal_keys::volatile::{VtPattern, strip_vt_control};
            let name = strip_vt_control(p, VtPattern::Node24_21);
            text.push_str(&format!("\n    {name}"));
        }
        if self.more > 0 {
            let up = if bounded { "up to " } else { "" };
            text.push_str(&format!("\n    and {up}{} more", self.more));
        }
        text
    }
}
