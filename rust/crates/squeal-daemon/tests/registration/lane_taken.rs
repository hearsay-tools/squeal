//! The lint lane forgets what changed only when a pass took it.
use super::*;
use squeal_keys::files::blob_hash;
use squeal_scheduler::capacity::Capacity;
use std::{fs, os::unix::fs::PermissionsExt, path::PathBuf};

pub(super) const CONFIG: &str = ".oxlintrc.json";
/// Stands for Node and oxlint, and finds nothing.
pub(super) const TOOL: &str = r#"#!/bin/sh
kind=lint
for a; do case $a in --version) echo v26.0.0; exit ;; --print-config) kind=config ;; --debug) kind=debug ;; esac; done
while [ $# -gt 0 ] && [ "$1" != -- ]; do shift; done
[ $# -gt 0 ] && shift
[ -z "$SQUEAL_OXLINT_OBSERVE" ] || echo '{"reads":[],"unobserved":[],"started":null,"uncaught":null}' > "$SQUEAL_OXLINT_OBSERVE"
case $kind in
config) echo '{}' ;;
debug) printf '%s\n' "$@" ;;
lint) echo "{\"number_of_files\":$#,\"diagnostics\":[]}" ;;
esac
"#;

fn blob(text: &str) -> String {
    blob_hash(text.as_bytes(), ObjectFormat::Sha1)
}

pub(super) struct Tree {
    pub root: PathBuf,
    pub db: Arc<Backend>,
    pub lint: lint::Lint,
    pub input: Input,
    _writers: Writers,
    _admission: squeal_scheduler::capacity::Admission,
    _tmp: tempfile::TempDir,
}
impl Tree {
    pub fn new() -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().canonicalize().unwrap().join("repo");
        let mut dir = fs::DirBuilder::new();
        dir.mode(0o700).create(&root).unwrap();
        crate::common::git(&root, &["init", "-q"]);
        fs::create_dir_all(root.join("node_modules/oxlint")).unwrap();
        let manifest = root.join("node_modules/oxlint/package.json");
        fs::write(manifest, r#"{"version":"1.65.0"}"#).unwrap();
        let policy = r#"{"lint":{"enabled":true,"tools":["oxlint"],"include":["*.js"]}}"#;
        fs::write(root.join("squeal.config.json"), policy).unwrap();
        let tool = root.with_file_name("tool");
        fs::write(&tool, TOOL).unwrap();
        fs::set_permissions(&tool, fs::Permissions::from_mode(0o700)).unwrap();
        let scratch = Scratch::initialize(&root).unwrap();
        let writers = Writers::open(&scratch).unwrap();
        let capacity = Capacity::new(2.try_into().unwrap(), 4.try_into().unwrap());
        let admission = capacity.register().unwrap();
        let permits = Permits::new(admission.analysis(), std::time::Instant::now());
        let shared = Arc::new(Shared::default());
        shared.generation.store(1, Ordering::Release);
        permits.invalidate(|| 1);
        let db = Arc::new(Backend {
            pids: Default::default(),
            kind: StoreKind::Lint,
            scratch,
            permits: Some(Arc::new(permits)),
            id: "root".into(),
            writer: writers.writer(StoreKind::Lint),
            shared,
            active: 1.into(),
            broken: Default::default(),
            bell: crate::bell::Bell::new().unwrap().0,
        });
        let input = Input {
            policy: Arc::new(squeal_policy::load_policy(&root)),
            env: Self::env(&root),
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
        Self {
            root,
            db,
            lint: lint::Lint::new("/unused".into()),
            input,
            _writers: writers,
            _admission: admission,
            _tmp: tmp,
        }
    }
    fn env(root: &std::path::Path) -> Arc<WorktreeEnv> {
        let home = root.parent().unwrap();
        let env = WorktreeEnv::new(
            root.into(),
            home.into(),
            home.into(),
            "/usr/bin/git".into(),
            Some(root.with_file_name("tool")),
            [("PATH".into(), "/usr/bin:/bin".into())].into(),
        );
        Arc::new(env.unwrap())
    }
    pub fn write(&self, path: &str, text: &str) {
        fs::write(self.root.join(path), text).unwrap();
    }
    /// The next revision has these texts.
    pub fn revision(&mut self, files: &[(&str, &str)]) {
        self.input.revision += 1;
        let files = files.iter().map(|(path, text)| {
            let file = sources::File {
                blob: blob(text),
                size: text.len() as i64,
                moved_at: None,
            };
            (path.to_string(), file)
        });
        self.input.files = Arc::new(files.collect());
        self.input.scope = Default::default();
    }
    pub fn pass(&mut self) -> Progress {
        let progress = self.lint.run(&self.db, &self.input).unwrap();
        assert!(!progress.problem, "{progress:?}");
        progress
    }
    /// The text of `a.js` that the current answer is for.
    fn judged(&self) -> Option<String> {
        let sql = "SELECT s.judged_blob FROM states s JOIN checks c ON c.id=s.check_id
            WHERE c.path='a.js' AND s.outcome='pass' AND s.stale=0";
        let read = |tx: &rusqlite::Transaction<'_>| {
            let mut rows = tx.prepare(sql)?;
            let mut rows = rows.query_map([], |r| r.get(0))?;
            rows.next().transpose()
        };
        self.db.read(read).unwrap()
    }
}

/// The tool opens while the config has another text for a moment, one that no
/// revision ever has. That pass can only wait, and the next one has the edit.
#[test]
fn an_edit_is_linted_when_a_config_changed_and_was_put_back_while_the_tool_opened() {
    let (plain, other) = (r#"{"rules":{}}"#, r#"{"rules":{"eqeqeq":"off"}}"#);
    for restart in [false, true] {
        let mut t = Tree::new();
        t.write(CONFIG, plain);
        t.write("a.js", "1;");
        t.revision(&[(CONFIG, plain), ("a.js", "1;")]);
        t.pass();
        assert_eq!(t.judged(), Some(blob("1;")), "{restart}");
        // Either opens the tool again: another daemon or another environment.
        if restart {
            t.lint = lint::Lint::new("/unused".into());
        } else {
            t.input.env = Tree::env(&t.root);
        }
        t.write("a.js", "2;");
        t.revision(&[(CONFIG, plain), ("a.js", "2;")]);
        t.write(CONFIG, other);
        assert!(t.pass().wake_at.is_some(), "{restart}");
        t.write(CONFIG, plain);
        // The same revision: nothing was written that a new one would tell of.
        for _ in 0..3 {
            if t.pass().wake_at.is_none() {
                break;
            }
        }
        assert_eq!(t.judged(), Some(blob("2;")), "{restart}");
    }
}
