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
    /// Who wrote the stored list of `NEW`, and whether it has the file.
    fn held(&self) -> (PathBuf, bool) {
        let db = Connection::open(self.repo.root.join(".git/squeal/store.sqlite")).unwrap();
        let sql = "SELECT updated_by,EXISTS(SELECT 1 FROM json_each(closure_paths) WHERE value=?2)
            FROM test_files WHERE path=?1";
        let row = db.query_row(sql, (NEW, FILE), |r| {
            Ok((r.get::<_, String>(0)?, r.get(1)?))
        });
        let (id, reads) = row.unwrap();
        let mut trees = [&self.repo.root, &self.peer].into_iter();
        let by = trees.find(|at| squeal_store::layout::worktree_id_for(at).unwrap() == id);
        (by.unwrap().clone(), reads)
    }
    /// A session of the other worktree.
    fn session_there(&self) {
        use std::{io::Write, process::Stdio};
        let mut hook = self.repo.cli();
        let hook = hook.current_dir(&self.peer).stdin(Stdio::piped());
        let hook = hook.args(["hook", "claude-code", "session-start"]);
        let mut hook = hook.stdout(Stdio::null()).spawn().unwrap();
        let text = r#"{"cwd":".","session_id":"first","source":"startup",
            "hook_event_name":"SessionStart"}"#;
        let mut stdin = hook.stdin.take().unwrap();
        stdin.write_all(text.as_bytes()).unwrap();
        drop(stdin);
        assert!(hook.wait().unwrap().success());
    }
    /// A wait names both readers. `why` of the one that fails names the file.
    #[track_caller]
    fn reads(&self, at: &Path, code: i32) {
        let (exit, text) = self.cli(at, &["status", "--wait", "20000", FILE]);
        assert_eq!(exit, Some(code), "{text}");
        assert!(text.contains(NEW) && text.contains("ok.test.mjs"), "{text}");
        let (exit, text) = self.cli(at, &["why", "both"]);
        assert_eq!(exit, Some(0), "{text}");
        let why = text.lines().find(|l| l.contains("Its imports include"));
        assert_eq!(why.is_some_and(|l| l.contains(FILE)), code == 1, "{text}");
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

/// There is one stored list per test file. The other worktree has it, without
/// the name, when the name comes here with no listing (032-1220 with 032-1221).
#[test]
fn a_list_that_the_other_worktree_holds_does_not_hide_the_reader() {
    let trees = Trees::new();
    let (here, there) = (&trees.repo.root, &trees.peer);
    for at in [here, there] {
        assert_eq!(trees.cli(at, &["start"]).0, Some(0));
        let (code, text) = trees.cli(at, &["run", "--all", "--wait", "20000"]);
        assert_eq!(code, Some(0), "{text}");
    }
    trees.hook("first", "session-start", "SessionStart");
    let new = |at: &Path, load: &str, code: i32| {
        fs::write(at.join(NEW), both(load)).unwrap();
        let (exit, text) = trees.cli(at, &["status", "--wait", "20000", NEW]);
        assert_eq!(exit, Some(code), "{text}");
    };
    fs::remove_file(here.join(FILE)).unwrap();
    new(here, "// here\n", 1);
    new(there, "// there\n", 0);
    assert_eq!(trees.held(), (there.clone(), false));

    // It fails when the file says so, which it does not yet.
    let load = format!(
        "await eval('imp'+'ort(\"./{FILE}\")');
        if(fs.readFileSync('{FILE}','utf8').includes('2')) throw Error('two');"
    );
    new(there, &load, 0);
    trees.here(&["status", "--wait", "20000", NEW], 1);
    trees.reads(here, 1);
    assert_eq!(trees.held(), (here.clone(), true));
    trees.reads(there, 0);

    for at in [here, there] {
        assert_eq!(trees.cli(at, &["stop"]).0, Some(0));
    }
    for (at, code) in [(there, 0), (here, 1)] {
        assert_eq!(trees.cli(at, &["start"]).0, Some(0));
        trees.reads(at, code);
    }
    // Now an edit there takes the list, and the reader here stays known.
    trees.session_there();
    fs::write(there.join(FILE), "export default 2;").unwrap();
    trees.reads(there, 1);
    assert_eq!(trees.held(), (there.clone(), true));
    let (exit, text) = trees.cli(here, &["status", "--wait", "20000", FILE]);
    assert_eq!(exit, Some(1), "{text}");
    assert!(text.contains(NEW) && text.contains("ok.test.mjs"), "{text}");
}
