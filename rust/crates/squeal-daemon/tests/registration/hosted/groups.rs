//! 032-1127. A group's port belongs to the clone, not to an engine.
use super::*;
use crate::engine::wait;

fn suite(gate: &Path) -> Repo {
    Repo::init(|root| {
        let node = std::env::var("SQUEAL_PEER_NODE").unwrap();
        let policy = format!(
            r#"{{"baseline":{{"onStart":"lookup-then-run-missing"}},
          "checks":[{{"name":"browser","runner":"nodeTest","tests":["**/x.test.mjs"],"at":"edit","limits":{{"maxParallel":1}}}}],
          "nodeTest":[{{"name":"app","node":"{node}","include":["**/*.test.mjs"]}}],
          "coverage":{{"enabled":false}}}}"#
        );
        fs::write(root.join("squeal.config.json"), policy).unwrap();
        fs::create_dir(root.join("node_modules")).unwrap();
        fs::write(root.join(".gitignore"), "node_modules/\n").unwrap();
        let test = format!(
            r#"import test from 'node:test';
import {{existsSync,appendFileSync}} from 'node:fs';
import {{setTimeout}} from 'node:timers/promises';
test('works',async()=>{{
 const gate={gate:?};
 appendFileSync(gate+'/pid',process.pid+'\n');
 appendFileSync(gate+'/starts','x');
 const end=Date.now()+15000;
 while(!existsSync(gate+'/go')){{if(Date.now()>end)throw Error('test gate');await setTimeout(20)}}
}});"#
        );
        fs::write(root.join("x.test.mjs"), test).unwrap();
    })
}

fn starts(gate: &Path) -> usize {
    fs::read(gate.join("starts")).map_or(0, |b| b.len())
}

fn waiting(h: &Hosted, root: &Path) -> bool {
    let key = format!("group-tier:{}", id(root));
    h.repo.read(|tx| tx.query_row("SELECT EXISTS(SELECT 1 FROM meta WHERE key=? AND json_extract(value,'$.browser.for')='slot')", [key], |r| r.get(0)))
}

#[test]
#[ignore = "requires paired Node executables"]
fn linked_worktrees_share_a_group_slot() {
    let gate = tempfile::tempdir().unwrap();
    let gate = gate.path();
    let repo = suite(gate);
    let peer = repo.linked();
    let file = peer.join("x.test.mjs");
    fs::write(&file, fs::read_to_string(&file).unwrap() + "\n// peer").unwrap();
    let h = Hosted::new(Store::dev(repo), "group", 8);
    let main = h.start(&h.repo.root).unwrap();
    wait(|| starts(gate) == 1);
    let other = h.start(&peer).unwrap();
    wait(|| starts(gate) == 2 || waiting(&h, &peer));
    let overlap = starts(gate) > 1;
    if !overlap {
        fs::write(
            peer.join("fast.test.mjs"),
            format!(
                r#"import test from 'node:test';
import {{writeFileSync}} from 'node:fs';
test('fast',()=>writeFileSync({gate:?}+'/fast','ok'));"#
            ),
        )
        .unwrap();
        wait(|| gate.join("fast").exists());
        assert_eq!(starts(gate), 1);
    }
    fs::write(gate.join("go"), "").unwrap();
    wait(|| starts(gate) == 2 && !waiting(&h, &peer));
    for a in [main, other] {
        assert!(!retire(&a).failed);
    }
    assert_eq!(h.finish(), Health::Ended);
    assert!(!overlap, "two linked worktrees ran the group at once");
}

#[test]
#[ignore = "requires paired Node executables"]
fn clones_are_independent_unless_the_user_shares_the_slot() {
    for user in [false, true] {
        let gate = tempfile::tempdir().unwrap();
        let gate = gate.path();
        let a = Hosted::new(Store::dev(suite(gate)), "clones-a", 8);
        let b = Hosted::new(Store::dev(suite(gate)), "clones-b", 8);
        if user {
            a.user_config(r#"{"capacity":{"groupSlotScope":"user"}}"#);
        }
        let main = a.start(&a.repo.root).unwrap();
        wait(|| starts(gate) == 1);
        // Both clones use the first one's user config and runtime directory.
        let other = b.owners.start(a.settings(&b.repo.root)).unwrap();
        wait(|| starts(gate) == 2 || waiting(&b, &b.repo.root));
        assert_eq!(starts(gate), if user { 1 } else { 2 });
        fs::write(gate.join("go"), "").unwrap();
        wait(|| starts(gate) == 2 && !waiting(&b, &b.repo.root));
        assert!(!retire(&main).failed);
        assert!(!retire(&other).failed);
        assert_eq!(b.finish(), Health::Ended);
        assert_eq!(a.finish(), Health::Ended);
    }
}

fn live(gate: &Path) -> Hosted {
    let repo = Store::live();
    let seed = suite(gate);
    for f in ["x.test.mjs", "squeal.config.json", ".gitignore"] {
        fs::copy(seed.root.join(f), repo.root.join(f)).unwrap();
    }
    fs::create_dir(repo.root.join("node_modules")).unwrap();
    Hosted::new(repo, "slot-live", 8)
}

fn stable(h: &Hosted, mode: &str) -> std::process::Command {
    let mut command = std::process::Command::new(std::env::var_os("SQUEAL_NODE").unwrap());
    command
        .env_clear()
        .arg("--disable-warning=ExperimentalWarning")
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/registration/hosted/slot.mjs"))
        .arg(h.dir.pool())
        .arg(h.repo.scratch.common_dir())
        .arg(mode);
    command
}

#[test]
#[ignore = "requires paired Node executables and the TypeScript tree"]
fn stable_and_native_share_a_permit_even_after_the_holder_dies() {
    use std::{
        io::{BufRead, BufReader},
        process::Stdio,
    };
    let gate = tempfile::tempdir().unwrap();
    let gate = gate.path();
    let h = live(gate);
    let mut child = stable(&h, "hold")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut line = String::new();
    BufReader::new(child.stdout.take().unwrap())
        .read_line(&mut line)
        .unwrap();
    assert_eq!(line.trim(), "held");
    let root = &h.repo.root;
    let main = h.start(root).unwrap();
    wait(|| starts(gate) > 0 || waiting(&h, root));
    assert_eq!(starts(gate), 0);
    child.kill().unwrap();
    child.wait().unwrap();
    wait(|| starts(gate) == 1 && !waiting(&h, root));
    let busy = stable(&h, "busy").output().unwrap();
    assert!(
        busy.status.success(),
        "{}",
        String::from_utf8_lossy(&busy.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&busy.stdout).trim(),
        format!("{} x.test.mjs", id(root))
    );
    fs::write(gate.join("go"), "").unwrap();
    wait(|| main.last().is_ok_and(|o| o.ready && !o.running));
    assert!(stable(&h, "free").status().unwrap().success());
    assert!(!retire(&main).failed);
    assert_eq!(h.finish(), Health::Ended);
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_refused_slot_reports_the_problem_and_retries_without_running_through_it() {
    let gate = tempfile::tempdir().unwrap();
    let gate = gate.path();
    let h = Hosted::new(Store::dev(suite(gate)), "slot-err", 8);
    h.user_config(r#"{"capacity":{"groupSlotScope":"user"}}"#);
    let dir = squeal_presence::host::pool::PoolDir::prepare(&h.dir.pool(), hp::uid()).unwrap();
    let lock = dir.path().join("group.browser.0.lock");
    fs::create_dir(&lock).unwrap();
    let root = &h.repo.root;
    let a = h.start(root).unwrap();
    let note = || {
        h.repo.read(|tx| tx.query_row("SELECT EXISTS(SELECT 1 FROM meta WHERE key=? AND instr(value,'capacity:group-slot')>0)",[format!("notes.{}",id(root))],|r|r.get::<_,bool>(0)))
    };
    wait(|| starts(gate) > 0 || note());
    assert_eq!(starts(gate), 0);
    fs::remove_dir(lock).unwrap();
    fs::write(gate.join("go"), "").unwrap();
    wait(|| starts(gate) == 1 && !note());
    assert!(!retire(&a).failed);
    assert_eq!(h.finish(), Health::Ended);
}

#[test]
#[ignore = "requires paired Node executables and the TypeScript tree"]
fn an_edit_cuts_the_old_run_before_a_peer_can_take_its_slot() {
    let gate = tempfile::tempdir().unwrap();
    let gate = gate.path();
    let h = live(gate);
    let root = &h.repo.root;
    let main = h.start(root).unwrap();
    wait(|| starts(gate) == 1);
    let pid: i32 = fs::read_to_string(gate.join("pid"))
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    assert!(stable(&h, "busy").status().unwrap().success());
    let file = root.join("x.test.mjs");
    fs::write(&file, fs::read_to_string(&file).unwrap() + "\n// edited").unwrap();
    wait(|| starts(gate) == 2);
    assert!(
        !std::process::Command::new("kill")
            .arg("-0")
            .arg(pid.to_string())
            .output()
            .unwrap()
            .status
            .success(),
        "old file still runs"
    );
    assert!(stable(&h, "busy").status().unwrap().success());
    fs::write(gate.join("go"), "").unwrap();
    wait(|| main.last().is_ok_and(|o| o.ready && !o.running));
    assert!(stable(&h, "free").status().unwrap().success());
    assert!(!retire(&main).failed);
    assert_eq!(h.finish(), Health::Ended);
}

#[test]
#[ignore = "requires paired Node executables and the stable TypeScript daemon bundle"]
fn the_stable_daemon_hands_a_user_slot_to_the_native_daemon() {
    use std::process::Command;
    struct Stable(Command);
    impl Drop for Stable {
        fn drop(&mut self) {
            let _ = self.0.arg("stop").output();
        }
    }
    let gate = tempfile::tempdir().unwrap();
    let gate = gate.path();
    let h = live(gate);
    h.user_config(r#"{"capacity":{"groupSlotScope":"user"}}"#);
    let a = suite(gate);
    // Stable's Unix socket has to fit even with a long TMPDIR.
    let run = tempfile::tempdir_in("/tmp").unwrap();
    let settings = |root: &Path| {
        let mut settings = h.settings(root);
        settings
            .env
            .insert("XDG_RUNTIME_DIR".into(), run.path().as_os_str().into());
        settings
    };
    let peer = settings(&h.repo.root);
    let settings = settings(&a.root);
    let cli = || {
        let mut cmd = Command::new(&settings.node);
        cmd.env_clear()
            .envs(&settings.env)
            .env(
                "PATH",
                format!(
                    "{}:/usr/bin:/bin",
                    settings.node.parent().unwrap().display()
                ),
            )
            .env("HOME", &settings.home)
            .current_dir(&a.root)
            .arg("--disable-warning=ExperimentalWarning")
            .arg(&settings.bundle);
        cmd
    };
    let stable = Stable(cli());
    let start = cli().arg("start").output().unwrap();
    assert!(
        start.status.success(),
        "{start:?} {:?}",
        fs::read_to_string(
            a.root
                .join(format!(".git/squeal/logs/daemon-{}.log", id(&a.root)))
        )
    );
    wait(|| starts(gate) == 1);
    let b = h.owners.start(peer).unwrap();
    wait(|| starts(gate) == 2 || waiting(&h, &h.repo.root));
    assert_eq!(starts(gate), 1);
    let mark = || {
        fs::read_dir(run.path().join("squeal"))
            .unwrap()
            .flatten()
            .any(|e| {
                e.file_name()
                    .to_string_lossy()
                    .starts_with("group.browser.wait.")
            })
    };
    assert!(mark(), "stable cannot see the native waiter");
    fs::write(gate.join("go"), "").unwrap();
    wait(|| starts(gate) == 2 && !waiting(&h, &h.repo.root));
    assert!(!mark());
    drop(stable);
    assert!(!retire(&b).failed);
    assert_eq!(h.finish(), Health::Ended);
}
