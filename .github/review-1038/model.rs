use squeal_scheduler::*;
use std::collections::{BTreeMap, BTreeSet};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{Arc, Mutex};

struct Rng(u64);
impl Rng {
    fn n(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % n
    }
}
#[derive(Default)]
struct Shadow {
    wanted: BTreeMap<FileId, String>,
    accepted: BTreeSet<(FileId, String)>,
    starts: usize,
    background_unleased: usize,
}
fn work(lane: u32, file: u32, rev: u64, r: &mut Rng) -> Work {
    let id = FileId { project: lane, path: file };
    let mut w = Work::new(id, format!("{lane}-{file}-{rev}"), rev, Lane(lane));
    w.slot = match lane { 1 => Some(1), 2 => Some(1 + r.n(5) as usize), _ => None };
    w.duration_ms = match r.n(5) { 0 => None, 1 => Some(1_500), _ => Some(10 + r.n(400)) };
    w.part = if lane == 3 { r.n(2) as u32 } else { 0 };
    w.older = r.n(5) == 0;
    w.priority = match r.n(4) { 0 => Priority::Failing, 1 => Priority::Edited, _ => Priority::Direct };
    w.many = lane == 0 && file >= 4;
    w
}
fn add(s: &mut Scheduler, m: &mut Shadow, at: u64, w: Work, origin: Origin) {
    m.wanted.insert(w.id, w.key.clone());
    s.enqueue(at, w, origin);
}
fn finish(s: &mut Scheduler, m: &mut Shadow, t: &Tier, end: End) {
    if end == End::Completed {
        for id in &t.files {
            let w = s.selected(t.id, *id).unwrap();
            m.accepted.insert((*id, w.key.clone()));
        }
        s.finish(t.id, end, t.files.iter().map(|id| (*id, Report::Accepted)));
    } else {
        s.finish(t.id, end, []);
    }
}
fn take(s: &mut Scheduler, m: &mut Shadow, now: u64, mode: u64) -> Step {
    let before: BTreeMap<_, _> = s.queued().map(|w| (w.id, s.origin(w.id))).collect();
    let step = s.step(now, |ask| match mode {
        0 => None,
        1 => Some(Grant { wait: true, ..Grant::local(0) }),
        2 => Some(Grant::local(0)),
        3 => Some(Grant::local(1)),
        _ => Some(Grant::local(ask.want.max(1))),
    });
    match &step {
        Step::Start(t) => {
            assert!(!t.files.is_empty(), "empty tier");
            assert!(t.files.iter().all(|id| id.project == t.lane.0));
            assert!(t.estimated_end.is_finite(), "nonfinite estimate");
            if t.kind == Kind::Edit && t.allocation == Allocation::Unleased
                && t.files.iter().all(|id| before.get(id) != Some(&Origin::Edit)) {
                m.background_unleased += 1;
            }
            m.starts += 1;
        }
        Step::Cancel(run, _) => { s.finish(*run, End::Cancelled, []); }
        _ => {}
    }
    step
}
fn history(seed: u64) -> Result<(usize, usize, usize), String> {
    let mut r = Rng(0x1038_f00d_7612_0001 ^ seed.wrapping_mul(0x9e37_79b9_7f4a_7c15));
    let mut s = Scheduler::new(Policy::new(4, 12 + r.n(24) as usize, None));
    let mut group = Group::slow(Moment::Edit { quiet_ms: 0 }, 1 + r.n(4) as usize);
    group.after_fast = false;
    s.configure_group(7, group);
    s.set_idle(true);
    let mut m = Shadow::default();
    // Broad-edit prefix, then three distinct background lanes. The random
    // suffix is generated independently for every seed, not a copied unit test.
    let count = 12 + r.n(20) as u32;
    for i in 0..count {
        let mut w = work(0, i, 1, &mut r);
        (w.duration_ms, w.priority, w.older) = (Some(20), Priority::Direct, false);
        add(&mut s, &mut m, 0, w, Origin::Edit);
    }
    if let Step::Start(t) = take(&mut s, &mut m, 0, 4) {
        finish(&mut s, &mut m, &t, End::Completed);
    }
    for lane in 1..4 {
        let mut w = work(lane, 0, 1, &mut r);
        (w.priority, w.older) = (Priority::Direct, false);
        if seed % 3 == 1 { (w.forced, w.second) = (true, true); }
        if seed % 7 == 0 && lane == 3 { w.older = true; }
        add(&mut s, &mut m, 1, w, if seed % 5 == 0 { Origin::CatchUp } else { Origin::Backlog });
    }
    if seed % 11 == 0 { s.promote(1, &[FileId { project: 2, path: 0 }], 10_000); }
    take(&mut s, &mut m, 1, if seed % 4 == 0 { 0 } else { 1 });
    let mut now = 2;
    let steps = 60 + r.n(50) as usize;
    for rev in 2..steps as u64 + 2 {
        now += 1 + r.n(300);
        match r.n(10) {
            0..=3 => {
                let lane = r.n(4) as u32;
                let mut w = work(lane, r.n(24) as u32, rev, &mut r);
                let origin = match r.n(4) { 0 => Origin::Edit, 1 => Origin::CatchUp, 2 => Origin::EditCatchUp, _ => Origin::Backlog };
                // These are external source/config edits, not key churn caused
                // by the flight's own reads. Do not model a deliberate rest as
                // a promised rerun.
                w.edited = true;
                if origin == Origin::Backlog && r.n(4) == 0 { (w.forced, w.second) = (true, true); }
                if lane == 3 && r.n(3) == 0 { w.group = Some(7); }
                add(&mut s, &mut m, now, w, origin);
            }
            4 => {
                let tiers: Vec<_> = s.running().cloned().collect();
                if !tiers.is_empty() {
                    let t = &tiers[r.n(tiers.len() as u64) as usize];
                    let end = match r.n(6) { 0 => End::NotStarted, 1 => End::Returned, 2 => End::Cancelled, _ => End::Completed };
                    finish(&mut s, &mut m, t, end);
                }
            }
            5 => {
                let tiers: Vec<_> = s.running().cloned().collect();
                if !tiers.is_empty() {
                    let t = &tiers[r.n(tiers.len() as u64) as usize];
                    s.file_ended(now, t.id, t.files[r.n(t.files.len() as u64) as usize]);
                }
            }
            6 => {
                let files: Vec<_> = s.queued().cloned().collect();
                if !files.is_empty() {
                    let w = &files[r.n(files.len() as u64) as usize];
                    s.defer(w.id, &w.key, now + r.n(3_000));
                }
            }
            7 => {
                let files: Vec<_> = s.queued().cloned().collect();
                if !files.is_empty() {
                    let w = &files[r.n(files.len() as u64) as usize];
                    s.promote(now, &[w.id], now + 30_000);
                    s.request(w.id, &w.key);
                }
            }
            8 => {
                let mode = r.n(4);
                s.refresh_routes(|w| {
                    let p = if w.lane.0 == 3 { match mode { 0 => Placement::Remote(Some(0)), 1 => Placement::Remote(None), 2 => Placement::Remote(Some(2)), _ => Placement::Local } } else { Placement::Local };
                    (p, p)
                });
            }
            _ => { s.release_catch_up(None); }
        }
        for _ in 0..1 + r.n(3) { take(&mut s, &mut m, now, r.n(6)); }
    }
    // Stop input events, release finite quiet/defer/route barriers, answer all
    // offers and complete each run. Do not promote the queue to force fairness.
    s.refresh_routes(|_| (Placement::Local, Placement::Local));
    s.release_all();
    now += 1_000_000;
    for drain in 0..1_000 {
        let tiers: Vec<_> = s.running().cloned().collect();
        for t in tiers.into_iter().rev() { finish(&mut s, &mut m, &t, End::Completed); }
        match take(&mut s, &mut m, now, 4) {
            Step::Idle(wake) => {
                if s.unfinished().next().is_none() {
                    for (id, key) in &m.wanted {
                        if !m.accepted.contains(&(*id, key.clone())) || s.state(*id).map(|(_, p)| p) != Some(Phase::Settled) {
                            return Err(format!("missing latest accepted outcome {id:?}: {key}"));
                        }
                    }
                    return Ok((m.starts, m.background_unleased, drain));
                }
                now = wake.map_or(now + 200_000, |t| (t + 1).max(now + 1));
            }
            _ => { now += 1; }
        }
    }
    Err(format!("quiet queue did not drain: {:?}", s.unfinished().map(|(w,p)| (w.id,p)).collect::<Vec<_>>()))
}
#[test]
fn twenty_thousand_independent_histories() {
    let messages = Arc::new(Mutex::new(Vec::new()));
    let sink = messages.clone();
    std::panic::set_hook(Box::new(move |info| { let mut v = sink.lock().unwrap(); if v.len() < 5 { v.push(format!("{info}")); } }));
    let (mut panics, mut errors, mut starts, mut unleased, mut max_drain) = (0, 0, 0, 0, 0);
    let mut first_errors = Vec::new();
    for seed in 0..20_000 {
        match catch_unwind(AssertUnwindSafe(|| history(seed))) {
            Ok(Ok((n, b, d))) => { starts += n; unleased += b; max_drain = max_drain.max(d); }
            Ok(Err(e)) => { errors += 1; if first_errors.len() < 5 { first_errors.push((seed,e)); } }
            Err(_) => panics += 1,
        }
    }
    println!("MODEL histories=20000 panics={panics} liveness_errors={errors} starts={starts} background_unleased={unleased} max_drain_steps={max_drain}");
    println!("MODEL first_panics={:?} first_errors={first_errors:?}", messages.lock().unwrap());
}
