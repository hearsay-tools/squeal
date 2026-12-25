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
    let brief = r.render(&d, size - 1).unwrap();
    assert_eq!(brief.slice(brief.len_utf16() - 4, brief.len_utf16()), code);
    assert!(brief.to_string_lossy().contains("workspace not confirmed"));
    let size = brief.len_utf16();
    assert_eq!(brief, r.render(&d, size).unwrap());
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
    let brief = r.render_complete(&d, size - 1).unwrap();
    assert!(brief.to_string_lossy().ends_with(
        "Omitted failures: 21 (21 tests). See `sq status`.\n\nFull output: sq why 'x.ts > case0'"
    ));
    let size = brief.len_utf16();
    assert_eq!(brief, r.render_complete(&d, size).unwrap());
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
    for room in [0, MESSAGE_CAP] {
        assert!(matches!(
            r.render_first_stop(&d, room),
            Err(RenderError::Incomplete)
        ));
    }
}

#[test]
fn ordinary_fresh_output_matches_ts_but_a_cut_group_command_cannot_pay() {
    let d = Display {
        command: &"sq".into(),
        zone: &UTC,
    };
    let known = failures(1);
    for n in [3, 5000] {
        let name = "g".repeat(n);
        let h = Header::decode(
            &object! {
                "revision"=>7,"groupTiers"=>array![group("suite",1),group(&name,0)],
                "testFileCounts"=>object!{"current"=>1,"pending"=>0,"stale"=>0,"unknown"=>1}
            },
            true,
        )
        .unwrap();
        let r = Registration {
            header: &h,
            known: &known,
            more: Default::default(),
            worktree: &"w".into(),
            now: 90000.,
            code: None,
            lint: None,
            ignored_config: &[],
        };
        let preview = r.render(&d, MESSAGE_CAP).unwrap();
        let admitted = r.render_complete(&d, MESSAGE_CAP).unwrap();
        let remedy = format!("`sq run {name} --wait 60000`");
        assert!(admitted.as_str().unwrap().contains(&remedy));
        if n == 3 {
            assert_eq!(preview, admitted);
        } else {
            assert_eq!(preview.len_utf16(), MESSAGE_CAP);
            let cut = preview.as_str().unwrap();
            assert!(!cut.contains(&remedy));
            assert!(!cut.contains("FAIL  "));
            assert!(cut.ends_with("...\n\nFull output: sq why 'x.ts > case0'"));
        }
    }
}

#[test]
fn an_oversize_first_why_or_side_warning_is_not_replaced_by_status() {
    let d = Display {
        command: &"sq".into(),
        zone: &UTC,
    };
    let h = RecordedHeader::decode(&manual("suite", 1)).unwrap();
    let mut known = failures(1);
    let worktree = "w".into();
    let lint = J::from(format!("Lint off: {}", "x".repeat(8000)));
    let r = RecordedRegistration {
        lint: Some(&lint),
        ..report(&h, &known, &worktree)
    };
    assert!(matches!(
        r.render_complete(&d, 8000),
        Err(RenderError::Incomplete)
    ));
    known[0].check = squeal_text::check::CheckId::File {
        project: "".into(),
        test_path: "x".repeat(8000).into(),
    };
    let r = report(&h, &known, &worktree);
    assert!(matches!(
        r.render_complete(&d, 8000),
        Err(RenderError::Incomplete)
    ));
    let text = r.render_complete(&d, MESSAGE_CAP).unwrap();
    assert!(text.as_str().unwrap().ends_with(&format!(
        "Full output: sq why '{} (file-level)'",
        "x".repeat(8000)
    )));
    assert!(
        text.as_str()
            .unwrap()
            .contains("Not shown: 1 more known failure (1 test file that did not load)")
    );
}

#[test]
fn first_stop_uses_only_the_validated_recorded_view_even_with_no_host_room() {
    let d = Display {
        command: &"sq".into(),
        zone: &UTC,
    };
    let known = failures(1);
    let worktree = "w".into();
    let name = "w".repeat(8000);
    let h = RecordedHeader::decode(&manual(&name, 0)).unwrap();
    let r = report(&h, &known, &worktree);
    let complete = r.render_complete(&d, MESSAGE_CAP).unwrap();
    assert_eq!(r.render_first_stop(&d, MESSAGE_CAP).unwrap(), complete);
    assert!(
        complete
            .as_str()
            .unwrap()
            .contains(&format!("`sq run {name} --wait 60000`"))
    );
    assert!(matches!(r.render(&d, 8000), Err(RenderError::Incomplete)));
    let preview = r.render_first_stop(&d, 8000).unwrap();
    assert_eq!(preview, r.render_first_stop(&d, 0).unwrap());
    assert_eq!(preview.len_utf16(), MESSAGE_CAP);
    let text = preview.as_str().unwrap();
    assert!(text.starts_with(
        "SQUEAL · registered at revision 7\nRecorded at revision 7; workspace not confirmed."
    ));
    assert!(text.contains("0 of 1 test file matched recorded inputs"));
    assert!(text.contains("Recorded tiers:") && text.contains(&name));
    assert!(text.ends_with("...\n\nFull output: sq why 'x.ts > case0'"));
    assert!(!text.contains("Not shown") && !text.contains("FAIL  "));
}

#[test]
fn irreducible_manual_groups_use_the_ts_preview_not_the_reduced_host_room() {
    let d = Display {
        command: &"squeal".into(),
        zone: &UTC,
    };
    let mut known = failures(1);
    known[0].check = squeal_text::check::CheckId::Test {
        project: "".into(),
        test_path: "src/math.test.ts".into(),
        full_name: "math > adds".into(),
    };
    for count in [1, 100] {
        let mut tiers = vec![group("suite", 1)];
        let name = "w".repeat(8000);
        for i in 0..count {
            let label = if count == 1 {
                name.clone()
            } else {
                format!("g{i:03}{}", "x".repeat(76))
            };
            tiers.push(group(&label, 0));
        }
        let h = Header::decode(&object! {
            "revision"=>7,"changedPaths"=>array!["src/math.ts"], "groupTiers"=>Value::Array(tiers),
            "testFileCounts"=>object!{"current"=>1,"pending"=>0,"stale"=>0,"unknown"=>count}
        }, true).unwrap();
        let r = Registration {
            header: &h,
            known: &known,
            more: Default::default(),
            worktree: &"w".into(),
            now: 90000.,
            code: None,
            lint: None,
            ignored_config: &[],
        };
        assert!(matches!(
            r.render_complete(&d, 8000),
            Err(RenderError::Incomplete)
        ));
        let preview = r.render_first_stop(&d, 8000).unwrap();
        assert_eq!(preview, r.render(&d, MESSAGE_CAP).unwrap());
        assert_eq!(preview.len_utf16(), MESSAGE_CAP);
        let text = preview.as_str().unwrap();
        assert!(text.ends_with("...\n\nFull output: squeal why 'src/math.test.ts > math > adds'"));
        assert!(!text.contains("FAIL  ") && !text.contains("Not shown"));
        if count == 1 {
            assert!(text.contains(&format!("squeal run {}...", "w".repeat(1661))));
        } else {
            assert_eq!(text.matches("--wait 60000`").count(), 33);
            assert!(text.contains("\ng033"));
        }
    }
}
