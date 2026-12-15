use super::*;
use squeal_remote::{pools::*, provider::SLOT_PROVIDER, summary::pool_names};

const POOLS: &str = r#"{
    "here":{"provider":"local","maxLeases":2},
    "lan":{"target":"box","maxLeases":4},
    "cloud":{"provider":"agent37"},
    "cmd":{"provider":"command","providerConfig":{"acquire":["x"]}},
    "match":{"target":"m","environmentMode":"match-local"},
    "key":{"target":"k","environmentMode":"remote-key"}
}"#;

fn loaded(entries: &str) -> RemoteSettings {
    parse_settings(&format!(
        r#"{{"repositories":{{{entries}}},"pools":{POOLS}}}"#
    ))
}

#[test]
fn stacks_resolve_after_pools_and_keep_their_own_order_modes_start_and_listing() {
    let s = loaded(
        r#"
        "only":{"stack":["here"]},
        "cmd":{"stack":["cmd"],"whenFull":"not-run"},
        "ssh":{"stack":["lan"],"whenFull":"local"},
        "cloud":{"stack":["cloud"]},
        "multi":{"stack":["lan","cloud"]},
        "mix":{"stack":["here","match","lan","cloud"],"start":"eager","listWhenDormant":false},
        "keyed":{"stack":["key","lan"]},
        "matched":{"stack":["match"]},
        "legacy":{"target":"b","environmentMode":"match-local","listWhenDormant":false},
        "eager":{"provider":"agent37","start":"eager"},
        "lazy":{"target":"box","start":"on-demand"}"#,
    );
    assert!(s.problems.is_empty(), "{:?}", s.problems);
    assert_eq!(
        s.pools["here"],
        RemotePool::Local {
            name: "here".into(),
            max_leases: Some(2)
        }
    );
    assert_eq!(s.pools["lan"].max_leases(), Some(4));
    assert_eq!(s.pools["cloud"].max_leases(), None);
    let stacks = &s.stacks;
    assert_eq!(pool_names(&stacks["mix"].pools), "here, match, lan, cloud");
    for k in ["cmd", "ssh", "mix"] {
        assert_eq!(stacks[k].start, LaneStart::Eager);
    }
    for k in ["only", "cloud", "multi", "keyed"] {
        assert_eq!(stacks[k].start, LaneStart::OnDemand);
    }
    assert_eq!(stacks["ssh"].when_full, WhenFull::Local);
    assert_eq!(stacks["cmd"].when_full, WhenFull::NotRun);
    assert_eq!(stacks["only"].when_full, WhenFull::Wait);
    assert!(stacks["only"].list_when_dormant);
    assert!(!stacks["mix"].list_when_dormant);
    for k in ["mix", "matched"] {
        assert!(
            stacks[k]
                .pools
                .iter()
                .filter_map(RemotePool::lane)
                .all(|l| l.environment_mode == EnvironmentMode::MatchLocal)
        );
    }
    assert_eq!(s.repositories["legacy"].list_when_dormant, Some(false));
    assert_eq!(
        s.repositories["legacy"].environment_mode,
        EnvironmentMode::MatchLocal
    );
    assert_eq!(s.repositories["eager"].start_of(), LaneStart::Eager);
    assert_eq!(s.repositories["lazy"].start_of(), LaneStart::OnDemand);
    assert_eq!(
        s.lane_of_record(Some("here"), "mix", SLOT_PROVIDER)
            .as_ref(),
        Some(&s.pools["here"])
    );
    assert_eq!(
        s.lane_of_record(Some("cloud"), "mix", "agent37").as_ref(),
        Some(&s.pools["cloud"])
    );
    assert_eq!(
        s.lane_of_record(None, "mix", "ssh").as_ref(),
        Some(&stacks["mix"].pools[1])
    );
    assert_eq!(
        s.lane_of_record(None, "mix", "agent37").as_ref(),
        Some(&stacks["mix"].pools[3])
    );
    assert_eq!(
        s.lane_of_record(None, "legacy", "ssh").unwrap().lane(),
        Some(&s.repositories["legacy"])
    );
    for (pool, key, provider) in [
        (Some("lan"), "mix", "command"),
        (Some("missing"), "mix", SLOT_PROVIDER),
        (None, "mix", "command"),
        (None, "unknown", "ssh"),
    ] {
        assert!(s.lane_of_record(pool, key, provider).is_none());
    }
}

#[test]
fn bad_stacks_are_diagnosed_after_the_leaf_problems() {
    for (entry, why) in [
        (r#"[]"#, "non-empty array"),
        (r#""here""#, "non-empty array"),
        (r#"["oops"]"#, "does not have"),
        (r#"["lan","lan"]"#, "twice"),
        (r#"["lan"],"target":"box""#, "beside"),
        (r#"["lan","match"]"#, "mixes"),
        (r#"["match","key"]"#, "mixes"),
        (r#"["here","key"]"#, "beside"),
        (r#"["here","key","lan"]"#, "mixes"),
        (r#"["here"],"start":null"#, "start"),
        (r#"["here"],"start":"later""#, "start"),
        (r#"["here"],"whenFull":null"#, "whenFull"),
        (r#"["here"],"whenFull":"spill""#, "whenFull"),
        (r#"["lan"],"listWhenDormant":null"#, "listWhenDormant"),
        (r#"["lan"],"listWhenDormant":0"#, "listWhenDormant"),
    ] {
        let s = loaded(&format!(
            r#""bad":{{"stack":{entry}}},"ok":{{"stack":["lan"]}},"old":{{"target":"ok"}}"#
        ));
        assert_eq!(s.stacks.iter().len(), 1, "{entry}");
        assert!(s.repositories.get("old").is_some());
        assert_eq!(s.problems.len(), 1);
        assert!(s.problems[0].contains(why), "{}", s.problems[0]);
    }
    let s = parse_settings(
        r#"{"repositories":{"a":{"stack":["bad"]}},"pools":{"bad":0,"ok":{"target":"box","deleteUnusedHours":4,"keepHours":2}}}"#,
    );
    assert_eq!(s.pools["ok"].lane().unwrap().keep_hours, 2.);
    assert!(s.problems[1].contains("is used"));
    assert!(s.problems[2].contains("a pool left out for its own problem"));
}

#[test]
fn invalid_pools_keep_their_siblings() {
    for (entry, why) in [
        (r#""-x":{"provider":"local"}"#, "bad name"),
        (r#""x":3"#, "must be an object"),
        (r#""x":{"provider":"local","maxLeases":0}"#, "maxLeases"),
        (r#""x":{"target":"b","maxLeases":1.5}"#, "maxLeases"),
        (r#""x":{"target":"b","maxLeases":"2"}"#, "maxLeases"),
        (r#""x":{"provider":"local","target":"b"}"#, "not \"target\""),
        (r#""x":{"provider":"local","lanes":"all"}"#, "not \"lanes\""),
        (r#""x":{"target":"b","start":"eager"}"#, "names \"start\""),
        (r#""x":{"target":"b","stack":[]}"#, "unknown key"),
        (r#""x":{"provider":"nope"}"#, "provider"),
        (r#""x":{"target":"b","lanes":["nope"]}"#, "lanes"),
        (
            r#""x":{"target":"b","listWhenDormant":false}"#,
            "listWhenDormant",
        ),
        (
            r#""x":{"provider":"local","listWhenDormant":true}"#,
            "listWhenDormant",
        ),
    ] {
        let s = parse_settings(&format!(
            r#"{{"pools":{{{entry},"ok":{{"provider":"local"}}}}}}"#
        ));
        assert_eq!(s.pools.iter().len(), 1);
        assert!(s.pools["ok"].is_local());
        assert_eq!(s.problems.len(), 1);
        assert!(s.problems[0].contains(why), "{entry}");
    }
}
