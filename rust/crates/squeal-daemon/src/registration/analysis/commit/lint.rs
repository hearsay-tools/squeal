//! The commit side reads the lint pass's own cursor, inputs and judged blobs.
//! Releases travel on that same lane, never racing a second lint writer.
use super::*;
use crate::registration::analysis::lint::policy;
use rusqlite::Result;
use squeal_lint::{
    core::{LintOutcome, LintTool},
    pass::{LintMoment, lint_scope},
    store::{LintStateFilter, LintTx},
    surface::findings_of,
};

pub(in crate::registration::analysis) type Releases = HashMap<LintTool, Vec<(String, String)>>;
pub(super) struct Tally {
    pub counts: Value,
    pub waiting: Vec<Value>,
    pub releases: Releases,
}

fn meta(db: &LintTx<'_>, scope: &str, name: &str) -> Result<Value> {
    Ok(db
        .meta(&format!("lint-{name}:{scope}"))?
        .and_then(|v| parse(&v).ok())
        .unwrap_or(Value::Null))
}
fn inputs_match(cursor: &Value, inputs: &Value, side: &Side, input: &Input) -> bool {
    cursor["environment"].as_str().is_some()
        && inputs["environment"] == cursor["environment"]
        && inputs["installed"]
            .as_bool()
            .is_some_and(|installed| !installed || side.environment.is_empty())
        && inputs["files"].as_array().is_some_and(|files| {
            files.iter().all(|pair| {
                let Some(p) = pair[0].as_str() else {
                    return false;
                };
                match side.committed.get(p) {
                    Some(blob) => {
                        pair[1] == blob.as_str()
                            || (!side.different.contains(p)
                                && input
                                    .files
                                    .get(p)
                                    .is_some_and(|file| pair[1] == file.blob.as_str()))
                    }
                    None => pair[1].is_null(),
                }
            })
        })
}

#[derive(Default)]
struct Counts {
    files: i64,
    findings: i64,
    apart: i64,
    running: i64,
    unlisted: i64,
}
impl Counts {
    fn fields(&self, tool: Option<LintTool>) -> Object {
        let mut o = Object::new();
        if let Some(t) = tool {
            o.insert("tool", t.as_str());
            o.insert("files", self.files);
        }
        o.insert("findings", self.findings);
        o.insert("notDetermined", self.apart);
        o.insert("running", self.running);
        if self.unlisted != 0 {
            o.insert("unlisted", self.unlisted);
        }
        o
    }
}

pub(super) fn tally(
    pool: &Pool,
    input: &Input,
    id: &str,
    side: &Side,
    listed: i64,
    ask: bool,
    status: Progress,
) -> Option<Tally> {
    let policy = policy(input).ok().filter(|p| p.enabled)?;
    let mut changed: Vec<_> = side
        .changed
        .iter()
        .filter(|p| side.committed.contains_key(*p))
        .cloned()
        .collect();
    changed.sort_by(|a, b| squeal_keys::js::compare_utf16(a, b));
    let mut releases = Releases::new();
    let mut total = Counts::default();
    let mut tools = vec![];
    let mut waiting = vec![];
    let mut keyed = false;
    let mut off = None;
    let result = writer::snapshot(&pool.scratch, StoreKind::Lint, |tx| {
        let db = LintTx::new(tx);
        let mut sorted = policy.tools.clone();
        sorted.sort_by_key(|t| t.as_str());
        for tool in sorted {
            let scope = lint_scope(id, tool);
            let cursor = meta(&db, &scope, "cursor")?;
            let reason = db.meta(&format!("lint-off:{scope}"))?;
            let rev = cursor["revision"].as_i64();
            keyed |= rev.is_some() && reason.is_none();
            // Lane::replace clears the revision until this generation has
            // returned. A never-keyed, idle or failed tool owns no wait.
            let listing = status.pending && status.revision.is_none() && !status.problem;
            let active = reason.is_none() && (rev.is_some() || listing);
            let behind = active && rev.is_none_or(|r| r < listed);
            if off.is_none() {
                off = reason;
            }
            let at = policy.group_of(tool).map(|g| g.at);
            let commit = at == Some(LintMoment::Commit);
            let inputs = inputs_match(&cursor, &meta(&db, &scope, "inputs")?, side, input);
            let program = meta(&db, &scope, "program")?;
            let extensions: Vec<_> = program["extensions"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect();
            let differs = side
                .different
                .iter()
                .any(|p| squeal_keys::lint::holds_blob(p, &extensions));
            let whole: HashSet<_> = program["files"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect();
            let states = db.states(
                id,
                LintStateFilter {
                    tool: Some(tool),
                    paths: Some(&changed),
                    outcome: None,
                },
            )?;
            let by_path: HashMap<_, _> = states.iter().map(|s| (&s.check.path, s)).collect();
            let mut own = Counts::default();
            for path in &changed {
                // Git can store normalized bytes. Once Side has proved that
                // conversion, use the *raw* listed blob throughout the lint
                // lane, including waiting and the post-completion judgment.
                let raw = input
                    .files
                    .get(path)
                    .filter(|_| !side.different.contains(path))
                    .map(|f| &f.blob);
                let matching = raw.is_some();
                let release = ask && commit && active && matching;
                if release && let Some(blob) = raw {
                    releases
                        .entry(tool)
                        .or_default()
                        .push((path.clone(), blob.clone()));
                }
                let mut wait = release;
                if let Some(state) = by_path.get(path) {
                    own.files += 1;
                    if state.outcome == LintOutcome::Pending
                        && active
                        && matching
                        && inputs
                        && at != Some(LintMoment::Manual)
                        && (!commit || release)
                    {
                        own.running += 1;
                        wait = true;
                    } else if !state.stale
                        && !matches!(state.outcome, LintOutcome::Pending | LintOutcome::Unknown)
                        && inputs
                        && state.judged.as_ref().is_some_and(|j| Some(&j.blob) == raw)
                        && !(differs && whole.contains(path.as_str()))
                        && let Some(findings) = findings_of(&db, state)?
                    {
                        own.findings += findings.len() as i64;
                    } else {
                        own.apart += 1;
                    }
                } else if behind {
                    own.unlisted += 1;
                    wait |= matching;
                }
                if wait && let Some(blob) = raw {
                    waiting.push(object! {"tool"=>tool.as_str(),"path"=>path,"blob"=>blob});
                }
            }
            total.running += own.running;
            total.findings += own.findings;
            total.apart += own.apart;
            if own.files + own.unlisted > 0 {
                tools.push(Value::Object(own.fields(Some(tool))));
            }
        }
        Ok(())
    });
    if let Err(err) = result {
        eprintln!("commit lint snapshot {id}: {err}");
        return None;
    }
    let mut counts = total.fields(None);
    let empty = tools.is_empty();
    counts.insert("tools", tools);
    if empty {
        let reason = if !keyed && let Some(reason) = off {
            format!("off: {reason}")
        } else if keyed && waiting.is_empty() {
            "no changed file is linted".into()
        } else {
            "the lint pass has not listed the changed files yet".into()
        };
        counts.insert("notRun", reason);
    }
    Some(Tally {
        counts: counts.into(),
        waiting,
        releases,
    })
}

pub(super) fn ended(
    pool: &Pool,
    input: &Input,
    id: &str,
    newest: &Value,
    status: Progress,
) -> bool {
    let Some(rows) = newest["waiting"]["lint"]
        .as_array()
        .filter(|r| !r.is_empty())
    else {
        return true;
    };
    let Ok(policy) = policy(input) else {
        return true;
    };
    if !policy.enabled || status.problem {
        return true;
    }
    if status.revision.is_none() {
        return !status.pending;
    }
    let revision = newest["revision"].as_i64().unwrap_or_default();
    writer::snapshot(&pool.scratch, StoreKind::Lint, |tx| {
        let db = LintTx::new(tx);
        for &tool in &policy.tools {
            let own: HashMap<_, _> = rows
                .iter()
                .filter(|r| r["tool"] == tool.as_str())
                .filter_map(|r| Some((r["path"].as_str()?, r["blob"].as_str()?)))
                .collect();
            if own.is_empty() {
                continue;
            }
            let scope = lint_scope(id, tool);
            let Some(rev) = meta(&db, &scope, "cursor")?["revision"].as_i64() else {
                continue;
            };
            if db.meta(&format!("lint-off:{scope}"))?.is_some() {
                continue;
            }
            if rev < revision {
                return Ok(false);
            }
            let commit = policy
                .group_of(tool)
                .is_some_and(|g| g.at == LintMoment::Commit);
            let released = meta(&db, &scope, "release")?;
            for state in db.states(
                id,
                LintStateFilter {
                    tool: Some(tool),
                    paths: None,
                    outcome: Some(LintOutcome::Pending),
                },
            )? {
                let path = state.check.path.as_str();
                if let Some(&blob) = own.get(path)
                    && input.files.get(path).is_some_and(|f| f.blob == blob)
                    && (!commit || released[path] == blob)
                {
                    return Ok(false);
                }
            }
        }
        Ok(true)
    })
    .unwrap_or_else(|e| {
        eprintln!("commit lint wait {id}: {e}");
        true
    })
}
