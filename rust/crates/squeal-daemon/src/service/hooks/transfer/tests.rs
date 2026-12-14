pub(super) mod cuts;
mod dispatch;
use super::*;
use crate::{
    allocator,
    consumers::{self, Key},
    launch::ServerGuard,
    observer_data::clock::clock_bytes,
    observer_proof::Frozen,
    observer_time::Entry,
    receipts::Private,
    scratch::Scratch,
    service::{
        Service,
        faults::repo,
        hooks::{Continuation, HistoryAccess, HistoryRequest},
    },
    writer::{Completion, Job, Priority, Writers},
};
use squeal_hooks::{
    Event, Harness, Origin, Prepare,
    stop::{Required, Slow},
};
use squeal_json::object;
use std::{fs, os::unix::fs::DirBuilderExt, time::Duration};

const SERVER: &str = "0123456789abcdef0123456789abcdef";
fn end() -> Instant {
    Instant::now() + Duration::from_secs(5)
}

struct Case {
    service: Service,
    transfers: Transfers,
    settings: Settings,
    hook: Hook,
    original: Original,
    clock: [u8; 64],
    stamp: crate::socket::native::Stamp,
    a: [u8; 32],
    b: [u8; 32],
    bytes: Vec<u8>,
    _writers: Writers,
    _guard: ServerGuard,
    _tmp: tempfile::TempDir,
}

impl Case {
    fn new() -> Self {
        Self::issue(1, 20_000.0, SERVER).0
    }

    fn issue(
        count: usize,
        wait_ms: f64,
        server: &str,
    ) -> (Self, Vec<settlement::observer::Issued>) {
        let tmp = repo::repo();
        let root = tmp.path().join("repo").canonicalize().unwrap();
        fs::write(
            root.join("squeal.config.json"),
            r#"{"checks":[{"name":"suite","runner":"nodeTest","at":"stop"}]}"#,
        )
        .unwrap();
        let settings = Settings {
            root: root.clone(),
            home: "/tmp".into(),
            git: "/usr/bin/git".into(),
            node: "/usr/bin/true".into(),
            bundle: "/usr/bin/true".into(),
            env: [
                ("PATH".into(), "/usr/bin:/bin".into()),
                ("GIT_NO_REPLACE_OBJECTS".into(), "1".into()),
            ]
            .into(),
        };
        let scratch = Scratch::initialize(&root).unwrap();
        let key = Key::new(
            &squeal_keys::files::worktree_id(root.to_str().unwrap()),
            "s",
            "main",
        )
        .unwrap();
        {
            let _guard = ServerGuard::acquire(&scratch).unwrap();
            let writers = Writers::open(&scratch).unwrap();
            let job = Job::new(
                key.identity().worktree_id.clone(),
                Priority::Edit,
                move |tx| {
                    consumers::open(
                        tx,
                        &key,
                        &Origin::Start { source: None },
                        &consumers::Facts::new(1, Harness::Codex),
                    )
                    .map(|_| ())
                },
            );
            let mut ticket = writers.writer(StoreKind::Main).submit(job).unwrap();
            repo::wait(|| match ticket.poll() {
                None => false,
                Some(Completion::Committed(())) => true,
                _ => panic!("seed failed"),
            });
            writers.close().unwrap();
        }
        let local = Entry::capture()
            .unwrap()
            .start(squeal_json::MAX_SAFE_INTEGER)
            .unwrap();
        let clock = clock_bytes(local.evidence).unwrap();
        let hook = Hook {
            harness: Harness::Codex,
            session: "s".into(),
            agent: "main".into(),
            action: Action::Prepare(Box::new(Prepare {
                generation: None,
                started_ms: local.evidence.started_ms as i64,
                process: None,
                command: "sq".into(),
                skill: None,
                event: Event::StopSlow { guarded: false },
            })),
        };
        let mut private = Private::<Continuation>::open(&scratch, &root, end()).unwrap();
        let (original, mut issues) = private
            .with_call(&settings, &hook, None, |ctx| {
                let (c, _) = ctx.pins.as_ref().unwrap();
                let turn =
                    writer::snapshot(&scratch, StoreKind::Main, |tx| c.turn_stamp(tx)).unwrap();
                let original = Original::new(
                    scratch.clone_id(),
                    &settings,
                    &hook,
                    &squeal_policy::load_policy(&root),
                    &turn,
                    local.evidence,
                )
                .unwrap();
                let mut issues = Vec::new();
                for _ in 0..count {
                    let (_, p) = ctx.pins.as_ref().unwrap();
                    let (next, issued) = ctx
                        .book
                        .record_wait_issue(p, &turn, original.sample().unwrap(), end(), |_| {
                            Ok(true)
                        })
                        .unwrap();
                    ctx.advance(next)?;
                    issues.push(issued);
                }
                Ok((original, issues))
            })
            .unwrap();
        private.close().unwrap();
        let issued = issues.pop().unwrap();
        let machine = Slow::begin(
            hook.harness,
            local.evidence.started_ms,
            0,
            wait_ms,
            &Required {
                tests: &["suite"],
                ..Default::default()
            },
        )
        .unwrap();
        let bytes = original.freeze(machine, None, None, local).unwrap();
        let guard = ServerGuard::acquire(&scratch).unwrap();
        let writers = Writers::open(&scratch).unwrap();
        let temp = root.parent().unwrap().join("owners");
        fs::DirBuilder::new().mode(0o700).create(&temp).unwrap();
        let service = Service::new(
            &scratch,
            server,
            temp,
            &writers,
            allocator::controls().unwrap(),
        )
        .unwrap();
        let case = Self {
            service,
            transfers: Transfers::new(SERVER).unwrap(),
            settings,
            hook,
            original,
            clock,
            stamp: issued.stamp,
            a: issued.a,
            b: issued.b,
            bytes,
            _writers: writers,
            _guard: guard,
            _tmp: tmp,
        };
        (case, issues)
    }

    fn peer(&self, by: Instant, run: impl FnOnce(&mut Call<'_>) -> Result<()>) -> Result<()> {
        HistoryAccess(&self.service)
            .admit(
                &self.settings,
                &self.hook,
                HistoryRequest::Prepare(None),
                by,
                |h| {
                    run(h.call()?)?;
                    Ok(object! {})
                },
            )
            .map(|_| ())
    }
    fn open(&self, by: Instant) -> Result<Nonce> {
        self.open_on(None, by)
    }
    fn open_on(&self, engine: Option<&str>, by: Instant) -> Result<Nonce> {
        let child = Frozen::new(
            self.original.binding(),
            SERVER,
            &self.bytes,
            self.b,
            Window::new(Instant::now(), by).unwrap(),
        )
        .unwrap();
        let slot = self
            .service
            .reserve_observer(&self.settings, &self.hook, &self.clock, by)?;
        let mut echo = None;
        let run = |ctx: &mut Call<'_>| {
            let response =
                self.transfers
                    .open(ctx, &self.hook, &self.clock, self.a, child.opening(), slot)?;
            echo = Some(response);
            Ok(())
        };
        match engine {
            Some(id) => self.engine(id, by, run)?,
            None => self.peer(by, run)?,
        }
        Ok(child.answer(SERVER, echo.unwrap()).unwrap().nonce)
    }
    fn engine(
        &self,
        id: &str,
        by: Instant,
        run: impl FnOnce(&mut Call<'_>) -> Result<()>,
    ) -> Result<()> {
        self.service
            .event_encoded(
                &self.settings.root,
                id,
                Some(&self.settings),
                &self.hook,
                by,
                |ctx| {
                    run(ctx)?;
                    Ok(object! {})
                },
            )
            .map(|_| ())
    }
    fn register(&self) -> String {
        self.service
            .register(self.settings.clone(), None, end())
            .unwrap()["registration"]
            .as_str()
            .unwrap()
            .into()
    }
    fn finish(&self, n: Nonce) -> Result<Retained> {
        let (retained, _, end) = self
            .transfers
            .finish(SERVER, n, Some((self.b, &self.bytes)))?;
        self.peer(end, |ctx| retained.check(ctx))?;
        Ok(retained)
    }
}
impl Drop for Case {
    fn drop(&mut self) {
        self.service.registry.lock().unwrap().stop();
        repo::wait(|| {
            self.service.tick(Instant::now());
            self.service.registry.lock().unwrap().drained()
        });
    }
}

#[test]
fn private_issue_to_peer_burns_once_then_finishes_with_exact_inputs() {
    if crate::test_isolation::ran_in_child() {
        return;
    }
    let c = Case::new();
    let n = c.open(end()).unwrap();
    assert!(c.open(end()).is_err());
    let retained = c.finish(n).unwrap();
    assert!(retained.engine.is_none());
    assert!(retained.settings == c.settings && retained.hook == c.hook);
    assert!(retained.original.binding() == c.original.binding());
    assert!(c.finish(n).is_err());
}

#[path = "../observations/restored.rs"]
mod observations;
