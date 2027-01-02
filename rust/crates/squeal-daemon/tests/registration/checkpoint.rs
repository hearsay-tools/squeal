//! 011-500: a revision recorded between a checkpoint's last result and the
//! write that completes it. The completion's own transaction has to refuse it.
use super::*;
use crate::journal::{Journal, Progress};
use crate::registration::{
    Handle, Temp,
    faults::fixture::{
        Repo,
        journal::{PASS, settle},
        owners, settings, wait,
    },
};
use squeal_json::{Value, array, object, to_string};
use std::{fs, os::unix::fs::symlink, path::Path, time::Instant};

struct Rig {
    owner: Owner,
    j: Journal,
    slot: Slot,
    asked: i64,
    repo: Repo,
}

impl Rig {
    /// A forced checkpoint of the one test file, up to its unsent completion.
    fn completing(repo: Repo) -> Self {
        let pool = owners(&repo).0;
        let temp = Arc::new(Temp::create(&pool.temp_parent).unwrap());
        let (_, mail) = Handle::channel(&temp, &settings(&repo.root), Instant::now()).unwrap();
        let mut j = repo.start("checkpoint");
        // A first result, so the key holds whatever the run observed.
        settle(&mut j);
        let owner = Owner {
            pool,
            id: j.engine().worktree().to_owned(),
            temp,
            mail,
        };
        let view = j.engine().status_view();
        let row = view.files().next().unwrap();
        let file = TestFileRef::new(row.project, row.path);
        let input = Input {
            requested: true,
            ..Input::new(&row, true)
        };
        let active = Active {
            id: "race".into(),
            joined: vec![],
            revision: view.control().revision,
            withdrawals: view.withdrawals() as i64,
            since: view.control().revision,
            policy: view.policy(),
            fast: false,
            force: Some(true),
            queue: vec![file.clone()],
            selected: [(file, input)].into(),
            dirty: true,
            asks: vec![],
            confirms: false,
            folders: FolderWait::default(),
            look_at: None,
            warmup: None,
        };
        let write = store::open(&owner, &active).unwrap();
        let slot = Slot::Opening(active, write, None);
        let mut rig = Self {
            owner,
            j,
            slot,
            asked: 0,
            repo,
        };
        rig.asked = rig.j.engine().control().revision;
        wait(|| {
            rig.tick();
            let done = matches!(rig.slot, Slot::Closing(..));
            if !done {
                rig.work();
            }
            done
        });
        assert_eq!(rig.row(), (rig.asked, None));
        rig
    }
    fn tick(&mut self) {
        self.slot.tick(&self.owner, self.j.engine_mut()).unwrap();
    }
    fn work(&mut self) {
        if self.j.engine().pending().is_none() {
            self.j.sync_shared().unwrap();
        }
        self.j.engine_mut().step(1, 1000).unwrap();
        let slot = &mut self.slot;
        if let Progress::Committed(_) = self.j.poll_attributed(1000, |e| slot.capture(e)).unwrap() {
            self.slot.recheck();
        }
    }
    /// The edit is a stored revision before the completion is even submitted.
    fn overtaken_by(&mut self, path: &str, text: &str) {
        fs::write(self.repo.root.join(path), text).unwrap();
        self.j.engine_mut().reconcile();
        wait(|| {
            self.work();
            self.j.engine().control().revision > self.asked
        });
        assert!(matches!(self.slot, Slot::Closing(..)));
        wait(|| {
            self.tick();
            !matches!(self.slot, Slot::Closing(..))
        });
        assert!(matches!(self.slot, Slot::Running(_)), "it was completed");
        assert_eq!(self.row(), (self.asked, None));
        wait(|| {
            self.tick();
            self.work();
            !self.slot.busy()
        });
    }
    fn row(&self) -> (i64, Option<String>) {
        self.repo.read(|tx| {
            tx.query_row(
                "SELECT revision,end_state FROM checkpoints WHERE id='race'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
        })
    }
    fn runs(&self) -> i64 {
        self.repo
            .read(|tx| tx.query_row("SELECT count(*) FROM runs", [], |r| r.get(0)))
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_real_edit_before_the_completion_commits_runs_the_file_again() {
    let mut rig = Rig::completing(Repo::live(PASS, true));
    let before = rig.runs();
    rig.overtaken_by("x.test.mjs", &format!("{PASS}//"));
    assert_eq!(rig.row(), (rig.asked + 1, Some("completed".into())));
    assert_eq!(rig.runs(), before + 1);
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_harmless_revision_before_the_completion_commits_moves_only_its_revision() {
    let mut rig = Rig::completing(Repo::live(PASS, true));
    rig.overtaken_by("stays.mjs", "export default 1;");
    assert_eq!(rig.row(), (rig.asked + 1, Some("completed".into())));
    assert_eq!(rig.runs(), 2);
}

/// 032-1219: an edit in another worktree names its own readers alone while
/// that one is proven, so the rows of a full run here must leave the proof.
#[test]
#[ignore = "requires paired Node executables"]
fn a_full_run_leaves_the_proof_of_another_worktree() {
    use crate::writer::{Job, Priority, proven};
    let mut rig = Rig::completing(Repo::live(PASS, true));
    let writer = rig.repo.writer.clone();
    let holds = |id: &str| proven::holds(&writer, id);
    let own = rig.owner.id.clone();
    for id in ["other", &own] {
        proven::listed(&writer, id);
    }
    let Slot::Closing(mut active, _) = std::mem::take(&mut rig.slot) else {
        panic!("not at its end");
    };
    active.id = "second".into();
    let open = store::open(&rig.owner, &active).unwrap();
    open.wait(&writer).unwrap();
    assert!(holds("other") && holds(&own), "begin");
    let finish = store::finish(&own, &active, "abandoned").unwrap();
    assert!(finish.wait(&writer).unwrap());
    assert!(holds("other") && holds(&own), "end");
    let slots = super::super::host_slots::Slots::default().stop(&own);
    Request::new(slots.unwrap()).wait(&writer).unwrap();
    assert!(holds("other") && holds(&own), "slots");
    // A claim on a file that is gone is taken back.
    let retry = to_string(&array![object! {
        "testFile"=>object!{"project"=>"app","path"=>"gone.mjs"},"key"=>"k","askedIn"=>&own,
        "claim"=>object!{"worktreeId"=>&own},"end"=>Value::Null
    }]);
    let ask = Job::new("asker", Priority::Ledger, move |tx| {
        tx.execute("INSERT OR REPLACE INTO meta VALUES('retries',?)", [&retry])
    });
    Request::new(ask).wait(&writer).unwrap();
    proven::listed(&writer, "other");
    let mut drain = super::super::retries::Drain::default();
    let claim = drain.claim(&rig.owner, rig.j.engine_mut()).unwrap();
    assert_eq!(claim.wait(&writer).unwrap(), 1);
    assert!(holds("other"), "a retry");
    // A daemon that ends in a full run saves it, and the next one takes it up.
    active.id = "third".into();
    let open = store::open(&rig.owner, &active).unwrap();
    open.wait(&writer).unwrap();
    let ending = Tracker {
        owner: Slot::Running(active),
        ..Default::default()
    };
    ending.stop(&rig.owner).unwrap();
    assert!(holds("other"), "saved");
    let mut next = Tracker::default();
    next.load(&rig.owner).unwrap();
    next.resume(&rig.owner, rig.j.engine()).unwrap();
    assert!(next.debt.is_none() && next.owner.opening(), "not taken up");
    wait(|| {
        next.owner.tick(&rig.owner, rig.j.engine_mut()).unwrap();
        !next.owner.opening()
    });
    assert!(holds("other"), "taken up");
    // These change files of their own worktree.
    proven::listed(&writer, &own);
    super::super::claims::clear(&rig.owner.pool, &own).unwrap();
    assert!(holds("other") && !holds(&own), "claims");
    super::super::failed::record_ended(&rig.owner, &io::Error::other("ended")).unwrap();
    assert!(holds("other"), "an owner without an engine");
}

/// A directory a covered test lists is in its key, so a scratch file there runs
/// the test again before the checkpoint completes.
#[test]
#[ignore = "requires paired Node executables"]
fn a_scratch_file_in_a_listed_directory_runs_its_test_again() {
    let repo = Repo::init(|root| {
        let write = |path: &str, text: &str| fs::write(root.join(path), text).unwrap();
        write("package.json", r#"{"type":"module"}"#);
        write(".gitignore", "node_modules/\n");
        write(
            "vitest.config.mjs",
            "export default {test:{cache:false,include:['*.test.mjs']}};",
        );
        write(
            "squeal.config.json",
            r#"{"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false},"lint":{"enabled":false}}"#,
        );
        write(
            "x.test.mjs",
            "import {it} from 'vitest'; import fs from 'node:fs'; it('lists',()=>{fs.readdirSync('data')});",
        );
        fs::create_dir(root.join("data")).unwrap();
        write("data/one.txt", "1");
        fs::create_dir(root.join("node_modules")).unwrap();
        let vitest = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../node_modules/vitest");
        symlink(
            vitest.canonicalize().unwrap(),
            root.join("node_modules/vitest"),
        )
        .unwrap();
    });
    let mut rig = Rig::completing(repo);
    let before = rig.runs();
    rig.overtaken_by("data/scratch.txt", "2");
    assert_eq!(rig.row(), (rig.asked + 1, Some("completed".into())));
    assert_eq!(rig.runs(), before + 1);
}
