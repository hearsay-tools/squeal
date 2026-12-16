//! A named status checks both cursor revision and bytes before displaying a saved verdict.
use super::*;
use snapshot::{Scope, Snapshot};
use squeal_keys::files::{ObjectFormat, blob_hash};

fn keying(scope: &Scope, rev: i64) -> String {
    let last = scope
        .revision
        .map(|r| format!("last keyed at revision {r}"))
        .unwrap_or_else(|| "no keying yet".into());
    format!("lint has not keyed revision {rev} yet ({last})")
}
fn pending(mut o: Object, reason: &str, waits: &str, cpu: Option<LintCpuWait>) -> Object {
    o.insert("outcome", "pending");
    o.insert("reason", reason);
    o.insert("waits", waits);
    if let Some(cpu) = cpu {
        o.insert("cpuWait", cpu.json());
    }
    o
}
fn unknown(mut o: Object, reason: &str) -> Object {
    o.insert("outcome", "unknown");
    o.insert("reason", reason);
    o
}
fn waiting(o: Object, s: &LintKnownState, scope: &Scope) -> Object {
    let path = &s.check.path;
    if let Some((group, at)) = scope.hold(path) {
        let reason = match at {
            "manual" => format!("waits for squeal run {group}"),
            "commit" => format!("waits for a commit (group {group})"),
            _ => format!("waits for the agent to {at} (group {group})"),
        };
        return pending(o, &reason, "held", None);
    }
    if s.outcome != LintOutcome::Pending {
        return pending(
            o,
            "stale: lints again once the agent is idle",
            "stale",
            None,
        );
    }
    if !scope.quiet.contains(path) || scope.edited.contains(path) {
        return pending(o, "linting as an edited file", "linting", None);
    }
    let mut reason = "waits in the backlog of a full re-lint".to_owned();
    if let Some(w) = scope.cpu {
        reason.push_str(&format!(", {}", cpu_wait_words(&w)));
    }
    pending(o, &reason, "backlog", scope.cpu)
}
fn fresh(
    db: &LintStore<impl LintConnection>,
    s: &LintKnownState,
    scope: &Scope,
    rev: i64,
    bytes: &impl Fn(&str) -> Option<Vec<u8>>,
) -> Result<Object> {
    let mut o = json::subject(&s.check, true);
    if let Some(reason) = &scope.off {
        return Ok(unknown(o, &format!("lint is off: {reason}")));
    }
    if let Some(reason) = &scope.failed {
        return Ok(unknown(
            o,
            &format!("the last lint keying failed: {reason}"),
        ));
    }
    if scope.revision.is_none_or(|r| r < rev) {
        return Ok(pending(o, &keying(scope, rev), "keying", None));
    }
    if matches!(s.outcome, LintOutcome::Pass | LintOutcome::Fail) {
        let same = bytes(&s.check.path)
            .as_deref()
            .zip(s.judged.as_ref())
            .is_some_and(|(b, j)| {
                blob_hash(
                    b,
                    if j.blob.len() == 64 {
                        ObjectFormat::Sha256
                    } else {
                        ObjectFormat::Sha1
                    },
                ) == j.blob
            });
        if !same {
            return Ok(pending(
                o,
                "its saved result is of other bytes; lint has not keyed the file as it is now",
                "keying",
                None,
            ));
        }
    }
    if s.stale || s.outcome == LintOutcome::Pending {
        return Ok(waiting(o, s, scope));
    }
    if s.outcome == LintOutcome::Unknown {
        return Ok(unknown(
            o,
            s.reason.as_deref().unwrap_or("no reason recorded"),
        ));
    }
    o.insert("outcome", s.outcome.as_str());
    if s.outcome == LintOutcome::Fail
        && let Some(f) = findings_of(db, s)?
    {
        o.insert("findings", f.len() as i64);
    }
    Ok(o)
}
/// `files` are the named files on disk, including those for which no check exists yet.
/// Inside a borrowed transaction both callbacks must use preloaded data, never filesystem I/O.
pub fn named_lint_of(
    db: &LintStore<impl LintConnection>,
    id: &str,
    now: i64,
    revision: i64,
    files: &[String],
    named: impl Fn(&str) -> bool,
    bytes: impl Fn(&str) -> Option<Vec<u8>>,
) -> Result<Option<Value>> {
    let mut rows = vec![];
    for scope in Snapshot::read(db, id, now)?.tools {
        let mut checked = HashSet::new();
        for s in db.states(
            id,
            LintStateFilter {
                tool: Some(scope.tool),
                ..Default::default()
            },
        )? {
            if !named(&s.check.path) {
                continue;
            }
            let row = fresh(db, &s, &scope, revision, &bytes)?;
            checked.insert(s.check.path.clone());
            rows.push((s.check, Value::from(row)));
        }
        if scope.revision.is_some_and(|r| r < revision)
            && scope.off.is_none()
            && scope.failed.is_none()
        {
            for p in files.iter().filter(|p| !checked.contains(*p)) {
                let check = LintCheckId {
                    path: p.clone(),
                    tool: scope.tool,
                };
                let row = pending(
                    json::subject(&check, true),
                    &keying(&scope, revision),
                    "keying",
                    None,
                );
                rows.push((check, Value::from(row)));
            }
        }
    }
    if rows.is_empty() {
        return Ok(None);
    }
    let col = squeal_code::Collation::new("en");
    rows.sort_by(|(a, _), (b, _)| col.compare(&a.path, &b.path).then(a.tool.cmp(&b.tool)));
    let files: Vec<_> = rows.into_iter().map(|(_, v)| v).collect();
    let count = |s: &str| files.iter().filter(|v| v["outcome"] == s).count() as i64;
    Ok(Some(object! {
        "done" => count("pass") + count("fail"),
        "pending" => count("pending"),
        "failing" => count("fail"),
        "unknown" => count("unknown"),
        "files" => files
    }))
}
pub fn named_lint_waits(lint: Option<&Value>) -> usize {
    lint.and_then(|v| v["files"].as_array())
        .into_iter()
        .flatten()
        .filter(|f| matches!(f["waits"].as_str(), Some("linting" | "backlog" | "keying")))
        .count()
}
