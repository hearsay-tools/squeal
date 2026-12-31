//! 032-1261: a pass over the code that something new overtakes.
use super::*;
use squeal_keys::files::blob_hash;
use std::{collections::BTreeMap, fs, path::PathBuf, rc::Rc};

const FILES: usize = 100;
const PLAIN: &str = "export function f(){return 1}";
/// Over the threshold of 1.
const BRANCHY: &str = "export function f(){return a && b}";
type Rows = Vec<String>;

struct Tree {
    root: PathBuf,
    db: Arc<Backend>,
    lane: Rc<Lane>,
    code: code::Code,
    input: Input,
    files: BTreeMap<String, String>,
    _writers: Writers,
    _tmp: tempfile::TempDir,
}
impl Tree {
    fn new() -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().canonicalize().unwrap().join("repo");
        let mut dir = fs::DirBuilder::new();
        dir.mode(0o700).create(&root).unwrap();
        crate::common::git(&root, &["init", "-q"]);
        let policy =
            r#"{"complexity":{"enabled":true,"threshold":1},"coverage":{"enabled":false}}"#;
        fs::write(root.join("squeal.config.json"), policy).unwrap();
        let scratch = Scratch::initialize(&root).unwrap();
        let writers = Writers::open(&scratch).unwrap();
        let shared = Arc::new(Shared::default());
        let db = Arc::new(Backend {
            pids: Default::default(),
            kind: StoreKind::Code,
            scratch,
            permits: None,
            id: "root".into(),
            writer: writers.writer(StoreKind::Code),
            shared: shared.clone(),
            active: Default::default(),
            broken: Default::default(),
            bell: crate::bell::Bell::new().unwrap().0,
        });
        let home = root.parent().unwrap();
        let path = [("PATH".into(), "/usr/bin:/bin".into())].into();
        let env = WorktreeEnv::new(
            root.clone(),
            home.into(),
            home.into(),
            "/usr/bin/git".into(),
            None,
            path,
        );
        let input = Input {
            policy: Arc::new(squeal_policy::load_policy(&root)),
            env: Arc::new(env.unwrap()),
            format: ObjectFormat::Sha1,
            revision: 0,
            head: None,
            files: Default::default(),
            scope: Default::default(),
            tests: vec![],
            names: Default::default(),
            listed: false,
            at: 0,
            releases: Default::default(),
            groups: Default::default(),
            promoted: Default::default(),
            named: Default::default(),
        };
        let mut tree = Self {
            root,
            db,
            lane: Rc::new(Lane {
                shared,
                permits: None,
                join: Some(thread::spawn(|| ())),
            }),
            code: Default::default(),
            input,
            files: BTreeMap::new(),
            _writers: writers,
            _tmp: tmp,
        };
        let files = (0..FILES).map(|i| (format!("f{i:03}.ts"), format!("{PLAIN} // {i}")));
        tree.edit(files.collect());
        tree
    }
    /// The next revision has these texts too.
    fn edit(&mut self, files: Vec<(String, String)>) {
        for (path, text) in &files {
            fs::write(self.root.join(path), text).unwrap();
        }
        self.files.extend(files);
        self.input.revision += 1;
        let files = self.files.iter().map(|(path, text)| {
            let file = sources::File {
                blob: blob_hash(text.as_bytes(), ObjectFormat::Sha1),
                size: text.len() as i64,
                moved_at: None,
            };
            (path.clone(), file)
        });
        self.input.files = Arc::new(files.collect());
        self.input.scope = Default::default();
    }
    /// A pass, as the lane begins it. `then` comes after its write number `n`.
    fn pass(&mut self, n: usize, then: impl Fn(&Lane) + 'static) -> bool {
        let now = self.db.shared.generation.load(Ordering::Acquire);
        self.db.active.store(now, Ordering::Release);
        let (lane, mut left) = (self.lane.clone(), n);
        WROTE.set(Some(Box::new(move || {
            left = left.wrapping_sub(1);
            if left == 0 {
                then(&lane);
            }
        })));
        let done = self.code.run(&self.db, &self.input);
        WROTE.set(None);
        assert!(!self.db.broken.load(Ordering::Acquire), "{done:?}");
        done.is_ok()
    }
    /// All that readers see, but for the time.
    fn rows(&self) -> Rows {
        let sql = "SELECT 'file '||worktree_id||path||blob||revision FROM files UNION ALL
            SELECT 'state '||worktree_id||path||qualified_name||measure||outcome||value||threshold
              ||counted_at||blob||changed_at||ifnull(edited_revision,'')
              FROM states JOIN checks c ON c.id=check_id UNION ALL
            SELECT 'transition '||worktree_id||path||kind||ifnull(from_outcome,'')||to_outcome
              ||revision FROM transitions JOIN checks c ON c.id=check_id UNION ALL
            SELECT 'meta '||key||CASE WHEN key LIKE 'recount:%' THEN value->>'revision'
              ELSE value END FROM meta WHERE key LIKE '%:root' ORDER BY 1";
        let read = |tx: &rusqlite::Transaction<'_>| {
            tx.prepare(sql)?.query_map([], |r| r.get(0))?.collect()
        };
        self.db.read(read).unwrap()
    }
    /// Without what is only prepared, which no reader takes.
    fn told(&self) -> Rows {
        let mut rows = self.rows();
        let prepared = [
            "file root recount",
            "state root recount",
            "transition root recount",
        ];
        rows.retain(|r| {
            !r.starts_with("meta recount:") && !prepared.iter().any(|p| r.starts_with(p))
        });
        rows
    }
    fn edited(&mut self) {
        let edit = |i: usize| (format!("f{i:03}.ts"), format!("{BRANCHY} // {i}"));
        self.edit(vec![edit(7), edit(70)]);
        assert!(self.pass(0, |_| ()));
    }
}

#[test]
fn what_comes_during_the_first_pass_leaves_the_rows_of_what_comes_just_after_it() {
    let mut after = Tree::new();
    assert!(after.pass(0, |_| ()));
    let first = after.rows();
    after.edited();
    let last = after.rows();
    assert_eq!(
        last.iter().filter(|r| r.starts_with("transition")).count(),
        2
    );
    assert_eq!(last.iter().filter(|r| r.starts_with("file")).count(), FILES);
    // One write for the counts, one for the states, the publication, the cleaning.
    for n in 1..=4 {
        let mut during = Tree::new();
        // Its coverage half is the next pass's.
        assert!(!during.pass(n, |lane| lane.follow(None)), "{n}");
        assert_eq!(during.rows(), first, "{n}");
        // A result came: the same files again.
        assert!(during.pass(0, |_| ()));
        assert_eq!(during.rows(), first, "{n}");
        during.edited();
        assert_eq!(during.rows(), last, "{n}");
    }
}

#[test]
fn a_pass_stores_nothing_more_after_a_new_policy_a_hold_or_the_end() {
    let end: [fn(&Lane); 2] = [|lane| lane.replace(None), Lane::stop];
    for end in end {
        for n in 1..=2 {
            let mut tree = Tree::new();
            assert!(!tree.pass(n, end));
            assert_eq!(tree.told(), Rows::new(), "{n}");
        }
    }
}

/// The edit came before its file was counted: nothing says what the file was,
/// so its functions must not count as new ones that the edit brought.
#[test]
fn a_first_pass_with_a_file_that_moved_before_its_count_is_not_stored() {
    let mut tree = Tree::new();
    fs::write(tree.root.join("f007.ts"), BRANCHY).unwrap();
    tree.pass(0, |_| ());
    // As before: nobody told of an edit yet, so the rest is stored.
    assert!(!tree.rows().is_empty());
    let mut tree = Tree::new();
    let (run, input) = (&mut tree.code, &tree.input);
    tree.lane.follow(None);
    assert!(run.run(&tree.db, input).is_err());
    assert_eq!(tree.rows(), Rows::new());
    tree.edited();
    let rows = tree.rows();
    assert!(
        rows.iter().all(|r| !r.starts_with("transition")),
        "{rows:?}"
    );
}

/// Two edits of many files, the second one while the first is stored. A
/// session that asks between them must not hear of a function that was over the
/// limit in the first alone: at the revision it is told, that is not so.
#[test]
fn a_later_pass_that_an_edit_overtakes_is_not_published() {
    let many = |transient: &str, n: usize| {
        let mut files: Vec<_> = (0..FILES)
            .map(|i| (format!("f{i:03}.ts"), format!("{PLAIN} // {n} {i}")))
            .collect();
        files[7].1 = format!("{transient} // {n}");
        files
    };
    let news = |rows: Rows| rows.iter().filter(|r| r.starts_with("transition")).count();
    let mut n = 0;
    loop {
        n += 1;
        let mut tree = Tree::new();
        assert!(tree.pass(0, |_| ()));
        let told = tree.told();
        tree.edit(many(BRANCHY, 1));
        let (db, was) = (tree.db.clone(), Rc::new(std::cell::Cell::new(0)));
        let seen = was.clone();
        assert!(!tree.pass(n, move |lane| {
            let sql = "SELECT count(*) FROM transitions WHERE worktree_id='root'";
            let read =
                |tx: &rusqlite::Transaction<'_>| tx.query_row(sql, [], |r| r.get::<_, i64>(0));
            seen.set(db.read(read).unwrap() as usize);
            lane.follow(None);
        }));
        // What a hook reads now.
        let between = tree.told();
        assert_eq!(news(between.clone()), was.get(), "after write {n}");
        if was.get() == 0 {
            assert_eq!(between, told, "after write {n}");
        }
        tree.edit(many(PLAIN, 2));
        assert!(tree.pass(0, |_| ()));
        assert_eq!(news(tree.told()), 2 * was.get(), "after write {n}");
        if was.get() != 0 {
            break;
        }
    }
    // The counts, what is prepared in parts, and the publication.
    assert!(n > 5, "{n}");
}
