use super::*;
use decision::{Decision, Verdict};

fn file(project: &str, path: &str) -> selection::File {
    let mut f = current(false).selected.files.remove(0);
    f.row.test_file = TestFileRef::new(project, path);
    f
}

fn failure(kind: &str, project: &str, path: &str, name: &str) -> Value {
    let check = object! {"kind"=>kind,"project"=>project,"testPath"=>path,"fullName"=>name};
    object! {"validity"=>"current","check"=>check}
}

#[test]
fn only_active_projects_and_exact_files_supply_evidence_in_status_order() {
    // Exercise both the direct and indexed lookups.
    for extras in [0, 50] {
        evidence(extras);
    }
}

fn evidence(extras: i64) {
    let mut a = current(false);
    for i in 0..extras {
        a.selected.files.push(file("ui", &format!("{i}.test")));
    }
    a.selected.files.push(file("ui", "last.test"));
    let mut left = file("paused", "x.test.mjs");
    left.live = Some(phases::Phase::Awaits);
    a.selected.files.push(left);
    let mut stale = failure("test", "ui", "last.test", "stale");
    insert(&mut stale, "validity", "stale");
    let failures = vec![
        failure("test", "ui", "last.test", "last file"),
        failure("file", "ui", "x.test.mjs", "wrong project"),
        failure("setup", "paused", "init", "left"),
        failure("file", "paused", "x.test.mjs", "left"),
        failure("test", "ui", "./last.test", "alias"),
        failure("setup", "ui", "init", "setup"),
        failure("other", "ui", "last.test", "invalid"),
        stale,
        failure("file", "", "x.test.mjs", "default"),
        failure("test", "ui", "last.test", "second"),
    ];
    insert(&mut a.status, "knownFailures", failures);
    let (d, _) = Decision::wait(&a, LIMIT, || a.start + LIMIT);
    assert!(matches!(d.verdict, Verdict::None("deadline")));
    assert_eq!(d.counts, [extras + 2, 0, 0, 0]);
    let names: Vec<_> = d
        .failures
        .iter()
        .map(|(f, _)| f["check"]["fullName"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["last file", "setup", "default", "second"]);

    a.selected.files[0].state = Validity::Unknown;
    a.selected.files[0].verdict = None;
    let (d, _) = Decision::wait(&a, LIMIT, || a.start + LIMIT);
    assert!(matches!(d.verdict, Verdict::None("not-current")));
    assert_eq!(d.failures.len(), 4);
}

/// Time only Decision::classify. The CLI comparison includes startup and store reads.
#[test]
#[ignore = "manual release measurement; see rust/status-selection.py"]
fn classify_scale() {
    for (files, failures, hits, repeats) in [
        (1, 1, false, 10000),
        (100, 5, false, 1000),
        (2700, 0, false, 1000),
        (2700, 1, false, 100),
        (500, 500, true, 10),
        (2700, 45900, false, 1),
    ] {
        let mut a = current(false);
        a.selected.files = (0..files)
            .map(|i| file("", &format!("selected/f{i:05}.test.mjs")))
            .collect();
        let group = if hits { "selected" } else { "other" };
        let rows: Vec<_> = (0..failures)
            .map(|i| {
                let path = format!("{group}/f{:05}.test.mjs", i % files);
                failure("test", "", &path, &format!("case {}", i / files))
            })
            .collect();
        insert(&mut a.status, "knownFailures", rows);
        let start = Instant::now();
        for _ in 0..repeats {
            let d = std::hint::black_box(Decision::classify(&a));
            assert_eq!(d.failures.len(), if hits { failures } else { 0 });
        }
        println!(
            "classify {files} {failures} {hits} {:.3} us",
            start.elapsed().as_secs_f64() * 1e6 / f64::from(repeats)
        );
    }
}
