//! 032-663. What the store has for a state that this worktree gets, where the
//! tests run on another machine.
use super::{
    remote_fixture::{PEER, remote_settings},
    *,
};
use squeal_daemon::registration::{Handle, Owners};
use squeal_engine::outcomes::{Known, Outcome};
use squeal_json::{array, to_string};
use std::path::{Path, PathBuf};

const TEST: &str = "x.test.mjs";

fn runs(repo: &Repo, root: &Path) -> i64 {
    let id = squeal_store::layout::worktree_id_of_real_path(root.to_str().unwrap());
    let sql = "SELECT count(*) FROM runs WHERE worktree_id=?";
    repo.read(|tx| tx.query_row(sql, [id], |r| r.get(0)))
}

/// Two worktrees of a clone whose tests run on the scripted machine of
/// `peer.cjs`. It reads `x.test.mjs`, which imports `repo.mjs`.
struct Two {
    repo: Repo,
    peer: PathBuf,
    pool: Owners,
    home: PathBuf,
    settings: Settings,
}

impl Two {
    fn new(mode: &str, planning: &str, core: Value) -> Self {
        let repo = Repo::live(
            "import './repo.mjs';import test from 'node:test';test('works',()=>{});",
            true,
        );
        let peer = repo.linked();
        let settings = remote_settings(&repo, planning);
        let home = settings.home.clone();
        fs::write(
            home.join("peer.cjs"),
            include_str!("../../../squeal-engine/tests/assembly/remote/peer.cjs"),
        )
        .unwrap();
        let (pool, _) = single_slot(&repo);
        let two = Self {
            repo,
            peer,
            pool,
            home,
            settings,
        };
        two.stack(mode, planning);
        two.machine(core, true);
        two
    }

    fn stack(&self, mode: &str, planning: &str) {
        self.write(
            ".config/squeal/pools.json",
            object! {"repositories"=>object!{self.repo.root.to_str().unwrap()=>object!{
                "target"=>"fake","start"=>"eager","runners"=>"all","lanes"=>"all","planning"=>planning,
                "environmentMode"=>mode,"whenLost"=>"not-run","diskCheck"=>object!{"enabled"=>false}
            }}},
        );
    }

    /// `whole`: its walks name what the test file imports.
    fn machine(&self, core: Value, whole: bool) {
        self.write(
            "peer.json",
            object! {"files"=>array![TEST],"core"=>core,"imports"=>whole,"made"=>true,
            "graph"=>object!{"repo.mjs"=>array![TEST]}},
        );
    }

    fn write(&self, name: &str, v: Value) {
        fs::write(self.home.join(name), to_string(&v)).unwrap();
    }

    fn start(&self, root: &Path) -> Handle {
        let mut s = self.settings.clone();
        s.root = root.into();
        self.pool.start(s).unwrap()
    }

    fn edit(&self, root: &Path, n: u8) {
        fs::write(root.join("repo.mjs"), format!("export default {n};")).unwrap();
    }
}

/// The present key and its result, once that is another one than `from`.
fn current(h: &Handle, from: Option<&Known>) -> Known {
    let mut known = None;
    wait(|| {
        let mut d = h.refresh(true, end()).unwrap().detail.unwrap();
        let Some(f) = d.files.pop() else { return false };
        known = f.known.filter(|k| {
            f.current
                && !f.looks_again
                && k.key.as_ref() == Some(&f.key)
                && from.is_none_or(|o| o.key != k.key)
        });
        known.is_some()
    });
    known.unwrap()
}

fn retire(h: Handle) {
    assert!(!h.retire(end()).unwrap().failed);
}

fn guest(mode: &str) -> Value {
    if mode == "match-local" {
        object! {}
    } else {
        object! {"platform"=>PEER}
    }
}

/// The runs of the second worktree for a change that the first has passed.
fn second_runs(two: &Two) -> i64 {
    let (root, peer) = (&two.repo.root, &two.peer);
    let first = two.start(root);
    let old = current(&first, None);
    let second = two.start(peer);
    current(&second, None);
    two.edit(root, 2);
    let new = current(&first, Some(&old));
    let before = runs(&two.repo, peer);
    two.edit(peer, 2);
    let taken = current(&second, Some(&old));
    assert_eq!(taken.key, new.key);
    let ran = runs(&two.repo, peer) - before;
    if ran == 0 {
        assert_eq!(taken, new);
        assert_eq!(taken.remote.as_deref(), Some("fake"));
    }
    retire(second);
    retire(first);
    ran
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_pass_of_another_worktree_on_the_same_kind_of_guest_stands() {
    for mode in ["remote-key", "match-local"] {
        assert_eq!(
            second_runs(&Two::new(mode, "remote", guest(mode))),
            0,
            "{mode}"
        );
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_pass_whose_imports_are_not_known_whole_is_not_taken_over() {
    let two = Two::new("remote-key", "remote", guest("remote-key"));
    two.machine(guest("remote-key"), false);
    assert_eq!(second_runs(&two), 1);
}

/// The first worktree has the input that the test makes, the second one does
/// not: the same key, but only a run on the guest can show it there.
#[test]
#[ignore = "requires paired Node executables"]
fn a_pass_is_not_taken_over_where_the_run_makes_an_input() {
    let two = Two::new("remote-key", "remote", guest("remote-key"));
    let (root, peer) = (&two.repo.root, &two.peer);
    let runtime = r#"{"runtimeFiles":[{"project":"app","tests":["x.test.mjs"],
        "paths":["runtime"],"createdByRun":true}],"#;
    for root in [root, peer] {
        let file = root.join("squeal.config.json");
        let config = fs::read_to_string(&file).unwrap();
        fs::write(file, config.replacen('{', runtime, 1)).unwrap();
    }
    fs::write(root.join("runtime"), "made").unwrap();
    let first = two.start(root);
    let pass = current(&first, None);
    let second = two.start(peer);
    wait(|| runs(&two.repo, peer) > 0 && !second.last().unwrap().running);
    let file = second
        .status(true, end())
        .unwrap()
        .detail
        .unwrap()
        .files
        .remove(0);
    assert_eq!(Some(&file.key), pass.key.as_ref());
    assert!(file.known.is_none_or(|k| k.run != pass.run));
    retire(second);
    retire(first);
}

#[test]
#[ignore = "requires paired Node executables"]
fn an_own_earlier_remote_result_stands_again() {
    let two = Two::new("remote-key", "remote", guest("remote-key"));
    let root = &two.repo.root;
    let h = two.start(root);
    let pass = current(&h, None);
    fs::write(two.home.join("fails"), TEST).unwrap();
    two.edit(root, 2);
    let fail = current(&h, Some(&pass));
    assert!(fail.states.iter().any(|s| s.outcome == Outcome::Fail));
    // The guest ran the new failure once more (032-904).
    assert_eq!(fail.remote.as_deref(), Some("fake"));
    let ran = runs(&two.repo, root);
    assert_eq!(ran, 3);
    for (n, was, old) in [(1, &fail, &pass), (2, &pass, &fail)] {
        two.edit(root, n);
        let again = current(&h, Some(was));
        assert_eq!((&again.key, &again.run), (&old.key, &old.run));
        assert_eq!(again.states.len(), old.states.len());
    }
    assert_eq!(runs(&two.repo, root), ran);
    // A failure of this worktree says nothing in another one before a run.
    let second = two.start(&two.peer);
    let clean = current(&second, None);
    let before = runs(&two.repo, &two.peer);
    two.edit(&two.peer, 2);
    current(&second, Some(&clean));
    // Its run confirms the failure: two runs failed, so there is no third.
    assert_eq!(runs(&two.repo, &two.peer), before + 1);
    retire(second);
    retire(h);
}

/// Another machine of the same kind took the guest's place, and its install is
/// another one. The keys do not show that: they have this machine's install.
/// It lists nothing, so nothing is taken.
#[test]
#[ignore = "requires paired Node executables"]
fn a_guest_with_another_install_takes_nothing() {
    let two = Two::new("match-local", "remote", object! {});
    let first = two.start(&two.repo.root);
    current(&first, None);
    retire(first);
    two.machine(object! {"installedDependencies"=>"another"}, true);
    let second = two.start(&two.peer);
    wait(|| refused(&two));
    for _ in 0..3 {
        let files = second.status(true, end()).unwrap().detail.unwrap().files;
        assert!(files.iter().all(|f| !f.current), "{files:?}");
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    retire(second);
}

fn refused(two: &Two) -> bool {
    let id = squeal_store::layout::worktree_id_of_real_path(two.peer.to_str().unwrap());
    read(&two.repo, &format!("notes.{id}")).is_some_and(|n| n.contains(" refused"))
}

/// 032-1340: listed here, the key says all that a pass here needs. So that
/// stands as it does with no machine, and a pass with another install does not,
/// even if it is the install of the machine.
#[test]
#[ignore = "requires paired Node executables"]
fn a_pass_made_here_stands_beside_a_guest_with_another_install() {
    for same in [true, false] {
        let two = Two::new("match-local", "local", object! {});
        // The scripted machine cannot equal a listing made here.
        fs::remove_file(two.home.join(".config/squeal/pools.json")).unwrap();
        let (root, peer) = (&two.repo.root, &two.peer);
        if !same {
            fs::create_dir_all(root.join("node_modules")).unwrap();
            let lock =
                r#"{"lockfileVersion":3,"packages":{"node_modules/demo":{"version":"2.0.0"}}}"#;
            fs::write(root.join("node_modules/.package-lock.json"), lock).unwrap();
        }
        let first = two.start(root);
        let pass = current(&first, None);
        retire(first);
        two.stack("match-local", "local");
        two.machine(object! {"installedDependencies"=>"another"}, true);
        let second = two.start(peer);
        wait(|| refused(&two));
        let file = || {
            let detail = second.refresh(true, end()).unwrap().detail.unwrap();
            detail.files.into_iter().next()
        };
        wait(|| file().is_some_and(|f| !f.key.is_empty()));
        for _ in 0..3 {
            let f = file().unwrap();
            assert_eq!(Some(&f.key) == pass.key.as_ref(), same);
            assert_eq!(f.current, same, "{f:?}");
            if same {
                assert_eq!(f.known.as_ref(), Some(&pass));
            }
            std::thread::sleep(std::time::Duration::from_millis(200));
        }
        // The machine still gives no result of its own.
        two.edit(peer, 2);
        wait(|| {
            let f = file().unwrap();
            let moved = Some(&f.key) != pass.key.as_ref() && !f.key.is_empty();
            let count = "SELECT count(*) FROM known_states s JOIN checks c ON c.id=s.check_id
                WHERE s.outcome='unknown' AND c.project='app'";
            let unknown: i64 = two.repo.read(|tx| tx.query_row(count, [], |r| r.get(0)));
            assert!(!moved || !f.current, "{f:?}");
            moved && unknown > 0
        });
        retire(second);
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_result_of_another_kind_of_machine_stands_for_none() {
    let two = Two::new("remote-key", "remote", guest("remote-key"));
    let (root, peer) = (&two.repo.root, &two.peer);
    // Whose result stands. A run that was not accepted is repeated.
    let ours = |known: &Known, root: &Path| {
        let id = squeal_store::layout::worktree_id_of_real_path(root.to_str().unwrap());
        assert_eq!(known.run.worktree, id);
    };
    let first = two.start(root);
    let there = current(&first, None);
    retire(first);
    // The same state, first here and then on the guest again.
    let pools = two.home.join(".config/squeal/pools.json");
    fs::remove_file(&pools).unwrap();
    let second = two.start(peer);
    let here = current(&second, None);
    assert_ne!(here.key, there.key);
    ours(&here, peer);
    assert!(here.remote.is_none());
    two.edit(peer, 2);
    let here = current(&second, Some(&here));
    retire(second);
    two.stack("remote-key", "remote");
    two.edit(root, 2);
    let first = two.start(root);
    let there = current(&first, Some(&there));
    assert_ne!(here.key, there.key);
    assert_eq!(there.remote.as_deref(), Some("fake"));
    ours(&there, root);
    retire(first);
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_run_that_lost_its_connection_is_not_taken_over() {
    let two = Two::new("remote-key", "remote", guest("remote-key"));
    let (root, peer) = (&two.repo.root, &two.peer);
    let first = two.start(root);
    // The copy of Squeal is on the machine then. Two at once are 032-1062.
    let old = current(&first, None);
    let second = two.start(peer);
    current(&second, None);
    let gate = two.home.join(format!("hold-run-{TEST}"));
    fs::write(&gate, "").unwrap();
    let calls = || fs::read_to_string(two.home.join("calls")).unwrap();
    let opened = calls().lines().count();
    two.edit(root, 2);
    let open = || {
        let calls = calls();
        let line = calls.lines().skip(opened).find(|l| l.contains(" open "));
        line.map(|l| l.split(' ').next().unwrap().to_owned())
    };
    wait(|| open().is_some());
    // Nobody answers there again: a second try would be a run of its own.
    fs::remove_file(two.home.join("peer.json")).unwrap();
    let killed = std::process::Command::new("/bin/kill")
        .arg(open().unwrap())
        .status();
    assert!(killed.unwrap().success());
    wait(|| !first.last().unwrap().running);
    fs::remove_file(&gate).unwrap();
    let before = runs(&two.repo, peer);
    two.edit(peer, 2);
    let own = current(&second, Some(&old));
    let id = squeal_store::layout::worktree_id_of_real_path(peer.to_str().unwrap());
    assert_eq!((own.run.worktree, runs(&two.repo, peer) - before), (id, 1));
    retire(second);
    retire(first);
}
