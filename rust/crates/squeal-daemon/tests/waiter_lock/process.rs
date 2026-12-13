use super::*;
use rusqlite::{Result as Sql, Transaction};
use squeal_daemon::{
    consumers::{Cleanup, Facts, Opened},
    launch::ServerGuard,
    lifecycle::{self, Open, Owner, Seed, Sides},
    waiter_lock::Offline,
    writer::{self, Writers},
};
use squeal_hooks::{Harness, Hook, Lifecycle, LifecycleReply, Origin};
use std::{
    env,
    os::unix::process::ExitStatusExt,
    process::Stdio,
    thread,
    time::{Duration, Instant},
};

fn deadline() -> Instant {
    Instant::now() + Duration::from_secs(10)
}

fn until(mut ready: impl FnMut() -> bool) {
    let end = deadline();
    while !ready() {
        assert!(Instant::now() < end, "waiter process barrier timed out");
        thread::sleep(Duration::from_millis(5));
    }
}

struct Header;
impl Seed for Header {
    type Data = ();
    fn read(&self, _: &Transaction<'_>, _: &Key) -> Sql<(Facts, ())> {
        Ok((Facts::new(1, Harness::ClaudeCode), ()))
    }
    fn save(&self, _: &Transaction<'_>, _: &Opened, _: &()) -> Sql<()> {
        Ok(())
    }
}

fn hook(action: Lifecycle) -> Hook<Lifecycle> {
    Hook {
        harness: Harness::ClaudeCode,
        session: "s".into(),
        agent: "main".into(),
        action,
    }
}

fn start(owner: &Owner, root: &Path, scratch: &Scratch) -> Opened {
    let request = hook(Lifecycle::Open {
        origin: Origin::Start {
            source: Some("startup".into()),
        },
        process: None,
    });
    owner
        .open(
            root,
            Open::Request(&request),
            Header,
            Sides {
                code: None,
                not_measured: vec![],
                lint: false,
            },
            &mut Offline(scratch),
            deadline(),
        )
        .unwrap()
        .unwrap()
        .opened
}

// Four independent execs. The winner stays in grace until the parent registers,
// sweeps and explicitly kills it. No mock lock or timing-based winner selection.
fn compete(root: &Path, index: &str) {
    let scratch = Scratch::open(root).unwrap();
    fs::create_dir(root.join(format!("ready-{index}"))).unwrap();
    until(|| root.join("go").exists());
    let k = key(root);
    let lock = acquire(&scratch, &k).unwrap();
    if lock.is_some() {
        fs::create_dir(root.join(format!("winner-{index}"))).unwrap();
    }
    fs::create_dir(root.join(format!("done-{index}"))).unwrap();
    if lock.is_some() {
        until(|| root.join("registered").exists());
        let pin = writer::snapshot(&scratch, squeal_store::StoreKind::Main, |tx| k.resolve(tx))
            .unwrap()
            .unwrap();
        fs::create_dir(root.join("waiting")).unwrap();
        until(|| root.join("swept").exists());
        assert!(
            !writer::snapshot(&scratch, squeal_store::StoreKind::Main, |tx| pin
                .current(tx))
            .unwrap()
        );
        fs::create_dir(root.join("stale")).unwrap();
        until(|| root.join("release").exists());
    }
}

#[test]
fn one_waiter_across_registration_and_sweep_then_death_and_expiry() {
    if let Some(root) = env::var_os("WAITER_TEST_ROOT") {
        compete(Path::new(&root), &env::var("WAITER_TEST_INDEX").unwrap());
        return;
    }
    let _serial = SERIAL.lock().unwrap();
    let (tmp, scratch) = fixture();
    let root = tmp.path().canonicalize().unwrap();
    git(
        &root,
        &[
            "-c",
            "user.name=test",
            "-c",
            "user.email=test@example.invalid",
            "commit",
            "-qm",
            "fixture",
            "--allow-empty",
        ],
    );
    git(&root, &["worktree", "add", "-q", "--detach", "linked"]);
    let linked = root.join("linked");
    let mut clients: Vec<_> = (0..4)
        .map(|i| {
            Command::new(env::current_exe().unwrap())
                .args(["--exact", thread::current().name().unwrap()])
                .env_clear()
                .env("WAITER_TEST_ROOT", &root)
                .env("WAITER_TEST_INDEX", i.to_string())
                .stdout(Stdio::null())
                .spawn()
                .unwrap()
        })
        .collect();
    let marked = |tag: &str, i| root.join(format!("{tag}-{i}")).exists();
    until(|| (0..4).all(|i| marked("ready", i)));
    fs::create_dir(root.join("go")).unwrap();
    until(|| (0..4).all(|i| marked("done", i)));
    let winners: Vec<_> = (0..4).filter(|&i| marked("winner", i)).collect();
    assert_eq!(winners.len(), 1);
    let mut winner = clients.swap_remove(winners[0]);
    for mut loser in clients {
        until(|| loser.try_wait().unwrap().is_some());
        assert!(loser.wait().unwrap().success());
    }
    assert!(!consumers::has_store(&scratch).unwrap());
    let _guard = ServerGuard::acquire(&scratch).unwrap();
    let writers = Writers::open(&scratch).unwrap();
    let owner = Owner::new(&scratch, &writers, |_, _| Ok(()));
    let main = key(&root);
    let peer = key(&linked);
    let original = start(&owner, &root, &scratch);
    fs::create_dir(root.join("registered")).unwrap();
    until(|| root.join("waiting").exists());
    assert!(acquire(&scratch, &main).unwrap().is_none());
    drop(
        acquire(&Scratch::open(&linked).unwrap(), &peer)
            .unwrap()
            .unwrap(),
    );
    let swept = start(&owner, &linked, &scratch);
    assert!(swept.removed == [original.consumer]);
    assert_eq!(state(&scratch, &main).unwrap(), State::Held);
    let resumed = start(&owner, &root, &scratch);
    assert!(resumed.removed == [swept.consumer]);
    fs::create_dir(root.join("swept")).unwrap();
    until(|| root.join("stale").exists());
    assert_eq!(state(&scratch, &peer).unwrap(), State::Free);
    remove(&scratch, &peer).unwrap();
    let expire = |at| {
        owner
            .expire(
                &root,
                &resumed.consumer,
                at,
                Cleanup {
                    free_lock: state(&scratch, &main).unwrap() == State::Free,
                    gone: None,
                },
                &mut Offline(&scratch),
                deadline(),
            )
            .unwrap()
    };
    assert!(!expire(600_002));
    assert!(acquire(&scratch, &main).unwrap().is_none());
    winner.kill().unwrap();
    assert_eq!(winner.wait().unwrap().signal(), Some(libc::SIGKILL));
    assert_eq!(state(&scratch, &main).unwrap(), State::Free);
    assert!(!expire(600_001));
    assert!(expire(600_002));
    assert_eq!(state(&scratch, &main).unwrap(), State::Absent);
    writers.close().unwrap();
}

#[test]
fn offline_end_tries_again_under_exclusion_and_spares_a_new_holder() {
    let _serial = SERIAL.lock().unwrap();
    let (tmp, scratch) = fixture();
    let root = tmp.path().canonicalize().unwrap();
    let k = key(&root);
    for reclaim in [true, false] {
        let guard = ServerGuard::acquire(&scratch).unwrap();
        let writers = Writers::open(&scratch).unwrap();
        let owner = Owner::new(&scratch, &writers, |_, _| Ok(()));
        let opened = start(&owner, &root, &scratch);
        writers.close().unwrap();
        drop(guard);
        drop(acquire(&scratch, &k).unwrap().unwrap());
        assert_eq!(state(&scratch, &k).unwrap(), State::Free);
        let next = reclaim.then(|| acquire(&scratch, &k).unwrap().unwrap());
        let request = hook(Lifecycle::EndSession {
            generation: Some(opened.consumer.generation().clone()),
        });
        let result = lifecycle::call(
            &scratch,
            &root,
            request,
            deadline(),
            |_, _| Ok(()),
            |owner, root, hook, by| {
                let pins = owner.end(&root, &hook, 2, &mut Offline(&scratch), by)?;
                assert!(pins == [opened.consumer]);
                Ok(LifecycleReply::Ended(1))
            },
        );
        assert!(matches!(result, Ok(Ok(LifecycleReply::Ended(1)))));
        assert!(!scratch.socket().unwrap().exists());
        if let Some(lock) = next {
            assert_eq!(state(&scratch, &k).unwrap(), State::Held);
            lock.release(true).unwrap();
        }
        assert_eq!(state(&scratch, &k).unwrap(), State::Absent);
    }
}
