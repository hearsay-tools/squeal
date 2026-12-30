//! 032-1220. A run in another worktree tells that a test reads a file, and that
//! file is nowhere here. From then on it is a reader of it here too, for each
//! question about the file, as after a start that knows all reads.
use super::*;
use std::path::Path;

const FILE: &str = "maybe/z.mjs";
const NEW: &str = "both.test.mjs";

/// It passes without the file.
const OK: &str = "import test from 'node:test';
test('ok',async()=>{await import('./maybe/z.mjs').catch(()=>0);});";

/// It fails without it, and only a load tells that it reads it.
fn both(load: &str) -> String {
    format!(
        "import test from 'node:test'; import fs from 'node:fs';
test('both',async()=>{{ {load} if(!fs.existsSync('{FILE}')) throw Error('no file'); }});"
    )
}

struct Trees {
    repo: Repo,
    peer: PathBuf,
}
impl Trees {
    /// Both have the file at first, and all tests pass there.
    fn new() -> Self {
        let repo = Repo::new();
        seed(&repo.root, &repo.runtime);
        fs::remove_file(repo.root.join("x.test.mjs")).unwrap();
        fs::create_dir(repo.root.join("maybe")).unwrap();
        for (name, text) in [
            (FILE, "export default 1;"),
            ("ok.test.mjs", OK),
            (NEW, &both("")),
            (".gitignore", "node_modules/\n"),
        ] {
            fs::write(repo.root.join(name), text).unwrap();
        }
        let peer = repo.runtime.join("peer");
        let trees = Self { repo, peer };
        let who = ["-c", "user.name=T", "-c", "user.email=t@example.org"];
        trees.git(&["add", "-A"]);
        trees.git(&[&who[..], &["commit", "-qm", "tests"]].concat());
        trees.git(&["worktree", "add", "--detach", "-q", "../peer"]);
        fs::create_dir(trees.peer.join("node_modules")).unwrap();
        trees
    }
    fn git(&self, args: &[&str]) {
        let mut git = self.repo.command("git");
        assert!(git.args(args).status().unwrap().success());
    }
    fn cli(&self, at: &Path, args: &[&str]) -> (Option<i32>, String) {
        let mut cli = self.repo.cli();
        // `why` names what this session changed.
        let cli = cli.env("PI_SESSION_ID", "first");
        let out = cli.current_dir(at).args(args).output().unwrap();
        let text = String::from_utf8(out.stdout).unwrap();
        (out.status.code(), text)
    }
    #[track_caller]
    fn here(&self, args: &[&str], code: i32) -> String {
        let (exit, text) = self.cli(&self.repo.root, args);
        assert_eq!(exit, Some(code), "{args:?}: {text}");
        text
    }
    fn hook(&self, session: &str, name: &str, event: &str) -> String {
        let out = (self.repo).hook_output("claude-code", session, name, event, &[]);
        assert!(out.status.success(), "{out:?}");
        String::from_utf8(out.stdout).unwrap()
    }
    /// What the store tells of the file's readers, to whom has no daemon. Not
    /// a list that the other worktree wrote for a key of its own.
    fn listed(&self) -> Vec<(String, bool)> {
        let id = squeal_store::layout::worktree_id_for(&self.repo.root).unwrap();
        let db = Connection::open(self.repo.root.join(".git/squeal/store.sqlite")).unwrap();
        let sql = "SELECT t.path,EXISTS(SELECT 1 FROM json_each(t.closure_paths) WHERE value=?2)
            FROM test_files t JOIN test_file_keys own USING(project,path)
            LEFT JOIN test_file_keys k ON k.worktree_id=t.updated_by AND k.project=t.project
                AND k.path=t.path
            WHERE own.worktree_id=?1 AND (t.updated_by=?1 OR k.key=own.key) ORDER BY t.path";
        let mut rows = db.prepare(sql).unwrap();
        let rows = rows.query_map((id, FILE), |r| Ok((r.get(0)?, r.get(1)?)));
        rows.unwrap().map(Result::unwrap).collect()
    }
    /// Each question names both readers, one of which fails.
    fn asks(&self, when: &str, session: &str) {
        let files = ["both.test.mjs", "ok.test.mjs"];
        for args in [
            &["status", FILE][..],
            &["status", "--wait", "5000", FILE],
            &["run", "tests", FILE, "--wait", "5000"],
        ] {
            let text = self.here(args, 1);
            assert!(text.contains(NEW), "{when} {args:?}: {text}");
        }
        for args in [&["status", "--wait", "5000", FILE][..], &["impact", FILE]] {
            let text = self.here(args, i32::from(args[0] == "status"));
            assert!(files.iter().all(|f| text.contains(f)), "{when}: {text}");
        }
        // Its own text, which was edited, and the file that is gone.
        let text = self.here(&["why", "both"], 0);
        let why = text.lines().find(|l| l.contains("Its imports include"));
        let why = why.unwrap_or_else(|| panic!("{when}: {text}"));
        assert!(why.contains(NEW) && why.contains(FILE), "{when}: {text}");
        let text = self.hook(session, "post-tool-batch", "PostToolBatch");
        assert!(text.contains(NEW) && text.contains(FILE), "{when}: {text}");
        let listed = self.listed();
        assert!(listed.contains(&(NEW.to_owned(), true)), "{when}");
        assert!(listed.iter().all(|&(_, reads)| reads), "{when}: {listed:?}");
    }
}

#[test]
fn a_file_that_another_worktree_reads_has_its_reader_here_at_once() {
    let trees = Trees::new();
    let root = &trees.repo.root;
    trees.here(&["start"], 0);
    trees.here(&["run", "--all", "--wait", "20000"], 0);
    for session in ["first", "second"] {
        trees.hook(session, "session-start", "SessionStart");
    }
    fs::remove_file(root.join(FILE)).unwrap();
    fs::write(root.join(NEW), both("// here\n")).unwrap();
    trees.here(&["status", "--wait", "20000", "ok.test.mjs"], 0);
    trees.here(&["status", "--wait", "20000", NEW], 1);
    let only_ok = [(NEW.to_owned(), false), ("ok.test.mjs".to_owned(), true)];
    assert_eq!(trees.listed(), only_ok);

    let load = format!("await eval('imp'+'ort(\"./{FILE}\")');");
    fs::write(trees.peer.join(NEW), both(&load)).unwrap();
    let (code, text) = trees.cli(&trees.peer, &["run", "--all", "--wait", "20000"]);
    assert_eq!(code, Some(0), "{text}");
    // The keys of its reader went with that, and come back.
    trees.here(&["status", "--wait", "20000", NEW], 1);
    trees.asks("told", "first");
    for at in [&trees.peer, root] {
        assert_eq!(trees.cli(at, &["stop"]).0, Some(0));
    }
    trees.here(&["start"], 0);
    trees.here(&["status", "--wait", "20000", NEW], 1);
    trees.asks("after a start", "second");
}
