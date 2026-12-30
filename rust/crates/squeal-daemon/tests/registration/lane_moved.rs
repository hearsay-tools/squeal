//! 032-1225: what a lint pass can still store when a newer revision is there.
use super::*;

/// The lane without a worker, and the store side of the pass that it ran last.
struct Late {
    db: Backend,
    lane: Arc<Lane>,
    needs: Arc<LintNeeds>,
}
impl Late {
    /// A pass begins at what is there now.
    fn begin(&self) {
        let now = self.lane.shared.generation.load(Ordering::Acquire);
        self.db.active.store(now, Ordering::Release);
    }
    fn writes(&self, paths: &[&str]) {
        self.lane.moved(Some(paths.to_vec()));
    }
    fn stores(&self, needs: Option<Arc<LintNeeds>>, then: impl Fn() + Send + 'static) -> bool {
        let before = self.db.writer.stats().committed_changes;
        let stored = self.db.write_with(needs, move |tx| {
            tx.execute_batch(
                "INSERT INTO meta(key,value) VALUES('probe','') ON CONFLICT(key)
                 DO UPDATE SET value=value||'x'",
            )?;
            then();
            Ok(())
        });
        let kind = stored.as_ref().map_err(|e| e.kind());
        assert!(matches!(kind, Ok(()) | Err(io::ErrorKind::Interrupted)));
        let changed = self.db.writer.stats().committed_changes != before;
        assert_eq!(stored.is_ok(), changed);
        stored.is_ok()
    }
    fn stored(&self) -> bool {
        self.stores(Some(self.needs.clone()), || ())
    }
}

#[test]
fn a_late_answer_is_stored_only_beside_known_writes_that_do_not_reach_it() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap().join("repo");
    let mut dir = std::fs::DirBuilder::new();
    dir.mode(0o700).create(&root).unwrap();
    crate::common::git(&root, &["init", "-q"]);
    let scratch = Scratch::initialize(&root).unwrap();
    let writers = Writers::open(&scratch).unwrap();
    let shared = Arc::new(Shared::default());
    let late = Late {
        db: Backend {
            pids: Default::default(),
            kind: StoreKind::Lint,
            scratch: scratch.clone(),
            permits: None,
            id: "root".into(),
            writer: writers.writer(StoreKind::Lint),
            shared: shared.clone(),
            active: Default::default(),
            broken: Default::default(),
            bell: crate::bell::Bell::new().unwrap().0,
        },
        lane: Arc::new(Lane {
            shared,
            permits: None,
            join: Some(thread::spawn(|| ())),
        }),
        needs: Arc::new(LintNeeds(["src/a.js".to_owned()].into())),
    };
    let after = |change: &dyn Fn()| {
        late.begin();
        assert!(late.stored());
        change();
        late.stored()
    };
    let lane = &late.lane;
    assert!(after(&|| {
        late.writes(&["note.txt", "src/b.js"]);
        lane.follow(None);
        lane.follow(None);
    }));
    let written = ["note.txt".to_owned(), "src/b.js".to_owned()];
    assert_eq!(late.db.written(), written.into());
    // The same moment, for a batch that says nothing of what it depends on.
    assert!(!late.stores(None, || ()));
    for path in [
        "src/a.js",
        "package.json",
        "app/.npmrc",
        "tsconfig.base.json",
        "app/.oxlintrc.json",
        "oxlint-suppressions.json",
        "pnpm-lock.yaml",
        "node_modules/dep/index.js",
    ] {
        assert!(
            !after(&|| {
                late.writes(&["note.txt", path]);
                lane.follow(None);
            }),
            "{path}"
        );
    }
    // Nobody can name what happened, before or after the writes that are known.
    assert!(!after(&|| {
        lane.moved(None);
        lane.follow(None);
        late.writes(&["note.txt"]);
    }));
    assert!(!after(&|| {
        late.writes(&["note.txt"]);
        lane.follow(None);
        lane.moved(None);
    }));
    assert!(!after(&|| lane.replace(None)));
    // The revision came while a newer one was already due, so none began for it.
    assert!(!after(&|| {
        lane.follow(None);
        late.writes(&["src/a.js"]);
    }));
    // It comes while the writer has the job.
    late.begin();
    let (at, needs) = (lane.clone(), late.needs.clone());
    assert!(!late.stores(Some(needs.clone()), move || {
        at.moved(Some(vec!["src/a.js"]));
        at.follow(None);
    }));
    late.begin();
    let at = lane.clone();
    assert!(late.stores(Some(needs), move || {
        at.moved(Some(vec!["note.txt"]));
        at.follow(None);
    }));
    drop(late);
    writers.close().unwrap();
}
