use super::*;
use squeal_engine::{
    outcomes::{Completion, Current, Decision, Outcomes, Selection},
    revision::Disk,
};
use squeal_keys::{files::ObjectFormat, volatile::TempRoots};

fn report(dirs: Value, recursive: Value, rewritten: Value) -> Value {
    object! {
        "end"=>"completed","durationMs"=>1,"failure"=>Value::Null,
        "completedFiles"=>array![file("a").json()],"fileErrors"=>array![],
        "results"=>array![object!{"check"=>object!{"kind"=>"test","project"=>"app","testPath"=>"a","fullName"=>"reads"},"outcome"=>"pass","durationMs"=>1,"errors"=>array![],"location"=>Value::Null}],
        "observed"=>array![object!{"testFile"=>file("a").json(),"paths"=>array![],"directories"=>dirs,"recursive"=>recursive,"rewritten"=>rewritten}]
    }
}
fn run(t: &mut Fixture, report: &Value, proof: &str) -> Decision {
    let mut outcomes = Outcomes::new("tree", TempRoots::new(&["/tmp"]));
    let before = t.index();
    let f = file("a");
    let selected = before.get(&t.ledger, &f).unwrap();
    let selection = if proof == "not selected" {
        Selection::new(f.clone(), &selected.key, selected.inputs.clone())
    } else {
        let selection = before.selection(&t.ledger, &f).unwrap();
        selection.with_top(t.listing.top())
    };
    outcomes
        .start(1, "run", &t.ledger, vec![selection])
        .unwrap();
    let mut moved = false;
    if proof == "reverted" {
        t.write("dir/added", "x");
        let pass = t.stage();
        moved = before
            .impact(&t.ledger, &pass)
            .unwrap()
            .listing_readers
            .contains(&f);
        assert!(moved);
        t.accept(pass);
        std::fs::remove_file(t.env.root().join("dir/added")).unwrap();
    }
    if proof != "no pass" {
        t.pass();
    }
    let after = t.index();
    assert_eq!(t.key(&before, "a"), t.key(&after, "a"));
    let mut disk = Disk::new(t.env.root(), ObjectFormat::Sha1, || 1234).unwrap();
    let batch = outcomes
        .finish(
            1,
            Completion::Report(report),
            &t.ledger,
            &mut disk,
            1234,
            |r| {
                if moved {
                    None
                } else if proof == "not rechecked" {
                    Some(Current::local(t.key(&after, "a")))
                } else {
                    let current = after.current(&t.ledger, r)?;
                    Some(current.with_top(t.listing.top()))
                }
            },
        )
        .unwrap();
    batch.files[0].decision
}

#[test]
fn each_observed_directory_needs_both_ends_of_the_listing_barrier() {
    let mut t = Fixture::new();
    t.add("a", &[]);
    t.write("dir/existing", "x");
    std::fs::create_dir(t.env.root().join("dir/sub")).unwrap();
    t.write("dir/sub/below", "x");
    // The key learns three flat reads. Whoever reported them is not asked.
    let seen = report(array!["dir", "dir/sub", ""], array![], array![]);
    t.keying.learn(&mut t.ledger, &seen).unwrap();
    t.pass();
    assert_eq!(run(&mut t, &seen, "both"), Decision::Accepted);
    for proof in ["not selected", "not rechecked", "no pass"] {
        assert_eq!(run(&mut t, &seen, proof), Decision::Unstable, "{proof}");
    }
    let recursive = report(array!["dir"], array!["dir"], array![]);
    t.keying.learn(&mut t.ledger, &recursive).unwrap();
    t.index();
    assert_eq!(run(&mut t, &recursive, "both"), Decision::Accepted);
    for proof in ["not selected", "not rechecked", "no pass"] {
        assert_eq!(run(&mut t, &recursive, proof), Decision::Unstable);
    }
    for unsupported in [
        report(array!["dir", "other"], array![], array![]),
        report(array!["dir"], array![], array!["a"]),
    ] {
        assert_eq!(run(&mut t, &unsupported, "both"), Decision::Unstable);
    }
    for moved in [&seen, &recursive] {
        assert_eq!(run(&mut t, moved, "reverted"), Decision::Stale);
    }
}

#[test]
fn a_recursive_read_needs_each_directory_below_it_in_the_key() {
    let mut t = Fixture::new();
    t.add("a", &[]);
    std::fs::create_dir_all(t.env.root().join("dir/sub")).unwrap();
    t.write("dir/sub/below", "x");
    let flat = report(array!["dir"], array![], array![]);
    t.keying.learn(&mut t.ledger, &flat).unwrap();
    t.pass();
    assert_eq!(run(&mut t, &flat, "both"), Decision::Accepted);
    let recursive = report(array!["dir"], array!["dir"], array![]);
    assert_eq!(run(&mut t, &recursive, "both"), Decision::Unstable);
    t.keying.learn(&mut t.ledger, &recursive).unwrap();
    t.pass();
    assert_eq!(run(&mut t, &recursive, "both"), Decision::Accepted);
}
