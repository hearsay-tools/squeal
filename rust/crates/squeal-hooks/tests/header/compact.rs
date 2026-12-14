use super::*;

const CODE: &str = "Complexity: 0 functions over 20; sq code lists them.";

fn fixture(name: &str) -> Value {
    object! {
        "revision"=>7,"groupTiers"=>array![group("suite",1),group(name,0)],
        "testFileCounts"=>object!{"current"=>1,"pending"=>0,"stale"=>0,"unknown"=>1}
    }
}

#[test]
fn first_answer_after_full_suite_policy_and_code() {
    let d = Display {
        command: &"sq".into(),
        zone: &UTC,
    };
    let known = failures(1);
    let worktree = "w".into();
    let code = J::from(CODE);
    assert_eq!(code.len_utf16() + 1, 53);
    for (side, shift) in [(None, 0), (Some(&code), 53)] {
        for n in [7328, 7329, 7484, 7538, 7539, 7540] {
            let name = "w".repeat(n - shift);
            let raw = fixture(&name);
            let policy = full_suite_reason(&Header::decode(&raw, true).unwrap(), d.command, false);
            assert_eq!(policy.len_utf16() + 2, 156);
            let h = RecordedHeader::decode(&raw).unwrap();
            let r = RecordedRegistration {
                code: side,
                ..report(&h, &known, &worktree)
            };
            let result = r.render_complete(&d, 8000 - policy.len_utf16() - 2);
            if n == 7540 {
                assert!(matches!(result, Err(RenderError::Incomplete)));
                continue;
            }
            let text = result.unwrap();
            // Exactly the previous 177 layout up to its cut, including
            // when the policy-free head alone could still fit unchanged.
            if n <= 7484 {
                let ordinary = r.render_complete(&d, 8000).unwrap();
                assert_eq!(ordinary.len_utf16(), n + 516);
                if n == 7328 {
                    assert_eq!(text, ordinary);
                }
            }
            if n > 7328 {
                assert_eq!(text.len_utf16(), n + 305);
                let s = text.as_str().unwrap();
                assert!(s.starts_with(concat!(
                    "SQUEAL · registered at revision 7; workspace not confirmed.\n",
                    "Known failures: 1 (1 test); 1/2 test files matched recorded inputs.\n",
                    "1 manual test file not run at revision 7 (not queued). Run and wait: "
                )));
                assert!(s.contains("Omitted failures: 1 (1 test)."));
            }
            let joined = format!("{}\n\n{}", policy.as_str().unwrap(), text.as_str().unwrap());
            assert!(joined.encode_utf16().count() <= 8000);
            assert!(joined.contains("`sq run --all`"));
            assert_eq!(joined.contains(CODE), side.is_some());
            assert!(joined.contains(&format!("`sq run {name} --wait 60000`")));
            assert!(joined.contains("`sq status`"));
            assert!(joined.ends_with("Full output: sq why 'x.ts > case0'"));
        }
    }
}

#[test]
fn mixed_tiers_and_side_warnings_keep_the_order_origins_and_remedies() {
    let row = mixed_vector();
    let d = Display {
        command: row["command"].as_js_str().unwrap(),
        zone: &UTC,
    };
    let known = list(&row["known"], "known", Failure::decode).unwrap();
    let mut groups = row["header"]["groupTiers"].as_array().unwrap().to_vec();
    groups.push(object! {
        "name"=>"queued", "at"=>"manual", "quietMs"=>0, "after"=>array![],
        "testFiles"=>3, "current"=>1, "currentAt"=>6, "notRun"=>0,
        "pending"=>2, "requested"=>1, "pendingOutside"=>array!["src/a.ts"], "activity"=>Value::Null
    });
    groups.extend((0..50).map(|i| group(&format!("manual-{i}"), 0)));
    let raw = object! {
        "revision"=>7, "groupTiers"=>Value::Array(groups), "slowTier"=>row["header"]["slowTier"].clone(),
        "testFileCounts"=>object!{"current"=>2,"pending"=>4,"stale"=>1,"unknown"=>51},
        "optimizerOff"=>"Optimizer off: missing config", "changedPaths"=>array!["ignored","src/x"],
        "ignoredPaths"=>array!["ignored"], "awaitingInstall"=>true, "missingInstalls"=>array!["app"],
        "installCommand"=>"pnpm install"
    };
    let h = RecordedHeader::decode(&raw).unwrap();
    let worktree = "w".into();
    let r = RecordedRegistration {
        code: Some(&"Complexity: 0 functions over 20; `'/bin/sq one' code` lists them.".into()),
        lint: Some(&"Lint off: see `'/bin/sq one' lint`.".into()),
        ignored_config: &["Not applied: checks.bad".into()],
        ..report(&h, &known, &worktree)
    };
    let text = r.render_complete(&d, 8000).unwrap();
    assert!(text.len_utf16() <= 8000);
    let mut rest = text.as_str().unwrap();
    for part in [
        "workspace not confirmed",
        "changed git-ignored ignored, src/x",
        "Run `pnpm install`",
        "Known failures: 6 (4 tests, 1 test file that did not load, 1 global setup); 2/58 test files matched recorded inputs.",
        "Earlier failures: 1 pending rerun, 1 stale",
        "Recorded tiers: “current” means matched recorded inputs.",
        "Stop waits up to 2 s",
        "`'/bin/sq one' run --slow --wait 60000`",
        "1 pending, waiting for a request; 1 not run at revision 7 (not queued)",
        "`'/bin/sq one' run browser --wait 60000`",
        "1 current at revision 6",
        "1 queued by a request (`'/bin/sq one' status --at <commit> --run` or `'/bin/sq one' run queued <path>...`)",
        "1 pending (src/a.ts), waiting for `'/bin/sq one' run queued`",
        "`'/bin/sq one' run queued --wait 60000`",
    ] {
        rest = rest
            .split_once(part)
            .unwrap_or_else(|| panic!("missing or out of order: {part}"))
            .1;
    }
    for i in 0..50 {
        rest = rest
            .split_once(&format!("`'/bin/sq one' run manual-{i} --wait 60000`"))
            .unwrap()
            .1;
    }
    assert!(rest.starts_with(concat!(
        ".\nOptimizer off: missing config\n",
        "Complexity: 0 functions over 20; `'/bin/sq one' code` lists them.\n",
        "Lint off: see `'/bin/sq one' lint`.\nNot applied: checks.bad\n\n",
        "FAIL  it 's 0.ts > fails\n      bad\n",
        "      observed at revision 6. Recorded 1 min ago in this worktree at revision 6"
    )));
    let shown = rest.matches("FAIL  ").count();
    assert!(rest.contains(&format!("Omitted failures: {} (", known.len() - shown)));
    assert!(rest.contains("See `'/bin/sq one' status`."));
    let tail = row["expected"]["registration"]
        .as_str()
        .unwrap()
        .split_once("\n\n2 of the 8 failing tests")
        .unwrap()
        .1;
    assert!(rest.ends_with(&format!("\n\n2 of the 8 failing tests{tail}")));
}
