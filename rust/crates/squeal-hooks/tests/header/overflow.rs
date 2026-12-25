use super::*;

#[test]
fn first_stop_fits_the_open_manual_action_and_both_sides_before_failures() {
    let d = Display {
        command: &"sq".into(),
        zone: &UTC,
    };
    let code = J::from(format!("Complexity: {}", "x".repeat(40)));
    let lint = J::from("Lint: one finding; `sq lint`");
    let worktree = "w".into();
    let known = failures(1);
    for n in [4595, 5000] {
        let name = "w".repeat(n);
        // Match 169's 9,978-unit disclosure before adding the 53-unit Code line.
        let note = format!("Optimizer off: {}", "x".repeat(239));
        let raw = object! {
            "optimizerOff"=>note,
            "revision"=>7, "groupTiers"=>array![group("suite",1), group(&name,0)],
            "testFileCounts"=>object!{"current"=>1,"pending"=>0,"unknown"=>1,"stale"=>0}
        };
        let fresh = Header::decode(&raw, true).unwrap();
        let recorded = RecordedHeader::decode(&raw).unwrap();
        if n == 4595 {
            let bare = report(&recorded, &known, &worktree)
                .render_complete(&d, MESSAGE_CAP)
                .unwrap();
            assert_eq!(bare.len_utf16(), 9978);
            assert!(
                bare.as_str()
                    .unwrap()
                    .contains("Not shown: 1 more known failure")
            );
            assert_eq!(code.len_utf16() + 1, 53);
        }
        let warning = J::from(format!("Not applied: {}", "a".repeat(160)));
        let live = Registration {
            header: &fresh,
            known: &known,
            more: Default::default(),
            worktree: &worktree,
            now: 90000.,
            code: Some(&code),
            lint: Some(&lint),
            ignored_config: &[warning],
        };
        let saved = RecordedRegistration {
            code: Some(&code),
            lint: Some(&lint),
            ..report(&recorded, &known, &worktree)
        };
        for max in [8000, MESSAGE_CAP] {
            for (recorded, text) in [
                (true, saved.render_complete(&d, max)),
                (false, live.render_complete(&d, max)),
            ] {
                let text = text.unwrap();
                assert!(text.len_utf16() <= max);
                let s = text.as_str().unwrap();
                assert_eq!(s.contains("workspace not confirmed"), recorded);
                assert_eq!(s.contains("matched recorded inputs"), recorded);
                assert!(!s.contains("suite"));
                let mut rest = s;
                for part in [
                    "Known failures: 1 (1 test); 1 of 2 test files",
                    "`sq status` counts the rest",
                    "1 not run at revision 7",
                    &format!("`sq run {name} --wait 60000`"),
                    code.as_str().unwrap(),
                    lint.as_str().unwrap(),
                    "FAIL  x.ts > case0",
                    "Full output: sq why 'x.ts > case0'",
                ] {
                    rest = rest
                        .split_once(part)
                        .unwrap_or_else(|| panic!("missing or out of order: {part}"))
                        .1;
                }
            }
        }
    }
}

#[test]
fn pending_paths_and_stop_wait_stay_distinct_from_unqueued_files() {
    let name = "w".repeat(5000);
    let pending = object! {
        "name"=>name.clone(), "at"=>"manual", "quietMs"=>0, "after"=>array![],
        "testFiles"=>4, "current"=>2, "currentAt"=>4,"currentUpTo"=>6,
        "notRun"=>1, "pending"=>1, "activity"=>Value::Null,
        "pendingOutside"=>array!["src/a.ts"], "stopWaitMs"=>60000
    };
    let h = RecordedHeader::decode(&object! {
        "revision"=>7,"groupTiers"=>array![pending],
        "testFileCounts"=>object!{"current"=>2,"pending"=>1,"stale"=>0,"unknown"=>1}
    })
    .unwrap();
    let d = Display {
        command: &"'/bin/a b'".into(),
        zone: &UTC,
    };
    let text = report(&h, &[], &"w".into())
        .render_complete(&d, 8000)
        .unwrap();
    let text = text.as_str().unwrap();
    assert!(text.contains("4 test files; 2 current at revisions 4 to 6; 1 pending (src/a.ts), waiting for a request; 1 not run at revision 7 (not queued); Stop waits up to 1 min"));
    assert!(text.contains(&format!(
        "`'/bin/a b' run {name} --wait 60000` runs them now and waits for their results"
    )));
    assert_eq!(text.matches(&name).count(), 1);
    assert!(h.group_mark().unwrap().ends_with("\"waiting\"]]"));
}

#[test]
fn distinct_group_commands_are_all_or_nothing_in_the_original_order() {
    let d = Display {
        command: &"sq".into(),
        zone: &UTC,
    };
    let worktree = "w".into();
    let known = failures(21);
    for count in [65, 500] {
        let groups = (0..count)
            .rev()
            .map(|n| group(&format!("g{n}"), 0))
            .collect();
        let h = RecordedHeader::decode(&object! {
            "revision"=>7,"groupTiers"=>Value::Array(groups),
            "testFileCounts"=>object!{"current"=>1,"pending"=>0,"stale"=>count,"unknown"=>0}
        })
        .unwrap();
        let r = report(&h, &known, &worktree);
        let result = r.render_complete(&d, 8000);
        if count == 500 {
            assert!(matches!(result, Err(RenderError::Incomplete)));
            continue;
        }
        let text = result.unwrap();
        assert!(text.len_utf16() <= 8000);
        let mut rest = text.as_str().unwrap();
        assert_eq!(
            rest.matches("1 not run at revision 7").count(),
            count as usize
        );
        for n in (0..count).rev() {
            rest = rest
                .split_once(&format!("`sq run g{n} --wait 60000`"))
                .unwrap()
                .1;
        }
        let shown = rest.matches("FAIL  ").count();
        assert!(shown < 21);
        assert!(rest.contains(&format!(
            "Not shown: {} more known failures ({} tests). `sq status` lists every known failure.",
            21 - shown,
            21 - shown
        )));
        assert!(rest.ends_with("Full output: sq why 'x.ts > case0'"));
    }
}

#[test]
fn primer_and_exact_why_word_survive_astral_name_and_summary_overflow() {
    use squeal_hooks::Harness;
    let d = Display {
        command: &"'/bin/a b'".into(),
        zone: &UTC,
    };
    let mut known = failures(1);
    let full = format!("{}🌍'last", "x".repeat(290));
    let summary = format!("{}🌍end", "b".repeat(296));
    known[0].summary = summary.clone().into();
    known[0].check = squeal_text::check::CheckId::Test {
        project: "".into(),
        test_path: "x.ts".into(),
        full_name: full.clone().into(),
    };
    let name = "🌍".repeat(2500);
    let h = RecordedHeader::decode(&manual(&name, 0)).unwrap();
    let worktree = "w".into();
    let r = report(&h, &known, &worktree);
    for (host, cap) in [(Harness::Codex, 8000), (Harness::ClaudeCode, MESSAGE_CAP)] {
        let text = with_tail(host, d.command, true, |max| {
            r.render_complete(&d, max - (MESSAGE_CAP - cap))
        })
        .unwrap();
        assert!(text.len_utf16() <= cap);
        let s = text.as_str().unwrap();
        assert!(s.contains(&format!("`'/bin/a b' run {name} --wait 60000`")));
        assert!(s.contains(&format!("FAIL  x.ts > {full}\n      {summary}")));
        assert!(s.contains(&format!(
            "Full output: '/bin/a b' why 'x.ts > {}🌍'\\''last'",
            "x".repeat(290)
        )));
        assert!(s.ends_with(primer(host, d.command).as_str().unwrap()));
    }
}

#[test]
fn long_command_cannot_clip_the_omission_pointer_even_beyond_the_usual_reserve() {
    let command = format!("'/bin/{} b'", "c".repeat(800));
    let d = Display {
        command: &command.clone().into(),
        zone: &UTC,
    };
    let h = RecordedHeader::decode(&manual("a", 1)).unwrap();
    let known = failures(21);
    let worktree = "w".into();
    let r = report(&h, &known, &worktree);
    let text = r.render_complete(&d, 2100).unwrap();
    let expected = format!(
        "Not shown: 21 more known failures (21 tests). `{command} status` lists every known failure.\n\nFull output: {command} why 'x.ts > case0'"
    );
    assert!(text.as_str().unwrap().ends_with(&expected));
    assert_eq!(text, r.render_complete(&d, text.len_utf16()).unwrap());
    let text = r.render_complete(&d, text.len_utf16() - 1).unwrap();
    assert!(text.as_str().unwrap().ends_with(&format!(
        "Omitted failures: 21 (21 tests). See `{command} status`.\n\nFull output: {command} why 'x.ts > case0'"
    )));
    assert_eq!(text, r.render_complete(&d, text.len_utf16()).unwrap());
    assert!(matches!(
        r.render_complete(&d, text.len_utf16() - 1),
        Err(RenderError::Incomplete)
    ));
}

#[test]
fn exact_host_cuts_count_the_name_and_whole_disclosure_in_utf16_units() {
    let d = Display {
        command: &"sq".into(),
        zone: &UTC,
    };
    let known = failures(1);
    let worktree = "w".into();
    for (cap, limit) in [(8000, 7484), (MESSAGE_CAP, 9484)] {
        let render = |n: usize| {
            let name = format!("{}{}", "🌍".repeat(n / 2), "w".repeat(n % 2));
            let h = RecordedHeader::decode(&object! {
                "revision"=>7,"groupTiers"=>array![group("suite",1),group(&name,0)],
                "testFileCounts"=>object!{"current"=>1,"pending"=>0,"stale"=>0,"unknown"=>1}
            })
            .unwrap();
            report(&h, &known, &worktree).render_complete(&d, cap)
        };
        let text = render(limit).unwrap();
        assert_eq!(text.len_utf16(), cap);
        assert!(text.as_str().unwrap().ends_with("Not shown: 1 more known failure (1 test). `sq status` lists every known failure.\n\nFull output: sq why 'x.ts > case0'"));
        assert_eq!(render(limit + 1).unwrap().len_utf16(), limit + 1 + 305);
        let limit = cap - 305;
        let text = render(limit).unwrap();
        assert_eq!(text.len_utf16(), cap);
        assert!(text.as_str().unwrap().ends_with("Omitted failures: 1 (1 test).\n\nSee `sq status`.\n\nFull output: sq why 'x.ts > case0'"));
        assert!(matches!(render(limit + 1), Err(RenderError::Incomplete)));
    }
}

#[test]
fn full_failure_detail_can_fit_where_even_the_status_pointer_cannot() {
    let command = J::from(format!("'/bin/{} b'", "c".repeat(800)));
    let d = Display {
        command: &command,
        zone: &UTC,
    };
    let h = RecordedHeader::decode(&manual("a", 1)).unwrap();
    let mut known = failures(2);
    for f in &mut known {
        f.summary = "bad".into();
        f.recorded_unknown = false;
    }
    let text = report(&h, &known, &"w".into())
        .render_complete(&d, 1300)
        .unwrap();
    assert!(text.len_utf16() <= 1300);
    assert_eq!(text.as_str().unwrap().matches("FAIL  ").count(), 2);
}

#[test]
fn an_automatic_wait_and_its_command_also_share_one_long_name() {
    let name = "g".repeat(5000);
    let pending = object! {
        "name"=>name.clone(), "at"=>"commit", "quietMs"=>0, "after"=>array![],
        "testFiles"=>1, "current"=>0, "currentAt"=>Value::Null,
        "notRun"=>0, "pending"=>1, "activity"=>Value::Null
    };
    let h = RecordedHeader::decode(&object! {
        "revision"=>7,"groupTiers"=>array![pending],
        "testFileCounts"=>object!{"current"=>0,"pending"=>1,"stale"=>0,"unknown"=>0}
    })
    .unwrap();
    let d = Display {
        command: &"sq".into(),
        zone: &UTC,
    };
    let text = report(&h, &[], &"w".into())
        .render_complete(&d, 8000)
        .unwrap();
    let text = text.as_str().unwrap();
    assert!(text.contains("1 pending, waiting for a commit"));
    assert!(text.contains(&format!("`sq run {name} --wait 60000`")));
}
