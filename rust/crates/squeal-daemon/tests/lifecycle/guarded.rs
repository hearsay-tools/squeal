use super::*;
use squeal_daemon::{
    lifecycle::OpenPrior,
    receipts::{Authority, Route},
    settlement::{Action, Held},
};

fn capture(scratch: &Scratch, root: &Path) -> OpenPrior {
    writer::snapshot(scratch, StoreKind::Main, |tx| {
        let key = key(root, "s", "main");
        OpenPrior::capture(tx, &key, key.resolve(tx)?.as_ref(), Harness::ClaudeCode)
    })
    .unwrap()
}

struct NoChange;
impl Fence for NoChange {
    fn revoke_and_drain(&mut self, _: Scope<'_>, _: Instant) -> Result<(), Refusal> {
        panic!("stale open revoked authority")
    }
    fn bind(&mut self, _: &Pin) -> Result<(), Refusal> {
        panic!("stale open bound a replacement")
    }
    fn departed(&mut self, _: &[Pin]) -> Result<(), Refusal> {
        panic!("stale open departed")
    }
}

#[test]
fn same_ms_replacement_rejected_before_keep_or_sweep() {
    let (tmp, scratch) = fixture();
    let root = tmp.path().canonicalize().unwrap();
    let _guard = owner::acquire(&scratch);
    let writers = Writers::open(&scratch).unwrap();
    let owner = Owner::new(&scratch, &writers, forget);
    let register = || {
        owner
            .open(
                &root,
                Open::Request(&start("startup")),
                Header,
                sides(),
                &mut lifecycle::Offline,
                deadline(),
            )
            .unwrap()
            .unwrap()
            .opened
            .consumer
    };
    let prior = register();
    let expected = capture(&scratch, &root);
    let replacement = register();
    assert!(prior != replacement);
    for source in ["compact", "reload", "startup", "resume"] {
        let result = owner.open(
            &root,
            Open::Checked(&start(source), &expected),
            Header,
            sides(),
            &mut NoChange,
            deadline(),
        );
        assert!(matches!(result, Err(Refusal::Conflict)));
    }
    writers.close().unwrap();
}

#[test]
fn original_absence_cannot_be_reused_after_open_and_end() {
    let (tmp, scratch) = fixture();
    let root = tmp.path().canonicalize().unwrap();
    let _guard = owner::acquire(&scratch);
    let writers = Writers::open(&scratch).unwrap();
    let owner = Owner::new(&scratch, &writers, forget);
    let missing = capture(&scratch, &root);
    let hook = start("startup");
    let first = owner
        .open(
            &root,
            Open::Checked(&hook, &missing),
            Header,
            sides(),
            &mut lifecycle::Offline,
            deadline(),
        )
        .unwrap()
        .unwrap()
        .opened
        .consumer;
    let end = Hook {
        action: Lifecycle::EndSession {
            generation: Some(first.generation().clone()),
        },
        ..hook.clone()
    };
    owner
        .end(&root, &end, 77, &mut lifecycle::Offline, deadline())
        .unwrap();
    let result = owner.open(
        &root,
        Open::Checked(&hook, &missing),
        Header,
        sides(),
        &mut NoChange,
        deadline(),
    );
    assert!(matches!(result, Err(Refusal::Conflict)));
    assert!(matches!(capture(&scratch, &root), OpenPrior::Absent(..)));
    writers.close().unwrap();
}

struct Drain<F>(F);
impl<F: Fn()> Fence for Drain<F> {
    fn revoke_and_drain(&mut self, scope: Scope<'_>, _: Instant) -> Result<(), Refusal> {
        assert!(matches!(scope, Scope::Session("s")));
        (self.0)();
        Ok(())
    }
    fn bind(&mut self, _: &Pin) -> Result<(), Refusal> {
        panic!("lost turn bound")
    }
    fn departed(&mut self, _: &[Pin]) -> Result<(), Refusal> {
        panic!("lost turn departed")
    }
}

#[test]
fn prompt_during_drain_rolls_back_resume_including_linked_session() {
    let (tmp, scratch) = fixture();
    let root = tmp.path().canonicalize().unwrap();
    git(
        &root,
        &[
            "-c",
            "user.name=fixture",
            "-c",
            "user.email=a@example.invalid",
            "commit",
            "-q",
            "--allow-empty",
            "-m",
            "fixture",
        ],
    );
    git(&root, &["worktree", "add", "-q", "--detach", "linked"]);
    let linked = root.join("linked");
    let guard = owner::acquire(&scratch);
    let writers = Writers::open(&scratch).unwrap();
    let owner = Owner::new(&scratch, &writers, forget);
    let register = |path: &Path, hook: Hook<Lifecycle>| {
        owner
            .open(
                path,
                Open::Request(&hook),
                Header,
                sides(),
                &mut lifecycle::Offline,
                deadline(),
            )
            .unwrap()
            .unwrap()
            .opened
            .consumer
    };
    let main = register(&root, start("startup"));
    let child = register(
        &linked,
        Hook {
            agent: "child".into(),
            ..start("startup")
        },
    );
    let book: Authority<Held, ()> = Authority::new(
        Route {
            server: guard.incarnation().into(),
            root: root.to_str().unwrap().into(),
            registration: "a".repeat(32),
        },
        &writers,
    );
    let pin = book
        .enroll(Hook {
            harness: Harness::ClaudeCode,
            session: "s".into(),
            agent: "main".into(),
            action: main.generation().clone(),
        })
        .unwrap();
    let expected = capture(&scratch, &root);
    let mut drain = Drain(|| {
        let next = book
            .immediate(&pin, &main, Action::Prompt, deadline(), |_| Ok(true))
            .unwrap();
        book.revoke(&next).unwrap();
        book.drain().unwrap();
    });
    let result = owner.open(
        &root,
        Open::Checked(&start("resume"), &expected),
        Header,
        sides(),
        &mut drain,
        deadline(),
    );
    assert!(matches!(result, Err(Refusal::Failed)));
    let OpenPrior::Present(rotated) = capture(&scratch, &root) else {
        panic!("lost main")
    };
    assert!(rotated.generation == *main.generation() && rotated.turn == 1);
    writer::snapshot(&scratch, StoreKind::Main, |tx| {
        assert!(child.current(tx)?);
        assert_eq!(child.read(tx, Slot::RegistrationOwed)?.primer(), Some(true));
        assert!(lifecycle::lines(tx, &child, "display")?.lint.is_some());
        Ok(())
    })
    .unwrap();
    let fresh = OpenPrior::Present(rotated);
    let next_boundary = |source| {
        owner
            .open(
                &root,
                Open::Checked(&start(source), &fresh),
                Header,
                sides(),
                &mut lifecycle::Offline,
                deadline(),
            )
            .unwrap()
            .unwrap()
            .opened
    };
    assert!(next_boundary("compact").kept);
    assert!(next_boundary("resume").removed == [child]);
    writers.close().unwrap();
}

#[test]
fn writer_rechecks_absence_even_if_the_key_is_missing_again_after_drain() {
    let (tmp, scratch) = fixture();
    let root = tmp.path().canonicalize().unwrap();
    let _guard = owner::acquire(&scratch);
    let writers = Writers::open(&scratch).unwrap();
    let owner = Owner::new(&scratch, &writers, forget);
    let missing = capture(&scratch, &root);
    // Fault injection at the FIFO boundary. Ordinary lifecycle operations
    // cannot enter a second Owner while the first one holds exclusion.
    let mut drain = Drain(|| {
        let key = key(&root, "s", "main");
        write(&writers, StoreKind::Main, move |tx| {
            let facts = Facts::new(77, Harness::ClaudeCode);
            let prior = consumers::open(tx, &key, &Origin::Register, &facts)?;
            assert!(prior.consumer.end(tx, 77)?);
            Ok(())
        });
    });
    let result = owner.open(
        &root,
        Open::Checked(&start("startup"), &missing),
        Header,
        sides(),
        &mut drain,
        deadline(),
    );
    assert!(matches!(result, Err(Refusal::Failed)));
    assert!(matches!(capture(&scratch, &root), OpenPrior::Absent(..)));
    writers.close().unwrap();
}
