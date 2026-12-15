use squeal_json::{object, parse};
use squeal_keys::environment::{CoreEnvironment, RunnerEnvironment};
use squeal_remote::{environment::*, remote_key::*};

#[test]
fn split_reports_keep_only_completed_files_on_the_machine_that_ran_them() {
    let a = object! {"project"=>"a","path"=>"x"};
    let b = object! {"project"=>"b","path"=>"x"};
    let linux = object! {"nodeVersion"=>"v26.13.0","platform"=>"linux","arch"=>"x64"};
    let mac = object! {"nodeVersion"=>"v26.13.0","platform"=>"darwin","arch"=>"arm64"};
    let one = tag_report_core(&object! {"completedFiles"=>vec![a.clone()]}, &linux);
    let two = tag_report_core(&object! {"completedFiles"=>vec![b.clone()]}, &mac);
    let merged = merge_core_reports(&one, &[one.clone(), two]);
    assert!(merged.get("executedCore").is_none());
    assert_eq!(executed_core_of(&merged, &a), Some(&linux));
    assert_eq!(executed_core_of(&merged, &b), Some(&mac));
    assert_eq!(
        merge_core_reports(&merged, &[one.clone(), one.clone()])["executedCore"],
        linux
    );
    let untagged = object! {"completedFiles"=>vec![b.clone()]};
    let mixed = merge_core_reports(&merged, &[one, untagged]);
    assert_eq!(executed_core_of(&mixed, &b), None);
    let retag = tag_report_core(&mixed, &mac);
    assert!(retag.get("fileCores").is_none());
    assert_eq!(executed_core_of(&retag, &a), Some(&mac));
    let runner = parse(r#"{"future":"\ud800","core":null}"#).unwrap();
    let env = attach_remote_core(&[runner], Some(&linux));
    assert_eq!(env[0]["core"], linux);
    assert_eq!(
        squeal_json::to_string(&attach_remote_core(&env, None)[0]),
        r#"{"future":"\ud800"}"#
    );
}

#[test]
fn project_node_pin_comparators_and_refusals() {
    for pin in [
        "26.13.0",
        "26",
        "26.x",
        ">=26.13.0",
        ">25",
        "<=26",
        "^26.1.0",
        "~26.13.0",
        ">= 20.0.0 < 27",
        "^22 || ^24 || ^26",
        "*",
    ] {
        assert_eq!(meets_pin("v26.13.0", pin), Some(true), "{pin}");
    }
    for pin in [
        "v26.13.1", "26.12", ">26.13.0", ">26", "<26", "^25.0.0", "~26.12.0",
    ] {
        assert_eq!(meets_pin("v26.13.0", pin), Some(false), "{pin}");
    }
    for pin in ["lts/*", "20 - 26", "26 || lts/*"] {
        assert_eq!(meets_pin("v26.13.0", pin), None);
    }
    for pins in [vec!["26"], vec!["v26", ">=24 <27"], vec!["^26.1.0 || ^28"]] {
        assert_eq!(node_refusal("v26.14.0", "v26.13.0", &pins), None);
    }
    for pins in [vec!["26.13.0"], vec!["lts/*"], vec!["26", ">=27"]] {
        assert!(node_refusal("v26.14.0", "v26.13.0", &pins).is_some());
    }
}

fn linux() -> CoreEnvironment {
    CoreEnvironment {
        node_version: "v26.13.0".into(),
        platform: "linux".into(),
        arch: "x64".into(),
        installed_dependencies: "deps-1".into(),
        env: vec![],
    }
}
fn mac() -> CoreEnvironment {
    CoreEnvironment {
        platform: "darwin".into(),
        arch: "arm64".into(),
        ..linux()
    }
}
fn runner(s: &str) -> RunnerEnvironment {
    RunnerEnvironment {
        project: "".into(),
        runner_name: "vitest".into(),
        runner_version: "5.0.3".into(),
        adapter_version: "1".into(),
        resolved_config: s.into(),
        files: vec!["vitest.config.ts".into()],
    }
}
#[test]
fn remote_machine_keys_match_native_without_substituting_install_or_variables() {
    use squeal_keys::{
        check_key::{TestFile, check_key},
        environment::{KEY_FORMAT_VERSION, environment_record},
    };
    let local = mac();
    let remote = CoreEnvironment {
        installed_dependencies: "other".into(),
        env: vec![("TZ".into(), "UTC".into())],
        ..linux()
    };
    let machine = MachineCore::from(&remote);
    let keyed = on_machine(&local, &machine);
    assert!(same_machine(&remote, &keyed));
    assert!(!same_machine(&local, &keyed));
    assert_eq!(
        remote_key_status_line("box", &machine),
        "remote box (linux/x64, Node v26.13.0); results keyed to remote environment"
    );
    let key = |core: &CoreEnvironment| {
        let env = environment_record(
            core,
            &runner("{}"),
            |_| Some(Some("blob-1".into())),
            false,
            KEY_FORMAT_VERSION,
        )
        .unwrap();
        assert_eq!(env.descriptor.platform, core.platform);
        check_key(
            &env.hash,
            TestFile {
                project: "",
                path: "a.test.ts",
            },
            &["a.test.ts"],
            |_| Some("abc".into()),
            "",
        )
    };
    // Node createHash over the exact environment and check-key arrays, including NULs.
    assert_eq!(
        key(&keyed),
        "3407d41eed1e361833684c9483731cb860cf06e7632c9e80a9bba29d7553d189"
    );
    assert_eq!(
        key(&local),
        "2061467d7aa0bc0a5cc4d0f7a5777bf13a73b0cc3fd07c3a77533aa175e9e0c3"
    );
    assert_eq!(key(&keyed), key(&linux()));
    assert_ne!(key(&keyed), key(&remote));
    let tmp = tempfile::tempdir().unwrap();
    let env = super::worktree(tmp.path());
    let names = ["TZ", "EMPTY", "MISSING", "TZ"].map(str::to_owned);
    assert_eq!(
        allowed_variables(&env, &names),
        [("EMPTY".into(), "".into()), ("TZ".into(), "UTC".into())]
    );
}

#[test]
fn only_machine_and_coverage_may_differ() {
    let compare = |a: &CoreEnvironment, b: &CoreEnvironment, x: &str, y: &str, blob: &str, mode| {
        environment_differences(
            &EnvironmentSide {
                core: a,
                runners: &[runner(x)],
                blob: &|_| Some(blob.into()),
            },
            &EnvironmentSide {
                core: b,
                runners: &[runner(y)],
                blob: &|_| Some("blob-1".into()),
            },
            DifferenceOptions {
                mode,
                node_pins: &[],
            },
        )
    };
    let here = r#"{"testTimeout":5000,"coverage":{"enabled":true}}"#;
    let there = r#"{"testTimeout":5000,"coverage":{"enabled":false}}"#;
    for (mode, local) in [
        (None, linux()),
        (Some(EnvironmentMode::MatchLocal), linux()),
        (Some(EnvironmentMode::RemoteKey), mac()),
    ] {
        let diff = |core: &CoreEnvironment, x: &str, y: &str, blob: &str| {
            compare(core, &local, x, y, blob, mode)
        };
        for config in [there, r#"{"testTimeout":5000}"#] {
            assert!(diff(&linux(), config, here, "blob-1").is_empty());
        }
        assert_eq!(
            diff(&linux(), there, here, "blob-2"),
            ["config and setup files differ: vitest.config.ts"]
        );
        assert_eq!(
            diff(&linux(), &there.replace("5000", "10000"), here, "blob-1"),
            ["config fields testTimeout differ"]
        );
        assert!(diff(&linux(), "same", "same", "blob-1").is_empty());
        assert_eq!(
            diff(&linux(), "a", "b", "blob-1"),
            ["config fields (config) differ"]
        );
        assert_eq!(
            diff(&linux(), "{ }", "{}", "blob-1"),
            ["the environment differs"]
        );
        let mut other = linux();
        other.node_version = "v24.22.1".into();
        assert_eq!(
            diff(&other, there, here, "blob-1"),
            ["Node v24.22.1 on the remote, v26.13.0 here"]
        );
        let mut other = linux();
        other.installed_dependencies = "deps-2".into();
        assert_eq!(
            diff(&other, there, here, "blob-1"),
            ["installed dependencies differ"]
        );
        other.installed_dependencies = "none".into();
        assert_eq!(
            diff(&other, there, here, "blob-1"),
            ["no installed dependencies on the remote"]
        );
        let mut other = linux();
        other.env.push(("TZ".into(), "UTC".into()));
        assert_eq!(
            diff(&other, there, here, "blob-1"),
            ["allow-listed variables differ (names: TZ)"]
        );
    }
    for mode in [None, Some(EnvironmentMode::MatchLocal)] {
        assert_eq!(
            compare(&linux(), &mac(), there, here, "blob-1", mode),
            [
                "platform linux on the remote, darwin here",
                "arch x64 on the remote, arm64 here"
            ]
        );
    }
}

#[test]
fn comparison_preserves_project_order_and_unknown_node_pins_refuse() {
    let mut other = linux();
    other.node_version = "v24.22.1".into();
    let named = |name: &str| RunnerEnvironment {
        project: name.into(),
        ..runner("{}")
    };
    let remote = EnvironmentSide {
        core: &other,
        runners: &[named("z"), named("x"), named("a"), named("z")],
        blob: &|_| None,
    };
    let local = EnvironmentSide {
        core: &mac(),
        runners: &[named("x"), named("y")],
        blob: &|_| None,
    };
    let diff = |pins: &[&str]| {
        environment_differences(
            &remote,
            &local,
            DifferenceOptions {
                mode: Some(EnvironmentMode::RemoteKey),
                node_pins: pins,
            },
        )
    };
    assert_eq!(
        diff(&[">=26"])[0],
        r#"Node v24.22.1 on the remote does not meet the project's Node pin ">=26" (v26.13.0 here)"#
    );
    assert_eq!(
        diff(&[">=24", "24.x"]),
        [
            "project \"y\" is not on the remote",
            "project \"z\" is only on the remote",
            "project \"a\" is only on the remote"
        ]
    );
}

#[test]
fn host_identity_is_not_inferred_from_the_local_node_or_lossy_text() {
    let native = squeal_hosts::identity::NativeIdentity::current();
    let mut host = native.in_process_host();
    let machine = MachineCore::try_from(&host).unwrap();
    assert_eq!(machine.node_version, "native");
    assert_eq!(
        machine,
        MachineCore::from(&native.core_environment("none", vec![]))
    );
    host.platform = squeal_json::JsString::from_utf16(vec![0xd800]);
    assert!(MachineCore::try_from(&host).is_err());
}
