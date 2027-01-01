//! 032-1401. Running tests make and remove their folders in `out/late`, which git
//! ignores, and something there or beside it matters all the same.
use super::listed::{LISTS, LOOKS, compares, of_b, outcome, rested, rests};
use super::*;

/// Folders come and go in `out/late`, as long as `goes_on` says.
fn churn(bed: &mut Bed, mut goes_on: impl FnMut(&mut Bed) -> bool) {
    let begun = Instant::now();
    let late = bed.t.0.join("repo/out/late");
    let mut old = None;
    for n in 0.. {
        let new = late.join(format!("s-{n}"));
        fs::create_dir(&new).unwrap();
        fs::write(new.join("file"), "x").unwrap();
        if let Some(old) = old.replace(new) {
            fs::remove_dir_all(old).unwrap();
        }
        let until = Instant::now() + Duration::from_millis(40);
        while Instant::now() < until {
            bed.pump();
            std::thread::sleep(Duration::from_millis(2));
        }
        if !goes_on(bed) {
            break;
        }
        assert!(begun.elapsed() < Duration::from_secs(10), "late");
    }
    fs::remove_dir_all(old.unwrap()).unwrap();
}
fn churns(bed: &mut Bed, ms: u64) {
    let begun = Instant::now();
    churn(bed, |_| begun.elapsed() < Duration::from_millis(ms));
}
/// A test that only looks whether the folder is there, and it is.
fn there(name: &str, body: &str) -> Bed {
    let mut bed = rested(name, body);
    fs::create_dir(bed.t.0.join("repo/out/late")).unwrap();
    rests(&mut bed);
    bed
}
fn content(bed: &Bed, name: &str) -> Option<String> {
    let ledger = bed.e.ledger();
    let id = ledger.paths().lookup(name.as_bytes())?;
    ledger.record(id).map(|_| format!("{:?}", ledger.hash(id)))
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_test_lists_the_folder_for_the_first_time_while_names_come_and_go() {
    for waits in [[0, 60, 130], [300, 700, 1_500]] {
        std::thread::scope(|s| {
            for wait in waits {
                // A scratch folder has the name of its test.
                let name = std::thread::current().name().unwrap().to_owned();
                let one = std::thread::Builder::new().name(name);
                one.spawn_scoped(s, move || lists_for_the_first_time(wait))
                    .unwrap();
            }
        });
    }
}
fn lists_for_the_first_time(wait: u64) {
    let mut bed = there(&format!("first-{wait}"), LOOKS);
    churns(&mut bed, 300);
    spec(&bed.t, "b.test.mjs", LISTS);
    churns(&mut bed, wait);
    bed.t.write("out/late/bad", "");
    churns(&mut bed, 1_000);
    // A run beside the writing proves no pass. If it fails that counts, and then the
    // file has no other run. The next look at everything would be 30 s later.
    until_in(10, || {
        bed.pump();
        outcome(&bed) == Outcome::Fail && !bed.e.status().running && bed.e.control().ready
    });
    churns(&mut bed, 300);
    fs::remove_file(bed.t.0.join("repo/out/late/bad")).unwrap();
    churns(&mut bed, 300);
    // If the name went while a run read it, that failure stands, as not proven, until
    // the next look at everything.
    until_in(45, || {
        bed.pump();
        of_b(&bed).current && outcome(&bed) == Outcome::Pass
    });
    rests(&mut bed);
    compares(bed, "first");
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn one_name_that_a_test_reads_is_news_among_many_that_nobody_does() {
    let one = "if(fs.existsSync('out/late/one'))throw Error('one');";
    let mut bed = there("one", one);
    let path = bed.t.0.join("repo/out/late/one");
    for n in 0..5 {
        let wanted = if n % 2 == 0 {
            fs::write(&path, "").unwrap();
            Outcome::Fail
        } else {
            fs::remove_file(&path).unwrap();
            Outcome::Pass
        };
        churn(&mut bed, |bed| !of_b(bed).current || outcome(bed) != wanted);
    }
    rests(&mut bed);
    compares(bed, "one");
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_folder_that_is_ignored_no_more_is_listed_by_git_in_the_middle_of_it() {
    let mut bed = there("rules", LOOKS);
    for n in 0..3 {
        churns(&mut bed, 300);
        bed.t.write(".gitignore", "none/\n");
        let name = format!("out/late/new-{n}");
        churns(&mut bed, 100 * n);
        bed.t.write(&name, "x");
        churn(&mut bed, |bed| content(bed, &name).is_none());
        bed.t.write(&name, "y");
        let old = content(&bed, &name);
        churn(&mut bed, |bed| content(bed, &name) == old);
        bed.t.write(".gitignore", "out/\n");
        churn(&mut bed, |bed| content(bed, &name).is_some());
    }
    rests(&mut bed);
    compares(bed, "rules");
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_tracked_file_in_an_ignored_folder_is_news_when_it_is_edited() {
    let mut bed = there("tracked", LOOKS);
    churns(&mut bed, 300);
    bed.t.write("out/late/kept", "0");
    git(&bed.t, &["add", "-f", "out/late/kept"]);
    // No event tells of the index. The next look does, whatever it is for.
    bed.t.write("other.txt", "edited");
    churn(&mut bed, |bed| content(bed, "out/late/kept").is_none());
    for n in 1..4 {
        let old = content(&bed, "out/late/kept");
        bed.t.write("out/late/kept", &n.to_string());
        churn(&mut bed, |bed| content(bed, "out/late/kept") == old);
    }
    rests(&mut bed);
    compares(bed, "tracked");
}

/// Somebody writes the same bytes again in a file there that a test reads. That
/// moves no key, so each look is only for that name.
fn rewrites(bed: &mut Bed, pause: u64, mut goes_on: impl FnMut(&mut Bed) -> bool) {
    let begun = Instant::now();
    let mut next = begun;
    while goes_on(bed) {
        assert!(begun.elapsed() < Duration::from_secs(20), "late");
        if Instant::now() >= next {
            bed.t.write("out/late/kept", "x");
            next = Instant::now() + Duration::from_millis(pause);
        }
        bed.pump();
        std::thread::sleep(Duration::from_millis(1));
    }
}
fn reads_kept(name: &str) -> Bed {
    let mut bed = there(name, "if(fs.existsSync('out/late/kept'))0;");
    bed.t.write("out/late/kept", "x");
    rests(&mut bed);
    bed
}

/// 032-1401, rule 2.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn looks_for_names_that_git_ignores_do_not_ask_git_for_the_files() {
    let mut bed = reads_kept("asks-not");
    bed.arm("");
    let begun = Instant::now();
    rewrites(&mut bed, 200, |_| begun.elapsed() < Duration::from_secs(4));
    // Each look asks for the settings.
    let (asked, looks) = (bed.calls("status"), bed.calls("config"));
    println!("{asked} times git status, {looks} times the settings");
    assert!(looks >= 10, "no look came: {looks}");
    // The clock brings a look at everything.
    assert!(asked <= 2, "{asked} of {looks}");
    rests(&mut bed);
    compares(bed, "asks-not");
}

/// It has its own name, and that one counts as soon as ever.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_new_source_file_beside_such_names_is_taken_in_at_once() {
    let mut took = vec![];
    for pause in [20, 130, 200] {
        let mut bed = reads_kept("beside");
        for n in 0..10 {
            let begun = Instant::now();
            rewrites(&mut bed, pause, |_| {
                begun.elapsed() < Duration::from_millis(300 + 17 * n)
            });
            let name = format!("source-{n}.txt");
            bed.t.write(&name, "x");
            let written = Instant::now();
            rewrites(&mut bed, pause, |bed| content(bed, &name).is_none());
            took.push(written.elapsed().as_millis());
        }
        rests(&mut bed);
        compares(bed, "beside");
    }
    took.sort_unstable();
    println!("taken in after {took:?} ms");
    // The looks at everything are 30 s apart.
    assert!(took.iter().all(|&ms| ms < 5_000), "{took:?}");
}
