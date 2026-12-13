use super::{
    Connection, Error, Facts, JsString, LintCheck, Mark, Patch, Read, Result, View, name, parse,
    plural,
};
use rusqlite::OptionalExtension;
use squeal_keys::js::is_js_whitespace;
use std::collections::{BTreeMap, HashMap};

pub(super) struct Entry {
    pub id: i64,
    pub rank: u8,
    pub check: LintCheck,
    stale: bool,
    net: Net,
}

// Net changes cancel by (rule,message), not location. Preserve first-seen order.
type Finding = (Option<JsString>, JsString);
#[derive(Default)]
struct Net {
    order: Vec<Finding>,
    counts: HashMap<Finding, i64>,
}
impl Net {
    fn add(&mut self, raw: &str, sign: i64) -> Result<()> {
        let data = parse(raw).map_err(|_| Error::InvalidQuery)?;
        for f in data.as_array().ok_or(Error::InvalidQuery)? {
            let key = (
                f["rule"].as_js_str().cloned(),
                f["message"].as_js_str().ok_or(Error::InvalidQuery)?.clone(),
            );
            if !self.counts.contains_key(&key) {
                self.order.push(key.clone());
            }
            *self.counts.entry(key).or_default() += sign;
        }
        Ok(())
    }
    fn append(&self, line: &mut JsString) {
        let mut single = None;
        let mut total = 0;
        for sign in [1, -1] {
            let mut rules = Vec::new();
            let mut counts = HashMap::new();
            for k in &self.order {
                let n = self.counts[k] * sign;
                if n <= 0 {
                    continue;
                }
                total += n;
                if sign == 1 && k.0.is_some() {
                    single = Some(&k.1);
                }
                let rule = k.0.clone().unwrap_or_else(|| first_line(&k.1));
                if !counts.contains_key(&rule) {
                    rules.push(rule.clone());
                }
                *counts.entry(rule).or_insert(0) += n;
            }
            for rule in rules.iter().take(3) {
                line.push_str(&format!(", {:+} ", counts[rule] * sign));
                line.push_js(rule);
            }
            let more = rules.iter().skip(3).map(|k| counts[k]).sum::<i64>();
            if more > 0 {
                line.push_str(&format!(", {:+} more", more * sign));
            }
        }
        if total == 1
            && let Some(message) = single
        {
            line.push_str(" (");
            line.push_js(&first_line(message));
            line.push_str(")");
        }
    }
}
fn first_line(s: &JsString) -> JsString {
    let units: Vec<_> = s.units().take_while(|&u| u != 10).collect();
    let space = |u: &u16| char::from_u32(*u as u32).is_some_and(is_js_whitespace);
    let start = units.iter().take_while(|u| space(u)).count();
    let end = units
        .iter()
        .rposition(|u| !space(u))
        .map_or(start, |i| i + 1);
    JsString::from_utf16(units[start..end].to_vec())
}
impl Entry {
    pub fn line(&self) -> JsString {
        let subject = self.check.subject();
        match self.rank {
            1 => return format!("PASS lint: {subject}: no findings").into(),
            2 => return format!("RESOLVED lint: {subject}: deleted or no longer linted").into(),
            _ => {}
        }
        let findings = self
            .check
            .findings
            .map_or_else(|| "findings not stored".into(), |n| plural(n, "finding"));
        let mut line = JsString::from(format!("FAIL lint: {subject}: {findings}"));
        if self.stale {
            line.push_str(
                " (an input changed since it was linted; linting resumes when the agent is idle)",
            );
        }
        self.net.append(&mut line);
        line
    }
}

#[derive(Default)]
struct Candidate {
    last: Option<i64>,
    net: Net,
}

pub(super) fn plan(
    db: &Connection,
    read: Read<'_>,
    old: &Mark,
    f: &mut Facts,
    patch: &mut Patch,
) -> Result<Vec<Entry>> {
    let wt = &read.target.consumer.worktree_id;
    let mut candidates: BTreeMap<_, Candidate> = old
        .deferred
        .keys()
        .map(|k| (k.clone(), Candidate::default()))
        .collect();
    let start = old
        .deferred
        .values()
        .fold(old.transition, |n, &id| n.min(id));
    let mut stmt = db.prepare(
        "SELECT t.id,c.path,c.tool,t.revision,t.added,t.removed
         FROM transitions t JOIN checks c ON t.check_id=c.id
         WHERE t.worktree_id=? AND t.id>? ORDER BY t.id",
    )?;
    let mut rows = stmt.query((wt, start))?;
    while let Some(row) = rows.next()? {
        let id: i64 = row.get(0)?;
        let key = name(&row.get::<_, String>(1)?, &row.get::<_, String>(2)?);
        if id <= *old.deferred.get(&key).unwrap_or(&old.transition) {
            continue;
        }
        let item = candidates.entry(key).or_default();
        if id <= f.cut {
            continue;
        }
        let revision = row.get(3)?;
        item.last = Some(revision);
        if read.own(revision) {
            item.net.add(&row.get::<_, String>(4)?, 1)?;
            item.net.add(&row.get::<_, String>(5)?, -1)?;
        }
    }
    let mut states = db.prepare(
        "SELECT c.id,s.outcome,s.stale,s.judged_outcome,s.judged_fingerprint,json_array_length(r.findings)
        FROM checks c LEFT JOIN states s ON s.worktree_id=? AND s.check_id=c.id
        LEFT JOIN results r ON r.check_id=c.id AND r.key=s.judged_key WHERE c.path=? AND c.tool=?")?;
    let mut entries = Vec::new();
    for (key, Candidate { last, net }) in candidates {
        let text = key.as_str().ok_or(Error::InvalidQuery)?;
        let (path, tool) = text.split_once('\0').unwrap_or((text, "eslint"));
        let Some((id, outcome, stale, judged, fp, findings)) = states
            .query_row((wt, path, tool), |r| {
                Ok((
                    r.get(0)?,
                    r.get::<_, Option<String>>(1)?,
                    r.get::<_, Option<bool>>(2)?.unwrap_or(false),
                    r.get::<_, Option<String>>(3)?,
                    r.get::<_, Option<String>>(4)?,
                    r.get::<_, Option<u32>>(5)?.map(|n| n as usize),
                ))
            })
            .optional()?
        else {
            continue;
        };
        let rank = match outcome.as_deref() {
            None => 2,
            Some("fail") if judged.is_some() => 0,
            Some("pass") if judged.is_some() && !stale => 1,
            _ => {
                let base = old.deferred.get(&key).copied().unwrap_or(old.transition);
                f.mark.deferred.insert(key, base);
                continue;
            }
        };
        let slot = (id, String::new());
        let prior = patch.prior.views.get(&slot);
        if rank == 0 {
            if prior.is_some_and(|p| p.fingerprint == fp) {
                continue;
            }
            patch.next.views.insert(
                slot,
                View {
                    threshold: None,
                    fingerprint: fp,
                    told: "count".into(),
                    at: read.at,
                },
            );
        } else if patch.next.views.remove(&slot).is_none() {
            continue;
        }
        if let Some(revision) = last
            && read.own(revision)
            && net.counts.values().any(|&v| v != 0)
        {
            entries.push(Entry {
                id,
                rank,
                stale,
                net,
                check: LintCheck {
                    path: path.into(),
                    tool: tool.into(),
                    findings,
                    revision,
                },
            });
        }
    }
    entries.sort_by_key(|e| e.rank);
    Ok(entries)
}
