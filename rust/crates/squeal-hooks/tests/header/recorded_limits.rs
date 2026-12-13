use super::*;

#[test]
fn exact_utf16_limits_protect_the_head_and_omission_disclosure() {
    let h = RecordedHeader::decode(&manual("a", 1)).unwrap();
    let d = Display {
        command: &"sq".into(),
        zone: &UTC,
    };
    let worktree = "w".into();
    let mut r = report(&h, &[], &worktree);
    let code = J::from_utf16(vec![0xd800, 0x20, 0xd83c, 0xdf0e]);
    r.code = Some(&code);
    let head = r.render_complete(&d, 1000).unwrap();
    let size = head.len_utf16();
    assert_eq!(head.slice(size - 4, size), code);
    assert_eq!(head, r.render_complete(&d, size).unwrap());
    assert!(matches!(
        r.render(&d, size - 1),
        Err(RenderError::Incomplete)
    ));
    let known = failures(21);
    let r = RecordedRegistration { known: &known, ..r };
    let disclosure = r.render_complete(&d, 500).unwrap();
    let size = disclosure.len_utf16();
    assert!(disclosure.to_string_lossy().contains(
        "Not shown: 21 more known failures (21 tests). `sq status` lists every known failure."
    ));
    assert_eq!(disclosure, r.render_complete(&d, size).unwrap());
    assert!(matches!(
        r.render_complete(&d, size - 1),
        Err(RenderError::Incomplete)
    ));
}

#[test]
fn installation_and_side_advice_precede_failure_locations_without_rewriting_inputs() {
    let raw = parse(r#"{
        "revision":9,"awaitingInstall":true,"missingInstalls":["app"],"installCommand":"pnpm install",
        "testFileCounts":{"current":1,"pending":0,"stale":0,"unknown":0},
        "optimizerOff":"optimizer off","changedPaths":["ignored","src/x"],"ignoredPaths":["ignored"]
    }"#).unwrap();
    let h = RecordedHeader::decode(&raw).unwrap();
    let known = [Failure::decode(&parse(r#"{
        "check":{"kind":"file","project":"","testPath":"current.ts"},
        "summary":"run on the files as they are now","observedAt":4,"validity":"current",
        "location":{"path":"src/x","line":1,"column":3},"testFileFrame":{"path":"current.ts","line":5},
        "changesInClosure":["src/x"]
    }"#).unwrap(),"known").unwrap()];
    let d = Display {
        command: &"sq".into(),
        zone: &UTC,
    };
    let worktree = "w".into();
    let r = RecordedRegistration {
        code: Some(&"Complexity: 2 functions".into()),
        lint: Some(&"Lint: one finding".into()),
        ignored_config: &["Not applied: a".into()],
        ..report(&h, &known, &worktree)
    };
    let t = r.render_complete(&d, 2000).unwrap();
    let text = t.as_str().unwrap();
    assert!(text.contains("(changed git-ignored ignored, src/x)"));
    assert!(text.contains("Run `pnpm install` to install them"));
    assert!(text.contains("optimizer off\nComplexity: 2 functions\nLint: one finding\nNot applied: a\n\nFAIL  current.ts (file-level)\n      run on the files as they are now\n      at src/x:1:3, called from current.ts:5\n      observed at revision 4"));
    assert!(
        text.contains("its imports include files changed here since this session started: src/x")
    );
    let status = r.status(&d).unwrap();
    assert!(!status.as_str().unwrap().contains("optimizer off"));
}

#[test]
fn invalid_recorded_counts_do_not_suppress_a_remedy_or_invent_observations() {
    let counts = object! {"current"=>0,"pending"=>1,"stale"=>0,"unknown"=>0};
    let lane = |n: i64, at: Option<i64>| {
        object! {
            "testFiles"=>1,"current"=>1,"currentAt"=>at,"notRun"=>0,"pending"=>n,"activity"=>Value::Null
        }
    };
    for invalid in [lane(1, Some(8)), lane(0, None), lane(0, Some(10))] {
        let raw = object! {"revision"=>9,"testFileCounts"=>counts.clone(),"slowTier"=>invalid};
        assert!(Header::decode(&raw, false).is_err());
        assert!(RecordedHeader::decode(&raw).is_err());
    }
    let raw = object! {"revision"=>9,"testFileCounts"=>counts,"groupTiers"=>array![group("g",1)]};
    assert!(Header::decode(&raw, false).is_err());
    for bad in [-1., 1.5, f64::INFINITY] {
        let raw = object! {"revision"=>9,"testFileCounts"=>object!{"current"=>bad,"pending"=>1,"stale"=>0,"unknown"=>0}};
        assert!(RecordedHeader::decode(&raw).is_err());
    }
}

#[test]
fn a_later_failure_is_not_part_of_the_registration() {
    let h = RecordedHeader::decode(&manual("a", 1)).unwrap();
    let d = Display {
        command: &"sq".into(),
        zone: &UTC,
    };
    let worktree = "w".into();
    let mut known = failures(1);
    known[0].observed_at = 8.;
    let r = report(&h, &known, &worktree);
    assert!(matches!(
        r.render_complete(&d, MESSAGE_CAP),
        Err(RenderError::Incomplete)
    ));
    assert!(matches!(r.status(&d), Err(RenderError::Incomplete)));
}
