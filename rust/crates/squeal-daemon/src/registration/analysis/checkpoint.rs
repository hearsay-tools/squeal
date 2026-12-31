//! One inventory cut per poll. Only the owner sees all file keys; never project
//! the full history, split a request at 1024 pairs, or treat a request as a pass.
use super::*;
use crate::registration::{
    Handle, Pool,
    handle::{Command, Counters, Response},
};
use crate::socket::{Checkpoint, MAX_REPLY};
use sha2::{Digest, Sha256};
use squeal_engine::assembly::{Saving, Standing};
use squeal_json::{Value, object};
use squeal_scheduler::Phase;
use std::time::Instant;

impl Progress {
    pub(crate) fn projection(self) -> Value {
        let p = self;
        let mut value = object! {
            "revision"=>p.revision,"pending"=>p.pending,"problem"=>p.problem,
            "fail"=>p.fail,"unknown"=>p.unknown,"wakeAt"=>p.wake_at
        };
        if let (Value::Object(fields), Some([complexity, crap, uncovered])) =
            (&mut value, p.measures)
        {
            fields.insert(
                "measures",
                object! {"complexity"=>complexity,"crap"=>crap,"uncovered"=>uncovered},
            );
        }
        value
    }
}

impl Handle {
    pub fn checkpoint(&self, query: Checkpoint, end: Instant) -> io::Result<Value> {
        // Non-wait checkpoints normally read the current view without stepping
        // the owner. Reconcile this same registration first, without promoting
        // missing tests or lint as a waiting checkpoint would.
        if query.refresh && !query.wait {
            // A forced discovery can queue behind a running tier. Never turn a
            // non-wait read into a wait for that tier's results.
            if self.last()?.running {
                return Err(io::ErrorKind::WouldBlock.into());
            }
            self.refresh(false, end)?;
        }
        let Response::Checkpoint(reply) = self.send(Command::Checkpoint(query), end, false)? else {
            unreachable!()
        };
        Ok(reply)
    }
}

// A pathless fresh read needs the same rekey proof as a named wait, but
// should not ship the entire test inventory back over the socket.
fn stamped(q: &Checkpoint) -> bool {
    q.selection || (q.refresh && !q.wait)
}

/// Half of what one answer may hold, in key text.
const MAX_QUEUE: usize = MAX_REPLY / 2;

/// What the scheduler holds, by key: the store has it only after a stop
/// (032-575). `null` when it does not fit: a cut list would read as whole.
fn queue<'a>(
    files: impl Iterator<Item = (&'a str, Phase, Option<&'a str>)>,
    whole: bool,
    mut left: usize,
) -> Value {
    let (mut queued, mut running) = (Vec::new(), Vec::new());
    // Optional hints index the queued array. Never displace queue keys
    // when the bounded response has no room for a reason.
    let mut hints = Vec::new();
    for (key, phase, owner) in files {
        // Its quotes and comma.
        let Some(rest) = left.checked_sub(key.len() + 3) else {
            return Value::Null;
        };
        left = rest;
        match phase {
            Phase::Queued => {
                if let Some(owner) = owner {
                    hints.push((queued.len(), owner));
                }
                queued.push(Value::from(key));
            }
            _ => running.push(Value::from(key)),
        }
    }
    let mut reply = object! {"whole"=>whole,"queued"=>queued,"running"=>running};
    if !hints.is_empty()
        && let Value::Object(o) = &mut reply
    {
        let mut claims = squeal_json::Object::new();
        for (i, id) in hints {
            // Hex worktree ids; index, punctuation and quotes fit in 32 bytes.
            if id.len() + 32 > left {
                break;
            }
            claims.insert(i.to_string(), id);
            left -= id.len() + 32;
        }
        o.insert("claims", claims);
    }
    reply
}

#[derive(Default)]
struct Counts {
    passed: i64,
    failed: i64,
    unknown: i64,
    inherited: i64,
    executed: i64,
    tests: Vec<String>,
    keys: Sha256,
    misses: Vec<TestFileRef>,
    /// Of the unknown: no result of these is ever saved here, so nothing that
    /// waits gets one (032-874).
    unsaved: i64,
    /// The run of one has ended and is not judged yet.
    ended: bool,
}

impl Analysis {
    fn select(&self, e: &WorktreeEngine, query: &Checkpoint) -> io::Result<Counts> {
        let view = e.standing_view(query.rest);
        let names = &query.files;
        let own: HashSet<_> = if names.is_empty() {
            HashSet::new()
        } else {
            view.files()
                .filter_map(|row| names.contains(row.path).then_some(row.path))
                .collect()
        };
        let wanted = |name: &str| names.contains(name) && !own.contains(name);
        // A question about listed tests alone needs no list.
        let entries = (own.len() < names.len()).then(|| self.walks.entries(wanted));
        let mut counts = Counts::default();
        for row in view.file_details() {
            let f = row.file;
            let file = TestFileRef::new(f.project, f.path);
            let whole = || names.iter().any(|name| view.starts_with(f.project, name));
            if !names.is_empty() && !names.contains(f.path) && !whole() {
                let Some(entries) = &entries else { continue };
                let reads = self.walks.reads(&file, f.key, entries);
                if !reads.ok_or(io::ErrorKind::WouldBlock)? {
                    continue;
                }
            }
            if query.selection {
                counts.tests.push(f.path.to_owned());
            }
            if stamped(query) {
                // A rekey (including observed inputs) need not advance the revision.
                for field in [f.project, f.path, f.key] {
                    counts.keys.update(field.as_bytes());
                    counts.keys.update([0]);
                }
            }
            let Some(k) = f.known.filter(|_| f.current) else {
                counts.unknown += 1;
                counts.ended |= row.ended;
                match row.saving {
                    Saving::Never(_) => counts.unsaved += 1,
                    Saving::Yes | Saving::Elsewhere | Saving::NotYet(_) => counts.misses.push(file),
                }
                continue;
            };
            if stamped(query) {
                counts.keys.update(k.run.run_id.as_bytes());
                counts.keys.update([0]);
            }
            if k.run.run_id.starts_with(view.incarnation()) {
                counts.executed += 1;
            } else {
                counts.inherited += 1;
            }
            if k.states.is_empty() || k.states.iter().any(|s| s.outcome == Outcome::Unknown) {
                counts.unknown += 1;
            } else if k.states.iter().any(|s| s.outcome == Outcome::Fail) {
                counts.failed += 1;
            } else {
                counts.passed += 1;
            }
        }
        Ok(counts)
    }

    // Release only requested blobs for non-edit lint groups, once per input.
    fn promote_lint(&mut self, query: &Checkpoint) -> bool {
        let Some(input) = self.last.as_mut() else {
            return false;
        };
        if input.policy.policy.get("lint").unwrap()["enabled"].as_bool() != Some(true)
            || !input
                .policy
                .policy
                .get("checks")
                .unwrap()
                .as_array()
                .unwrap()
                .iter()
                .any(|g| g.get("lint").is_some() && g["at"] != "edit")
        {
            return false;
        }
        let paths = input
            .files
            .keys()
            .filter(|p| {
                (query.files.is_empty() || query.files.contains(*p)) && !input.promoted.contains(*p)
            })
            .cloned()
            .collect::<Vec<_>>();
        if paths.is_empty() {
            return false;
        }
        Arc::make_mut(input).promoted.extend(paths);
        self.lint.replace(Some(input.clone()));
        true
    }

    fn selected_lint(
        &self,
        pool: &Pool,
        e: &WorktreeEngine,
        q: &Checkpoint,
        mut status: Progress,
    ) -> io::Result<(Vec<String>, Progress)> {
        if !q.selection || status.revision != Some(e.ledger().number()) || status.problem {
            return Ok((vec![], status));
        }
        let input = self.last.as_ref().ok_or(io::ErrorKind::WouldBlock)?;
        if input.policy.policy.get("lint").unwrap()["enabled"].as_bool() != Some(true) {
            return Ok((vec![], status));
        }
        if !q.files.is_empty() {
            status.pending = false;
            status.fail = 0;
            status.unknown = 0;
        }
        writer::snapshot(&pool.scratch, StoreKind::Lint, |tx| {
            let mut statement=tx.prepare("SELECT c.path,s.outcome,s.stale,s.judged_blob FROM states s JOIN checks c ON c.id=s.check_id WHERE s.worktree_id=? ORDER BY c.path,c.tool")?;
            let mut rows = statement.query([e.worktree()])?;
            let mut selected = vec![];
            while let Some(row) = rows.next()? {
                let path: String = row.get(0)?;
                if !q.files.is_empty() {
                    if !q.files.contains(&path) {
                        continue;
                    }
                    let blob: Option<String> = row.get(3)?;
                    if row.get::<_, bool>(2)?
                        || input
                            .files
                            .get(&path)
                            .is_none_or(|f| Some(&f.blob) != blob.as_ref())
                    {
                        status.pending = true;
                    }
                    match row.get::<_, String>(1)?.as_str() {
                        "pass" => (),
                        "fail" => status.fail += 1,
                        "pending" => status.pending = true,
                        _ => status.unknown += 1,
                    }
                }
                selected.push(path);
            }
            Ok((selected, status))
        })
    }

    pub(in crate::registration) fn checkpoint(
        &mut self,
        pool: &Pool,
        e: &mut WorktreeEngine,
        q: &Checkpoint,
        counters: &Counters,
        end: Instant,
    ) -> io::Result<Value> {
        // Beside a run that has ended, what is published stands: that run's files
        // count as running (032-1264). A request needs a listing of its own.
        let view = match q.wait {
            true => e.status_view(),
            false => e.standing_view(q.rest),
        };
        let (c, listed) = (view.control(), view.omitted().is_some());
        let stands = c.ready && c.standing == Standing::Yes;
        let revision = c.revision;
        // Before the inventory is published its misses are not queued yet. With a dormant remote
        // none is: nothing here runs until something wakes it.
        let whole = e.control().ready;
        let ready = c.ready
            && !c.quiet
            && !c.conflict
            && (stands || !c.judging)
            && !e.tentative_inventory()
            && listed;
        let mut counts = if ready {
            self.select(e, q)?
        } else {
            Counts {
                unknown: c.files as i64,
                ..Default::default()
            }
        };
        let [code, mut lint] = counters.analysis;
        let mut selected = vec![];
        let mut pending = !ready || !counts.misses.is_empty() || (stands && counts.ended);
        if ready && (q.selection || q.analysis) {
            if q.wait && self.promote_lint(q) {
                lint = Progress {
                    pending: true,
                    ..Default::default()
                };
            }
            (selected, lint) = self.selected_lint(pool, e, q, lint)?;
            let waiting = |p: Progress| !p.problem && (p.pending || p.revision != Some(revision));
            pending |=
                waiting(lint) || (q.analysis && (waiting(code) || counters.coverage.pending));
        }
        let total = counts.passed + counts.failed + counts.unknown;
        if ready && q.wait && !counts.misses.is_empty() && Instant::now() < end {
            // Measure the selection, not the shrinking tail. Polling a broad
            // wait must not promote it to an unleased batch mid-backlog.
            const SOURCE_PROMOTE_CAP: i64 = 50;
            if q.files.is_empty() || total > SOURCE_PROMOTE_CAP {
                e.request_backlog(&counts.misses)?;
            } else {
                e.request(
                    &counts.misses,
                    pool.now().saturating_add(
                        end.saturating_duration_since(Instant::now()).as_millis() as u64,
                    ),
                )?;
            }
        }
        let problem = |p: Progress| p.problem || p.unknown > 0;
        let unknown = counts.unknown > 0
            || ((q.selection || q.analysis) && problem(lint))
            || (q.analysis && problem(code))
            || (!q.files.is_empty() && total == 0 && selected.is_empty());
        let failed = counts.failed > 0
            || ((q.selection || q.analysis) && lint.fail > 0)
            || (q.analysis && code.fail > 0);
        let result = if pending || unknown {
            "unknown"
        } else if failed {
            "fail"
        } else {
            "pass"
        };
        counts.tests.sort();
        let stamp = stamped(q).then(|| squeal_keys::digest::hex(&counts.keys.finalize()));
        let mut reply = object! {"revision"=>revision,"total"=>total,"passed"=>counts.passed,"failed"=>counts.failed,"unknown"=>counts.unknown,"unsaved"=>counts.unsaved,
        "inherited"=>counts.inherited,"executed"=>counts.executed,"pending"=>pending,"result"=>result,
        "tests"=>counts.tests,"lintFiles"=>selected,"stamp"=>stamp,
        "code"=>code.projection(),"lint"=>lint.projection()};
        if q.queue
            && let Value::Object(o) = &mut reply
        {
            o.insert("queue", queue(e.queue_status(), whole, MAX_QUEUE));
        }
        Ok(reply)
    }
}

#[test]
fn a_queue_that_does_not_fit_is_not_told_at_all() {
    let keys: Vec<_> = (0..100).map(|i| format!("{i:064}")).collect();
    let files = || keys.iter().map(|k| (k.as_str(), Phase::Queued, None));
    let all = queue(files(), true, 100 * 67);
    assert_eq!(all["queued"].as_array().unwrap().len(), 100);
    assert!(squeal_json::to_string(&all["queued"]).len() <= 100 * 67 + 2);
    assert_eq!(queue(files(), true, 100 * 67 - 1), Value::Null);
    // Thousands of files after a wide edit still fit.
    const { assert!(MAX_QUEUE / 67 > 15_000) };
}
