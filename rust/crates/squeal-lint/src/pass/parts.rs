//! D7 step 4. Feed changed program texts first, then edits, backlog, and stale files.
use super::*;
use crate::surface::LintWaitCause;
use pace::{PART_FILES, Pace};
use std::time::Instant;
#[derive(Default)]
struct Part {
    unavailable: Vec<(Id, &'static str)>,
    hits: Vec<(Id, LintResult)>,
    misses: Vec<Id>,
    call: Vec<LintFile>,
}
impl Round<'_> {
    fn queue(&self) -> [Vec<Id>; 3] {
        let mut queues: [Vec<Id>; 3] = Default::default();
        for (&id, s) in &self.states {
            if self.held.contains(&id) {
                continue;
            }
            let index = if s.outcome == LintOutcome::Pending {
                usize::from(self.records.quiet.contains(&id) && !self.records.edited.contains(&id))
            } else if s.stale && self.records.whole.contains(&id) {
                2
            } else {
                continue;
            };
            queues[index].push(id);
        }
        for q in &mut queues {
            q.sort_by(|&a, &b| {
                self.first
                    .contains(&b)
                    .cmp(&self.first.contains(&a))
                    .then_with(|| compare_utf16(self.paths.name(a), self.paths.name(b)))
            });
        }
        queues
    }
    pub fn parts<G>(
        &mut self,
        p: &mut dyn LintProvider,
        keys: &mut Keys,
        pace: &mut Pace,
        interrupted: &mut dyn FnMut() -> bool,
        admit: &mut dyn FnMut(LintPart) -> std::result::Result<G, LintGate>,
    ) -> Result<bool> {
        self.records.quiet.retain(|id| {
            self.states
                .get(id)
                .is_some_and(|s| matches!(s.outcome, LintOutcome::Pending | LintOutcome::Unknown))
        });
        let mut queue = self.queue();
        let mut grew = false;
        loop {
            let next = queue.iter().position(|q| !q.is_empty());
            let mut part = self.paths.sorted(&self.session.feed);
            if next.is_none() && (part.is_empty() || self.holds().is_some()) {
                break;
            }
            let kind = if part.is_empty() { next.unwrap() } else { 0 };
            if kind == 2 && self.source.idle_in > 0 {
                self.wake(self.source.idle_in);
                break;
            }
            let class = if kind == 0 {
                LintPart::Edit
            } else {
                LintPart::Backlog
            };
            let permit = match admit(class) {
                Ok(permit) => permit,
                Err(gate) => {
                    if !gate.pending {
                        self.cpu_wait(Some(gate))?;
                    }
                    self.wake(2000);
                    break;
                }
            };
            if class == LintPart::Backlog {
                self.cpu_wait(None)?;
            }
            let judged = part.len() <= PART_FILES;
            // Only a first or config keying's files: an edit's wait for no more.
            let anew = p.starts_anew().filter(|_| kind == 1);
            let most = anew.map_or(PART_FILES, |_| pace.take(&queue[kind], self.paths));
            part.extend(
                queue[kind]
                    .iter()
                    .take(most)
                    .filter(|id| !self.session.feed.contains(id)),
            );
            part.truncate(most);
            let mut retry = Set::new();
            if let Err(why) = keys.inputs(self, p, &part) {
                if why.starts_with(source::INPUT_ERROR) {
                    self.unavailable(p, why)?;
                    return Ok(false);
                }
                self.unknown_part(&part, why)?;
            } else {
                keys.key(self, &part);
                let still = self.still(p, &part);
                let mut files = self.files(&part, keys)?;
                if let Err(e) = self
                    .prove()
                    .and_then(|_| self.prove_configs(p, keys, &part))
                {
                    self.unavailable(p, e.off)?;
                    return Ok(false);
                }
                let mut results = Default::default();
                let mut observed = held::Observed::default();
                let mut kept = HashSet::new();
                let mut again = vec![];
                if !files.call.is_empty() {
                    let began = Instant::now();
                    let report = match p.lint(&files.call) {
                        Ok(report) => report,
                        Err(e) if e.off.starts_with(source::INPUT_ERROR) => {
                            self.unavailable(p, e.off)?;
                            return Ok(false);
                        }
                        Err(e) => {
                            self.turn_off(p, e.off)?;
                            break;
                        }
                    };
                    let took = began.elapsed();
                    if let Err(e) = self
                        .prove_after(&report.environment)
                        .and_then(|_| self.prove_configs(p, keys, &part))
                    {
                        self.unavailable(p, e.off)?;
                        return Ok(false);
                    }
                    kept = still.and_then(|s| s.kept(&self.o.root)).unwrap_or_default();
                    results = report.results;
                    observed = self.observe(keys, report.environment, &files.misses);
                    grew = observed.closure || observed.program;
                    if !observed.spoiled.is_empty() {
                        self.wake(1000);
                    }
                    let none = |r| matches!(r, &LintFileResult::Unknown { .. });
                    if let Some(limit) = anew {
                        if files.call.len() > PART_FILES && results.values().all(none) {
                            pace.failed(files.call.len());
                            again = std::mem::take(&mut files.misses);
                        } else {
                            pace.answered(files.call.len(), took, limit);
                        }
                    }
                }
                retry = self.commit_part(keys, files, observed, results, &kept, judged)?;
                retry.extend(again);
            }
            drop(permit);
            self.report.interrupted = interrupted();
            if grew || self.report.interrupted {
                break;
            }
            if !judged {
                queue = self.queue();
                continue;
            }
            for q in &mut queue {
                q.retain(|id| !part.contains(id) || retry.contains(id));
            }
        }
        let mut batch = LintBatch::default();
        self.records
            .write_paths(&mut batch, self.paths, "quiet", &self.records.quiet);
        self.store.commit(batch)?;
        Ok(grew)
    }
    /// Before `files` and the proofs read the bytes that the call is keyed by.
    fn still(&self, p: &dyn LintProvider, part: &[Id]) -> Option<still::Still> {
        let snapshot = self.session.snapshot.as_ref().unwrap();
        let configs = snapshot.declaration.config_files.iter();
        let shared = configs.chain(&snapshot.environment.closure).cloned();
        let files = part.iter().map(|&id| self.paths.name(id).to_owned());
        let tree = p.runs_javascript().then(|| {
            let files = self.source.files.iter().map(|(path, _)| path.as_str());
            let folders = source::folders(files.filter(|path| !under_modules(path)));
            folders.into_iter().map(Path::to_owned).collect()
        });
        still::Still::start(
            &self.o.root,
            self.o.tool,
            self.session.loaded,
            shared.collect(),
            files.collect(),
            tree,
        )
    }
    fn files(&mut self, ids: &[Id], keys: &Keys) -> Result<Part> {
        let mut part = Part::default();
        let eligible: Vec<_> = ids
            .iter()
            .copied()
            .filter(|id| !self.held.contains(id) && self.states.get(id).is_some_and(moment::waits))
            .collect();
        let mut hits = self.hits(&eligible, keys)?;
        for &id in ids {
            let feed = self.session.feed.remove(&id);
            let path = self.paths.name(id);
            let Some(blob) = self.blob(path) else {
                continue;
            };
            let Ok(bytes) = source::read(&self.o.root, path) else {
                if eligible.contains(&id) {
                    part.unavailable.push((id, source::UNAVAILABLE));
                }
                continue;
            };
            if keys.unavailable.contains(&id) || blob_hash(&bytes, self.o.format) != blob {
                if eligible.contains(&id) {
                    part.unavailable
                        .push((id, "lint source changed before linting"));
                }
                continue;
            }
            let mut call = feed;
            if keys.keys.contains_key(&id) && eligible.contains(&id) {
                if let Some(hit) = hits.remove(&id) {
                    part.hits.push((id, hit));
                } else {
                    part.misses.push(id);
                    call = true;
                }
            }
            if call {
                part.call.push(LintFile {
                    path: path.into(),
                    text: String::from_utf8_lossy(&bytes).into_owned(),
                    blob: Some(blob.into()),
                });
            }
        }
        Ok(part)
    }
    fn commit_part(
        &mut self,
        keys: &Keys,
        part: Part,
        observed: held::Observed,
        mut results: std::collections::BTreeMap<String, LintFileResult>,
        kept: &HashSet<String>,
        judged: bool,
    ) -> Result<Set> {
        let moved = |id| observed.closure || observed.program && keys.whole(id);
        let mut changes = self.judgments(
            part.hits
                .iter()
                .map(|(id, _)| *id)
                .chain(part.misses.iter().copied()),
        )?;
        let mut retry = Set::new();
        let mut writes = vec![];
        for (id, why) in part.unavailable {
            let state = self.moved(id, Some(why.into()));
            self.states.insert(id, state.clone());
            writes.push(state);
        }
        for (id, r) in part.hits {
            if !moved(id) {
                self.hit(&mut changes, id, &r, PassMode::Edit);
                writes.push(self.states[&id].clone());
            }
        }
        for id in part.misses {
            if !judged || moved(id) || observed.spoiled.contains(&id) {
                continue;
            }
            let answer = if let Some(reason) = observed.unknown.get(&id) {
                LintFileResult::Unknown {
                    unknown: reason.clone(),
                    timed_out: false,
                }
            } else {
                results
                    .remove(self.paths.name(id))
                    .unwrap_or_else(|| LintFileResult::Unknown {
                        unknown: "the provider gave no result".into(),
                        timed_out: false,
                    })
            };
            match answer {
                LintFileResult::Unknown { unknown, timed_out } => {
                    let key = &keys.keys[&id];
                    if timed_out && self.records.timeouts.get(&id) != Some(key) {
                        self.records.timeouts.insert(id, key.clone());
                        retry.insert(id);
                        continue;
                    }
                    self.records.timeouts.remove(&id);
                    self.states.insert(id, self.moved(id, Some(unknown)));
                }
                LintFileResult::Findings(f) => {
                    let result = self.result_of(id, keys, f);
                    self.judge(&mut changes, id, Some(&result), PassMode::Edit);
                    // A whole-program rule reads files that `still` does not know.
                    let holds = !keys.whole(id) && kept.contains(self.paths.name(id));
                    changes.batch.put(result, self.source.now, holds);
                }
            }
            writes.push(self.states[&id].clone());
            self.report.linted += 1;
        }
        changes.batch.states(writes);
        self.records.write_timeouts(&mut changes.batch, self.paths);
        self.store.commit(changes.batch)?;
        Ok(retry)
    }
    fn unknown_part(&mut self, part: &[Id], why: String) -> Result<()> {
        let mut states = vec![];
        for &id in part {
            self.session.feed.remove(&id);
            if self.states.get(&id).is_some_and(moment::waits) && !self.held.contains(&id) {
                let state = self.moved(id, Some(why.clone()));
                self.states.insert(id, state.clone());
                states.push(state);
            }
        }
        let mut batch = LintBatch::default();
        batch.states(states);
        self.store.commit(batch)
    }
    fn cpu_wait(&self, gate: Option<LintGate>) -> Result<()> {
        let key = self.records.key("cpu-wait");
        let mut batch = LintBatch::default();
        let Some(gate) = gate else {
            batch.delete(&key);
            return self.store.commit(batch);
        };
        let cause = match gate.cause {
            LintWaitCause::Share => "share",
            LintWaitCause::Queue => "queue",
            LintWaitCause::Ceiling => "ceiling",
        };
        let prev = records::json(self.store.read(|db| db.meta(&key))?.as_deref());
        let now = self.source.now;
        let age = prev["at"].as_i64().map(|t| now.saturating_sub(t));
        let live = age.is_some_and(|a| (0..=30000).contains(&a));
        if live && prev["cause"] == cause && age.unwrap() < 10000 {
            return Ok(());
        }
        let since = prev["since"].as_i64().filter(|_| live).unwrap_or(now);
        let wait = object! {
            "since" => since, "at" => now, "busy" => gate.busy,
            "limit" => gate.limit, "cause" => cause,
        };
        batch.set(&key, to_string(&wait));
        self.store.commit(batch)
    }
}
