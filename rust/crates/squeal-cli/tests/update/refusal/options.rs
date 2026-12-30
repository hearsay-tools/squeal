//! 032-1152: edits inside the registration, not just elsewhere in the file.
use super::*;

#[test]
fn edited_package_options_survive_switches_and_rollback() {
    for (shell, last) in [(true, false), (true, true), (false, true), (false, false)] {
        let tmp = machine();
        let h = tmp.path();
        let old = format!("file:{}/data/squeal/opencode/old", h.display());
        write(
            h,
            OC,
            &to_string(&squeal_json::object! {"plugin"=>vec![old.clone()]}),
        );
        install(h, false);
        let current = format!("file:{}/data/squeal/opencode/current", h.display());
        let edit = |version: &str, n: i64| {
            let pi = format!("{}/data/squeal/pi/{version}", h.display());
            write(
                h,
                PI,
                &to_string(
                    &squeal_json::object! {"packages"=>squeal_json::array![squeal_json::object!{"source"=>pi,"mine"=>n}]},
                ),
            );
            write(
                h,
                OC,
                &to_string(
                    &squeal_json::object! {"plugin"=>squeal_json::array![squeal_json::array![current.clone(),squeal_json::object!{"mine"=>n}]]},
                ),
            );
        };
        let read = |p: &str| parse(&fs::read_to_string(h.join(p)).unwrap()).unwrap();
        edit("current", 5);
        fixture::release(h, "0.2.0-beta.105");
        switch(h, shell, "0.2.0-beta.105");
        let pi = read(PI);
        let name = if shell { "0.2.0-beta.105" } else { "current" };
        assert_eq!(pi["packages"][0]["mine"], 5, "{pi:?}");
        assert!(
            pi["packages"][0]["source"]
                .as_str()
                .unwrap()
                .ends_with(name)
        );
        assert_eq!(read(OC)["plugin"][0][1]["mine"], 5);
        edit(name, 6);
        ok(cmd(h, last).args(["--rollback", "--yes"]));
        let pi = read(PI);
        assert_eq!(pi["packages"].as_array().unwrap().len(), 1);
        assert_eq!(pi["packages"][0]["source"], "../../data/squeal/pi/old");
        assert_eq!(pi["packages"][0]["mine"], 6);
        let oc = read(OC);
        assert_eq!(oc["plugin"][0][0], old.as_str());
        assert_eq!(oc["plugin"][0][1]["mine"], 6);
    }
}

#[test]
fn one_removed_hook_stays_removed_while_the_other_updates() {
    let tmp = machine();
    let h = tmp.path();
    let path = "claude/settings.json";
    install(h, true);
    let read = || parse(&fs::read_to_string(h.join(path)).unwrap()).unwrap();
    let doc = read();
    let first = doc["hooks"]["SessionStart"][0].clone();
    assert_eq!(doc["hooks"]["SessionStart"].as_array().unwrap().len(), 2);
    let mine = squeal_json::object! {"matcher"=>"mine"};
    let edited = squeal_json::object! {"hooks"=>squeal_json::object! {"SessionStart"=>vec![mine.clone(),first.clone()]}};
    write(h, path, &to_string(&edited));
    install(h, true);
    assert_eq!(read(), edited);
    ok(cmd(h, false).args(["--rollback", "--yes"]));
    assert_eq!(read()["hooks"]["SessionStart"], squeal_json::array![mine]);
}

#[test]
fn first_native_update_does_not_opt_removed_harnesses_back_in() {
    let tmp = machine();
    let h = tmp.path();
    let configs = [
        (OC, r#"{"plugin":[]}"#),
        (PI, r#"{"packages":["other"]}"#),
        (
            "claude/settings.json",
            r#"{"enabledPlugins":{"squeal@hearsay":false}}"#,
        ),
        (
            "codex/config.toml",
            "[plugins.\"squeal@hearsay\"]\nenabled = false\n",
        ),
        (
            ".gemini/config/plugins/squeal/hooks.json",
            r#"{"squeal":{}}"#,
        ),
    ];
    for (path, text) in configs {
        write(h, path, text);
    }
    for dir in [
        "claude/plugins/cache/hearsay/squeal/0.1.812",
        "codex/plugins/cache/hearsay/squeal/1.0.4",
        ".gemini/config/plugins/squeal",
    ] {
        write(h, &format!("{dir}/bin/squeal"), TS);
    }
    let secondary = ".config/opencode/opencode.jsonc";
    let moved = format!(
        "// moved\n{{\"plugin\":[\"file:{}/data/squeal/opencode/current\"]}}",
        h.display()
    );
    for pass in 0..2 {
        if pass == 1 {
            ok(cmd(h, false).args(["--rollback", "--yes"]));
            write(h, secondary, &moved);
        }
        install(h, false);
        for (path, text) in configs {
            assert_eq!(fs::read_to_string(h.join(path)).unwrap(), text, "{path}");
        }
        assert!(!h.join("codex/hooks.json").exists());
        if pass == 1 {
            assert_eq!(fs::read_to_string(h.join(secondary)).unwrap(), moved);
        }
    }
}

#[test]
fn an_explicit_first_install_registers_the_requested_packages() {
    let tmp = machine();
    let h = tmp.path();
    write(h, OC, r#"{"plugin":[]}"#);
    write(h, PI, r#"{"packages":[]}"#);
    ok(cmd(h, true).args(["--yes", "--version", BETA, "--opencode", "--pi"]));
    for (path, key) in [(OC, "plugin"), (PI, "packages")] {
        let doc = parse(&fs::read_to_string(h.join(path)).unwrap()).unwrap();
        assert_eq!(doc[key].as_array().unwrap().len(), 1);
    }
}
