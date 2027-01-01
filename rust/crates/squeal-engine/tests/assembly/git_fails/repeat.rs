//! 032-1385. A look for a few files that fails because a folder moved is
//! repeated with its own hints and those that came since. It looks at
//! everything only if an event was lost. Nothing that happened in it is missed.
use super::*;
use squeal_engine::assembly::FileStatus;

/// The test reads `third/x.txt` and `fourth/x.txt`, and asks for files that are
/// not there. A look for the first of them asks git about it: that is the
/// moment when the folder `data`, where the look was before, moves.
fn rested(name: &str) -> Bed {
    rested_and(name, "")
}
fn rested_and(name: &str, more: &str) -> Bed {
    let mut bed = Bed::rests(&format!("repeat-{name}"), false);
    for file in ["data/keep.txt", "third/x.txt", "fourth/x.txt"] {
        fs::create_dir_all(bed.t.0.join("repo").join(file).parent().unwrap()).unwrap();
        bed.t.write(file, "old");
    }
    let reads = "for(const f of ['data/maybe.txt','data/other.txt','data/never.txt'])fs.existsSync(f);
        for(const f of ['third/x.txt','fourth/x.txt'])if(fs.readFileSync(f,'utf8')=='bad')throw Error(f);";
    spec(&bed.t, "b.test.mjs", &format!("{reads}{more}"));
    git(&bed.t, &["add", "-A"]);
    let by = ["-c", "user.name=x", "-c", "user.email=x"];
    git(&bed.t, &[&by[..], &["commit", "-qm", "x"]].concat());
    rests(&mut bed);
    fs::create_dir(bed.t.0.join("meanwhile")).unwrap();
    bed
}
/// Until all files have their result, and nothing came for a while.
fn rests(bed: &mut Bed) {
    rests_with(bed, true);
}
/// The same, and the second file has a result only if `current`.
fn rests_with(bed: &mut Bed, current: bool) {
    let mut since = Instant::now();
    until_in(30, || {
        let ended = bed.pump().is_some();
        let s = bed.e.status();
        let settled = s.files[0].current && s.files[1].current == current;
        if ended || s.running || !bed.e.control().ready || !settled {
            since = Instant::now();
        }
        since.elapsed() > Duration::from_millis(1_200)
    });
}
/// A file comes and goes, and each look for it runs the next of `scripts`. What
/// moves the folder leaves nothing there: after a change that the keys know, a
/// look at everything would follow in any case.
fn disturbed(bed: &mut Bed, scripts: &[&str]) {
    disturbed_with(bed, scripts, true);
}
fn disturbed_with(bed: &mut Bed, scripts: &[&str], current: bool) {
    for (n, script) in scripts.iter().enumerate() {
        let script = format!("touch data/more.txt; rm data/more.txt\n{script}\n");
        fs::write(bed.t.0.join(format!("meanwhile/{n}")), script).unwrap();
    }
    bed.arm(&"check-ignore meanwhile\n".repeat(scripts.len()));
    bed.t.write("data/maybe.txt", "x");
    fs::remove_file(bed.t.0.join("repo/data/maybe.txt")).unwrap();
    until_in(30, || {
        bed.pump();
        bed.disturbed()
    });
    rests_with(bed, current);
    assert!(!bed.t.0.join("broken").exists(), "a script failed");
}
/// For each question to git whether it was about everything.
fn whole(bed: &Bed) -> Vec<bool> {
    let asks = fs::read_to_string(bed.t.0.join("asks")).unwrap();
    let about = |name: &'static str| move |line: &str| line.contains(name);
    let first = asks.lines().filter(|l| about("./data/maybe.txt")(l));
    first.map(about("./data/never.txt")).collect()
}
fn of_b(bed: &Bed) -> FileStatus {
    bed.e.status().files.pop().unwrap()
}
fn outcome(file: &FileStatus) -> Outcome {
    file.known.as_ref().unwrap().states[0].outcome
}
/// A look at everything finds nothing that the looks before did not.
fn compares(mut bed: Bed, last: Outcome, what: &str) {
    let now = of_b(&bed);
    assert_eq!(outcome(&now), last, "{what}");
    let loss = bed.e.status().last_loss;
    assert_eq!(loss.is_some(), what == "lost", "{what}: {loss:?}");
    let number = bed.e.ledger().number();
    bed.e.reconcile();
    rests(&mut bed);
    assert_eq!(of_b(&bed).key, now.key, "{what}: missed");
    assert_eq!(bed.e.ledger().number(), number, "{what}: missed");
    bed.e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_failed_look_for_a_file_is_repeated_for_that_file() {
    let mut bed = rested("narrow");
    let hosts = bed.e.status().hosts;
    let key = of_b(&bed).key;
    disturbed(&mut bed, &[""]);
    let asked = whole(&bed);
    // The look, and the same once more.
    assert_eq!(asked[..2], [false, false], "{asked:?}");
    assert_eq!(bed.e.status().hosts, hosts);
    assert_eq!(of_b(&bed).key, key);
    compares(bed, Outcome::Pass, "nothing");
}

/// The names of the worktree itself did not move because a look failed. So its
/// test is not listed again, and no look at everything closes such a listing.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_failed_look_says_nothing_of_the_names_of_the_worktree() {
    let lists = "fs.readdirSync('.');";
    let mut bed = rested_and("top", lists);
    let number = bed.e.ledger().number();
    disturbed(&mut bed, &["", ""]);
    assert_eq!(whole(&bed), [false; 3]);
    assert_eq!(bed.e.ledger().number(), number);
    compares(bed, Outcome::Pass, "nothing");
    // Somebody did write there, in the look that failed.
    let mut bed = rested_and("top-came", lists);
    disturbed(&mut bed, &["touch came; rm came", ""]);
    let asked = whole(&bed);
    assert!(
        asked[..3] == [false; 3] && asked.contains(&true),
        "{asked:?}"
    );
    compares(bed, Outcome::Pass, "nothing");
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn what_happens_elsewhere_during_a_failed_look_is_found() {
    let scripts = [
        ("edit", "printf bad > third/x.txt", Outcome::Fail),
        (
            "another-file",
            "printf bad > x; mv x third/x.txt",
            Outcome::Fail,
        ),
        ("removed", "rm -r third", Outcome::Fail),
        (
            "link-inside",
            "mkdir new; printf bad > new/x.txt; rm -r third; ln -s new third",
            Outcome::Fail,
        ),
        (
            "another-folder",
            "mkdir new; printf bad > new/x.txt; mv third old; mv new third",
            Outcome::Fail,
        ),
        ("and-back", "mv third old; mv old third", Outcome::Pass),
    ];
    for (what, script, last) in scripts {
        let mut bed = rested(what);
        disturbed(&mut bed, &[script]);
        let asked = whole(&bed);
        assert_eq!(asked[..2], [false, false], "{what}: {asked:?}");
        compares(bed, last, what);
    }
}

/// No result stands for a file that reads beyond the repository.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_folder_that_leads_out_since_a_failed_look_is_found() {
    let mut bed = rested("out");
    let out = "mv third ../third; printf bad > ../third/x.txt; ln -s ../third third";
    disturbed_with(&mut bed, &[out], false);
    let asked = whole(&bed);
    assert_eq!(asked[..2], [false, false], "{asked:?}");
    let number = bed.e.ledger().number();
    bed.e.reconcile();
    rests_with(&mut bed, false);
    assert_eq!(bed.e.ledger().number(), number);
    bed.e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn two_failed_looks_in_a_row_keep_the_hints_of_both() {
    for (what, one, two) in [
        ("first", "printf bad > third/x.txt", "touch fourth/new.txt"),
        ("second", "touch third/new.txt", "printf bad > fourth/x.txt"),
        (
            "undone",
            "printf bad > third/x.txt",
            "printf old > third/x.txt; printf bad > fourth/x.txt",
        ),
    ] {
        let mut bed = rested(&format!("two-{what}"));
        disturbed(&mut bed, &[one, two]);
        let asked = whole(&bed);
        assert_eq!(asked[..3], [false; 3], "{what}: {asked:?}");
        compares(bed, Outcome::Fail, what);
    }
}

/// What came meanwhile goes into a repeat, not into one more look after it.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_repeat_takes_the_newer_hints_in() {
    let mut bed = rested("joined");
    disturbed(
        &mut bed,
        &["touch data/other.txt; rm data/other.txt", "", ""],
    );
    let asks = fs::read_to_string(bed.t.0.join("asks")).unwrap();
    let about = |line: &str, name: &str| line.contains(&format!("./data/{name}.txt"));
    let first = asks.lines().position(|line| about(line, "other"));
    let first = first.unwrap_or_else(|| panic!("lost: {asks}"));
    let line = asks.lines().nth(first).unwrap();
    assert!(!about(line, "never"), "found only by a whole look: {asks}");
    // macOS tells of a change later, maybe after the last repeat. Then the look
    // after that is for it.
    let in_repeat = first < 4 && about(line, "maybe");
    assert!(in_repeat || cfg!(target_os = "macos"), "{asks}");
    assert_eq!(whole(&bed)[..4], [false; 4], "{asks}");
    compares(bed, Outcome::Pass, "joined");
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_look_at_everything_that_failed_is_repeated_as_one() {
    let mut bed = rested("whole");
    let script = "touch data/more.txt; rm data/more.txt";
    fs::write(bed.t.0.join("meanwhile/0"), script).unwrap();
    bed.arm("check-ignore meanwhile\n");
    bed.e.reconcile();
    until_in(30, || {
        bed.pump();
        bed.disturbed()
    });
    rests(&mut bed);
    // The one that failed, the same again, and the one that closes the listing.
    assert_eq!(whole(&bed), [true; 3]);
    compares(bed, Outcome::Pass, "whole");
}

/// So many names at once that there is no room for them. The edit comes after
/// that, so no event tells of it.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_lost_event_during_a_failed_look_asks_for_everything() {
    let mut bed = rested("lost");
    let many = "mkdir many; cd data; seq 1 9000 | sed 's/$/.txt/' | xargs touch; seq 1 9000 | sed 's/$/.txt/' | xargs rm; cd ..; printf bad > third/x.txt";
    disturbed(&mut bed, &[many]);
    let asked = whole(&bed);
    assert!(!asked[0] && asked.contains(&true), "{asked:?}");
    compares(bed, Outcome::Fail, "lost");
}

/// The look is tried as often as before, and then it does without the folder.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_folder_that_moves_in_each_look_holds_no_edit_up() {
    let mut bed = rested("endless");
    let hosts = bed.e.status().hosts;
    let scripts = ["printf bad > third/x.txt", "", "", "", "", "", "", ""];
    for (n, script) in scripts.iter().enumerate() {
        let script = format!("touch data/more.txt; rm data/more.txt\n{script}\n");
        fs::write(bed.t.0.join(format!("meanwhile/{n}")), script).unwrap();
    }
    bed.arm(&"check-ignore meanwhile\n".repeat(scripts.len()));
    bed.t.write("data/maybe.txt", "x");
    fs::remove_file(bed.t.0.join("repo/data/maybe.txt")).unwrap();
    let start = Instant::now();
    until(|| {
        bed.pump();
        outcome(&of_b(&bed)) == Outcome::Fail
    });
    println!(
        "the result after {} ms, {:?}",
        start.elapsed().as_millis(),
        whole(&bed)
    );
    assert!(start.elapsed() < Duration::from_secs(4));
    bed.arm("");
    rests(&mut bed);
    let s = bed.e.status();
    assert_eq!((s.last_loss, s.hosts), (None, hosts));
    compares(bed, Outcome::Fail, "endless");
}
