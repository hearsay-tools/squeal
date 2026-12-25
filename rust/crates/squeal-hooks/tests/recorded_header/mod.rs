use squeal_hooks::header::*;
use squeal_json::{JsString as J, Value, array, object, parse};
use squeal_text::{decode::list, zone::UTC};

#[path = "../header/compact.rs"]
mod compact;
#[path = "../header/recorded_limits.rs"]
mod limits;
mod more;
#[path = "../header/overflow.rs"]
mod overflow;

fn report<'a>(
    header: &'a RecordedHeader,
    known: &'a [Failure],
    worktree: &'a J,
) -> RecordedRegistration<'a> {
    RecordedRegistration {
        header,
        known,
        more: Default::default(),
        worktree,
        now: 90000.,
        code: None,
        lint: None,
        ignored_config: &[],
    }
}

#[test]
fn a_match_at_registration_is_not_a_workspace_claim() {
    let raw = object! {"revision"=>9,"testFileCounts"=>object!{"current"=>1,"pending"=>0,"stale"=>0,"unknown"=>0}};
    assert!(Header::decode(&raw, false).is_err());
    let h = RecordedHeader::decode(&raw).unwrap();
    let d = Display {
        command: &"squeal".into(),
        zone: &UTC,
    };
    let text = report(&h, &[], &"w".into())
        .render_complete(&d, 4000)
        .unwrap();
    assert_eq!(
        text,
        J::from(
            "SQUEAL · registered at revision 9\nRecorded at revision 9; workspace not confirmed.\nKnown failures: 0; 1 of 1 test file matched recorded inputs."
        )
    );
}

fn failures(n: usize) -> Vec<Failure> {
    (0..n)
        .map(|i| {
            let check = object! {
                "kind"=>"test", "project"=>"", "testPath"=>"x.ts", "fullName"=>format!("case{i}")
            };
            let raw = object! {
                "check"=>check, "validity"=>"current", "observedAt"=>7,
                "summary"=>"x".repeat(300), "location"=>Value::Null, "recordedUnknown"=>true
            };
            Failure::decode(&raw, "failure").unwrap()
        })
        .collect()
}

fn group(name: &str, current: i64) -> Value {
    object! {
        "name"=>name, "at"=>"manual", "quietMs"=>0, "after"=>array![],
        "testFiles"=>1, "current"=>current, "currentAt"=>(current > 0).then_some(7),
        "notRun"=>1-current, "pending"=>0, "activity"=>Value::Null
    }
}

fn manual(name: &str, current: i64) -> Value {
    let counts = object! {"current"=>current,"pending"=>0,"stale"=>1-current,"unknown"=>0};
    object! {"revision"=>7, "testFileCounts"=>counts, "groupTiers"=>array![group(name, current)]}
}

#[test]
fn a_closed_manual_group_does_not_spend_the_budget_or_hide_failures() {
    let name = "w".repeat(5000);
    let raw = manual(&name, 1);
    let h = RecordedHeader::decode(&raw).unwrap();
    let d = Display {
        command: &"squeal".into(),
        zone: &UTC,
    };
    let worktree = "w".into();
    let known = failures(21);
    assert_eq!(h.group_mark(), Some(format!(r#"[["{name}","current"]]"#)));
    for n in [0, 1, 21] {
        let r = report(&h, &known[..n], &worktree);
        let text = r.render_complete(&d, MESSAGE_CAP).unwrap();
        assert!(text.len_utf16() <= MESSAGE_CAP);
        let text = text.as_str().unwrap();
        assert!(!text.contains(&name));
        assert!(!text.contains("not run"));
        assert!(text.contains(&format!("Known failures: {n}")));
        assert_eq!(text.matches("FAIL  ").count(), n);
        assert_eq!(text.matches("observed at revision 7").count(), n);
    }
    let r = report(&h, &known, &worktree);
    let status = r.status(&d).unwrap();
    assert!(
        status
            .as_str()
            .unwrap()
            .contains("x.ts > case4 and 16 more; `squeal status` lists every one")
    );
    let limited = r.render_complete(&d, 8000).unwrap();
    let shown = limited.as_str().unwrap().matches("FAIL  ").count();
    assert!(shown < 21 && shown > 0);
    assert!(limited.as_str().unwrap().contains(&format!(
        "Not shown: {} more known failures ({} tests). `squeal status` lists every known failure.",
        21 - shown,
        21 - shown
    )));
    assert!(
        limited
            .as_str()
            .unwrap()
            .ends_with("Full output: squeal why 'x.ts > case0'")
    );
    let open = RecordedHeader::decode(&manual(&name, 0)).unwrap();
    assert_ne!(open.group_mark(), h.group_mark());
    let r = report(&open, &known[..1], &worktree);
    assert!(matches!(
        r.render_complete(&d, name.len()),
        Err(RenderError::Incomplete)
    ));
    let text = r.render_complete(&d, MESSAGE_CAP).unwrap();
    let text = text.as_str().unwrap();
    assert!(text.contains("1 not run at revision 7"));
    assert_eq!(text.matches(&name).count(), 1);
    assert!(text.contains(&format!("`squeal run {name} --wait 60000`")));
    assert!(text.contains("FAIL  x.ts > case0"));
    assert!(text.ends_with("Full output: squeal why 'x.ts > case0'"));
}

#[test]
fn missing_or_demoted_data_is_not_a_recorded_match() {
    assert!(RecordedHeader::decode(&Value::Null).is_err());
    assert!(RecordedHeader::decode(&object! {"revision"=>7}).is_err());
    let raw = manual("old", 0);
    let d = Display {
        command: &"squeal".into(),
        zone: &UTC,
    };
    let old = Header::decode(&raw, false).unwrap();
    assert!(known_lines(&old, &failures(1), d.command, false).is_err());
    let h = RecordedHeader::decode(&raw).unwrap();
    let mut unclassified = failures(1);
    unclassified[0].validity = squeal_hooks::news::Validity::Unknown;
    let text = report(&h, &unclassified, &"w".into())
        .render(&d, MESSAGE_CAP)
        .unwrap();
    let text = text.as_str().unwrap();
    assert!(!text.contains("1 stale"));
    assert!(text.contains("unknown, observed at revision 7"));
    assert!(text.contains("`squeal run old --wait 60000`"));
}

fn mixed_vector() -> Value {
    include_str!("../../../../../test/contracts/hooks-header/vectors.jsonl")
        .lines()
        .map(|line| parse(line).unwrap())
        .find(|r| r["kind"] == "header" && r["header"].get("groupTiers").is_some())
        .unwrap()
}

#[test]
fn mixed_registration_keeps_ts_tier_order_origins_advice_and_failure_details() {
    let row = mixed_vector();
    let h = RecordedHeader::decode(&row["header"]).unwrap();
    let known = list(&row["known"], "known", Failure::decode).unwrap();
    let d = Display {
        command: row["command"].as_js_str().unwrap(),
        zone: &UTC,
    };
    let worktree = "w".into();
    let r = report(&h, &known, &worktree);
    let text = r.render_complete(&d, MESSAGE_CAP).unwrap();
    let text = text.as_str().unwrap();
    let ts = row["expected"]["registration"].as_str().unwrap();
    assert_eq!(
        h.group_mark().as_deref(),
        row["expected"]["groups"].as_str()
    );
    assert_eq!(h.slow_mark().as_deref(), row["expected"]["slow"].as_str());
    assert!(text.contains("Known failures: 6 (4 tests, 1 test file that did not load, 1 global setup); 1 of 5 test files matched recorded inputs, and `'/bin/sq one' status` counts the rest."));
    assert!(text.contains("Earlier failures: 1 pending rerun, 1 stale"));
    assert_eq!(text.matches("observed at revision 6").count(), 8);
    assert!(text.contains("pending, observed at revision 6"));
    assert!(text.contains("stale, observed at revision 6"));
    let tiers = ts
        .split_once("Slow tier: ")
        .unwrap()
        .1
        .split_once("\n\n")
        .unwrap()
        .0;
    assert!(text.contains(&format!("Slow tier: {tiers}\n\nFAIL  ")));
    for (i, section) in ts.split("\n\n").skip(1).enumerate() {
        if i < known.len() && known[i].validity == squeal_hooks::news::Validity::Current {
            let (start, detail) = section.split_once("\n      Recorded").unwrap();
            assert!(text.contains(&format!(
                "{start}\n      observed at revision 6. Recorded{detail}"
            )));
        } else {
            assert!(text.contains(section));
        }
    }
}

#[test]
fn unlisted_is_not_zero_or_a_denial_of_recorded_evidence() {
    let h = RecordedHeader::decode(&object! {"revision"=>9,"testFilesListed"=>false}).unwrap();
    let d = Display {
        command: &"sq".into(),
        zone: &UTC,
    };
    for n in [0, 1] {
        let t = report(&h, &failures(n), &"w".into())
            .render_complete(&d, 1000)
            .unwrap();
        let text = t.as_str().unwrap();
        assert!(text.contains("`sq status --wait 60000 <path>...`"));
        assert!(!text.contains("Known failures: 0"));
        assert_eq!(text.contains("has no results"), n == 0);
        assert_eq!(text.contains("FAIL  x.ts"), n == 1);
    }
}

#[test]
fn partial_groups_keep_their_own_wait_paths_and_observation_ranges() {
    let raw = parse(r#"{
        "revision":9,"runnerPartPending":true,"listingRunners":["Vitest","pytest"],
        "testFileCounts":{"current":3,"pending":2,"stale":0,"unknown":0},
        "slowTier":{"testFiles":2,"current":2,"currentAt":3,"currentUpTo":6,"pending":0,"notRun":0,"activity":null},
        "groupTiers":[{"name":"web","at":"manual","quietMs":0,"after":[],"testFiles":3,
            "current":1,"currentAt":5,"pending":2,"requested":1,"notRun":0,"activity":null,
            "pendingOutside":["current at revision 5"]}]
    }"#).unwrap();
    let h = RecordedHeader::decode(&raw).unwrap();
    assert_eq!(h.slow_mark().as_deref(), Some("[2,2,0,0,3,6]"));
    assert_eq!(h.group_mark().as_deref(), Some(r#"[["web","queued"]]"#));
    let d = Display {
        command: &"sq".into(),
        zone: &UTC,
    };
    let t = report(&h, &[], &"w".into())
        .render_complete(&d, 1000)
        .unwrap();
    let text = t.as_str().unwrap();
    assert!(text.contains("Vitest and pytest have not yet listed the test files of revision 9, so new test files are not counted."));
    assert!(text.contains("3 of 5 test files matched recorded inputs"));
    assert!(text.contains("workspace not confirmed"));
    assert!(text.contains("Recorded tiers:"));
    assert!(text.contains("2 current at revisions 3 to 6"));
    assert!(!text.contains("run --slow"));
    assert!(text.contains(
        "1 queued by a request (`sq status --at <commit> --run` or `sq run web <path>...`)"
    ));
    assert!(text.contains("1 pending (current at revision 5), waiting for `sq run web`"));
    assert!(text.contains("`sq run web --wait 60000`"));
    assert!(!text.contains("not run"));
}
