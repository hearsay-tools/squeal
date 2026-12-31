//! Stored and replaced failures, selected before applying the list limit.
pub(crate) mod records;
mod text;
use crate::{Io, code};
use records::*;
use squeal_json::{Object, Value, object};
use squeal_states::model::{CheckId, Kind};
use squeal_store::{
    Snapshot,
    failed_runners::{FailedRunner, FailedRunners},
    layout::find_worktree_root,
};
use std::{collections::HashSet, path::Path};
const USAGE: &str = "usage: squeal failures [<test file or directory>...] [--check <text>]... [--error <text>]...\n                       [--per-check] [--limit <n>|all] [--all-worktrees] [--since <duration>]\n                       [--json]";
#[derive(Default)]
struct Options {
    json: bool,
    all: bool,
    per: bool,
    checks: Vec<String>,
    errors: Vec<String>,
    paths: Vec<String>,
    limit: Option<i64>,
    since: Option<f64>,
}
fn duration(v: &str) -> Option<f64> {
    let mut chars = squeal_keys::js::js_trim(v).chars();
    let unit = match chars.next_back()? {
        's' => 1000.,
        'm' => 60000.,
        'h' => 3600000.,
        'd' => 86400000.,
        _ => return None,
    };
    let digits = chars.as_str();
    if !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some(digits.parse::<f64>().ok()? * unit)
}
fn parse(args: &[String], io: &Io<'_>) -> Result<Options, String> {
    let mut o = Options::default();
    let mut iter = args.iter();
    let mut limit = "20";
    let mut since = None;
    while let Some(arg) = iter.next() {
        let (key, value) = arg
            .split_once('=')
            .map_or((arg.as_str(), None), |(k, v)| (k, Some(v)));
        if matches!(key, "--check" | "--error" | "--limit" | "--since") {
            let v = value.unwrap_or_else(|| iter.next().map(String::as_str).unwrap_or_default());
            match key {
                "--check" => o.checks.push(v.into()),
                "--error" => o.errors.push(v.into()),
                "--limit" => limit = v,
                _ => since = Some(v),
            }
        } else {
            match arg.as_str() {
                "--json" => o.json = true,
                "--per-check" => o.per = true,
                "--all-worktrees" => o.all = true,
                _ if arg.starts_with('-') => return Err(format!("unexpected argument \"{arg}\"")),
                _ => o.paths.push(arg.clone()),
            }
        }
    }
    if let Some(v) = since {
        o.since = Some(
            io.now
                - duration(v).ok_or_else(|| {
                    format!("--since takes a duration such as 90s, 30m, 2h or 1d, not \"{v}\"")
                })?,
        );
    }
    if limit != "all" {
        o.limit = Some(
            limit
                .parse::<i64>()
                .ok()
                .filter(|n| {
                    (1..=squeal_json::MAX_SAFE_INTEGER).contains(n)
                        && limit.bytes().all(|b| b.is_ascii_digit())
                })
                .ok_or_else(|| {
                    format!(
                        "--limit takes a positive whole number such as 50, or all, not \"{limit}\""
                    )
                })?,
        );
    }
    if o.checks.iter().any(String::is_empty) {
        return Err("--check takes a part of a check name".into());
    }
    if o.errors.iter().any(String::is_empty) {
        return Err("--error takes a part of an error".into());
    }
    if let Some(root) = find_worktree_root(&io.cwd) {
        for p in &mut o.paths {
            let rel = code::relative(&root, &io.cwd, p);
            if rel == ".." || rel.starts_with("../") {
                return Err(format!(
                    "\"{p}\" is outside the worktree {}",
                    root.display()
                ));
            }
            *p = if rel.is_empty() { ".".into() } else { rel };
        }
    }
    Ok(o)
}
pub fn run(args: &[String], io: &mut Io<'_>) -> u8 {
    let opts = match parse(args, io) {
        Ok(o) => o,
        Err(e) => {
            let _ = writeln!(io.stderr, "squeal failures: {e}\n{USAGE}");
            return 2;
        }
    };
    let look = crate::status_wait::look::first(&io.cwd);
    let mut report = code::with_store(&io.cwd, |s, root, _, id| read(s, root, id, &opts))
        .unwrap_or_else(|e| e.to_object().into());
    let out = if opts.json {
        look.tell(&mut report);
        squeal_json::to_string_pretty(&report)
    } else {
        look.lead(io.stdout);
        for failed in report["failedRunners"].as_array().into_iter().flatten() {
            let why = failed["message"].as_str().unwrap_or_default();
            let _ = writeln!(io.stdout, "Not every test file is known: {why}");
        }
        text::format(&report, &opts)
    };
    let _ = writeln!(io.stdout, "{out}");
    look.code(u8::from(report["available"].as_bool() != Some(true)))
}
struct Hit {
    at: i64,
    check: CheckId,
    source: Source,
}
enum Source {
    Stored(i64),
    Kept(Value),
}
impl Options {
    fn matches(&self, c: &CheckId) -> bool {
        (self.paths.is_empty()
            || self.paths.iter().any(|p| {
                p == "."
                    || c.test_path == *p
                    || c.test_path
                        .strip_prefix(p)
                        .is_some_and(|s| s.starts_with('/'))
            }))
            && (self.checks.is_empty() || {
                let full = name(c);
                self.checks.iter().any(|v| full.contains(v))
            })
    }
}
fn hits(s: &Snapshot<'_>, id: &str, o: &Options) -> Read<Vec<Hit>> {
    // Scan the small partial index, fetching error stacks only for listed entries.
    let sql="SELECT r.rowid, r.recorded_at, c.kind, c.project, c.test_path, c.full_name
        FROM results r INDEXED BY results_by_failure CROSS JOIN checks c ON c.id=r.check_id
        WHERE r.failure_id IS NOT NULL AND r.outcome='fail' AND (?1 OR r.worktree_id=?2)
        AND (?3 IS NULL OR r.recorded_at>=?3) AND (?4='[]' OR EXISTS
        (SELECT 1 FROM json_each(?4) e JOIN failure_texts f ON f.id=r.failure_id WHERE instr(f.summary,e.value)>0))
        ORDER BY r.recorded_at DESC,r.rowid DESC";
    let mut stmt = s.connection().prepare(sql).map_err(|e| s.error(e))?;
    let mut rows = stmt
        .query((
            o.all,
            id,
            o.since,
            squeal_json::to_string(&Value::from(&o.errors)),
        ))
        .map_err(|e| s.error(e))?;
    let mut found = vec![];
    while let Some(row) = rows.next().map_err(|e| s.error(e))? {
        let text = |i: usize| row.get::<_, String>(i).map_err(|e| s.error(e));
        let kind = Kind::of(&text(2)?).unwrap_or(Kind::File);
        let check = CheckId {
            kind,
            project: text(3)?,
            test_path: text(4)?,
            full_name: (kind == Kind::Test).then(|| text(5)).transpose()?,
        };
        if o.matches(&check) {
            found.push(Hit {
                at: row.get(1).map_err(|e| s.error(e))?,
                check,
                source: Source::Stored(row.get(0).map_err(|e| s.error(e))?),
            });
        }
    }
    for r in kept(s)? {
        let p = &r["provenance"];
        let at = p["recordedAt"].as_i64().unwrap_or_default();
        let check = check(&r["check"]);
        if (o.all || p["worktreeId"] == id)
            && o.since.is_none_or(|t| at as f64 >= t)
            && o.matches(&check)
            && (o.errors.is_empty() || o.errors.iter().any(|e| str_of(&r["summary"]).contains(e)))
        {
            found.push(Hit {
                at,
                check,
                source: Source::Kept(r),
            });
        }
    }
    found.sort_by_key(|h| std::cmp::Reverse(h.at));
    if o.per {
        let mut seen = HashSet::new();
        found.retain(|h| seen.insert(h.check.clone()));
    }
    Ok(found)
}
fn read(s: &Snapshot<'_>, root: &Path, id: &str, o: &Options) -> Read<Value> {
    let roots = roots(s)?;
    let loads = meta(s, "failed-run-loads")?;
    let found = hits(s, id, o)?;
    let total = found.len() as i64;
    let replaced = found
        .iter()
        .filter(|h| matches!(h.source, Source::Kept(_)))
        .count() as i64;
    let limit = o.limit.unwrap_or(total);
    let failures = found
        .into_iter()
        .take(limit as usize)
        .map(|h| entry(s, h, &roots, &loads))
        .collect::<Read<Vec<_>>>()?;
    let selection = object! {"paths" => &o.paths,"checks" => &o.checks,"errors" => &o.errors,"perCheck" => o.per};
    let mut report = object! {
        "schemaVersion" => 1i64,
        "available" => true,
        "worktreeId" => id,
        "worktreeRoot" => roots[id].as_str().unwrap_or(&root.to_string_lossy()),
        "allWorktrees" => o.all,
        "since" => o.since,
        "selection" => selection,
        "failures" => failures,
        "total" => total,
        "replaced" => replaced,
        "limit" => limit
    };
    // Without them "no failures" would say too much (032-1267).
    let failed = FailedRunners::read(s, id)?;
    if !failed.is_empty() {
        let runners = failed.runners.iter().map(FailedRunner::json).collect();
        if let Value::Object(report) = &mut report {
            report.insert("failedRunners", Value::Array(runners));
        }
    }
    Ok(report)
}
fn entry(s: &Snapshot<'_>, hit: Hit, roots: &Value, loads: &Value) -> Read<Value> {
    let c = hit.check;
    let (r, errors) = match hit.source {
        Source::Stored(row) => {
            let r = stored(s, &c, row)?;
            let errors = r["errors"].clone();
            (r, errors)
        }
        Source::Kept(r) => {
            let (_, errors) = failure_text(s, &r["failureId"])?;
            (r, errors)
        }
    };
    let p = &r["provenance"];
    let id = str_of(&p["worktreeId"]);
    let run = str_of(&p["runId"]);
    let mut out = Object::new();
    out.insert("check", r["check"].clone());
    out.insert("worktreeId", id);
    out.insert("worktreeRoot", roots[id].clone());
    for k in ["revision", "commit", "dirty", "recordedAt"] {
        out.insert(k, p[k].clone());
    }
    for k in ["durationMs", "fingerprint", "summary"] {
        out.insert(k, r[k].clone());
    }
    out.insert("runId", run);
    out.insert("location", r["location"].clone());
    if let Some(frame) = squeal_states::test_file_frame(&c, array(&errors)) {
        out.insert("testFileFrame", frame);
    }
    out.insert(
        "loadPerCpu",
        number(r.get("loadPerCpu").unwrap_or(&loads[run])),
    );
    if let Value::Object(mut by) = r["replacedBy"].clone() {
        by.insert(
            "worktreeRoot",
            roots[str_of(&r["replacedBy"]["worktreeId"])].clone(),
        );
        out.insert("replacedBy", by);
    }
    out.insert(
        "active",
        !s.select(
            "test_file_keys",
            &["key"],
            "WHERE worktree_id=? AND project=? AND path=?",
            (id, &c.project, &c.test_path),
        )?
        .is_empty(),
    );
    Ok(out.into())
}
