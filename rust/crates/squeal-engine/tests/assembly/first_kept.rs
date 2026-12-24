//! 032-566 beside 032-560 and 032-573: the first run of an edited test, listed
//! before the rest, read more than its key named. It is kept under the newer
//! key and stays so when the rest is listed, but only if the disk says that
//! nothing moved since its launch.
use super::edit_first::{begun, edit, test};
use super::first_part::{Log, restart};
use super::look_again::Writer;
use super::scratch::{project, spec};
use super::*;

const OWN: &str = "a.test.mjs";
/// A tracked file, an absent name and a folder. No key has them before a run.
const READS: &str = "read('data.txt','old');if(fs.existsSync('sub/nope.json'))throw Error('there');
if(fs.readdirSync('dir').join()!=='f')throw Error('names');";

/// A long listing has begun in a new clone, and one test was edited.
fn edited(name: &str, body: &str) -> (Scratch, WorktreeEngine, Log) {
    let t = Scratch::new(name);
    project(
        &t,
        "",
        &["data.txt", "sub/f", "dir/f", "made.txt"],
        &[],
        body,
    );
    for n in 0..4 {
        spec(&t, &test(n), "");
    }
    let mut e = restart(&t, Seed::default());
    begun(&mut e);
    edit(&t, &mut e, OWN);
    let log = Log {
        clock: Some(Instant::now()),
        ..Log::default()
    };
    (t, e, log)
}

fn own(log: &Log) -> Vec<(Decision, &str)> {
    let own = log.said.iter().filter(|s| s.0 == OWN);
    own.map(|s| (s.1, s.2.as_str())).collect()
}

/// The last word on the edited test, which is true for the disk now.
fn current(e: &WorktreeEngine) -> (String, Outcome) {
    let files = e.status().files;
    let file = files.iter().find(|f| f.file.path == OWN).unwrap();
    assert!(file.current);
    let known = file.known.as_ref().unwrap();
    (known.key.clone().unwrap(), known.states[0].outcome)
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_first_part_that_read_more_runs_once() {
    let (_t, mut e, mut log) = edited("kept-once", READS);
    log.until(&mut e, |log, _| !log.runs.is_empty());
    // Listed, listed again with what the run read, and kept.
    assert_eq!(log.lists, vec![(true, vec![OWN.to_owned()]); 2]);
    assert_eq!(log.runs, [[OWN]]);
    // The keys that were just saved were not made again (032-559).
    assert_eq!(log.keyed[1], log.keyed[2], "{:?}", log.keyed);
    log.rest(&mut e);
    let said = own(&log);
    assert_eq!(said.len(), 1, "{said:?}");
    assert_eq!(said[0].0, Decision::Accepted);
    // The whole listing gives it the same key.
    assert_eq!(current(&e), (said[0].1.to_owned(), Outcome::Pass));
    assert_eq!(e.status().files.len(), 5);
    e.shutdown().unwrap();
}

/// The run is then judged by the first part of both edits.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_edit_of_another_test_meanwhile_costs_no_second_run() {
    let (t, mut e, mut log) = edited("kept-other", &format!("{READS}await pause();"));
    t.write("../gate", "");
    log.until(&mut e, |_, _| t.0.join("entered").exists());
    edit(&t, &mut e, &test(1));
    log.until(&mut e, |log, _| log.lists.len() > 1);
    fs::remove_file(t.0.join("gate")).unwrap();
    log.rest(&mut e);
    assert_eq!(
        log.first_parts(),
        [&[OWN.to_owned()][..], &[OWN.to_owned(), test(1)]]
    );
    let said = own(&log);
    assert_eq!(said.len(), 1, "{said:?}");
    assert_eq!(current(&e), (said[0].1.to_owned(), Outcome::Pass));
    e.shutdown().unwrap();
}

/// Each change is made while the test runs, after it has looked.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_first_part_is_not_kept_if_what_it_read_moved() {
    type Case = (&'static str, fn(&Scratch), Outcome);
    let cases: [Case; 4] = [
        (
            "came-went",
            |t| {
                t.write("sub/nope.json", "");
                fs::remove_file(t.0.join("repo/sub/nope.json")).unwrap();
            },
            Outcome::Pass,
        ),
        ("came", |t| t.write("sub/nope.json", ""), Outcome::Fail),
        ("listed", |t| t.write("dir/new", ""), Outcome::Fail),
        ("read", |t| t.write("data.txt", "new"), Outcome::Fail),
    ];
    for (name, change, last) in cases {
        let (t, mut e, mut log) =
            edited(&format!("kept-{name}"), &format!("{READS}await pause();"));
        t.write("../gate", "");
        log.until(&mut e, |_, _| t.0.join("entered").exists());
        assert!(e.partial_inventory());
        change(&t);
        fs::remove_file(t.0.join("gate")).unwrap();
        log.rest(&mut e);
        let said = own(&log);
        assert_ne!(said[0].0, Decision::Accepted, "{name}: {said:?}");
        assert_eq!(current(&e).1, last, "{name}: {said:?}");
        e.shutdown().unwrap();
    }
}

/// The look that would keep the run fails for a while (032-573). The launch
/// still answers for all of that time.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_disturbed_look_neither_drops_nor_proves_a_first_run() {
    for flash in [false, true] {
        let (t, mut e, mut log) = edited(
            &format!("kept-look-{flash}"),
            &format!("{READS}await pause();"),
        );
        t.write("../gate", "");
        log.until(&mut e, |_, _| t.0.join("entered").exists());
        let hosts = e.status().hosts;
        // It stood there before the launch, so its folder does not change.
        let writer = Writer::new(&t);
        fs::remove_file(t.0.join("gate")).unwrap();
        let from = Instant::now();
        log.until(&mut e, |_, _| from.elapsed() > Duration::from_millis(1500));
        assert!(own(&log).is_empty(), "{:?}", log.said);
        if flash {
            t.write("sub/nope.json", "");
            fs::remove_file(t.0.join("repo/sub/nope.json")).unwrap();
        }
        drop(writer);
        log.until(&mut e, |log, _| !log.runs.is_empty());
        let s = e.status();
        assert_eq!((s.hosts, s.last_loss), (hosts, None));
        log.rest(&mut e);
        let said = own(&log);
        assert_eq!(said[0].0 == Decision::Accepted, !flash, "{said:?}");
        assert_eq!(said.len(), 1 + flash as usize, "{said:?}");
        assert_eq!(current(&e).1, Outcome::Pass);
        e.shutdown().unwrap();
    }
}
