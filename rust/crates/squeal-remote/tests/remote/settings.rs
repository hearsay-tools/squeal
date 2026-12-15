#[path = "settings/boundaries.rs"]
mod boundaries;
#[path = "settings/keys.rs"]
mod keys;
#[path = "settings/policy.rs"]
mod policy;
#[path = "settings/pools.rs"]
mod pools;
#[path = "settings/providers.rs"]
mod providers;
#[path = "settings/summary.rs"]
mod summary;

use squeal_remote::{pools::max_leases_of, settings::*};
use squeal_worktree::WorktreeEnv;
use std::{fs, os::unix::fs::symlink, path::Path};

#[test]
fn shared_pool_takes_the_default_of_each_stack() {
    let settings = parse_settings(
        r#"{
        "pools":{"here":{"provider":"local"},"lan":{"target":"box"}},
        "repositories":{"a":{"stack":["here","lan"]},"b":{"stack":["lan"]}}
    }"#,
    );
    assert!(settings.problems.is_empty());
    let mode = |key| {
        settings.stacks[key]
            .pools
            .last()
            .unwrap()
            .lane()
            .unwrap()
            .environment_mode
    };
    assert_eq!(mode("a"), EnvironmentMode::MatchLocal);
    assert_eq!(mode("b"), EnvironmentMode::RemoteKey);
}

fn worktree(root: &Path) -> WorktreeEnv {
    WorktreeEnv::new(
        root.into(),
        root.into(),
        root.join("home"),
        root.join("git"),
        None,
        [
            ("XDG_CONFIG_HOME".into(), root.join("xdg").into_os_string()),
            ("EMPTY".into(), "".into()),
            ("TZ".into(), "UTC".into()),
        ]
        .into(),
    )
    .unwrap()
}

#[test]
fn paths_and_live_caps_never_fall_through_a_present_primary() {
    let scratch = tempfile::tempdir().unwrap();
    let dir = scratch.path();
    let env = worktree(dir);
    let home = WorktreeEnv::new(
        dir.into(),
        dir.into(),
        dir.into(),
        dir.join("git"),
        None,
        Default::default(),
    )
    .unwrap();
    assert_eq!(
        remote_settings_path(&home),
        dir.join(".config/squeal/pools.json")
    );
    let primary = pools_settings_path(&env);
    let legacy = legacy_remote_settings_path(&env);
    assert_eq!(primary, dir.join("xdg/squeal/pools.json"));
    assert_eq!(legacy, dir.join("xdg/squeal/remote.json"));
    fs::create_dir_all(primary.parent().unwrap()).unwrap();
    let load = || load_remote_settings(&env);
    let cap = || max_leases_of(&env, "lan", Some(4));
    assert_eq!(load().path, primary);
    assert!(load().note().is_none());
    assert!(load().remote_lane_for(dir, dir).is_none());
    assert_eq!(cap(), Some(4));
    let write = |path: &Path, n| {
        let json = format!(
            r#"{{
            "repositories":{{"{n}":{{"target":"box"}}}},
            "pools":{{"lan":{{"target":"box","maxLeases":{n}}}}}
        }}"#
        );
        fs::write(path, json).unwrap()
    };
    write(&primary, 4);
    assert!(load().note().is_none());
    assert_eq!(cap(), Some(4));
    fs::remove_file(&primary).unwrap();
    write(&legacy, 2);
    assert_eq!(load().path, legacy);
    assert!(load().note().is_none());
    assert_eq!(cap(), Some(2));
    write(&legacy, 3);
    assert_eq!(cap(), Some(3));
    write(&primary, 1);
    write(&legacy, 5);
    assert_eq!(cap(), Some(1));
    assert_eq!(load().problems, [BOTH_FILES_PROBLEM]);
    assert!(load().repositories.get("1").is_some());
    assert!(load().repositories.get("5").is_none());
    assert!(
        load()
            .note()
            .unwrap()
            .starts_with(primary.to_str().unwrap())
    );
    fs::write(&primary, r#"{"pools":{"lan":{"target":"box"}}}"#).unwrap();
    assert_eq!(cap(), None);
    for input in ["{}", r#"{"pools":{"lan":false}}"#, "{ not json"] {
        fs::write(&primary, input).unwrap();
        assert_eq!(cap(), Some(4));
        assert_eq!(load().problems.last().unwrap(), BOTH_FILES_PROBLEM);
    }
    assert!(load().problems[0].starts_with("not valid JSON"));
    fs::remove_file(&primary).unwrap();
    symlink("missing", &primary).unwrap();
    assert_eq!(load().path, primary);
    assert!(load().repositories.is_empty());
    assert_eq!(load().problems, [BOTH_FILES_PROBLEM]);
    fs::remove_file(&primary).unwrap();
    symlink("pools.json", &primary).unwrap();
    assert!(load().problems[0].starts_with("could not be read: Error: ELOOP"));
    fs::remove_file(&primary).unwrap();
    assert_eq!(cap(), Some(5));
}

#[test]
fn root_beats_git_urls_and_only_legacy_entries_name_a_lane() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let link = dir.join("link");
    symlink(dir, &link).unwrap();
    let settings = parse_settings(&format!(
        r#"{{"repositories":{{
            {}:{{"target":"box"}},
            "git@host:x":{{"stack":["lan"]}},
            "git@host:y":{{"target":"me@host","node":"/opt/node","whenLost":"not-run"}}
        }},"pools":{{"lan":{{"target":"b"}}}}}}"#,
        squeal_json::quote(link.to_str().unwrap())
    ));
    assert!(settings.problems.is_empty());
    let lane = &settings.remote_lane_for(dir, dir).unwrap().1;
    assert_eq!(lane.label(), "box");
    assert_eq!(lane.provider, "ssh");
    assert_eq!(lane.when_lost, WhenLost::Local);
    assert_eq!((&*lane.cache, &*lane.node), (".squeal-remote", "node"));
    assert_eq!(lane.runners, [RemoteRunner::Vitest]);
    assert_eq!(lane.lanes, [RemoteTier::Background]);
    assert_eq!(
        (lane.planning, lane.coverage),
        (Planning::Local, Coverage::Off)
    );
    assert_eq!(lane.environment_mode, EnvironmentMode::RemoteKey);
    assert_eq!(lane.list_when_dormant, Some(true));
    assert_eq!(lane.idle_sleep_minutes, None);
    assert_eq!(
        (
            lane.idle_sleep_minutes_of(true),
            lane.idle_sleep_minutes_of(false)
        ),
        (5., 0.)
    );
    let other = dir.join("other");
    assert!(settings.stack_for(&other, dir).is_none());
    let git = "[core]\nurl = ignored\n[remote \"one\"]\n url = unknown\n[ REMOTE \"two\" ]\n URL = \"git@host:x\"\r\n url = git@host:y\n[branch \"main\"]\nurl = ignored";
    fs::write(dir.join("config"), git).unwrap();
    assert_eq!(remote_urls(dir), ["unknown", "git@host:x", "git@host:y"]);
    let (key, stack) = settings.stack_for(&link, dir).unwrap();
    assert_eq!(key, normalize(dir));
    assert_eq!(stack.pools[0].name(), None);
    assert_eq!(stack.pools[0].max_leases(), None);
    let (key, stack) = settings.stack_for(&other, dir).unwrap();
    assert_eq!(key, "git@host:x");
    assert_eq!(stack.pools[0].name(), Some("lan"));
    let (key, lane) = settings.remote_lane_for(&other, dir).unwrap();
    assert_eq!(key, "git@host:y");
    assert_eq!(lane.when_lost, WhenLost::NotRun);
    assert_eq!(lane.node, "/opt/node");
}

#[test]
fn lane_defaults_overrides_and_retention_aliases() {
    let s = parse_settings(
        r#"{"repositories":{
        "all":{"target":"b","lanes":"all","runners":"all"},
        "single":{"target":"b","runner":"pytest","keepHours":2.5,"keep":0},
        "alias":{"target":"b","deleteUnusedHours":3,"keep":3,"idleSleepMinutes":12},
        "never":{"target":"b","deleteUnusedHours":0},
        "both":{"target":"b","deleteUnusedHours":30,"keepHours":1},
        "edit":{"target":"b","lanes":["edit"],"planning":"local","coverage":"off","idleSleepMinutes":0,"diskCheck":{"onSlowDisk":"refuse"}},
        "off":{"provider":"agent37","diskCheck":{"enabled":false}},
        "warn":{"provider":"agent37","diskCheck":{"maxWriteMs":20,"onSlowDisk":"warn"}}
    }}"#,
    );
    assert_eq!(
        s.problems,
        [
            r#""repositories[both]" names both "keepHours" and "deleteUnusedHours"; "keepHours" is used"#
        ]
    );
    let r = &s.repositories;
    assert_eq!(
        r.iter()
            .take(5)
            .map(|(_, l)| l.keep_hours)
            .collect::<Vec<_>>(),
        [8., 2.5, 3., 0., 1.]
    );
    assert_eq!(
        [r["all"].keep, r["single"].keep, r["alias"].keep],
        [1, 0, 3]
    );
    assert_eq!(r["single"].runners, [RemoteRunner::Pytest]);
    assert_eq!(r["all"].runners, REMOTE_RUNNERS);
    assert_eq!(r["all"].lanes, RemoteTier::ALL);
    assert_eq!(
        (r["all"].planning, r["all"].coverage),
        (Planning::Remote, Coverage::Remote)
    );
    assert_eq!(
        (r["edit"].planning, r["edit"].coverage),
        (Planning::Local, Coverage::Off)
    );
    assert_eq!(r["edit"].idle_sleep_minutes_of(true), 0.);
    assert_eq!(r["alias"].idle_sleep_minutes_of(true), 12.);
    assert_eq!(r["edit"].disk_check, disk_check_defaults("agent37"));
    assert_eq!(
        r["warn"].disk_check,
        DiskCheck {
            max_write_ms: 20.,
            ..disk_check_defaults("ssh")
        }
    );
    assert_eq!(
        r["off"].disk_check,
        DiskCheck {
            enabled: false,
            ..disk_check_defaults("agent37")
        }
    );
}

#[test]
fn invalid_entries_each_give_one_problem_without_losing_valid_siblings() {
    for (fields, why) in [
        (r#""target":"-oBad""#, "target"),
        (r#""target":"has space""#, "target"),
        (r#""runner":"mocha""#, "runners"),
        (r#""lanes":["nightly"]"#, "lanes"),
        (r#""whenLost":"fail""#, "whenLost"),
        (r#""colour":"red""#, "unknown key"),
        (r#""provider":"boat""#, "provider"),
        (
            r#""provider":"command","providerConfig":{"acquire":["x"]}"#,
            "applies to provider",
        ),
        (r#""runner":"vitest","runners":["pytest"]"#, "names both"),
        (r#""idleSleepMinutes":-1"#, "idleSleepMinutes"),
        (r#""diskCheck":{"maxWriteMs":0}"#, "maxWriteMs"),
        (r#""providerConfig":{"args":"-p 22"}"#, "args"),
        (r#""environmentMode":"darwin""#, "environmentMode"),
        (r#""keep":-1"#, "whole number"),
        (r#""keep":1.5"#, "whole number"),
        (r#""deleteUnusedHours":-1"#, "never delete"),
        (r#""keepHours":"24""#, "by age"),
        (r#""start":"later""#, "start"),
        (r#""listWhenDormant":"no""#, "listWhenDormant"),
        (r#""listWhenDormant":null"#, "listWhenDormant"),
    ] {
        let s = parse_settings(&format!(
            r#"{{"repositories":{{"bad":{{"target":"box",{fields}}},"ok":{{"target":"box"}}}}}}"#
        ));
        assert_eq!(s.repositories.iter().len(), 1, "{fields}");
        assert_eq!(s.repositories["ok"].label(), "box");
        assert_eq!(s.problems.len(), 1);
        assert!(s.problems[0].contains(why), "{:?}", s.problems);
    }
}

#[path = "settings/roots.rs"]
mod roots;
#[path = "settings/urls.rs"]
mod urls;
