//! Named status and edit waits. Only a pinned, reconciled daemon can attest to a pass.
use crate::{Io, serving};
use std::time::Duration;

const NEEDS_TEST: &str = "--check selects checks inside a test file named by its own path";

#[derive(Default)]
struct Options {
    wait: Option<Duration>,
    checks: Vec<String>,
    paths: Vec<String>,
    full: bool,
    notes: bool,
    json: bool,
}

mod args;
pub(super) fn run(args: &[String], io: &mut Io<'_>) -> u8 {
    let opts = match args::parse(args) {
        Ok(o) => o,
        Err(e) => {
            let _ = write!(io.stderr, "squeal status: {e}\n\n{}", crate::HELP);
            return 2;
        }
    };
    execute(&opts, io)
}

mod ask;
mod by_name;
mod decision;
mod details;
mod disk;
mod edit;
mod focus;
mod kept;
mod lint;
pub(crate) mod live;
pub(crate) mod look;
mod moments;
mod move_up;
mod named;
mod one_run;
mod own_proof;
mod pace;
mod phases;
mod promote;
mod readers;
mod records;
mod report;
mod selection;
mod snapshot;
mod stale;
mod still;
mod unseen;
mod wake;
mod walks;
mod wide;
use live::Live;
use selection::{Selection, Store};
use squeal_daemon::socket::{Checkpoint, Refusal};
use squeal_json::{Value, object};
use squeal_states::{
    QUEUE_UNKNOWN,
    model::{Outcome, Validity},
};
use squeal_status::Daemon;
use std::{path::Path, sync::Arc, time::Instant};

const SETTLE: Duration = Duration::from_millis(750);
/// So long a wait asks again which tests a path selects.
const UNANSWERED: Duration = Duration::from_secs(5);
/// So long the last reads of a wait may take together behind a locked store.
const REREAD: Duration = Duration::from_millis(250);

/// One bounded, read-only probe. Plain status must not wait for registration,
/// reconcile edits or wake a dormant pool just to report presence.
pub(super) fn daemon(cwd: &Path, io: &mut Io<'_>) -> Daemon {
    let end = Instant::now() + SETTLE;
    let Some(root) = squeal_store::layout::find_worktree_root(cwd) else {
        return Daemon::default();
    };
    let read = Live::connect(&root, false, end).and_then(|(live, _)| {
        serving::answered(end, || match live.report(end) {
            Err(e) if move_up::busy(&e) => Ok(Err(Refusal::Busy)),
            reply => reply.map(Ok),
        })
    });
    match read {
        Ok(reply) => snapshot::daemon(Some(&reply)),
        Err(e) => unanswered(&root, &e, io),
    }
}

fn unanswered(root: &Path, e: &std::io::Error, io: &mut Io<'_>) -> Daemon {
    if serving::is_full(e) {
        let _ = writeln!(
            io.stderr,
            "squeal status: not validating this worktree: {e}"
        );
    }
    snapshot::unanswered(root, e)
}

fn list(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}
fn n(v: &Value) -> i64 {
    v.as_i64().unwrap_or_default()
}
fn s(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}
fn yes(v: &Value) -> bool {
    v.as_bool() == Some(true)
}
fn insert(v: &mut Value, k: &str, x: impl Into<Value>) {
    if let Value::Object(o) = v {
        o.insert(k, x);
    }
}

struct Answer {
    status: Value,
    selected: Selection,
    outcome: &'static str,
    start: Instant,
    edit: Option<edit::Report>,
    /// Without names: files are unknown, and CI's results for them can come yet.
    taking: bool,
    synced: bool,
    asked: Vec<ask::Ask>,
    /// The engine vouches for these files alone: it still lists the others (032-1362),
    /// or did so when the status was read (032-1396).
    alone: bool,
    /// How long into the wait this was proved, if that was well before its end.
    as_of: Option<Duration>,
}

fn execute(opts: &Options, io: &mut Io<'_>) -> u8 {
    let start = Instant::now();
    let Some(end) = start.checked_add(opts.wait.unwrap_or(SETTLE)) else {
        return 2;
    };
    let Some(root) = squeal_store::layout::find_worktree_root(&io.cwd) else {
        return report::unavailable(snapshot::read(io, opts, &Daemon::default()), opts, io);
    };
    let Some(store) = Store::new(&root, &io.cwd, opts) else {
        return report::unavailable(snapshot::read(io, opts, &Daemon::default()), opts, io);
    };
    let store = Arc::new(store);
    // A listener can be up before its writer has initialized the v1 stores.
    // Give that registration time to finish before opening any read transaction.
    // `unasked`: what the store alone tells beside a daemon that has not said
    // its queue.
    let (live, unasked) = match Live::discover(&root, end) {
        Ok(live) => (Some(Arc::new(live)), snapshot::daemon(None)),
        Err(e) => (None, unanswered(&root, &e, io)),
    };
    // If the upgrade commits during the read, its mark cannot vouch for a
    // snapshot we opened before it. A ready owner has already fenced it.
    if live.is_none() && look::upgrading(&root) {
        squeal_store::unsynced();
    }
    let mut asks = ask::Wait::default();
    let mut own = own_proof::Ask::new();
    let mut refreshed = false;
    let mut confirmed = None;
    let named_wait = opts.wait.is_some() && !opts.paths.is_empty();
    let mut wake_pending = named_wait;
    let mut wake_asked = false;
    let mut short_probe = false;
    let mut pace = match opts.wait {
        Some(wait) if named_wait => pace::Pace::named(wait),
        _ => pace::Pace::new(opts.wait.is_some()),
    };
    let mut pauses = still::Rest::default();
    let mut names = by_name::names(&store);
    let asked_last = by_name::asked(&store);
    let mut alone = false;
    if named_wait && let Some(l) = &live {
        match wake::remote(&store, end) {
            Some(wake::Remote::Other) => (),
            Some(remote) if wake::relevant(&root, &store, end) => {
                l.wake(end, io);
                wake_pending = remote != wake::Remote::Dormant;
            }
            Some(wake::Remote::Lost) => (),
            _ => short_probe = true,
        }
    }
    let mut window = None;
    let mut unanswered = None;
    // The last cut proved in sync, for a last look that proves nothing.
    let mut kept: Option<kept::Kept> = None;
    // Lint that took as long to read as a pause, and its revision. The look
    // that proves the verdict anew takes it, and does not read it again.
    let mut slow_lint: Option<(i64, Option<lint::Report>)> = None;
    loop {
        let pass = Instant::now();
        // The next look after such an answer compares with the disk again.
        refreshed &= !std::mem::take(&mut alone);
        let disk = store.stamps();
        // A run that is stored during this look can be missing in it.
        let newest = opts.paths.is_empty().then(|| store.newest_run()).flatten();
        if opts.paths.is_empty()
            && window.is_none()
            && let Some(l) = &live
        {
            window = edit::Window::begin(&store, io, l, end);
        }
        // Reserve time to recheck dormancy once at startup. A routed Refresh
        // starts discovery over, so repeating the short probe (or the normal
        // poll cap) can prevent even a healthy listing from ever finishing.
        let probing = std::mem::take(&mut short_probe);
        let mut by = if probing {
            end.min(Instant::now() + SETTLE)
        } else if named_wait && !refreshed {
            end
        } else {
            end.min(Instant::now() + Duration::from_secs(5))
        };
        let refreshing = !refreshed;
        // Why this pass has no report of a daemon that served this worktree.
        let mut lost = None;
        let mut heard = |reply: std::io::Result<Value>| reply.map_err(|e| lost = Some(e)).ok();
        // Do not consume the one Refresh before the edit start read.
        let observation = live
            .as_ref()
            .filter(|_| !opts.paths.is_empty() || window.is_some())
            .and_then(|l| {
                let look = || match opts.paths.is_empty() {
                    true => l.status(!refreshed, by),
                    false => l.look(!refreshed, (&names, named_wait), by),
                };
                if !wake_pending || refreshed || probing {
                    return heard(look());
                }
                let (seen, woken) = l.waking(&store, by, io, look);
                wake_pending = woken == live::Woken::No;
                wake_asked = woken == live::Woken::Asked;
                heard(seen)
            });
        let call = pass.elapsed();
        refreshed |= observation.is_some();
        if probing && refreshed {
            // The refresh answered: this pass still needs time for its proof.
            by = end;
        }
        let obs = observation.as_ref().unwrap_or(&Value::Null);
        if refreshing && refreshed {
            confirmed = obs["withdrawals"].as_i64();
        }
        if let Some(window) = &mut window {
            window.capture(obs);
        }
        let readers = live
            .as_ref()
            .filter(|_| refreshed)
            .map(|l| store.live_readers(l, obs, by, opts.wait.is_none()))
            .unwrap_or_default();
        // Bracket status with the inventory/state marker: publication can change
        // a result without advancing the workspace revision.
        // Until Refresh has compared the files, the disk can contradict the
        // stored result even with a healthy watch. Read both on the same cut.
        let compare = !refreshed || !yes(&obs["ready"]);
        let mut selection = store.read(&readers, compare, &mut asks);
        // Live phase pages carry the edit window. A named wait needs them
        // only for possible queue entries, including a stored queue. A refused
        // cut is no proof either way, and no reason to hold a call that does not wait (032-688).
        let mut pages = 0;
        let mut phase_gap = false;
        let mut queue = false;
        let mut edits = None;
        // Results found by import lists that the daemon still confirms (032-1425).
        // The pages say of which files. Mostly there is none, and no page is read.
        let unconfirmed = n(&obs["unconfirmed"]);
        if refreshed
            && yes(&obs["ready"])
            && !yes(&obs["quiet"])
            && !yes(&obs["conflict"])
            && let (Ok(sel), Some(l)) = (&mut selection, &live)
            && (window.is_some()
                || unconfirmed > 0
                || sel.needs_phases()
                || sel.files.iter().any(|f| f.told))
        {
            match l.phases(obs, confirmed, by) {
                Ok(p) => {
                    queue = true;
                    pages = ((n(&obs["fileCount"]).max(1) + 1023) / 1024) as u32;
                    if window.is_some() {
                        edits = Some(p);
                    } else {
                        sel.overlay(&p, named_wait);
                        if named_wait {
                            sel.hold_for_folders(&p);
                        }
                    }
                }
                Err(_) => {
                    phase_gap =
                        named_wait && sel.needs_phases() || window.is_some() || unconfirmed > 0;
                }
            }
        }
        let before = live
            .as_ref()
            .filter(|_| observation.is_some())
            .and_then(|l| heard(l.report(by)));
        // A call that the limit cut short does not say that the daemon ended.
        let ended = |e: &std::io::Error| serving::is_ended(e) && !serving::cut_short(e, by);
        let mut left_us = lost.as_ref().is_some_and(ended);
        let told = match lost {
            Some(e) => Some(Daemon {
                busy: live::lives(&root, &e),
                ..snapshot::daemon(None)
            }),
            None => before.as_ref().map(|b| snapshot::daemon(Some(b))),
        };
        let told = told.as_ref().unwrap_or(&unasked);
        let mut status = snapshot::read(io, opts, told);
        // The socket may answer ping while registration still creates the schema.
        if (!yes(&status["available"]) || selection.is_err())
            && Instant::now() < end
            && start.elapsed() < SETTLE
        {
            std::thread::sleep(
                Duration::from_millis(40).min(end.saturating_duration_since(Instant::now())),
            );
            continue;
        }
        if !yes(&status["available"]) {
            return report::unavailable(status, opts, io);
        }
        let mut selected = match selection {
            Ok(v) => v,
            Err(e) => return unreadable(&e, &store, opts, io),
        };
        selected.disk = disk;
        selected.ready = Some(refreshed && yes(&obs["ready"]));
        selected.still_confirms(unconfirmed);
        // A dormant runner may never list until we wake it. Neither the old
        // selection nor an acknowledgement is proof after catch-up.
        if wake_pending
            && status["remoteState"] == "dormant"
            && let Some(l) = &live
        {
            wake_pending = false;
            if !selected.files.is_empty() || wake::relevant(&root, &store, end) {
                l.wake(end, io);
                refreshed = false;
                continue;
            }
        }
        // The daemon has the wake, and may have answered before it took it.
        if std::mem::take(&mut wake_asked) && status["remoteState"] == "dormant" {
            refreshed = false;
            continue;
        }
        // The probe was too short for this listing, which goes on in the
        // daemon. No remote is known to sleep: ask on, with the whole wait.
        if probing
            && !refreshed
            && live.is_some()
            && pace::may_start(end.saturating_duration_since(Instant::now()))
        {
            continue;
        }
        let proof = live
            .as_ref()
            .filter(|_| {
                refreshed && yes(&obs["ready"]) && !yes(&obs["conflict"]) && !yes(&obs["quiet"])
            })
            .map(|l| l.checkpoint(Checkpoint::default(), by));
        left_us |= matches!(&proof, Some(Err(e)) if ended(e));
        let proof = proof.and_then(Result::ok);
        // This pass's own cut, unmoved from its status call to its proof.
        let still = proof.as_ref().zip(before.as_ref()).map(|(p, b)| {
            same_cut(b, p)
                && same_lists(obs, p)
                && p["revision"] == status["revision"]
                && p["revision"] == obs["revision"]
        });
        let checked = still == Some(true)
            && proof.as_ref().is_some_and(|p| {
                !phase_gap
                    && !yes(&obs["problem"])
                    && !yes(&obs["unsatisfiable"])
                    && p["total"] == obs["fileCount"]
                    && selected.agrees(p)
                    && selected
                        .files
                        .iter()
                        .all(|f| p["revision"] == f.row.revision)
            });
        let mut synced = checked && store.unchanged(&selected);
        let proven = by_name::proves(obs, &selected);
        alone = proven
            && selected.told_by(&status)
            && live
                .as_ref()
                .is_some_and(|l| by_name::stands((l, by), (obs, &status), (&store, &selected)));
        if alone {
            synced = true;
        } else if proven {
            // Something came meanwhile. Its own tests are listed first again.
            refreshed = false;
        } else if !obs["named"].is_null() {
            // The store has another file or result by now. Ask for the whole list.
            names.clear();
            refreshed = false;
        }
        if named_wait
            && (!synced || selected.readers_pending)
            && refreshed
            && !own_proof::stopped(obs)
            && !asked_last.is_empty()
            && let Some(l) = &live
        {
            // Results or edits of other files came meanwhile, or something else moved.
            let look = own_proof::Look {
                selected: &selected,
                status: &status,
            };
            let now = own.proves(
                &look,
                by,
                |end| l.lists(end),
                |end| l.named(&asked_last, end),
            );
            if now.is_some_and(|now| store.stands(&selected, &now)) {
                synced = true;
                alone = !look.listed();
                // The daemon has named the same tests for the named sources.
                selected.readers_pending = false;
                selected.unanswered.clear();
            }
        }
        // An answer, also in a look that does not count as an edit came meanwhile.
        if !selected.readers_pending {
            unanswered = None;
        }
        let looked = Instant::now();
        let cuts = [Some(obs), before.as_ref(), proof.as_ref()];
        if synced
            || left_us
            || !kept
                .as_ref()
                .is_some_and(|k| k.stands(&status, &selected, &cuts, queue))
        {
            kept = None;
        }
        // Moved under the pass: no proof either way, so worth one recheck.
        let moved = !synced && (still == Some(false) || checked);
        // Results that land leave a pass without proof. The readers need none
        // to move up, and the engine may have nothing else to start.
        if named_wait
            && !synced
            && refreshed
            && yes(&obs["ready"])
            && ["quiet", "conflict", "problem", "unsatisfiable"]
                .iter()
                .all(|k| !yes(&obs[*k]))
            && let Some(l) = &live
        {
            asks.move_up_unproven(l, &store, &selected, by);
        }
        let edit = if synced
            && yes(&status["testFilesListed"])
            && !yes(&status["runnerPartPending"])
            && !yes(&status[QUEUE_UNKNOWN])
            && !yes(&obs["failedRetrying"])
        {
            window
                .as_mut()
                .zip(edits.as_ref())
                .and_then(|(w, p)| w.report(p, &store, &selected))
        } else {
            None
        };
        let taking = opts.paths.is_empty()
            && yes(&obs["taking"])
            && n(&status["testFileCounts"]["unknown"]) > 0;
        // A failure that an agent can act on is not held back for the others.
        let failed = list(&status["knownFailures"])
            .iter()
            .any(|f| f["validity"] == "current" || yes(&f["unsaved"]));
        let no_daemon = live.is_none() && status["daemon"]["state"] != "alive";
        if !opts.checks.is_empty()
            && !selected.files.iter().any(|f| f.named)
            && yes(&status["testFilesListed"])
            && !yes(&status["runnerPartPending"])
        {
            let _ = writeln!(io.stderr, "squeal status: {NEEDS_TEST}");
            return 2;
        }
        let mut outcome = None;
        if no_daemon {
            outcome = Some("no-daemon");
        } else if yes(&obs["conflict"])
            && obs["revision"] == status["revision"]
            && status["holds"][0]["cause"] == "merge"
            && store.holds().as_ref() == Some(&selected.holds)
            && store.unchanged(&selected)
        {
            // No listing can complete until git lists no unmerged path. The
            // hold can answer a wait, not certify the old keys or their checks.
            outcome = Some("on-hold");
            for f in &mut selected.files {
                f.state = Validity::Pending;
                f.verdict = None;
            }
            selected.focus = None;
        } else if refreshed && crate::failed_runner::alone(obs) {
            outcome = Some("runner-failed");
        } else if synced {
            let held = yes(&obs["held"]) || !list(&status["holds"]).is_empty();
            if opts.paths.is_empty() {
                if let Some(report) = &edit {
                    if report.transitions > 0 {
                        outcome = Some("news");
                    } else if report.pending == 0 {
                        outcome = (!taking || failed).then_some("quiet");
                    } else if held {
                        outcome = Some("on-hold");
                    }
                }
            } else if held {
                outcome = Some("on-hold");
            } else if opts.wait.is_some() && selected.awaits_runner(obs) {
                // The deadline still ends a retry that hangs.
            } else if alone {
                outcome = Some("settled");
            } else if selected.failed && !yes(&status["testFilesListed"]) {
                outcome = Some("runner-failed");
            } else if selected.readers_pending {
                // Just after a listing the daemon may not know the readers of
                // an env file yet (032-1096). A timeout never proves zero hits.
                // Keys move as long as tests run, and each move refuses the
                // question for a moment: then only the deadline ends the wait.
                let since = *unanswered.get_or_insert_with(Instant::now);
                let over =
                    since.elapsed() >= UNANSWERED && !yes(&obs["running"]) && unconfirmed == 0;
                if opts.wait.is_none() || over {
                    outcome = Some("timeout");
                }
            } else if !yes(&status["runnerPartPending"]) && selected.listed(&status) {
                let reread = opts.wait.is_some()
                    && live.as_ref().is_some_and(|l| {
                        asks.decide(l, &store, &selected, !opts.checks.is_empty(), end, io)
                    });
                // The refresh, lock or nudge itself can consume the last of the
                // budget. Keep this cut instead of settling an unasked miss.
                let expired = end.saturating_duration_since(Instant::now()).as_millis() == 0;
                if opts.wait.is_some()
                    && expired
                    && selected.files.iter().any(|f| f.state != Validity::Current)
                {
                    outcome = Some("timeout");
                } else if reread {
                    kept = kept::Kept::of(status, selected, proof.as_ref(), start, looked);
                    continue;
                } else if selected.files.is_empty() {
                    outcome = Some("unmatched");
                } else if !selected.files.iter().any(|f| asks.holds(f)) {
                    outcome = Some("settled");
                } else if opts.wait.is_none() {
                    outcome = Some("timeout");
                }
            }
        }
        // Each phase page costs the owner a projection: poll in proportion.
        // Every pass that does not end the wait is paced, confirmed or not.
        let base = Duration::from_millis(60 * u64::from(pages.max(1)));
        let left = end.saturating_duration_since(Instant::now());
        let spent = pace::Spent {
            pass: pass.elapsed(),
            call,
            refresh: refreshing,
            moved,
            whole: proof.is_some() && !phase_gap && !selected.readers_pending,
        };
        let next = match outcome {
            Some(_) => pace::Next::End(Duration::ZERO),
            None => pace.next(left, base, spent),
        };
        // Keep this cut to the deadline rather than start a pass without
        // budget: it would replace the cut with an unsynced snapshot. A CLI
        // can wake later than planned, so check the time actually left.
        let rest = match next {
            pace::Next::Pass(pause) => {
                // A hold ends the wait as soon as a look proves it.
                let mut still = still::Still::of(&selected, synced).filter(|_| {
                    named_wait
                        && refreshed
                        && !yes(&obs["held"])
                        && list(&status["holds"]).is_empty()
                });
                if let Some(s) = &mut still {
                    // Without the answer about a source the wait does not know all
                    // its tests: each look asks again, none is left out (032-1405).
                    s.asked = asks.done(s.revision) && !selected.readers_pending;
                }
                if opts.wait.is_some() && opts.paths.is_empty() && refreshed {
                    let revision = n(&status["revision"]);
                    let newest = edit.as_ref().and(newest);
                    let open = edit.as_ref().is_none_or(|e| e.pending > 0);
                    still = open.then(|| {
                        still::Still::of_edits(revision, &selected, newest, start.elapsed())
                    });
                }
                pauses.take(pause, still, live.as_deref(), &store, end);
                let left = end.saturating_duration_since(Instant::now());
                (!pace.may_start(left)).then_some(left)
            }
            pace::Next::End(rest) => Some(rest),
        };
        if let Some(rest) = rest {
            std::thread::sleep(rest);

            // No look follows the last pause. What it would tell of an edit or
            // a hold, the disk and the store tell too, but not of a folder:
            // that is as good as the look only while the look is fresh.
            let cut = kept.as_ref().map(kept::Kept::cut);
            let cut = cut.or(synced.then(|| (&selected, looked.duration_since(start))));
            let gone = named_wait
                && outcome.is_none()
                && cut.is_some_and(|(cut, at)| {
                    let old = start.elapsed().saturating_sub(at) >= pace::TAIL * 2;
                    store.moved_on(cut, &status).unwrap_or(old)
                });
            if opts.wait.is_some() && outcome.is_none() {
                squeal_store::until(Instant::now() + REREAD);
            }
            let mut as_of = None;
            let blind = live
                .as_ref()
                .filter(|_| !synced && kept.is_none())
                .and_then(|l| look::blind(l, refreshed));
            let failed = blind == Some(look::Blind::Failed);
            if failed && opts.paths.is_empty() {
                outcome = Some(look::REASON);
            }
            // The read above was for the wait: it says current of what no look confirmed.
            if gone || blind.is_some() || (!refreshed && !look::confirmed(&root, no_daemon)) {
                if opts.paths.is_empty() && !failed {
                    let _ = writeln!(io.stderr, "No verdict: {}.", look::UNSYNCED);
                }
                match reread(&store, &readers, &mut asks, (opts, told), io) {
                    Ok(read) => (status, selected) = read,
                    // The whole cut that was proved, and when that was.
                    Err(_) if gone => {
                        as_of = Some(looked.duration_since(start));
                        if let Some(old) = kept.take() {
                            let old = old.answer(vec![]);
                            (status, selected, as_of) = (old.status, old.selected, old.as_of);
                        }
                    }
                    Err(status) => return report::unavailable(status, opts, io),
                }
            }
            if opts.wait.is_none()
                && !opts.paths.is_empty()
                && !refreshed
                && (selected.needs_phases() || selected.files.iter().any(|f| f.told))
                && let Some(l) = &live
                && let Ok(queue) = l.beside_a_run(Instant::now() + REREAD)
            {
                selected.overlay(&queue, false);
            }
            if gone {
                kept = None;
                synced = false;
            }
            let asked = std::mem::take(&mut asks.committed);
            let answer = match kept.take().filter(|_| outcome.is_none()) {
                Some(kept) => kept.answer(asked),
                None => Answer {
                    status,
                    synced: synced && !selected.readers_pending,
                    selected,
                    outcome: outcome.unwrap_or("timeout"),
                    start,
                    edit,
                    taking,
                    asked,
                    alone,
                    // No whole look fitted into the rest any more.
                    as_of: as_of.or((named_wait
                        && synced
                        && outcome.is_none()
                        && looked.elapsed() >= pace::TAIL * 2)
                        .then(|| looked.duration_since(start))),
                },
            };
            // Decide tests first: even a busy lint store cannot invalidate a
            // timely verdict. If we wait for lint, re-prove the whole cut.
            let answer = stale::explain(&store, answer);
            let decided = report::decide(&answer, opts, Instant::now);
            let revision = n(&answer.status["revision"]);
            let asked_lint = Instant::now();
            let lint = match slow_lint.take() {
                Some((at, lint)) if at == revision => lint,
                _ if named_wait => lint::read(&store, &io.cwd, revision, end),
                _ => None,
            };
            // A locked lint store can hold that read as long as a pause. Then
            // it is one: a verdict needs a look that comes after it.
            let verdict =
                matches!(&decided.0, Some(d) if !matches!(d.verdict, decision::Verdict::None(_)));
            let mut late = verdict && asked_lint.elapsed() >= pace::TAIL;
            if late && pace.may_start(end.saturating_duration_since(Instant::now())) {
                asks.committed = answer.asked;
                slow_lint = Some((revision, lint));
                continue;
            }
            if !late
                && opts.checks.is_empty()
                && matches!(outcome, Some("settled" | "unmatched"))
                && answer.status["daemon"]["state"] == "alive"
                && lint.as_ref().is_some_and(lint::Report::waits)
                && let pace::Next::Pass(pause) =
                    pace.next(end.saturating_duration_since(Instant::now()), base, spent)
                && end.saturating_duration_since(Instant::now())
                    >= pause + pace::TAIL + spent.pass.saturating_sub(spent.call)
            {
                std::thread::sleep(pause);
                if pace.may_start(end.saturating_duration_since(Instant::now())) {
                    asks.committed = answer.asked;
                    continue;
                }
                late = true;
            }
            // No look follows the pause, so nothing proves the verdict from
            // before it: another wait can have proved a failure since.
            if late {
                std::thread::sleep(end.saturating_duration_since(Instant::now()));
                squeal_store::until(Instant::now() + REREAD);
                asks.committed = answer.asked;
                let (status, selected, as_of) =
                    match reread(&store, &readers, &mut asks, (opts, told), io) {
                        Ok((status, selected)) => (status, selected, None),
                        // The whole cut of the verdict, no longer proved.
                        Err(_) => {
                            let at = looked.duration_since(start);
                            (answer.status, answer.selected, Some(at))
                        }
                    };
                let lint = lint::read(&store, &io.cwd, n(&status["revision"]), end);
                let answer = Answer {
                    status,
                    selected,
                    outcome: "timeout",
                    start,
                    edit: None,
                    taking: false,
                    synced: false,
                    alone: false,
                    asked: std::mem::take(&mut asks.committed),
                    as_of,
                };
                let answer = stale::explain(&store, answer);
                let decided = report::decide(&answer, opts, Instant::now);
                asks.unheard(io);
                return report::print(&answer, opts, io, decided, lint);
            }
            asks.unheard(io);
            return report::print(&answer, opts, io, decided, lint);
        }
        if named_wait && synced {
            kept = kept::Kept::of(status, selected, proof.as_ref(), start, looked);
        }
        slow_lint = None;
    }
}

/// The store once more, for an answer that no look proves. Both reads or none:
/// the counts of one never stand beside the files of another answer. The error
/// is the status that says why.
fn reread(
    store: &Store,
    readers: &std::collections::HashMap<String, Value>,
    asks: &mut ask::Wait,
    (opts, told): (&Options, &Daemon),
    io: &Io<'_>,
) -> Result<(Value, Selection), Value> {
    let status = snapshot::read(io, opts, told);
    if !yes(&status["available"]) {
        return Err(status);
    }
    match store.read(readers, true, asks) {
        Ok(selected) => Ok((status, selected)),
        Err(e) => Err(unavailable(&e, store)),
    }
}

fn unavailable(e: &squeal_store::StoreError, store: &Store) -> Value {
    Value::Object(squeal_status::open::unavailable_of(e, &store.paths).to_object())
}

fn unreadable(e: &squeal_store::StoreError, store: &Store, opts: &Options, io: &mut Io<'_>) -> u8 {
    report::unavailable(unavailable(e, store), opts, io)
}

/// Render the checkpoint only against its own worktree revision.
pub(crate) fn warmup_text(io: &Io<'_>, sample: &Value) -> Option<String> {
    let opts = Options::default();
    let status = snapshot::read(io, &opts, &snapshot::daemon(Some(sample)));
    if !yes(&status["available"])
        || status["revision"] != sample["revision"]
        || !yes(&status["testFilesListed"])
        || yes(&status["runnerPartPending"])
        || yes(&status["awaitingInstall"])
        || (sample["result"] != "unknown" && status["testFileCounts"]["current"] != sample["total"])
    {
        return None;
    }
    Some(snapshot::render(io, &status, &opts, &"squeal".into()))
}

/// Compare observations, not the heartbeat which can advance between polls.
pub(crate) fn same_cut(a: &Value, b: &Value) -> bool {
    [
        "revision", "passed", "failed", "unknown", "pending", "total", "result",
    ]
    .iter()
    .all(|k| a[*k] == b[*k])
}

/// Whether no import list got unconfirmed from `a` to `b`. One that was confirmed
/// can turn back: a list that is another one here puts all the others in doubt. So
/// what the first answer says of each file holds for the second one only then
/// (032-1425).
pub(crate) fn same_lists(a: &Value, b: &Value) -> bool {
    n(&b["unconfirmed"]) == 0 || a["walksTaken"] == b["walksTaken"]
}

#[cfg(test)]
mod decision_tests;
