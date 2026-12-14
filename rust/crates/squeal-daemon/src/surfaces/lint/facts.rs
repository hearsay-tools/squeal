use super::{Budget, Connection, Mark, RegistrationLine, Result, Value, plural};
use squeal_keys::js::js_trim;

#[derive(Default)]
pub(super) struct Facts {
    pub mark: Mark,
    pub cut: i64,
    pub complete: bool,
    pub failing: usize,
    pub stale: usize,
    pub config: bool,
    progress: Option<String>,
    failed: Option<String>,
    off: Option<String>,
}

fn reason(what: &str, text: &str) -> String {
    let line = js_trim(text.split('\n').next().unwrap_or_default());
    format!("Lint: {what}: {}.", line.strip_suffix('.').unwrap_or(line))
}

fn number(v: &Value) -> Option<f64> {
    match v {
        Value::Real(n) => Some(*n),
        Value::Int(n) => Some(*n as f64),
        _ => None,
    }
}
fn wait(w: &Value) -> String {
    let cause = match w["cause"].as_str() {
        Some("share") => "waiting for this worktree's share of the worker pool".into(),
        Some("queue") => "waiting in line for a free worker of the pool".into(),
        _ => {
            let busy = number(&w["busy"])
                .map(|n| format!("{} busy, ", n.round()))
                .unwrap_or_default();
            let limit = number(&w["limit"]).unwrap_or_default();
            format!(
                "waiting for CPU ({busy}limit {})",
                (limit * 100.).round() / 100.
            )
        }
    };
    format!("; {cause}")
}

impl Facts {
    pub fn read(
        db: &Connection,
        wt: &str,
        at: i64,
        told: Option<i64>,
        budget: &mut Budget,
    ) -> Result<Self> {
        let mut f = Self::default();
        let k = budget.json(db, &format!("lint-keying:{wt}"))?;
        if k["at"].as_i64().is_some()
            && k["revision"].as_i64().is_some()
            && matches!(k["mode"].as_str(), Some("first" | "config"))
            && let (Some(seq), Some(cut)) = (k["seq"].as_i64(), k["transition"].as_i64())
        {
            f.mark.keying = seq;
            f.cut = cut;
            f.config = k["mode"] == "config";
        }
        f.mark.transition = db.query_row(
            "SELECT coalesce(max(id),0) FROM transitions WHERE worktree_id=?",
            [wt],
            |r| r.get(0),
        )?;
        // A regular delivery with no new keying only needs candidate states.
        // Scan all states for registration or a possible keying summary.
        let count = told.is_none_or(|seq| f.mark.keying > seq);
        let (total, pending) = if count {
            db.query_row(
                "SELECT count(*), count(*) FILTER(WHERE outcome='pending'),
                    count(*) FILTER(WHERE outcome='fail' AND stale=0),
                    count(*) FILTER(WHERE stale=1) FROM states WHERE worktree_id=?",
                [wt],
                |r| {
                    f.failing = r.get::<_, u32>(2)? as usize;
                    f.stale = r.get::<_, u32>(3)? as usize;
                    Ok((r.get::<_, u32>(0)? as usize, r.get::<_, u32>(1)? as usize))
                },
            )?
        } else {
            (0, 0)
        };
        let mut keyed = false;
        let mut live = false;
        let mut offs = Vec::new();
        let mut held = 0;
        let mut waiting = false;
        let mut quiet = false;
        let mut cpu = None;
        let mut earliest = i64::MAX;
        for (tool, scope) in [
            ("eslint", wt.to_owned()),
            ("oxlint", format!("{wt}:oxlint")),
        ] {
            let cursor = budget.json(db, &format!("lint-cursor:{scope}"))?;
            let active =
                cursor["revision"].as_i64().is_some() && cursor["environment"].as_str().is_some();
            keyed |= active;
            if let Some(reason) = budget.meta(db, &format!("lint-off:{scope}"))? {
                offs.push(reason);
            } else {
                live |= active;
            }
            f.failed = f
                .failed
                .or(budget.meta(db, &format!("lint-failed:{scope}"))?);
            f.mark.failures += budget
                .json(db, &format!("lint-failures:{scope}"))?
                .as_i64()
                .unwrap_or(0);
            f.mark.offs += budget
                .json(db, &format!("lint-offs:{scope}"))?
                .as_i64()
                .unwrap_or(0);
            if !count {
                continue;
            }
            let w = budget.json(db, &format!("lint-cpu-wait:{scope}"))?;
            if let (Some(since), Some(last)) = (w["since"].as_i64(), w["at"].as_i64())
                && at.saturating_sub(last) <= 30_000
                && since < earliest
                && number(&w["limit"]).is_some()
            {
                earliest = since;
                cpu = Some(w);
            }
            if pending == 0 {
                continue;
            }
            let paths = budget.json(db, &format!("lint-quiet:{scope}"))?;
            let paths: std::collections::HashSet<_> = paths
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect();
            let holds = budget.meta(db, &format!("lint-held:{scope}"))?.is_some();
            let released = budget.json(db, &format!("lint-release:{scope}"))?;
            let mut stmt = db.prepare(
                "SELECT path FROM states s JOIN checks c ON c.id=s.check_id
                 WHERE worktree_id=? AND tool=? AND outcome='pending' ORDER BY path",
            )?;
            for path in stmt.query_map([wt, tool], |r| {
                budget.row(r)?;
                r.get::<_, String>(0)
            })? {
                let path = path?;
                let is_quiet = paths.contains(path.as_str());
                quiet |= is_quiet;
                if holds && released[path.as_str()].as_str().is_none() {
                    held += 1;
                } else {
                    waiting |= is_quiet;
                }
            }
        }
        f.complete = keyed && !quiet;
        if !f.complete {
            f.mark.keying = (f.mark.keying - 1).max(0);
        }
        if !live {
            offs.sort_by_key(|s| {
                s.starts_with("no ESLint installed in ") || s.starts_with("no oxlint installed in ")
            });
            f.off = offs.into_iter().next();
        }
        if told.is_none() && (!keyed || waiting) {
            let words = if total == held {
                "linting has not started".into()
            } else {
                format!(
                    "linting, {} of {}",
                    total - pending,
                    plural(total - held, "file")
                )
            };
            f.progress = Some(format!(
                "Lint: {words}{}.",
                cpu.as_ref().map(wait).unwrap_or_default()
            ));
        }
        Ok(f)
    }
    fn stale(&self) -> String {
        if self.stale == 0 {
            String::new()
        } else {
            format!(", {} stale", self.stale)
        }
    }
    pub fn registration(&self) -> RegistrationLine {
        if let Some(s) = &self.off {
            RegistrationLine::plain(reason("off", s), false)
        } else if let Some(s) = &self.failed {
            RegistrationLine::plain(reason("unknown", s), false)
        } else if let Some(s) = &self.progress {
            RegistrationLine::plain(s.clone(), true)
        } else {
            RegistrationLine {
                before: format!(
                    "Lint: {} with findings{}; ",
                    plural(self.failing, "file"),
                    self.stale()
                ),
                after: Some(" lint lists them.".into()),
                in_progress: false,
            }
        }
    }
    pub fn summary(&self, cmd: &str) -> String {
        if self.config {
            format!(
                "Lint config changed: {} with findings now{}; {cmd} lint lists them.",
                plural(self.failing, "file"),
                self.stale()
            )
        } else {
            format!(
                "Lint: {} with findings{}; {cmd} lint lists them.",
                plural(self.failing, "file"),
                self.stale()
            )
        }
    }
    pub fn notices(&self, old: &Mark, notes: &mut Vec<squeal_json::JsString>) -> Vec<String> {
        let mut reasons = Vec::new();
        if self.mark.failures > old.failures
            && let Some(s) = &self.failed
        {
            notes.push("lint unknown".into());
            reasons.push(reason("unknown", s));
        }
        if self.mark.offs > old.offs
            && let Some(s) = &self.off
        {
            notes.push("lint off".into());
            reasons.push(reason("off", s));
        }
        reasons
    }
}
