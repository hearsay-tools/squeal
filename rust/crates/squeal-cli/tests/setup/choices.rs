use super::{Repo, Value, fs, parse};
use std::os::unix::fs::symlink;

const GATES: &str = "Run `npm test`.\nDo not run `npm test`.\nExample: `npm test`.\nRun `npm test && npm run build`.\n";
fn vitest() -> Repo {
    let r = Repo::new();
    r.put("AGENTS.md", GATES);
    r.put(
        "package.json",
        r#"{"devDependencies":{"vitest":"*"},"scripts":{"test":"vitest run","lint":"eslint ."}}"#,
    );
    r.put("test/e2e/x.test.ts", "");
    r.put("fixtures/sample", "");
    r.git(&["add", "."]);
    r
}

#[test]
fn plan_is_byte_identical_to_the_typescript_fixture() {
    let r = vitest();
    let expected = include_str!("plan.json.txt").replace("<root>", r.root().to_str().unwrap());
    assert_eq!(r.run(&["setup", "--plan", "--json"], 0), expected);
    assert_eq!(r.run(&["setup", "--check", "--json"], 1), expected);
    assert_eq!(r.read("AGENTS.md"), GATES);
    assert!(!r.root().join("squeal.config.json").exists());
}

#[test]
fn explicit_choices_reword_a_gate_before_appending_the_block_and_normalize_directories() {
    let r = vitest();
    let choices = [
        "setup",
        "--yes",
        "--harness=claude-code",
        "--block",
        "AGENTS.md",
        "--block=CLAUDE.md",
        "--slow",
        "test/e2e",
        "--input=test/e2e=fixtures",
        "--no-trust",
        "--no-warmup",
    ];
    let out = r.run(
        &[&choices[..], &["--gate", "AGENTS.md:1=reword"]].concat(),
        0,
    );
    assert!(out.contains("reworded gate line AGENTS.md:1"));
    assert!(!out.contains("skipped warm-up"));
    let instructions = r.read("AGENTS.md");
    assert!(instructions.starts_with("Run `squeal run --all --wait 110000`."));
    assert!(instructions.contains(GATES.split_once('\n').unwrap().1));
    assert!(instructions.ends_with(&r.read("CLAUDE.md")));
    assert_eq!(instructions.matches("<!-- squeal:begin v1").count(), 1);
    let config = r.read("squeal.config.json");
    let obj = parse(&config).unwrap();
    assert_eq!(obj["slow"]["include"][0], "test/e2e/**");
    assert_eq!(obj["inputs"]["test/e2e/**"][0], "fixtures/**");
    r.run(&choices, 0);
    assert_eq!(r.read("AGENTS.md"), instructions);
    assert_eq!(r.read("squeal.config.json"), config);
    assert!(!r.0.path().join("home").exists());
}

#[test]
fn defaults_keep_gates_and_pick_slow_without_requiring_a_daemon() {
    let r = vitest();
    assert!(r.run(&["setup"], 1).contains("no terminal to ask on"));
    assert!(!r.root().join("squeal.config.json").exists());
    let out = r.run(&["setup", "--yes", "--harness", "antigravity"], 0);
    assert!(out.contains("skipped warm-up"));
    assert!(r.read("AGENTS.md").starts_with(GATES));
    assert!(r.read("squeal.config.json").contains("test/e2e/**"));
    assert!(!r.root().join(".claude").exists());
    assert!(!r.0.path().join("home").exists());
}

#[test]
fn init_choices_preserve_existing_keys_and_exclusion_removes_only_matching_inputs() {
    let r = vitest();
    r.put(
        "squeal.config.json",
        r#"{"other":42,"inputs":{"test/e2e/**":["fixtures/**"],"unrelated":["src/**"]}}"#,
    );
    r.run(
        &[
            "init",
            "--block",
            "none",
            "--gate=AGENTS.md:1=keep",
            "--exclude",
            "test/e2e",
        ],
        0,
    );
    let config = parse(&r.read("squeal.config.json")).unwrap();
    assert_eq!(config["other"], 42);
    assert_eq!(config["vitest"]["exclude"][0], "test/e2e/**");
    assert_eq!(config["inputs"]["unrelated"][0], "src/**");
    assert!(config["inputs"]["test/e2e/**"].is_null());
    assert_eq!(r.read("AGENTS.md"), GATES);
}

#[test]
fn bad_flags_return_usage_without_changing_the_worktree() {
    let r = Repo::new();
    for args in [
        &["init", "--yes"][..],
        &["init", "--trust"],
        &["init", "--harness=pi"],
        &["init", "--print-launcher-config"],
        &["init", "--block", "none", "--block", "AGENTS.md"],
        &["setup", "--json"],
        &["setup", "--plan", "--check"],
        &["setup", "--plan", "--yes"],
        &["setup", "--harness", "none", "--harness=codex"],
        &["setup", "--slow=none", "--input=a=b"],
        &["setup", "--gate", "id=yes"],
        &["setup", "--input=input"],
        &["setup", "--compose-project", "a"],
    ] {
        assert!(r.run(args, 2).contains("Usage: squeal"));
    }
    assert_eq!(fs::read_dir(r.root()).unwrap().count(), 1);
}

#[test]
fn invalid_choices_or_malformed_settings_abort_before_init() {
    let r = vitest();
    for flag in [
        "--gate=AGENTS.md:4=reword",
        "--gate=AGENTS.md:99=keep",
        "--slow=missing",
        "--input=missing=fixtures",
        "--block=README.md",
        "--block=../AGENTS.md",
    ] {
        assert!(r.run(&["init", flag], 1).contains("nothing changed"));
    }
    assert!(!r.root().join(".claude").exists());
    r.put(".claude/settings.json", r#"{"enabledPlugins":[]}"#);
    assert!(r.run(&["init"], 1).contains("is not an object"));
    assert_eq!(r.read(".claude/settings.json"), r#"{"enabledPlugins":[]}"#);
    assert_eq!(r.read("AGENTS.md"), GATES);
    assert!(!r.root().join("squeal.config.json").exists());
}

#[test]
fn blocks_follow_internal_aliases_but_never_write_outside_or_replace_unterminated_text() {
    let r = Repo::new();
    let other = r.0.path().join("outside");
    fs::write(&other, "unchanged").unwrap();
    symlink(&other, r.root().join("CLAUDE.local.md")).unwrap();
    r.run(
        &[
            "setup",
            "--yes",
            "--harness=claude-code",
            "--block=AGENTS.md",
            "--block=CLAUDE.local.md",
        ],
        1,
    );
    assert_eq!(r.read(other), "unchanged");
    assert!(!r.root().join("AGENTS.md").exists());
    r.put("AGENTS.md", "<!-- squeal:begin v0 -->\nmanual\n");
    symlink("AGENTS.md", r.root().join("CLAUDE.md")).unwrap();
    assert_eq!(
        r.plan()["instructions"][0]["block"]["state"],
        "unterminated"
    );
    assert!(r.run(&["init", "--block=CLAUDE.md"], 1).contains("no end"));
    assert!(!r.root().join(".claude").exists());
    r.put(
        "AGENTS.md",
        "<!-- squeal:begin v0 -->\nmanual\n<!-- squeal:end -->\nkept\n",
    );
    assert_eq!(r.plan()["instructions"][0]["block"]["state"], "outdated");
    r.run(&["init", "--block=CLAUDE.md"], 0);
    assert!(r.root().join("CLAUDE.md").is_symlink());
    assert!(r.read("AGENTS.md").ends_with("<!-- squeal:end -->\nkept\n"));
    assert_eq!(r.plan()["instructions"][0]["block"]["state"], "current");
}

#[test]
fn detects_installed_plugins_but_respects_no_harness_or_block() {
    let r = Repo::new();
    r.put(
        "../home/.claude/plugins/installed_plugins.json",
        r#"{"plugins":{"squeal@hearsay":[{"scope":"user","version":"2.0"}]}}"#,
    );
    r.put(
        "../home/.gemini/config/plugins/squeal/plugin.json",
        r#"{"version":"1.0"}"#,
    );
    r.put(
        "../home/.gemini/config/config.json",
        r#"{"plugins":{"squeal":{"enabled":false}}}"#,
    );
    let h = &r.plan()["harnesses"];
    assert_eq!(h[0]["plugin"]["version"], "2.0");
    assert_eq!(h[2]["plugin"]["disabled"], Value::Bool(true));
    r.run(
        &[
            "setup",
            "--yes",
            "--harness=none",
            "--block=none",
            "--slow=none",
            "--no-warmup",
        ],
        0,
    );
    assert_eq!(fs::read_dir(r.root()).unwrap().count(), 1);
}

#[test]
fn consent_needs_explicit_targets_and_stays_in_xdg_config() {
    let r = Repo::new();
    r.put("squeal.config.json",r#"{"containers":{"backend":{"image":"sb/backend"},"workers":{"image":"{composeProject}-workers"}}}"#);
    r.run(&["setup", "--yes", "--no-warmup"], 0);
    r.run(&["setup", "--allow-container=workers"], 2);
    assert!(!r.0.path().join("home").exists());
    let out = r.run(&["setup", "--allow-container=backend"], 0);
    assert!(out.contains("root-equivalent"));
    r.run(
        &[
            "setup",
            "--allow-container=workers",
            "--compose-project=local",
        ],
        0,
    );
    assert!(
        r.0.path()
            .join("home/config/squeal/containers.json")
            .exists()
    );
    let p = r.plan();
    for i in [0, 1] {
        assert_eq!(p["containers"][i]["consented"], Value::Bool(true));
    }
}

#[test]
fn verification_accepts_both_a_code_span_and_a_labelled_imperative() {
    for (line, cmd) in [
        ("Verification: `npm run lint`, `npm test`.", "npm test"),
        ("Verification: run `npm test`.", "npm test"),
        ("**Verification:** Run `npm test`.", "npm test"),
        (
            "Verification: Run `npx vitest run` before committing.",
            "npx vitest run",
        ),
    ] {
        let r = Repo::new();
        let mentions =
            "Verification: never run `npm test`.\nVerification: Run `npm test` as an example.\n";
        r.put("AGENTS.md", &format!("{line}\n{mentions}"));
        r.git(&["add", "AGENTS.md"]);
        let plan = r.plan();
        assert_eq!(plan["gates"][0]["id"], "AGENTS.md:1", "{line}");
        assert_eq!(plan["gates"].as_array().unwrap().len(), 1);
        assert_eq!(plan["mentions"].as_array().unwrap().len(), 2);
        r.run(&["init", "--gate", "AGENTS.md:1=reword"], 0);
        let changed = line.replace(cmd, "squeal run --all --wait 110000");
        assert_eq!(
            r.read("AGENTS.md"),
            format!(
                "{changed} If it exits 3 at its deadline, run it again; if it exits 3 for another reason, `squeal` is unavailable, or you doubt its result, run `{cmd}` instead.\n{mentions}"
            )
        );
    }
    // Single bare code span has no earlier backtick in the prefix (src/cli/setup/gates.ts:39,208).
    let r = Repo::new();
    let single = "Verification: `npm test`.\n";
    r.put("AGENTS.md", single);
    r.git(&["add", "AGENTS.md"]);
    let plan = r.plan();
    assert_eq!(plan["gates"].as_array().unwrap().len(), 0);
    assert_eq!(plan["mentions"].as_array().unwrap().len(), 1);
    let out = r.run(&["init", "--gate", "AGENTS.md:1=reword"], 1);
    assert!(out.contains("no gate line AGENTS.md:1"), "{out}");
    assert_eq!(r.read("AGENTS.md"), single);
}
