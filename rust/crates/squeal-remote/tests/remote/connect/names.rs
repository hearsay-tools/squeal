use super::*;
use squeal_json::JsString;

fn named(unit: u16, prefix: &str, suffix: &str) -> JsString {
    JsString::from_utf16(
        prefix
            .encode_utf16()
            .chain([unit])
            .chain(suffix.encode_utf16())
            .collect(),
    )
}

#[test]
fn orphan_name_survives_live_and_returned_dry_run_reports() {
    for unit in [0xd800, 0xdfff, 0xfffd] {
        let u = User::new();
        u.track("a", true, false, 1.);
        let path = registry_path(&u.env);
        Registry::new(&path)
            .change(|rows| rows[0].pool = Some(named(unit, "", "")))
            .unwrap();
        let expected = named(
            unit,
            "orphaned: pools.json has no pool \"",
            "\" of its provider",
        );
        let check = |outcome: &Outcome| {
            let Outcome::Kept(why) = outcome else {
                panic!("{outcome:?}")
            };
            assert_eq!(why, &expected);
        };
        let mut count = 0;
        let result = prune_removed_worktrees(
            u.env.clone(),
            PruneOptions {
                dry_run: true,
                ..Default::default()
            },
            |_| panic!(),
            |_, outcome| {
                count += 1;
                check(outcome)
            },
        )
        .unwrap();
        assert_eq!(count, 1);
        check(&result.outcomes[0].1);
    }
}

#[test]
fn unknown_provider_survives_reattach_and_release_failure() {
    for unit in [0xd800, 0xdfff, 0xfffd] {
        let u = User::new();
        u.track("a", true, false, 1.);
        let path = registry_path(&u.env);
        let db = Registry::new(&path);
        db.change(|rows| rows[0].provider = named(unit, "", ""))
            .unwrap();
        let expected = named(unit, "no remote provider \"", "\" in this Squeal");
        let err = reattach(&db.read().machines[0], &u.env, |_| None)
            .err()
            .unwrap();
        assert_eq!(err.0, expected);
        let check = |outcome: &Outcome| {
            let Outcome::Failed(_, why) = outcome else {
                panic!("{outcome:?}")
            };
            assert_eq!(why.0, expected);
        };
        let mut count = 0;
        let result = prune_removed_worktrees(
            u.env.clone(),
            PruneOptions::default(),
            |_| None,
            |_, outcome| {
                count += 1;
                check(outcome)
            },
        )
        .unwrap();
        assert_eq!(count, 1);
        check(&result.outcomes[0].1);
    }
}
