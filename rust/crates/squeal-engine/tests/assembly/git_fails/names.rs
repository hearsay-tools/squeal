//! 032-1357. An edit asks git for the files of the worktree twice: for the edit,
//! and before its result is saved. Between them the watch answers.
use super::*;
use squeal_engine::assembly::FileStatus;

/// It fails as soon as there is a file `n.bad`, which only `inputs` name.
fn reads(t: &Scratch, n: u32) {
    spec(
        t,
        "b.test.mjs",
        &format!("if(fs.readdirSync('.').includes('n.bad'))throw Error('bad');/*{n}*/"),
    );
}
fn rests(bed: &mut Bed) {
    until_in(30, || {
        bed.pump();
        let s = bed.e.status();
        bed.e.control().ready && !s.running && s.files.iter().all(|f| f.current)
    });
}
/// Looks at everything once.
fn compares(bed: &mut Bed) {
    bed.e.reconcile();
    let asked = Instant::now();
    until_in(30, || {
        bed.pump();
        asked.elapsed() > Duration::from_millis(700) && bed.e.control().ready
    });
    rests(bed);
}
/// With a commit: before the first one, git is asked each time.
fn committed(name: &str) -> Bed {
    let mut bed = Bed::rests(name, false);
    let by = ["-c", "user.name=x", "-c", "user.email=x"];
    git(&bed.t, &[&by[..], &["commit", "-qm", "x"]].concat());
    compares(&mut bed);
    bed
}
fn of_b(e: &WorktreeEngine) -> FileStatus {
    e.status().files.pop().unwrap()
}
fn outcome(file: &FileStatus) -> Outcome {
    file.known.as_ref().unwrap().states[0].outcome
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_edit_asks_git_for_the_files_twice() {
    let mut bed = committed("names-edit");
    for n in 1..=4 {
        bed.arm("");
        reads(&bed.t, n);
        assert_eq!(bed.result().files[0].decision, Decision::Accepted);
        rests(&mut bed);
        let calls = (bed.calls("status"), bed.calls("ls-files"));
        println!("edit {n}: {calls:?}");
        // The first edit changes what `git status` says, so the look asks for the
        // names too. Elsewhere no event tells of everything.
        if cfg!(target_os = "linux") {
            assert_eq!(calls, (2, usize::from(n == 1)), "edit {n}");
        }
    }
    bed.e.shutdown().unwrap();
}

/// What comes at any moment between an edit and its result is in the end in the
/// key, and no result from before it stands for it.
fn at_any_moment(name: &str, change: impl Fn(&Scratch), last: Outcome) {
    let mut moments = vec![];
    for wait in (0..12).map(|n| n * 35) {
        let mut bed = committed(&format!("names-{name}"));
        bed.t.write("n.old", "");
        rests(&mut bed);
        bed.arm("");
        reads(&bed.t, 1);
        let edited = Instant::now();
        while edited.elapsed() < Duration::from_millis(wait) {
            bed.pump();
            std::thread::sleep(Duration::from_millis(1));
        }
        moments.push(bed.calls("status"));
        change(&bed.t);
        // The watch tells what came, and a look follows.
        let changed = Instant::now();
        until_in(30, || {
            bed.pump();
            let s = bed.e.status();
            changed.elapsed() > Duration::from_millis(700)
                && bed.e.control().ready
                && !s.running
                && s.files.iter().all(|f| f.current)
        });
        let now = of_b(&bed.e);
        assert_eq!(outcome(&now), last, "{name} after {wait} ms");
        // Later git is asked anew, and it says nothing else.
        bed.clock -= Duration::from_secs(31);
        bed.arm("");
        compares(&mut bed);
        assert!(bed.calls("status") > 0, "{name} after {wait} ms");
        let later = of_b(&bed.e);
        assert_eq!(later.key, now.key, "{name} after {wait} ms");
        assert_eq!(outcome(&later), last, "{name} after {wait} ms");
        bed.e.shutdown().unwrap();
    }
    println!("{name}: git status had been asked {moments:?} times");
}
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_new_file_at_any_moment_of_an_edit_is_found() {
    at_any_moment("new", |t| t.write("n.bad", ""), Outcome::Fail);
}
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_renamed_file_at_any_moment_of_an_edit_is_found() {
    at_any_moment(
        "renamed",
        |t| {
            let repo = t.0.join("repo");
            fs::rename(repo.join("other.txt"), repo.join("n.bad")).unwrap();
        },
        Outcome::Fail,
    );
}
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_ignore_rule_at_any_moment_of_an_edit_is_found() {
    at_any_moment(
        "ignored",
        |t| t.write(".gitignore", "out/\nn.old\n"),
        Outcome::Pass,
    );
}
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn another_index_at_any_moment_of_an_edit_is_found() {
    at_any_moment(
        "index",
        |t| git(t, &["rm", "-q", "--cached", "other.txt"]),
        Outcome::Pass,
    );
}
