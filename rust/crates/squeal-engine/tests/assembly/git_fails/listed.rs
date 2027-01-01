//! 032-1385. Git ignores the folder `out/late`, where running tests make and remove
//! their own. A key that holds only that it is there needs no look for what is in it.
use super::*;
use squeal_engine::assembly::FileStatus;

/// `body` is that of a test, which ends well at first.
pub(super) fn rested(name: &str, body: &str) -> Bed {
    let mut bed = Bed::rests(&format!("listed-{name}"), false);
    spec(&bed.t, "b.test.mjs", body);
    git(&bed.t, &["add", "-A"]);
    let by = ["-c", "user.name=x", "-c", "user.email=x"];
    git(&bed.t, &[&by[..], &["commit", "-qm", "x"]].concat());
    rests(&mut bed);
    assert_eq!(outcome(&bed), Outcome::Pass, "{name}");
    bed
}
/// Until all files have their result, and nothing came for a while.
pub(super) fn rests(bed: &mut Bed) {
    let mut since = Instant::now();
    until_in(30, || {
        let ended = bed.pump().is_some();
        let s = bed.e.status();
        let current = s.files.iter().all(|f| f.current);
        if ended || s.running || !bed.e.control().ready || !current {
            since = Instant::now();
        }
        since.elapsed() > Duration::from_millis(1_200)
    });
}
pub(super) fn of_b(bed: &Bed) -> FileStatus {
    bed.e.status().files.pop().unwrap()
}
pub(super) fn outcome(bed: &Bed) -> Outcome {
    of_b(bed).known.unwrap().states[0].outcome
}
/// Folders come and go in `out/late`, for longer than the watch waits. How often git
/// was asked for the files meanwhile, and until all is at rest.
fn others_write(bed: &mut Bed) -> usize {
    bed.arm("");
    let tmp = bed.t.0.join("repo/out/late");
    for n in 0..20 {
        fs::create_dir(tmp.join(format!("s-{n}"))).unwrap();
        fs::write(tmp.join(format!("s-{n}/file")), "x").unwrap();
        if n > 0 {
            fs::remove_dir_all(tmp.join(format!("s-{}", n - 1))).unwrap();
        }
        let until = Instant::now() + Duration::from_millis(60);
        while Instant::now() < until {
            bed.pump();
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    fs::remove_dir_all(tmp.join("s-19")).unwrap();
    rests(bed);
    bed.calls("status")
}
/// A look at everything finds nothing that the looks before did not.
pub(super) fn compares(mut bed: Bed, what: &str) {
    let now = of_b(&bed);
    let number = bed.e.ledger().number();
    bed.e.reconcile();
    rests(&mut bed);
    assert_eq!(of_b(&bed).key, now.key, "{what}: missed");
    assert_eq!(bed.e.ledger().number(), number, "{what}: missed");
    bed.e.shutdown().unwrap();
}

/// The folder is not there yet, so its name alone is an input, and stays one.
pub(super) const LOOKS: &str = "fs.existsSync('out/late');";
pub(super) const LISTS: &str =
    "if(fs.existsSync('out/late')&&fs.readdirSync('out/late').includes('bad'))throw Error('bad');";

/// In a new clone the first test that looks for such a folder finds nothing.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_folder_that_no_test_lists_needs_no_look_for_what_is_in_it() {
    let stat = "try{fs.statSync('out/late')}catch{}";
    for (what, body) in [("looks", LOOKS), ("stat", stat)] {
        let mut bed = rested(what, body);
        fs::create_dir(bed.t.0.join("repo/out/late")).unwrap();
        rests(&mut bed);
        let key = of_b(&bed).key;
        assert_eq!(others_write(&mut bed), 0, "{what}");
        assert_eq!(of_b(&bed).key, key, "{what}");
        compares(bed, what);
    }
}

/// Its own coming and going is an input.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_folder_that_no_test_lists_is_news_when_it_goes_and_comes() {
    let mut bed = rested("goes", "if(fs.existsSync('out/late'))throw Error('there');");
    let late = bed.t.0.join("repo/out/late");
    let away = bed.t.0.join("away");
    for n in 0..4 {
        match n {
            0 => fs::create_dir(&late).unwrap(),
            1 => fs::rename(&late, &away).unwrap(),
            2 => fs::rename(&away, &late).unwrap(),
            _ => fs::remove_dir(&late).unwrap(),
        }
        let wanted = [Outcome::Fail, Outcome::Pass][n % 2];
        let moved = Instant::now();
        until_in(30, || {
            bed.pump();
            of_b(&bed).current && outcome(&bed) == wanted
        });
        assert!(moved.elapsed() < Duration::from_secs(10), "{n}: late");
    }
    rests(&mut bed);
    compares(bed, "goes");
}

/// A test begins to list the folder. What comes in it at any moment from then on
/// is in the end in its key.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_folder_that_a_test_begins_to_list_is_news_from_then_on() {
    for wait in (0..12).map(|n| n * 50) {
        let mut bed = rested("begins", LOOKS);
        fs::create_dir(bed.t.0.join("repo/out/late")).unwrap();
        rests(&mut bed);
        spec(&bed.t, "b.test.mjs", LISTS);
        let edited = Instant::now();
        while edited.elapsed() < Duration::from_millis(wait) {
            bed.pump();
            std::thread::sleep(Duration::from_millis(1));
        }
        bed.t.write("out/late/bad", "");
        let written = Instant::now();
        until_in(30, || {
            bed.pump();
            let s = bed.e.status();
            let current = s.files.iter().all(|f| f.current);
            written.elapsed() > Duration::from_millis(700)
                && bed.e.control().ready
                && !s.running
                && current
        });
        assert_eq!(outcome(&bed), Outcome::Fail, "after {wait} ms");
        compares(bed, "begins");
    }
}

/// By its name, and as a part of a listed tree that has it only since a while.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_name_in_a_listed_folder_is_news() {
    let tree = "if(fs.readdirSync('out',{recursive:true}).some((n)=>n.endsWith('bad')))throw Error('bad');";
    for (what, body) in [("name", LISTS), ("tree", tree)] {
        let mut bed = rested(what, &format!("{LOOKS}{body}"));
        fs::create_dir(bed.t.0.join("repo/out/late")).unwrap();
        rests(&mut bed);
        bed.t.write("out/late/bad", "");
        let written = Instant::now();
        until_in(30, || {
            bed.pump();
            of_b(&bed).current && outcome(&bed) == Outcome::Fail
        });
        // The next look at everything would find it after 30 s.
        let took = written.elapsed();
        assert!(took < Duration::from_secs(10), "{what}: {took:?}");
        rests(&mut bed);
        compares(bed, what);
    }
}
