use rusqlite::{Connection, OpenFlags};
use squeal_daemon::{inventory::load, scratch::Scratch};
use squeal_engine::assembly::{Registration, Seed, WorktreeEngine};
use squeal_store::StoreKind;
use squeal_worktree::{WorktreeEnv, path_first};
use std::{
    fs,
    path::{Path, PathBuf},
};

use crate::common::git;

pub struct Fixture {
    _dir: tempfile::TempDir,
    pub root: PathBuf,
    pub peer: PathBuf,
    pub scratch: Scratch,
}

impl Fixture {
    pub fn new(policy: &str, test: &str) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let top = dir.path().canonicalize().unwrap();
        let root = top.join("main");
        let peer = top.join("peer");
        git(&top, &["init", "-q", "main"]);
        for (path, data) in [
            ("squeal.config.json", policy),
            ("a.test.mjs", test),
            ("module.mjs", "export default 1;"),
            ("input.txt", "declared"),
            ("startup.mjs", "export default 2;"),
        ] {
            fs::write(root.join(path), data).unwrap();
        }
        git(&root, &["add", "."]);
        git(&root, &["commit", "-qm", "base"]);
        git(&root, &["worktree", "add", "-q", "--detach", "../peer"]);
        let scratch = Scratch::initialize(&root).unwrap();
        scratch.validate_root(&peer).unwrap();
        let fixture = Self {
            _dir: dir,
            root,
            peer,
            scratch,
        };
        let sql = include_str!("../../../../../test/contracts/store/schema.sql");
        fixture
            .open()
            .execute_batch(sql.split("-- database: code.sqlite").next().unwrap())
            .unwrap();
        fixture
    }
    pub fn open(&self) -> Connection {
        Connection::open_with_flags(
            self.scratch.database(StoreKind::Main).unwrap(),
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NOFOLLOW,
        )
        .unwrap()
    }
    pub fn start(&self, root: &Path, variable: &str, incarnation: &str) -> WorktreeEngine {
        let node = PathBuf::from(std::env::var_os(variable).expect(variable))
            .canonicalize()
            .unwrap();
        let temp = root.with_file_name(incarnation);
        fs::create_dir(&temp).unwrap();
        let env = WorktreeEnv::new(
            root.into(),
            temp.clone(),
            temp,
            "/usr/bin/git".into(),
            Some(node.clone()),
            [("PATH".into(), path_first(&node, None).unwrap())].into(),
        )
        .unwrap();
        let cli = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../plugins/claude-code/dist/cli/squeal.mjs"
        );
        let reg = Registration::new(env, cli.into(), incarnation.into());
        let shared = load(&self.open().transaction().unwrap()).unwrap();
        let seed = Seed {
            observed: shared.observed,
            globs: shared.globs,
            ..Seed::default()
        };
        WorktreeEngine::start(reg, seed, 0).unwrap()
    }
}
