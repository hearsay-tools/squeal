//! 032-1110 B1. The real request methods on a published inventory. Step the
//! scheduler ourselves so the runner cannot answer until after the edit.
use super::bed::*;
use crate::assembly::{
    host::facts::{At, Place},
    *,
};
use squeal_scheduler::{
    End, Grant, Group, Lane, Moment, Origin, Report, Scheduler, Step, Tier, Work,
};

#[derive(Clone, Copy, Debug)]
enum Ask {
    Named,
    Again,
    Forced,
    All,
    Group,
    Awaited,
    Commit,
}

impl Ask {
    fn send(self, e: &mut WorktreeEngine, file: &TestFileRef, key: &str) {
        let files = std::slice::from_ref(file);
        match self {
            Self::Named => e.request(files, e.now + 30_000).unwrap(),
            Self::Again => e.request_again(files, false).unwrap(),
            Self::Forced => e.request_live_forced(files).unwrap(),
            Self::All => e.request_backlog(files).unwrap(),
            Self::Group => assert_eq!(e.request_groups(&["suite".into()]).unwrap(), 1),
            Self::Awaited => e.await_files(&[(file.clone(), key.to_owned())]),
            Self::Commit => {
                e.request_commit(files).unwrap();
                assert!(e.commit_asked(file, key));
            }
        }
    }
}

fn start(s: &mut Scheduler, now: u64) -> Tier {
    let Step::Start(tier) = s.step(now, |ask| Some(Grant::local(ask.want))) else {
        panic!("expected a start");
    };
    tier
}

fn check(ask: Ask, before: bool, running: bool) {
    let case = format!("{ask:?} before={before} running={running}");
    let at = At {
        runner: Some(squeal_policy::Kind::Vitest),
        place: Place::JsHere,
    };
    let more = match ask {
        Ask::Group | Ask::Commit => r#""checks":[{"name":"suite","runner":"vitest","at":"edit"}],"#,
        _ => "",
    };
    let mut bed = Bed::new(at, more);
    bed.publish();
    let e = &mut bed.e;
    let (id, file) = e.inventory.files(&e.ledger).next().unwrap();
    let work = e.work(&e.inventory, id, &file);
    let now = e.now;
    let s = &mut e.scheduler;
    // The edit cuts the named file's background flight if possible. Group
    // runs cannot be cut, so give the edit another flight beside the group.
    let beside = !running || work.group.is_some();
    s.forget(id);
    let background = FileId {
        project: u32::MAX,
        path: 0,
    };
    let mut cut = None;
    if beside {
        let extra = Work::new(background, "other".into(), 1, Lane(47));
        s.enqueue(now, extra, Origin::Backlog);
        cut = Some(start(s, now));
    }
    s.enqueue(now, work.clone(), Origin::Backlog);
    let flight = running.then(|| start(s, now));
    if let Some(tier) = &flight {
        assert_eq!(tier.files, [id], "{case}");
    }
    let cut = cut.as_ref().or(flight.as_ref()).unwrap();
    // Open a group run without a previous request. Only now change its
    // moment to Commit, so a joined commit must leave its own mark.
    if matches!(ask, Ask::Commit) {
        s.configure_group(work.group.unwrap(), Group::slow(Moment::Commit, 1));
    }
    e.await_files(&[(file.clone(), "stale".into())]);
    assert!(!e.scheduler.has_request(), "background: {case}");
    if before {
        ask.send(e, &file, &work.key);
    }
    e.first.note_edit(std::iter::empty());
    assert!(e.scheduler.edit_comes(now, cut.id, cut.lane), "{case}");
    if !before {
        ask.send(e, &file, &work.key);
    }
    let s = &mut e.scheduler;
    assert!(s.has_request(), "lost request: {case}");
    // The whole publication can supply the same miss again before replay.
    s.enqueue(now, work, Origin::Backlog);
    assert!(s.has_request(), "lost on publication: {case}");
    if beside {
        assert!(s.finish(cut.id, End::Cancelled, [(background, Report::Accepted)]));
        assert!(s.has_request(), "unrelated save: {case}");
    }
    let run = flight.unwrap_or_else(|| start(s, now + 30_001));
    assert!(s.file_ended(now + 30_002, run.id, id), "{case}");
    assert!(s.has_request(), "end is not save: {case}");
    assert!(s.finish(run.id, End::Completed, [(id, Report::Accepted)]));
    assert!(!s.has_request(), "already answered: {case}");
    bed.end();
}

#[test]
fn explicit_demand_survives_the_cut_until_its_own_answer() {
    use Ask::*;
    let _turn = Turn::take();
    for ask in [Named, Again, Forced, All, Group, Awaited, Commit] {
        for before in [true, false] {
            for running in [true, false] {
                check(ask, before, running);
            }
        }
    }
}
