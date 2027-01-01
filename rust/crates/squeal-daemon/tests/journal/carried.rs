//! 032-1343. A run in another worktree adds a name to the list of a test, and
//! this worktree has its result from a CI run. That result stands at the longer
//! list only where the new file is here as in the commit of that run.
use super::*;
use std::path::Path;

/// Loads `<name of the worktree>.mjs`, which only a run tells.
const READS: &str = r#"import test from 'node:test';
import path from 'node:path';
test('works', async () => {
  const name = path.basename(process.cwd());
  await eval('imp' + 'ort("./' + name + '.mjs")');
});"#;

fn head(repo: &Repo) -> String {
    let out = std::process::Command::new("git")
        .args(["rev-parse", "HEAD"])
        .current_dir(&repo.root)
        .output()
        .unwrap();
    String::from_utf8(out.stdout).unwrap().trim().into()
}

/// As taking an export leaves it.
fn take(repo: &Repo, key: &str, commit: &str, dirty: bool) {
    let version = squeal_keys::environment::KEY_FORMAT_VERSION;
    repo.fault_db().execute_batch(&format!(r#"
        INSERT INTO imports VALUES('ci','{{"keyFormat":{version},"wholeSets":true,"commit":"{commit}","dirty":{dirty}}}','hash',1);
        INSERT INTO import_files VALUES('ci','app','x.test.mjs','{key}','','','');
        INSERT OR IGNORE INTO checks(kind,project,test_path,full_name,templated,first_seen_at)
            VALUES('file','app','x.test.mjs','',0,1),('test','app','x.test.mjs','works',0,1);
        INSERT INTO results(check_id,key,outcome,duration_ms,worktree_id,revision,commit_sha,dirty,run_id,recorded_at,last_used_at)
            SELECT id,'{key}','pass',1,'import:ci',0,'{commit}',{dirty},'import:ci',1,1 FROM checks WHERE test_path='x.test.mjs';
    "#)).unwrap();
}

fn current(j: &mut Journal) -> String {
    drive(j, |j| {
        let e = j.engine();
        let all = e.status().files.iter().all(|f| f.current);
        e.control().ready && e.pending().is_none() && !e.control().running && all
    });
    let known = j.engine().status().files.remove(0).known;
    known.unwrap().run.run_id
}

fn save(j: &mut Journal, files: &[(&Path, &str)]) {
    for (file, text) in files {
        fs::write(file, text).unwrap();
    }
    j.sync_shared().unwrap();
    if !j.engine_mut().confirm_inputs(1000).unwrap() && j.engine().pending().is_some() {
        commit(j);
    }
}

fn edit(j: &mut Journal, file: &Path, text: &str) -> String {
    save(j, &[(file, text)]);
    current(j)
}

struct Case {
    repo: Repo,
    here: Journal,
    /// The key that the result of the CI run is at.
    old: String,
}

/// This worktree has the CI run's result. Then `change` happens in it, and a run
/// in the other worktree adds `peer.mjs` to the list.
fn grow(commit: impl FnOnce(&Repo) -> String, change: impl FnOnce(&Repo, &Path)) -> Case {
    grow_from(commit, false, change)
}

fn grow_from(
    commit: impl FnOnce(&Repo) -> String,
    dirty: bool,
    change: impl FnOnce(&Repo, &Path),
) -> Case {
    let repo = Repo::live(READS, false);
    let peer = repo.linked();
    let mut here = repo.start("here");
    here.enable_result_lookup();
    drive(&mut here, |j| j.engine().control().ready);
    let old = stored_key(&repo, &here).unwrap();
    take(&repo, &old, &commit(&repo), dirty);
    assert!(here.refresh_shared().unwrap());
    assert_eq!(current(&mut here), "import:ci");
    change(&repo, &peer);
    let mut there = repo.at(&peer, "there");
    drive(&mut there, |j| j.engine().control().ready);
    let own = edit(&mut there, &peer.join("x.test.mjs"), &format!("{READS}\n"));
    assert_ne!(own, "import:ci");
    there.retire().unwrap();
    Case { repo, here, old }
}

impl Case {
    /// The run whose result counts after the news.
    fn result(&mut self) -> String {
        self.here.refresh_shared().unwrap();
        let run = current(&mut self.here);
        assert_ne!(stored_key(&self.repo, &self.here).unwrap(), self.old);
        run
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn a_ci_result_stands_at_a_list_that_grew_by_a_file_of_its_commit() {
    let mut case = grow(head, |_, _| ());
    assert_eq!(case.result(), "import:ci");
    // It is on record as any other: a start finds it, and an edit ends it.
    case.here.retire().unwrap();
    case.here = case.repo.start("again");
    case.here.enable_result_lookup();
    assert_eq!(current(&mut case.here), "import:ci");
    let file = case.repo.root.join("peer.mjs");
    let run = edit(&mut case.here, &file, "export default 2;");
    assert_ne!(run, "import:ci");
    case.here.retire().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn a_list_that_grew_by_anything_else_runs() {
    type Change = fn(&Repo, &Path);
    let changes: [(&str, Change); 3] = [
        ("the new file is another one here", |repo, _| {
            fs::write(repo.root.join("peer.mjs"), "export default 3;").unwrap();
        }),
        ("the test was edited too", |repo, _| {
            fs::write(repo.root.join("x.test.mjs"), format!("{READS}\n\n")).unwrap();
        }),
        ("the environment moved too", |repo, _| {
            let file = repo.root.join("squeal.config.json");
            let text = fs::read_to_string(&file).unwrap();
            let text = text.replace(r#""nodeTest":[{"#, r#""nodeTest":[{"env":{"A":"1"},"#);
            fs::write(file, text).unwrap();
        }),
    ];
    for (why, change) in changes {
        let mut case = grow(head, change);
        assert_ne!(case.result(), "import:ci", "{why}");
        case.here.retire().unwrap();
    }
    // The names of a folder are no blob of the commit. What a commit had in it
    // stays open here, so the test runs.
    let mut case = grow(head, |repo, peer| {
        for root in [&repo.root, peer] {
            fs::create_dir(root.join("data")).unwrap();
            fs::write(root.join("data/a"), "").unwrap();
        }
        let record = r#"{"x.test.mjs":["data/"]}"#;
        let sql = "INSERT INTO meta(key,value) VALUES ('observed.app',?)";
        repo.fault_db().execute(sql, [record]).unwrap();
    });
    assert_ne!(case.result(), "import:ci", "a folder came too");
    case.here.retire().unwrap();
    // As in a shallow clone.
    let mut case = grow(|_| "1".repeat(40), |_, _| ());
    assert_ne!(case.result(), "import:ci", "no such commit");
    case.here.retire().unwrap();
    // The commit is not what was tested.
    let mut case = grow_from(head, true, |_, _| ());
    assert_ne!(case.result(), "import:ci", "a dirty tree");
    case.here.retire().unwrap();
}

/// Here it is a result of this worktree's own run.
fn grow_own(reads: &str, change: impl FnOnce(&Repo, &mut Journal)) -> (Case, String) {
    let repo = Repo::live(reads, false);
    let peer = repo.linked();
    let mut here = repo.start("here");
    here.enable_result_lookup();
    drive(&mut here, |j| j.engine().control().ready);
    let file = repo.root.join("x.test.mjs");
    let own = edit(&mut here, &file, &format!("{reads}\n\n"));
    let old = stored_key(&repo, &here).unwrap();
    change(&repo, &mut here);
    let mut there = repo.at(&peer, "there");
    drive(&mut there, |j| j.engine().control().ready);
    edit(&mut there, &peer.join("x.test.mjs"), &format!("{reads}\n"));
    there.retire().unwrap();
    (Case { repo, here, old }, own)
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn an_own_result_stands_at_a_list_that_grew_by_a_file_that_has_not_moved() {
    // The walk of the second one knows that something is missing.
    for reads in [READS, DYNAMIC] {
        let (mut case, own) = grow_own(reads, |_, _| ());
        assert_eq!(case.result(), own);
        case.here.retire().unwrap();
        case.here = case.repo.start("again");
        case.here.enable_result_lookup();
        assert_eq!(current(&mut case.here), own);
        case.here.retire().unwrap();
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn an_own_result_does_not_stand_beside_a_file_edited_since() {
    // The edit reaches no test yet, and is taken back in the second case.
    for texts in [
        &["export default 4;"][..],
        &["export default 4;", "export default 1;"],
    ] {
        let (mut case, own) = grow_own(READS, |repo, here| {
            for text in texts {
                let run = edit(here, &repo.root.join("peer.mjs"), text);
                assert!(!run.is_empty());
            }
        });
        assert_ne!(case.result(), own, "{texts:?}");
        case.here.retire().unwrap();
    }
}

/// An edit that a run can have met, and that is taken back before the run ends.
/// Nobody looks at the file until it is an input.
#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn an_own_result_does_not_stand_beside_a_file_edited_during_its_run() {
    let wait = "import fs from 'node:fs';
while (!fs.existsSync('../go')) await new Promise((r) => setTimeout(r, 20));
";
    let waits = READS.replace("import path", &format!("{wait}import path"));
    let repo = Repo::live(&waits, false);
    let peer = repo.linked();
    let mut here = repo.start("here");
    here.enable_result_lookup();
    drive(&mut here, |j| j.engine().control().ready);
    save(
        &mut here,
        &[(&repo.root.join("x.test.mjs"), &format!("{waits}\n\n"))],
    );
    drive(&mut here, |j| j.engine().control().executing);
    for text in ["export default 4;", "export default 1;"] {
        fs::write(repo.root.join("peer.mjs"), text).unwrap();
    }
    fs::write(repo.root.join("../go"), "").unwrap();
    let own = current(&mut here);
    let old = stored_key(&repo, &here).unwrap();
    let mut there = repo.at(&peer, "there");
    drive(&mut there, |j| j.engine().control().ready);
    edit(&mut there, &peer.join("x.test.mjs"), &format!("{waits}\n"));
    there.retire().unwrap();
    let mut case = Case { repo, here, old };
    assert_ne!(case.result(), own);
    case.here.retire().unwrap();
}

/// Each list for itself, and one after the other.
#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn lists_that_grow_at_once_are_judged_each_for_itself() {
    let repo = Repo::live(PASS, false);
    for name in ["same.mjs", "other.mjs", "y.test.mjs"] {
        fs::write(repo.root.join(name), PASS).unwrap();
    }
    let mut here = repo.start("here");
    here.enable_result_lookup();
    drive(&mut here, |j| j.engine().control().ready);
    let (x, y) = (repo.root.join("x.test.mjs"), repo.root.join("y.test.mjs"));
    let text = format!("{PASS}\n");
    save(&mut here, &[(&x, &text), (&y, &text)]);
    current(&mut here);
    let runs = |j: &Journal| {
        let mut files = j.engine().status().files;
        files.sort_by(|a, b| a.file.path.cmp(&b.file.path));
        let runs: Vec<_> = (files.into_iter())
            .map(|f| f.known.unwrap().run.run_id)
            .collect();
        <[String; 2]>::try_from(runs).unwrap()
    };
    let [x, y] = runs(&here);
    fs::write(repo.root.join("other.mjs"), "export default 5;").unwrap();
    let mut grow = |record: &str| {
        let sql = "INSERT OR REPLACE INTO meta(key,value) VALUES ('observed.app',?)";
        repo.fault_db().execute(sql, [record]).unwrap();
        here.refresh_shared().unwrap();
        current(&mut here);
        runs(&here)
    };
    let [still, again] = grow(r#"{"x.test.mjs":["same.mjs"],"y.test.mjs":["other.mjs"]}"#);
    assert_eq!(still, x);
    assert_ne!(again, y);
    // One is carried for the second time, and the other one for the first.
    let both = r#"{"x.test.mjs":["repo.mjs","same.mjs"],"y.test.mjs":["other.mjs","peer.mjs"]}"#;
    assert_eq!(grow(both), [x.clone(), again.clone()]);
    // Two names at once, and one of them has moved.
    let all = r#"{"x.test.mjs":["other.mjs","peer.mjs","repo.mjs","same.mjs"],
        "y.test.mjs":["other.mjs","peer.mjs"]}"#;
    let [moved, stands] = grow(all);
    assert_ne!(moved, x);
    assert_eq!(stands, again);
    here.retire().unwrap();
}
