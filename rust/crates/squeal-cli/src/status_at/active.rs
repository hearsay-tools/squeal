//! 023 D7.3: join never starts, and a wait bound never cancels either queue.
use super::*;
use crate::run::live::Live;
use queue::Queue;
use std::{io, thread};

pub(super) fn now(c: &Call, end: Instant) -> io::Result<Queue> {
    if c.args.run {
        preflight::allowed(c, end)?;
    }
    let live = Live::connect(&c.root, end, c.args.run)?;
    if c.args.run {
        live.wake()?;
    }
    let mut q = Queue {
        live: Some(live),
        ..Queue::default()
    };
    q.read(c, c.args.run)?;
    if !c.args.run {
        q.join(&Value::Null);
    }
    Ok(q)
}
fn commit(
    c: &Call,
    q: &mut Queue,
    id: &squeal_ps::model::checkouts::identity::CommitIdentity,
    first: bool,
    until: Instant,
    end: Instant,
) -> io::Result<()> {
    q.tree = Some(id.tree.clone());
    let request = loop {
        if !checkout::alive(id) {
            return Err(io::Error::other("commit daemon stopped"));
        }
        if let Some(value) = checkout::receipt(id, first) {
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
            if request["by"] == "git" {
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
    if first || !c.args.run {
        q.admission(c, &request);
    }
    q.read(c, false)?;
    if !first && c.args.run {
        if let Some(p) = keyed::changed(c, root).map_err(io::Error::other)? {
            q.changed = Some((p, "run"));
            return Ok(());
        }
        q.enqueue(c, None)?;
        checkout::record(c, id, q).map_err(|e| io::Error::other(e.to_string()))?;
    } else {
        q.join(&request);
    }
    Ok(())
}
fn run(c: &Call, at: &Queue, now: &Queue, omitted: i64) -> Value {
    let mode = if c.args.run { "queue" } else { "join" };
    let mut v = object! {"mode"=>mode,"waitMs"=>c.args.wait.map(|m|m as i64),"usedMs"=>c.start.elapsed().as_millis() as i64,"commit"=>at.summary(true),"notSelected"=>omitted,"now"=>now.summary(false)};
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
    set(&mut v, "retry", Value::Null);
    if !c.paths.is_empty() {
        set(&mut v, "paths", c.args.paths.clone());
    }
    if at.running() || now.running() {
        let estimates = object! {"commit"=>estimate::side(c,at),"now"=>estimate::side(c,now)};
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
pub(super) fn compare(c: &Call) -> Result<Comparison, String> {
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
        Ok(Some((id, first))) => {
            if let Err(e) = commit(c, &mut at, id, *first, bound, end) {
                at.problem = Some(e.to_string());
            }
        }
        Err(e) => at.problem = Some(e.to_string()),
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
        && let Err(e) = now.enqueue(c, Some(&at))
    {
        now.problem = Some(e.to_string());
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
    if let Ok(Some((id, _))) = &checkout
        && let Err(e) = checkout::verify(c, id, &mut at)
    {
        at.problem = Some(e.to_string());
        for state in at.side.states.values_mut() {
            *state = object! {"state"=>"not comparable","reason"=>e.to_string()};
        }
    }
    let mut omitted = 0;
    for (f, v) in &mut at.side.states {
        if let Some(why) = at.facts.refused.get(f) {
            *v = object! {"state"=>"not comparable","reason"=>why};
            continue;
        }
        if known(v) && c.changed.contains(&f.path) {
            set(v, "changedSince", true);
        }
        if at.live.is_some()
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
    let run = run(c, &at, &now, omitted);
    let mut s = Comparison::new(now.side, source);
    s.run = run;
    if at.revision.is_some() {
        s.selects = Some(at.side.affected.len() as i64);
    }
    s.changed = at.changed;
    s.at = at.side;
    Ok(s)
}
