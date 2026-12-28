//! 023 D7.3: join never starts, and a wait bound never cancels either queue.
use super::*;
use crate::{run::live::Live, status_wait::look};
use queue::Queue;
use std::{io, thread};

pub(super) fn now(c: &Call, end: Instant) -> io::Result<Queue> {
    if c.args.run {
        preflight::allowed(c, end)?;
    }
    let live = Live::connect(&c.root, end, c.args.run)?;
    if c.args.run {
        live.wake(None)?;
    }
    let mut q = Queue {
        live: Some(live),
        ..Queue::default()
    };
    // Without a file watcher, or before the daemon's first look, only a
    // `Refresh` sees the last edit (032-916, 032-1051).
    let look = c.args.run || look::limited(&c.root) || look::unlooked(&c.root);
    q.read(c, look)?;
    if !c.args.run {
        q.join(c, &Value::Null);
    }
    Ok(q)
}
fn commit(
    c: &Call,
    q: &mut Queue,
    ticket: &checkout::Ticket,
    until: Instant,
    end: Instant,
) -> io::Result<()> {
    let id = &ticket.id;
    q.tree = Some(id.tree.clone());
    let request = loop {
        if !checkout::alive(id) {
            return Err(io::Error::other("commit daemon stopped"));
        }
        if let Some(value) = ticket.receipt(ticket.number) {
            break value;
        }
        if Instant::now() >= until {
            q.setup = Some("install".into());
            return Ok(());
        }
        thread::sleep(Duration::from_millis(35));
    };
    if let Some(p) = request["changed"].as_str() {
        q.changed = Some((
            p.into(),
            if request["by"] == "run" {
                "run"
            } else if request["by"] == "git" {
                "git"
            } else {
                "install"
            },
        ));
        return Ok(());
    }
    if let Some(e) = request["problem"].as_str() {
        return Err(io::Error::other(e.to_string()));
    }
    let root = Path::new(&id.tree);
    q.live = Some(Live::connect(root, end, false)?);
    q.admission(c, &request);
    q.read(c, false)?;
    if !c.args.run {
        for n in 1..ticket.number {
            if let Some(earlier) = ticket.receipt(n) {
                q.join(c, &earlier);
            }
        }
    }
    q.join(c, &request);
    Ok(())
}
fn run(c: &Call, at: &Queue, now: &Queue, omitted: i64, err: &mut dyn io::Write) -> Value {
    let mode = if c.args.run { "queue" } else { "join" };
    let mut v = object! {"mode"=>mode,"waitMs"=>c.args.wait.map(|m|m as i64),"usedMs"=>c.start.elapsed().as_millis() as i64,"commit"=>at.summary(true),"notSelected"=>omitted,"now"=>now.summary(false)};
    if !c.args.run
        && let Some(idle) = idle::report(c, at, now)
    {
        set(&mut v, "idle", idle);
    }
    if !c.args.run {
        let resolved = at.resolved();
        let here = now.resolved();
        if !resolved.is_empty() || !here.is_empty() {
            set(&mut v, "resolved", object! {"commit"=>resolved,"now"=>here});
        }
    }
    set(
        &mut v,
        "again",
        c.args
            .wait
            .map(|_| format!("{} --wait 100000", c.args.command())),
    );
    set(
        &mut v,
        "retry",
        (at.late || now.late).then(|| format!("{} --run", c.args.command())),
    );
    if !c.paths.is_empty() {
        set(&mut v, "paths", c.args.paths.clone());
    }
    if at.running() || now.running() {
        let estimates = estimate::both(c, at, now, v["usedMs"].as_i64().unwrap_or_default(), err);
        set(&mut v, "estimate", estimates);
        set(
            &mut v,
            "narrow",
            c.paths
                .is_empty()
                .then(|| format!("{} <path>... --run", c.args.wide())),
        );
    }
    v
}
/// `err` takes the lines a text answer prints beside the report (an estimate refusal).
pub(super) fn compare(c: &Call, err: &mut dyn io::Write) -> Result<Comparison, String> {
    let bound = c
        .start
        .checked_add(Duration::from_millis(
            c.args.wait.unwrap_or(u64::MAX).saturating_sub(2000),
        ))
        .unwrap_or_else(|| crate::code_gate::deadline(i64::MAX));
    let end = bound.max(c.start + Duration::from_secs(10));
    let checkout = checkout::open(c);
    let mut at = Queue::default();
    let (mut now, mut source) = match now(c, end) {
        Ok(q) => {
            let source = object! {"kind"=>"daemon","revision"=>q.revision};
            (q, source)
        }
        Err(e) => {
            let why = if c.args.run {
                e.to_string()
            } else {
                "no daemon answers in this worktree, and --wait alone starts none; squeal start starts it".into()
            };
            (Queue::default(), object! {"kind"=>"unserved","why"=>why})
        }
    };
    match &checkout {
        Ok(Some(ticket)) => {
            // The lease installs independently. Start changed worktree tests
            // before waiting for its receipt, on the same admission snapshot.
            if c.args.run
                && let Err(e) = now.enqueue_changed(c)
            {
                now.problem = Some(e.to_string());
            }
            if let Err(e) = commit(c, &mut at, ticket, bound, end) {
                at.problem = Some(e.to_string());
            }
        }
        Err(e) => {
            at.late = e
                .downcast_ref::<io::Error>()
                .is_some_and(|err| err.kind() == io::ErrorKind::TimedOut);
            at.problem = Some(e.to_string());
        }
        Ok(None) => at = checkout::former(c)?,
    }
    if c.args.run && now.live.is_none() {
        now.files.extend(
            at.asked
                .iter()
                .filter(|f| c.root.join(&f.path).exists())
                .cloned(),
        );
        if !now.files.is_empty() {
            now.problem = source["why"].as_str().map(String::from);
        }
    }
    if c.args.run
        && now.problem.is_none()
        && let Err(e) = now.enqueue(c, Some(&at))
    {
        now.problem = Some(e.to_string());
    }
    // A join may have waited through installation and several accepted asks.
    // Re-read the pinned current side even when the receipt is already settled:
    // a completed key can differ from the one visible before the barrier.
    if !c.args.run && now.live.is_some() && Instant::now() < end {
        match now.read(c, false) {
            Ok(()) => now.join(c, &Value::Null),
            Err(e) if e.kind() == io::ErrorKind::TimedOut => (),
            Err(e) => now.problem = Some(e.to_string()),
        }
    }
    while (at.running() || now.running()) && Instant::now() < bound {
        thread::sleep(
            Duration::from_millis(60).min(bound.saturating_duration_since(Instant::now())),
        );
        for q in [&mut at, &mut now] {
            if q.problem.is_none()
                && let Err(e) = q.read(c, false)
                && e.kind() != io::ErrorKind::TimedOut
            {
                q.problem = Some(e.to_string());
            }
        }
    }
    if let Ok(Some(ticket)) = &checkout
        && let Err(e) = checkout::verify(c, &ticket.id, &mut at)
    {
        at.problem = Some(e.to_string());
        for state in at.side.states.values_mut() {
            *state = object! {"state"=>"not comparable","reason"=>e.to_string()};
        }
    }
    let differs = names(
        &c.root,
        &["diff", "--name-only", "--no-renames", "-z", &c.commit, "--"],
    )
    .unwrap_or_default();
    let mut omitted = 0;
    for (f, v) in &mut at.side.states {
        if at.changed.is_some() {
            *v = object! {"state"=>"not comparable"};
            continue;
        }
        if let Some(why) = at.facts.refused.get(f) {
            *v = object! {"state"=>"not comparable","reason"=>why};
            continue;
        }
        if known(v) && differs.contains(&f.path) {
            set(v, "changedSince", true);
        }
        if at.live.is_some()
            && (c.args.run || at.scope.wide)
            && !at.asked.contains(f)
            && at.side.selected.contains(f)
            && v["state"] == "no result"
            && v["pending"].is_null()
        {
            omitted += 1;
            set(v, "notSelected", true);
            set(
                v,
                "closure",
                at.facts
                    .completeness
                    .get(f)
                    .map_or("unchecked", String::as_str),
            );
        }
    }
    if let Some(rev) = now.revision {
        set(&mut source, "revision", rev);
    }
    let run = run(c, &at, &now, omitted, err);
    let mut s = Comparison::new(now.side, source);
    s.run = run;
    s.selects = at.scope.selects;
    s.changed = at.changed;
    s.at = at.side;
    Ok(s)
}
