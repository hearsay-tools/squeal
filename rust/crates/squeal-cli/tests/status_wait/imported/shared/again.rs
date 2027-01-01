//! 032-1331: what a run teaches about its own file is no reason to unpack the
//! export again. Each begin of a take writes one mark, so a trigger counts them.
use super::*;

pub(super) const FILES: usize = 8;
/// A run of it takes a while if the test says so.
pub(super) const SLOW: &str = "
if(fs.existsSync(process.env.HOME+'/slow'))await new Promise(r=>setTimeout(r,8000));";

/// A repository with that many tests, its export and a clone of it.
fn many(look: &str) -> (Repo, PathBuf, Repo) {
    many_of(look, |_| format!("{TEST}{SLOW}"))
}
pub(super) fn many_of(look: &str, text: impl Fn(usize) -> String) -> (Repo, PathBuf, Repo) {
    let (from, _) = donor(&format!(r#","shared":{{"ref":"refs/squeal"{look}}}"#));
    for i in 0..FILES {
        fs::write(from.root.join(format!("data-{i}.mjs")), "export {};").unwrap();
        fs::write(from.root.join(name(i)), text(i)).unwrap();
    }
    from.git(&["add", "."]);
    from.git(&["commit", "-qm", "many"]);
    let mut child = from.start();
    from.run(&["run", "--all", "--wait"], 0);
    from.stop();
    assert!(child.wait().unwrap().success());
    let file = from.home.join("many.gz");
    from.run(&["export", "--out", file.to_str().unwrap()], 0);
    let (from, remote, file) = remote(from, file);
    let r = clone(&remote);
    (from, file, r)
}
fn name(i: usize) -> String {
    format!("t{i}.test.mjs")
}
/// Its run loads a file that no import names.
pub(super) fn reads(i: usize) -> String {
    format!("{TEST}\nconst of='./data-'; await import(of+'{i}.mjs');")
}

/// A take writes the comparison of each file that it compares. Put a mark there.
fn mark(r: &Repo) {
    let sql = "UPDATE import_rekeys SET observed='previous'";
    r.store().execute(sql, []).unwrap();
}
fn taken(r: &Repo) -> i64 {
    r.count("SELECT count(*) FROM import_rekeys WHERE observed IS NOT 'previous'")
}

pub(super) fn publish(from: &Repo, file: &Path) {
    from.run(&["ci", "publish", file.to_str().unwrap()], 0);
}
#[track_caller]
fn all(r: &Repo) {
    until(|| r.status(&[], 0)["testFileCounts"]["current"] == 1 + FILES as i64);
}
/// Where the current results of this test come from: here, or the import.
fn origin(r: &Repo, i: usize) -> Option<String> {
    let sql = "SELECT max(coalesce(s.origin_worktree,'here')) FROM known_states s
               JOIN checks c ON c.id=s.check_id
               WHERE s.validity='current' AND c.test_path=?";
    r.store()
        .query_row(sql, [name(i)], |row| row.get(0))
        .unwrap()
}
fn edit(r: &Repo, i: usize) {
    fs::write(r.root.join(name(i)), reads(i)).unwrap();
    r.status(&["--wait", "20000", &name(i)], 0);
    assert_eq!(origin(r, i).unwrap(), "here");
}
// The reader looks within two seconds.
fn look() {
    std::thread::sleep(Duration::from_millis(1200));
}

#[test]
fn results_one_after_the_other_do_not_unpack_the_export_again() {
    let (from, file, r) = many("");
    publish(&from, &file);
    let mut child = r.start();
    all(&r);
    look();
    let mut takes = 0;
    for i in 0..FILES {
        mark(&r);
        edit(&r, i);
        look();
        takes += i64::from(taken(&r) > 0);
    }
    // One may come after its rest, on a slow machine.
    assert!(takes <= 2, "{takes} takes for {FILES} results");
    // Files wait now. They hold up neither a stop nor what comes after it.
    r.stop();
    assert!(child.wait().unwrap().success());
    let runs = r.count(RUNS);
    let mut child = r.start();
    all(&r);
    look();
    assert_eq!(r.count(RUNS), runs);
    r.stop();
    assert!(child.wait().unwrap().success());
}

#[test]
fn a_key_that_moves_back_finds_the_result_of_ci() {
    let (from, file, r) = many(r#","lookAgain":{"everySeconds":1,"forSeconds":60}"#);
    let mut child = r.start();
    until(|| r.status(&[], 0)["testFileCounts"]["unknown"] == 1 + FILES as i64);
    // CI's results come while two files are edited. Two more are edited after it.
    edit(&r, 0);
    edit(&r, 1);
    publish(&from, &file);
    until(|| origin(&r, 3).is_some_and(|o| o.starts_with("import:")));
    edit(&r, 2);
    look();
    let runs = r.count(RUNS);
    r.git(&["stash", "-q"]);
    for i in 0..3 {
        r.status(&["--wait", "20000", &name(i)], 0);
    }
    for i in 0..2 {
        assert!(origin(&r, i).unwrap().starts_with("import:"), "{i}");
    }
    // A run taught the last one a longer list, and its take rests. So it may
    // run once more, and CI's result does not come in the middle of that.
    assert!(r.count(RUNS) <= runs + 1);
    // The same on a branch, which is another head.
    r.git(&["switch", "-qc", "side"]);
    edit(&r, 4);
    r.git(&["commit", "-qam", "side"]);
    look();
    r.git(&["switch", "-q", "-"]);
    all(&r);
    eprintln!(
        "after the switch: {:?} runs {}",
        origin(&r, 4),
        r.count(RUNS)
    );
    r.stop();
    assert!(child.wait().unwrap().success());
}

#[test]
fn a_worktree_that_stops_while_files_wait_leaves_its_peer() {
    let (from, file, r) = many("");
    publish(&from, &file);
    let peer = r.peer();
    let mut child = r.start();
    peer.run(&["start"], 0);
    all(&r);
    all(&peer);
    fs::write(peer.root.join(name(0)), reads(0)).unwrap();
    peer.status(&["--wait", "20000", &name(0)], 0);
    look();
    peer.run(&["stop"], 0);
    // The one reader still serves the other: the results of the next commit.
    r.git(&["commit", "-q", "--allow-empty", "-m", "next"]);
    edit(&r, 1);
    all(&r);
    r.stop();
    assert!(child.wait().unwrap().success());
}

#[test]
fn a_file_that_could_win_does_not_wait_for_those_that_cannot() {
    let (from, file, r) = many("");
    publish(&from, &file);
    let peer = r.peer();
    let mut child = r.start();
    peer.run(&["start"], 0);
    all(&r);
    all(&peer);
    // The peer can have the results of the other before its own take ends.
    let compared = "SELECT (SELECT count(*) FROM import_rekeys)
                    -(SELECT count(*) FROM meta WHERE key LIKE 'importing:%')";
    until(|| r.count(compared) == 2 * (1 + FILES as i64));
    peer.run(&["stop"], 0);
    mark(&r);
    // The run teaches both worktrees a longer list of this test. Here the file
    // has its result. There it is as in the commit, and a start runs nothing.
    edit(&r, 3);
    look();
    assert_eq!(taken(&r), 0);
    // Another mode is no edit.
    fs::set_permissions(
        peer.root.join(name(3)),
        std::os::unix::fs::PermissionsExt::from_mode(0o755),
    )
    .unwrap();
    peer.run(&["start"], 0);
    let new = "SELECT count(*) FROM import_rekeys r JOIN test_file_keys k
               USING(worktree_id,project,path,key) WHERE r.observed<>'previous'";
    until(|| r.count(new) == 1);
    all(&peer);
    assert_eq!(taken(&r), 1);
    assert_eq!(r.count(RUNS), 1);
    peer.run(&["stop"], 0);
    r.stop();
    assert!(child.wait().unwrap().success());
}
