use super::*;

const ON: Policy = Policy {
    on_regression: true,
    deny_when_current: true,
};
fn state(result: Observed<'_>) -> State<'_> {
    State {
        result,
        validity: Validity::Current,
        summary: None,
        location: None,
        inherited: None,
    }
}
fn spend(plan: &Plan<'_>, live: &Live<'_>) -> bool {
    match plan.decide(Consumer::Available, Peek::Unavailable, Some(live)) {
        Decision::Spend { .. } => true,
        Decision::Allow(Immediate::Resume) => false,
        _ => panic!(),
    }
}
#[test]
fn every_selected_file_needs_the_entire_current_check_set_at_the_live_key() {
    let input = "/alias".into();
    let ctx = context("/repo");
    let files = [file("a.ts"), file("b.ts")];
    let a = check("a.ts");
    let b = check("b.ts");
    let extra = CheckId::File {
        project: "".into(),
        test_path: "b.ts".into(),
    };
    let first = [Observed {
        check: &a,
        outcome: Outcome::Pass,
    }];
    let first_states = [state(first[0])];
    let engine = [
        Observed {
            check: &b,
            outcome: Outcome::Fail,
        },
        Observed {
            check: &extra,
            outcome: Outcome::Skip,
        },
    ];
    let states = [state(engine[1]), state(engine[0])];
    let ask = event("Bash", "vitest run");
    let narrow = event("Bash", "vitest run a.ts");
    let verify = |other: FileEvidence<'_>, can_deny: bool| {
        let evidence = [proof(&first, &first_states), other];
        let live = snapshot(&ctx, &input, &files, &evidence);
        let request = |event| plan(Harness::ClaudeCode, event, ON, Some(live.resolved));
        assert_eq!(spend(&request(&ask), &live), can_deny);
        assert!(spend(&request(&narrow), &live));
    };
    verify(proof(&engine, &states), true);
    verify(
        FileEvidence {
            pending: true,
            ..proof(&engine, &states)
        },
        false,
    );
    verify(
        FileEvidence {
            key: None,
            ..proof(&engine, &states)
        },
        false,
    );
    for key in [None, Some("moved")] {
        verify(
            FileEvidence {
                engine_key: key,
                ..proof(&engine, &states)
            },
            false,
        );
    }
    verify(proof(&engine, &states[..1]), false);
    verify(proof(&[], &[]), false);
    verify(proof(&engine, &[state(engine[0]), state(engine[0])]), false);
    verify(
        proof(
            &[engine[0], engine[0]],
            &[state(engine[0]), state(engine[0])],
        ),
        false,
    );
    verify(proof(&engine, &[state(engine[0]), state(first[0])]), false);
    verify(
        proof(
            &engine,
            &[
                state(engine[1]),
                state(Observed {
                    check: &b,
                    outcome: Outcome::Pass,
                }),
            ],
        ),
        false,
    );
    let unknown = Observed {
        check: &b,
        outcome: Outcome::Unknown,
    };
    verify(proof(&[unknown], &[state(unknown)]), false);
    for validity in [Validity::Stale, Validity::Unknown, Validity::Pending] {
        verify(
            proof(
                &engine,
                &[
                    state(engine[1]),
                    State {
                        validity,
                        ..state(engine[0])
                    },
                ],
            ),
            false,
        );
    }
}

#[test]
fn complete_live_selection_or_no_spend_even_if_revision_did_not_change() {
    let ctx = context("/repo");
    let input = "/alias".into();
    let call = event("Bash", "npm test");
    let files = [file("a.ts")];
    let id = check("a.ts");
    let engine = [Observed {
        check: &id,
        outcome: Outcome::Pass,
    }];
    let states = [state(engine[0])];
    let evidence = [proof(&engine, &states)];
    let snapshot = || snapshot(&ctx, &input, &files, &evidence);
    let request = plan(Harness::ClaudeCode, &call, ON, Some(snapshot().resolved));
    assert!(spend(&request, &snapshot()));
    for live in [
        Live {
            complete: false,
            ..snapshot()
        },
        Live {
            fresh: false,
            ..snapshot()
        },
        Live {
            listed: false,
            ..snapshot()
        },
        Live {
            installed: false,
            ..snapshot()
        },
        Live {
            deny_when_current: false,
            ..snapshot()
        },
        Live {
            evidence: &[],
            ..snapshot()
        },
    ] {
        assert!(!spend(&request, &live));
    }
    for context in [
        context("/repo/sub"),
        Context {
            scripts: &[("test", "vitest run a.ts")],
            ..context("/repo")
        },
    ] {
        let mut live = snapshot();
        live.resolved.context = &context;
        assert!(!spend(&request, &live));
    }
    let mut live = snapshot();
    live.listing.configured = &[""];
    assert!(!spend(&request, &live));
    let other = "/other".into();
    live = snapshot();
    live.resolved.input = &other;
    assert!(!spend(&request, &live));
    assert!(matches!(
        plan(Harness::Codex, &call, ON, Some(live.resolved)),
        Plan::Resume
    ));
    assert!(matches!(
        request.decide(Consumer::Available, Peek::Unavailable, None),
        Decision::Allow(Immediate::Resume)
    ));
}

#[test]
fn ambiguous_or_incomplete_inventory_never_proves_a_selection() {
    let cmd = Command::Vitest(vec![]);
    let a = file("a.ts");
    for files in [
        &[a.clone(), a.clone()],
        &[
            a.clone(),
            TestFileRef {
                project: "web".into(),
                path: "b.ts".into(),
            },
        ],
    ] {
        let listing = Listing {
            files,
            configured: &[],
            omitted: Some(0),
            vitest_excludes: false,
            filters_from: &[],
            matching: &Ordinary,
        };
        assert!(resolve(&cmd, "/repo", &listing).is_none());
    }
}

/// Row 032-899: Vitest matches a filter from the project's root or `test.dir`, which the
/// listing does not say. It can be any folder that all of the files share.
#[test]
fn a_filter_that_selects_more_from_a_shared_folder_proves_nothing() {
    let select = |paths: &[&str], filters: &[&str]| {
        let files: Vec<_> = paths.iter().map(|p| file(p)).collect();
        let listing = Listing {
            files: &files,
            configured: &[],
            omitted: Some(0),
            vitest_excludes: false,
            filters_from: &[],
            matching: &Ordinary,
        };
        let filters = filters.iter().map(|f| f.to_string()).collect();
        resolve(&Command::Vitest(filters), "/repo", &listing)
    };
    let app = ["app/T/a.ts", "app/x/t/a.ts", "app/app.ts"];
    // From `app` these are `t/a.ts` and `t`, which other files hold too.
    assert_eq!(select(&app, &["app/T/a.ts"]), None);
    assert_eq!(select(&app, &["/repo/app/t/a.ts"]), None);
    assert_eq!(select(&app, &["./app/t"]), None);
    // From a deeper shared folder.
    assert_eq!(
        select(&["p/app/a.ts", "p/app/x/a.ts"], &["p/app/a.ts"]),
        None
    );
    // The same files from each folder.
    assert_eq!(select(&app, &["app/x/t/a.ts"]), Some(vec![1]));
    assert_eq!(select(&app, &["t/a.ts"]), Some(vec![0, 1]));
    assert_eq!(select(&app, &["app"]), Some(vec![0, 1, 2]));
    assert_eq!(select(&app, &["app/"]), Some(vec![0, 1, 2]));
    // Another filter selects the file that the first one leaves out.
    assert_eq!(select(&app, &["app/t/a.ts", "app/x"]), Some(vec![0, 1]));
    // No folder holds them all, so only the worktree can be the root.
    let two = ["app/t/a.ts", "app/x/t/a.ts", "lib/b.ts"];
    assert_eq!(select(&two, &["app/t/a.ts"]), Some(vec![0]));
    assert_eq!(
        select(&["apps/t/a.ts", "app/x/t/a.ts"], &["app/x/t/a.ts"]),
        Some(vec![1])
    );
}

/// The ten commands of row 899's review that lost a right answer, and the ones that must not get
/// the wrong one. From the folder Vitest uses, the files are the ones that Vitest runs.
#[test]
fn a_filter_selects_what_vitest_runs_from_its_own_folder() {
    const A: &str = "app/mid/app/t/a.test.mjs";
    const B: &str = "app/t/a.test.mjs";
    const C: &str = "app/t/b.test.mjs";
    const D: &str = "app/spec/c.test.mjs";
    const E: &str = "app/x/spec/c.test.mjs";
    const F: &str = "app/x/t/a.test.mjs";
    let all = [A, D, B, C, E, F];
    let files = all.map(file);
    let select = |from: &str, filters: &[&str]| {
        let from = [(String::new(), from.to_owned())];
        let listing = Listing {
            files: &files,
            configured: &[],
            omitted: Some(0),
            vitest_excludes: false,
            filters_from: &from,
            matching: &Ordinary,
        };
        let filters = filters.iter().map(|f| f.to_string()).collect();
        let found = resolve(&Command::Vitest(filters), "/repo", &listing);
        found.map(|own| own.into_iter().map(|i| all[i]).collect::<Vec<_>>())
    };
    let full = "/repo/app/t/a.test.mjs";
    for (filters, runs) in [
        (&["app/t/a.test.mjs"][..], &[A, B][..]),
        (&["./app/t/a.test.mjs"], &[A, B]),
        (&[full], &[A, B]),
        (&["app/t"], &[A, B, C]),
        (&["app/t", "app/x"], &[A, B, C, E, F]),
        (
            &["app/t/b.test.mjs", "./app/t/a.test.mjs", "c.test.mjs"],
            &[A, D, B, C, E],
        ),
        (&[full, "app/t"], &[A, B, C]),
    ] {
        assert_eq!(select("", filters), Some(runs.to_vec()), "{filters:?}");
    }
    // `test.dir` or the root is `app`: these are `t/a.test.mjs` and `t` there.
    for filter in ["app/t/a.test.mjs", "./app/t/a.test.mjs", full] {
        assert_eq!(select("app", &[filter]), Some(vec![A, B, F]), "{filter}");
    }
    assert_eq!(select("app", &["app/t"]), Some(vec![A, B, C, F]));
    for folder in ["app", "app/", "/repo/app"] {
        assert_eq!(select("app", &[folder]), Some(all.to_vec()), "{folder}");
    }
    assert_eq!(select("app", &["app/none"]), None);
}

#[test]
fn edit_peek_and_ordinary_calls_have_different_immediate_effects() {
    let edit = event("apply_patch", "vitest run");
    let ask = plan(Harness::Codex, &edit, ON, None);
    assert!(matches!(
        ask.decide(Consumer::Spent, Peek::Silent, None),
        Decision::Allow(Immediate::SilentPeek)
    ));
    assert!(matches!(
        ask.decide(Consumer::Spent, Peek::Unavailable, None),
        Decision::Allow(Immediate::Resume)
    ));
    let delta = DELTA.into();
    assert!(matches!(
        ask.decide(Consumer::Spent, Peek::PassToFail(&delta), None),
        Decision::HoldPeek { .. }
    ));
    assert!(matches!(
        ask.decide(Consumer::Unregistered, Peek::PassToFail(&delta), None),
        Decision::Allow(Immediate::None)
    ));
    assert!(matches!(
        plan(Harness::ClaudeCode, &edit, ON, None),
        Plan::Resume
    ));
    assert!(matches!(
        plan(Harness::Pi, &event("bash", "ls"), ON, None),
        Plan::Skip
    ));
}
