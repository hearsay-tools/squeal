//! Read the pass's meta records once per tool. Held quiet files delay a summary but do not
//! inflate the progress denominator: no lint can run for them yet.
use super::*;

pub fn counts_of(states: &[LintKnownState]) -> LintCounts {
    let mut c = LintCounts {
        files: states.len(),
        ..Default::default()
    };
    let mut reasons = HashMap::new();
    for s in states {
        c.stale += usize::from(s.stale);
        match s.outcome {
            LintOutcome::Fail if !s.stale => c.failing += 1,
            LintOutcome::Pending => c.pending += 1,
            LintOutcome::Unknown => {
                c.unknown += 1;
                *reasons
                    .entry(
                        s.reason
                            .clone()
                            .unwrap_or_else(|| "no reason recorded".into()),
                    )
                    .or_insert(0usize) += 1;
            }
            _ => {}
        }
    }
    c.reasons = reasons.into_iter().collect();
    let col = squeal_code::Collation::new("en");
    c.reasons
        .sort_by(|(a, n), (b, m)| m.cmp(n).then_with(|| col.compare(a, b)));
    c
}
pub fn findings_of(
    db: &LintStore<impl LintConnection>,
    s: &LintKnownState,
) -> Result<Option<Vec<LintFinding>>> {
    if let Some(j) = &s.judged
        && j.outcome == JudgedOutcome::Fail
    {
        return Ok(db.result(&s.check, &j.key)?.map(|r| r.findings));
    }
    Ok(Some(vec![]))
}
fn numeric(v: &Value) -> Option<f64> {
    match v {
        Value::Int(n) => Some(*n as f64),
        Value::Real(n) => Some(*n),
        _ => None,
    }
}
fn cpu(v: &Value, now: i64) -> Option<LintCpuWait> {
    if now.saturating_sub(v["at"].as_i64()?) > 30000 {
        return None;
    }
    let busy = match v.get("busy")? {
        Value::Null => None,
        x => Some(numeric(x)?),
    };
    let cause = match v["cause"].as_str() {
        Some("share") => LintWaitCause::Share,
        Some("queue") => LintWaitCause::Queue,
        _ => LintWaitCause::Ceiling,
    };
    Some(LintCpuWait {
        since: v["since"].as_i64()?,
        busy,
        limit: numeric(&v["limit"])?,
        cause,
    })
}
fn json(db: &LintStore<impl LintConnection>, key: &str) -> Result<Value> {
    Ok(db
        .meta(key)?
        .and_then(|s| parse(&s).ok())
        .unwrap_or(Value::Null))
}
fn paths(v: &Value) -> HashSet<String> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|s| s.as_str().map(str::to_owned))
        .collect()
}
fn hold(raw: String) -> (String, String) {
    if let Ok(v) = parse(&raw)
        && let (Some(group), Some(at @ ("pause" | "stop" | "manual" | "commit"))) =
            (v["group"].as_str(), v["at"].as_str())
    {
        return (group.into(), at.into());
    }
    (raw, "commit".into())
}
pub(super) struct Scope {
    pub tool: LintTool,
    pub revision: Option<i64>,
    pub quiet: HashSet<String>,
    pub edited: HashSet<String>,
    pub cpu: Option<LintCpuWait>,
    held: Option<(String, String)>,
    released: Value,
    pub off: Option<String>,
    pub failed: Option<String>,
    failures: i64,
    offs: i64,
}
impl Scope {
    pub fn hold(&self, path: &str) -> Option<(&str, &str)> {
        let (group, at) = self.held.as_ref()?;
        self.released[path]
            .as_str()
            .is_none()
            .then_some((group, at))
    }
    fn read(
        db: &LintStore<impl LintConnection>,
        id: &str,
        tool: LintTool,
        now: i64,
    ) -> Result<Self> {
        let scope = if tool == LintTool::Eslint {
            id.into()
        } else {
            format!("{id}:{tool}")
        };
        let get = |key: &str| json(db, &format!("lint-{key}:{scope}"));
        let raw = |key: &str| db.meta(&format!("lint-{key}:{scope}"));
        let cursor = get("cursor")?;
        let revision = cursor["environment"]
            .as_str()
            .and_then(|_| cursor["revision"].as_i64());
        Ok(Self {
            tool,
            revision,
            quiet: paths(&get("quiet")?),
            edited: paths(&get("edited")?),
            cpu: cpu(&get("cpu-wait")?, now),
            held: raw("held")?.map(hold),
            released: get("release")?,
            off: raw("off")?,
            failed: raw("failed")?,
            failures: get("failures")?.as_i64().unwrap_or(0),
            offs: get("offs")?.as_i64().unwrap_or(0),
        })
    }
}
#[derive(Default)]
pub(super) struct Keying {
    pub seq: i64,
    pub transition: i64,
    pub revision: i64,
    pub mode: Option<SummaryReason>,
}
fn read_keying(v: &Value) -> Option<Keying> {
    v["at"].as_i64()?;
    let mode = match v["mode"].as_str()? {
        "first" => SummaryReason::First,
        "config" => SummaryReason::Config,
        _ => return None,
    };
    Some(Keying {
        seq: v["seq"].as_i64()?,
        transition: v["transition"].as_i64()?,
        revision: v["revision"].as_i64()?,
        mode: Some(mode),
    })
}
pub(super) struct Snapshot {
    pub tools: [Scope; 2],
    pub keying: Keying,
    pub reasons: LintReasons,
    pub failures: i64,
    pub offs: i64,
}
impl Snapshot {
    pub fn read(db: &LintStore<impl LintConnection>, id: &str, now: i64) -> Result<Self> {
        let tools = [
            Scope::read(db, id, LintTool::Eslint, now)?,
            Scope::read(db, id, LintTool::Oxlint, now)?,
        ];
        let keying = read_keying(&json(db, &format!("lint-keying:{id}"))?).unwrap_or_default();
        let lints = tools
            .iter()
            .any(|s| s.off.is_none() && s.revision.is_some());
        let (mut shown, missing): (Vec<_>, Vec<_>) =
            tools.iter().filter_map(|s| s.off.clone()).partition(|s| {
                !(s.starts_with("no ESLint installed in ")
                    || s.starts_with("no oxlint installed in "))
            });
        let off = if lints {
            None
        } else if shown.is_empty() {
            missing.into_iter().next()
        } else {
            Some(shown.remove(0))
        };
        let reasons = LintReasons {
            off,
            tools_off: shown,
            failed: tools.iter().find_map(|s| s.failed.clone()),
            unreadable: None,
        };
        Ok(Self {
            failures: tools.iter().map(|t| t.failures).sum(),
            offs: tools.iter().map(|t| t.offs).sum(),
            tools,
            keying,
            reasons,
        })
    }
    pub fn keyed(&self) -> bool {
        self.tools.iter().any(|s| s.revision.is_some())
    }
    pub fn keying_linted(&self, states: &[LintKnownState]) -> bool {
        self.keyed()
            && !self.tools.iter().any(|s| {
                states.iter().any(|state| {
                    state.check.tool == s.tool
                        && state.outcome == LintOutcome::Pending
                        && s.quiet.contains(&state.check.path)
                })
            })
    }
    pub fn status(&self, states: &[LintKnownState]) -> LintStatus {
        let mut status = LintStatus {
            counts: counts_of(states),
            reasons: self.reasons.clone(),
            ..Default::default()
        };
        let mut waiting = !self.keyed();
        let mut held = 0;
        for scope in &self.tools {
            for s in states
                .iter()
                .filter(|s| s.outcome == LintOutcome::Pending && s.check.tool == scope.tool)
            {
                let path = &s.check.path;
                let Some((group, at)) = scope.hold(path) else {
                    waiting |= scope.quiet.contains(path);
                    continue;
                };
                held += 1;
                match at {
                    "pause" | "stop" => status.awaiting_pause += 1,
                    "manual" => {
                        if let Some((_, n)) =
                            status.awaiting_run.iter_mut().find(|(g, _)| g == group)
                        {
                            *n += 1;
                        } else {
                            status.awaiting_run.push((group.into(), 1));
                        }
                    }
                    _ => {}
                }
            }
        }
        if waiting {
            status.linting = Some(LintProgress {
                done: states.len() - status.counts.pending,
                total: states.len() - held,
                cpu_wait: self
                    .tools
                    .iter()
                    .filter_map(|s| s.cpu)
                    .min_by_key(|w| w.since),
            });
        }
        status
    }
}
