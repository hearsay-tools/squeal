//! 019 D5: releases name a blob. Only a commit makes a quiet release news.
use super::*;
use records::{json, keying, write_map};

fn map(raw: Option<&str>) -> Object {
    json(raw).as_object().cloned().unwrap_or_default()
}
/// A request releases waiting paths, but does not make a first keying loud.
pub fn release_request(
    db: &LintStore<impl LintConnection>,
    scope: &str,
    paths: &[(String, String)],
) -> Result<()> {
    if paths.is_empty() {
        return Ok(());
    }
    db.transaction(|| {
        let key = format!("lint-release:{scope}");
        let mut released = map(db.meta(&key)?.as_deref());
        for (p, b) in paths {
            released.insert(p, b);
        }
        db.set_meta(&key, &to_string(&released.into()))
    })
}
/// A commit records provenance as well, even for an already cached result.
pub fn release(
    db: &LintStore<impl LintConnection>,
    scope: &str,
    paths: &[(String, String)],
) -> Result<()> {
    if paths.is_empty() {
        return Ok(());
    }
    db.transaction(|| {
        release_request(db, scope, paths)?;
        let key = format!("lint-committed:{scope}");
        let mut committed = map(db.meta(&key)?.as_deref());
        for (p, b) in paths {
            committed.insert(p, (b, 0_i64));
        }
        db.set_meta(&key, &to_string(&committed.into()))
    })
}
/// Release waiting checks selected by a group request, optionally limited to a
/// base diff. Use only the captured listing: no blob callback runs under SQL.
pub fn release_lint_group(
    db: &LintStore<impl LintConnection>,
    policy: &LintPolicy,
    worktree: &str,
    group: &str,
    source: &LintRevision,
    paths: Option<&[String]>,
) -> Result<usize> {
    if !policy.enabled {
        return Ok(0);
    }
    let listing: HashMap<_, _> = source.files.iter().map(|(p, b)| (p, b)).collect();
    db.transaction(|| {
        let mut count = 0;
        for tool in policy.group_tools(group) {
            let states = db.states(
                worktree,
                LintStateFilter {
                    paths,
                    tool: Some(tool),
                    outcome: None,
                },
            )?;
            let held = policy
                .group_of(tool)
                .is_some_and(|g| g.at != LintMoment::Edit);
            let mut released = vec![];
            for s in states.into_iter().filter(waits) {
                count += 1;
                if held && let Some(&blob) = listing.get(&s.check.path) {
                    released.push((s.check.path, blob.clone()));
                }
            }
            release_request(db, &lint_scope(worktree, tool), &released)?;
        }
        Ok(count)
    })
}

pub(super) fn waits(s: &LintKnownState) -> bool {
    s.outcome == LintOutcome::Pending || s.stale
}
fn told(history: Vec<LintTransition>) -> Option<Vec<LintFinding>> {
    if history.is_empty() {
        return None;
    }
    let mut list: Vec<LintFinding> = vec![];
    for t in history {
        for gone in t.change.removed {
            if let Some(at) = list
                .iter()
                .position(|f| f.rule == gone.rule && finding_message(f) == finding_message(&gone))
            {
                list.remove(at);
            }
        }
        list.extend(t.change.added);
    }
    Some(list)
}
impl Round<'_> {
    pub fn holds(&self) -> Option<&LintGroup> {
        self.policy
            .group_of(self.o.tool)
            .filter(|g| g.at != LintMoment::Edit)
    }
    // A Git conversion can have proved a different stored object, but the
    // release and its news both name the raw object this lane keyed. Never
    // transfer either across a new listing of the same path.
    fn listed_at(&self, id: Id, raw: &str) -> bool {
        self.listed.get(&id).copied() == Some(raw)
    }
    pub fn moment(&mut self) -> Result<()> {
        let group = self.holds();
        let at = group.map(|g| g.at);
        let held = group.map(|g| to_string(&object! {"group"=>&g.name,"at"=>g.at.as_str()}));
        let mut batch = LintBatch::default();
        let pause = matches!(at, Some(LintMoment::Pause | LintMoment::Stop));
        let held_key = self.records.key("held");
        match held {
            Some(held) => batch.set(&held_key, held),
            None => batch.delete(&held_key),
        }
        if at != Some(LintMoment::Commit) {
            batch.delete(&self.records.key("committed"));
        }
        if at.is_none() {
            return self.store.commit(batch);
        }
        let key = self.records.key("release");
        let previous = self.store.read(|db| db.meta(&key))?;
        let mut releases = map(previous.as_deref());
        batch.expect(&key, previous);
        let waiting: Set = self
            .states
            .iter()
            .filter(|(_, s)| waits(s))
            .map(|(&id, _)| id)
            .collect();
        if pause && self.source.pause_in <= 0 {
            let mut ids: Vec<_> = waiting.iter().copied().collect();
            ids.sort_by_key(|&id| self.paths.name(id));
            for id in ids {
                if let Some(&b) = self.listed.get(&id) {
                    releases.insert(self.paths.name(id), b);
                }
            }
        }
        let mut live: Object = releases
            .iter()
            .filter_map(|(p, b)| {
                let name = p.as_str()?;
                let id = self.paths.ids.get(name)?;
                let raw = b.as_str()?;
                (waiting.contains(id) && self.listed_at(*id, raw)).then_some((name, raw))
            })
            .collect();
        if at == Some(LintMoment::Commit) {
            self.committed_news(&mut batch, &mut live)?;
        }
        self.held = waiting
            .into_iter()
            .filter(|&id| live.get(self.paths.name(id)).is_none())
            .collect();
        write_map(&mut batch, &key, live);
        self.store.commit(batch)?;
        if pause && !self.held.is_empty() && self.source.pause_in > 0 {
            self.wake(self.source.pause_in);
        }
        Ok(())
    }
    fn committed_news(&mut self, batch: &mut LintBatch, live: &mut Object) -> Result<()> {
        let key = self.records.key("committed");
        let previous = self.store.read(|db| db.meta(&key))?;
        let committed = map(previous.as_deref());
        batch.expect(&key, previous);
        if committed.is_empty() {
            return Ok(());
        }
        let worktree = &self.o.worktree_id;
        let (raw, latest) = self.store.read(|db| {
            Ok((
                db.meta(&format!("lint-keying:{worktree}"))?,
                db.latest(worktree)?,
            ))
        })?;
        let (seq, cut) = keying(raw.as_deref());
        let visible: HashSet<_> = latest
            .into_iter()
            .filter(|r| r.id > cut)
            .map(|r| r.transition.check)
            .collect();
        let mut next = Object::new();
        let mut pending = vec![];
        for (p, value) in committed.iter() {
            let Some(name) = p.as_str() else { continue };
            let Some(&id) = self.paths.ids.get(name) else {
                continue;
            };
            let Some(s) = self.states.get(&id) else {
                continue;
            };
            let (blob, last) = match (value.as_str(), value[0].as_str(), value[1].as_i64()) {
                (Some(blob), _, _) => (blob, 0),
                (_, Some(blob), Some(last)) => (blob, last),
                _ => continue,
            };
            if !self.listed_at(id, blob) {
                continue;
            }
            let seen = visible.contains(&s.check);
            if waits(s) {
                self.records.quiet.remove(&id);
                live.insert(name, blob);
                next.insert(name, (blob, 0_i64));
                if seen
                    || s.judged
                        .as_ref()
                        .is_none_or(|j| j.outcome != JudgedOutcome::Fail)
                {
                    continue;
                }
            } else if s.outcome == LintOutcome::Unknown || last == seq {
                next.insert(name, (blob, last));
                continue;
            } else {
                next.insert(name, (blob, seq));
            }
            let Some(j) = &s.judged else { continue };
            pending.push((s, seen, j.revision));
        }
        let evidence = self.store.read(|db| {
            let mut rows = vec![];
            for (s, seen, revision) in pending {
                let Some(findings) = crate::surface::findings_of(db, s)? else {
                    continue;
                };
                let history = if seen || findings.is_empty() {
                    db.history(&s.worktree_id, &s.check)?
                } else {
                    vec![]
                };
                rows.push((s, revision, findings, history));
            }
            Ok(rows)
        })?;
        for (s, revision, findings, history) in evidence {
            let before = told(history);
            if let Some(change) =
                lint_transition(before.as_deref(), Some(&findings), LintCause::Edit)
            {
                batch.append(LintTransition {
                    worktree_id: s.worktree_id.clone(),
                    check: s.check.clone(),
                    change,
                    revision,
                    at: self.source.now,
                });
            }
        }
        self.records
            .write_paths(batch, self.paths, "quiet", &self.records.quiet);
        write_map(batch, &key, next);
        Ok(())
    }
}
