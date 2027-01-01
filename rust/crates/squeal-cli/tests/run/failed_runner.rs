//! 003-52: a runner that cannot list costs only its own files, and no command
//! calls the worktree clean while one is failed. Its recovery needs no restart.
use super::{
    FAIL,
    repairs::{gate, until},
    repo::Repo,
};
use squeal_json::{Value, parse};
use std::fs;

mod partial;
mod told;

const NODE: &str = r#""nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"#;
const NAMED: &str = "the vitest runner could not list its test files: ";

fn config(runners: &str) -> String {
    format!(
        r#"{{{runners}"baseline":{{"onStart":"lookup-then-run-missing"}},"coverage":{{"enabled":false}}}}"#
    )
}
/// A healthy node:test project beside a Vite config that names Vitest.
fn mixed(runners: &str) -> Repo {
    let r = Repo::new();
    r.put("squeal.config.json", &config(runners));
    r.put(".gitignore", "node_modules/\n");
    r.put(
        "vite.config.mjs",
        "// vitest\nexport default {test:{include:['*.spec.mjs']}};",
    );
    r.put("v.spec.mjs", "import {it} from 'vitest'; it('v',()=>{});");
    let _ = fs::create_dir(r.root.join("node_modules"));
    r
}
/// Projects whose own Node is an ignored link, which `gone` takes away and
/// `back` restores: no watched file and no revision changes with it.
fn own(healthy: &str, names: &[&str]) -> Repo {
    let r = Repo::new();
    let mut projects: Vec<_> = (!healthy.is_empty())
        .then(|| healthy.to_owned())
        .into_iter()
        .collect();
    projects.extend(names.iter().map(|n| {
        format!(r#"{{"name":"{n}","node":"./node_modules/{n}","include":["{n}.spec.mjs"]}}"#)
    }));
    let nodes = format!(r#""nodeTest":[{}],"#, projects.join(","));
    r.put("squeal.config.json", &config(&nodes));
    r.put(".gitignore", "node_modules/\n");
    let _ = fs::create_dir(r.root.join("node_modules"));
    for name in names {
        r.put(
            &format!("{name}.spec.mjs"),
            "import t from 'node:test'; t('own',()=>{});",
        );
        back(&r, name);
    }
    r
}
const APP: &str = r#"{"name":"app","include":["**/*.test.mjs"]}"#;
const GONE: &str = "the node-test runner of project one could not list its test files: ";
fn back(r: &Repo, name: &str) {
    let path = std::env::var_os("PATH").unwrap();
    let mut nodes = std::env::split_paths(&path).map(|dir| dir.join("node"));
    let node = nodes.find(|node| node.is_file()).expect("node on PATH");
    std::os::unix::fs::symlink(node, r.root.join("node_modules").join(name)).unwrap();
}
fn gone(r: &Repo, name: &str) {
    fs::remove_file(r.root.join("node_modules").join(name)).unwrap();
}
fn status(r: &Repo, args: &[&str], code: i32) -> Value {
    let out = r
        .cmd(env!("CARGO_BIN_EXE_squeal"))
        .args(["status", "--json"])
        .args(args)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(code), "{args:?} {out:?}");
    parse(str::from_utf8(&out.stdout).unwrap()).unwrap()
}
fn incomplete(text: &str) {
    unlisted(text, NAMED);
}
fn unlisted(text: &str, named: &str) {
    assert!(text.contains(named), "{text}");
    for claim in ["every test file", "completed at", "Checkpoint completed"] {
        assert!(!text.contains(claim), "{claim}: {text}");
    }
}

#[test]
fn the_healthy_files_are_answered_and_nothing_is_called_complete() {
    let r = mixed(NODE);
    let warm = r.cli(&["warmup"], 3);
    incomplete(&warm);
    assert!(!warm.contains("npx vitest run"), "{warm}");
    let all = r.cli(&["run", "--all", "--wait", "20000"], 3);
    incomplete(&all);
    assert!(all.contains("from the other runners: no known"), "{all}");
    let s = status(&r, &[], 0);
    assert_eq!(s["fullSuite"]["atCurrentRevision"], Value::Bool(false));
    assert_eq!(s["failedRunners"][0]["runner"], "vitest");
    assert_eq!(s["testFileCounts"]["current"], 1);
    let text = r.cli(&["status"], 0);
    assert!(
        text.contains(NAMED) && !text.contains("all 1 test"),
        "{text}"
    );

    // A look with a failed runner is a look: each command answers (032-1267).
    for args in [
        &["why", "x.test.mjs (file-level)"][..],
        &["checks"],
        &["failures"],
        &["code"],
    ] {
        let text = r.cli(args, 0);
        assert!(!text.contains("No verdict"), "{args:?}: {text}");
    }
    let text = r.cli(&["failures"], 0);
    assert!(
        text.contains(NAMED) && text.contains("No stored failures"),
        "{text}"
    );
    let own = r.cli(&["status", "--wait", "10000", "x.test.mjs"], 0);
    assert!(own.contains("1 test file, each with a current"), "{own}");
    let other = r.cli(&["status", "--wait", "10000", "v.spec.mjs"], 3);
    assert!(other.contains("a failed runner's may") && other.contains(NAMED));
    let other = status(&r, &["--wait", "10000", "v.spec.mjs"], 3);
    assert_eq!(other["wait"]["reason"], "runner-failed");
    assert_eq!(other["wait"]["complete"], Value::Bool(false));

    // A known failure of a healthy runner keeps its exit code.
    r.put("y.test.mjs", FAIL);
    for args in [&["warmup"][..], &["run", "--all", "--wait", "20000"]] {
        let text = r.cli(args, 1);
        incomplete(&text);
        assert!(text.contains("ouch"), "{text}");
    }
}

#[test]
fn a_failed_listing_after_restart_explains_the_unknown_file_without_a_run() {
    let r = own("", &["one"]);
    r.cli(&["run", "--all", "--wait", "30000"], 0);
    r.stop();
    gone(&r, "one");
    r.cli(&["start"], 0);
    until(|| status(&r, &[], 0).get("failedRunners").is_some());
    assert_eq!(status(&r, &[], 0)["testFileCounts"]["unknown"], 1);
    for args in [&["checks"][..], &["why", "one.spec.mjs (file-level)"]] {
        let text = r.cli(args, 0);
        assert!(text.contains("unknown") && text.contains(GONE), "{text}");
    }
    back(&r, "one");
    all_back(&r, 1);
}

#[test]
fn a_stored_clean_checkpoint_does_not_outlive_its_runner() {
    let r = own(APP, &["one"]);
    r.cli(&["run", "--all", "--wait", "30000"], 0);
    let s = status(&r, &[], 0);
    assert_eq!(s["fullSuite"]["atCurrentRevision"], Value::Bool(true));
    let revision = s["revision"].clone();
    r.stop();
    gone(&r, "one");
    unlisted(&r.cli(&["warmup"], 3), GONE);
    let s = status(&r, &["--wait", "10000", "one.spec.mjs"], 3);
    assert_eq!(s["revision"], revision);
    assert_eq!(s["fullSuite"]["atCurrentRevision"], Value::Bool(false));
    assert_eq!(s["testFileCounts"]["current"], 1);
    let file = &s["wait"]["testFiles"][0];
    assert_eq!(file["path"], "one.spec.mjs");
    assert_ne!(file["state"], "current");
    let reason = file["reason"].as_str().unwrap();
    assert!(reason.contains(GONE), "{reason}");
    // The live listing has only the healthy project. Registration must
    // still account for the stored file of the other project.
    let event = squeal_json::object! {
        "cwd"=>r.root.to_str().unwrap(),
        "session_id"=>"s",
        "hook_event_name"=>"SessionStart", "source"=>"startup"
    };
    r.put("../event", &squeal_json::to_string(&event));
    let hook = r
        .cmd(env!("CARGO_BIN_EXE_squeal"))
        .args(["hook", "claude-code", "session-start"])
        .stdin(fs::File::open(r.root.join("../event")).unwrap())
        .output()
        .unwrap();
    let text = String::from_utf8(hook.stdout).unwrap();
    assert!(text.contains("unknown") && text.contains(GONE), "{text}");
    // The link is outside git: the next request finds it.
    back(&r, "one");
    let all = r.cli(&["run", "--all", "--wait", "30000"], 0);
    assert!(all.contains("2 test files, 2 already current"), "{all}");
    let s = status(&r, &["--wait", "10000", "one.spec.mjs"], 0);
    assert_eq!(s["fullSuite"]["atCurrentRevision"], Value::Bool(true));
    assert_eq!(s.get("failedRunners"), None);
}

/// Nothing here is listed any more, whatever an older clean checkpoint says.
fn nothing_left(r: &Repo, named: &str, failed: usize, files: i64) {
    for args in [&["run", "--all", "--wait", "20000"][..], &["warmup"]] {
        let start = std::time::Instant::now();
        unlisted(&r.cli(args, 3), named);
        assert!(start.elapsed().as_secs() < 15, "{args:?} waited");
    }
    let s = status(r, &[], 0);
    assert_eq!(s["fullSuite"]["atCurrentRevision"], Value::Bool(false));
    assert_eq!(s["testFileCounts"]["current"], 0);
    assert_eq!(s["testFileCounts"]["unknown"], files);
    assert_eq!(s["failedRunners"].as_array().unwrap().len(), failed);
    let text = r.cli(&["status", "--full"], 0);
    assert!(text.contains(named), "{text}");
    assert!(!text.contains("completed at revision"), "{text}");
}
fn all_back(r: &Repo, files: usize) {
    let all = r.cli(&["run", "--all", "--wait", "30000"], 0);
    let current = format!("{files} already current, 0 run now");
    assert!(all.contains(&current), "{all}");
    let s = status(r, &[], 0);
    assert_eq!(s["fullSuite"]["atCurrentRevision"], Value::Bool(true));
    assert_eq!(s.get("failedRunners"), None);
}

#[test]
fn the_loss_of_every_node_ends_an_older_clean_checkpoint() {
    for names in [&["one"][..], &["one", "two"]] {
        let r = own("", names);
        r.cli(&["run", "--all", "--wait", "30000"], 0);
        for restart in [true, false] {
            if restart {
                r.stop();
            }
            names.iter().for_each(|name| gone(&r, name));
            nothing_left(&r, GONE, names.len(), names.len() as i64);
            names.iter().for_each(|name| back(&r, name));
            all_back(&r, names.len());
        }
    }
}

/// A checkpoint left open by a stop, whose x.test.mjs was still running. The
/// next daemon has to end it, and never as completed.
fn resumed(projects: &str, before: bool) {
    let r = own("", &["one"]);
    r.put(
        "squeal.config.json",
        &config(&format!(r#""nodeTest":[{projects}],"#)),
    );
    gate(&r, "x");
    if before {
        gone(&r, "one");
    }
    let text = r.cli(&["run", "--all"], 0);
    let id = text.split_whitespace().nth(1).unwrap().to_owned();
    until(|| r.root.join("../started-x").exists());
    r.cli(&["stop"], 0);
    let end = || -> Option<String> {
        let sql = "SELECT end_state FROM checkpoints WHERE id=?";
        r.db().query_row(sql, [&id], |row| row.get(0)).unwrap()
    };
    assert_eq!(end(), None);
    if !before {
        gone(&r, "one");
    }
    r.put("../done-x", "");
    r.cli(&["start"], 0);
    until(|| end().is_some());
    assert_eq!(end().as_deref(), Some("abandoned"));
    let s = status(&r, &[], 0);
    assert_eq!(s["fullSuite"]["atCurrentRevision"], Value::Bool(false));
    assert_eq!(s["failedRunners"][0]["project"], "one");
}

#[test]
fn an_open_checkpoint_is_not_completed_after_a_restart_beside_a_failed_runner() {
    let app = r#"{"name":"app","include":["x.test.mjs"]}"#;
    let one = r#"{"name":"one","node":"./node_modules/one","include":["one.spec.mjs"]}"#;
    let both = format!("{app},{one}");
    // The runner failed before the request, so the resumed selection is proven.
    resumed(&both, true);
    // It fails while the daemon is down: its file is selected but not listed.
    resumed(&both, false);
    // It was the only one, so nothing is ever listed again.
    resumed(&one.replace("one.spec.mjs", "x.test.mjs"), false);
}

#[test]
fn settings_that_no_longer_load_end_an_older_clean_checkpoint() {
    let r = own("", &["one"]);
    let good = fs::read_to_string(r.root.join("squeal.config.json")).unwrap();
    r.cli(&["run", "--all", "--wait", "30000"], 0);
    let why = "no runner could list its test files: squeal.config.json: ";
    for bad in [r#"{"inputs":7}"#, r#"{"nodeTest":["#] {
        r.cli(&["stop"], 0);
        r.put("squeal.config.json", bad);
        nothing_left(&r, why, 1, 1);
        let text = r.cli(&["status"], 0);
        assert!(
            text.contains("line 1:") && !text.contains("the defaults apply"),
            "{text}"
        );
        r.put("squeal.config.json", &good);
        all_back(&r, 1);
    }
}

/// 032-905: it registered again for 30 s, then blamed a daemon that answers.
#[test]
fn a_start_says_at_once_which_setting_no_daemon_can_work_with() {
    let r = own("", &["one"]);
    let good = fs::read_to_string(r.root.join("squeal.config.json")).unwrap();
    let start = || {
        let mut cmd = r.cmd(env!("CARGO_BIN_EXE_squeal"));
        let began = std::time::Instant::now();
        let out = cmd.arg("start").output().unwrap();
        assert!(began.elapsed().as_secs() < 15, "{out:?}");
        (out.status.code(), String::from_utf8(out.stderr).unwrap())
    };
    // In a worktree that no daemon has listed yet, and in one that is known.
    for bad in [r#"{"inputs":7}"#, r#"{"remote":{"allowed":7}}"#] {
        r.put("squeal.config.json", bad);
        let (code, said) = start();
        assert_eq!(code, Some(1), "{said}");
        let failed = status(&r, &[], 0)["failedRunners"][0]["message"].clone();
        let why = failed.as_str().unwrap().to_owned();
        assert!(why.contains("squeal.config.json: "), "{why}");
        assert!(said.trim_end().ends_with(&why), "{said}");
        // The recorded reason does not hold back a start that can work.
        r.put("squeal.config.json", &good);
        assert_eq!(start(), (Some(0), String::new()));
        r.cli(&["run", "--all", "--wait", "30000"], 0);
        r.stop();
    }
}

/// The healthy file runs until the test lets it go; the runner is installed meanwhile.
fn recovers_during(force: bool) -> Repo {
    let r = own(APP, &["one"]);
    gone(&r, "one");
    let at = |name: &str| r.root.join("node_modules").join(name);
    r.put(
        "x.test.mjs",
        "import t from 'node:test'; import fs from 'node:fs';
        t('x',async()=>{fs.writeFileSync('node_modules/started','');
          while(!fs.existsSync('node_modules/go')) await new Promise(r=>setTimeout(r,20));});",
    );
    let mut args = vec!["run", "--all", "--wait", "40000"];
    if force {
        fs::write(at("go"), "").unwrap();
        unlisted(&r.cli(&args, 3), GONE);
        fs::remove_file(at("go")).unwrap();
        fs::remove_file(at("started")).unwrap();
        args.push("--force");
    }
    let run = r
        .cmd(env!("CARGO_BIN_EXE_squeal"))
        .args(args)
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let end = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while !at("started").exists() {
        assert!(std::time::Instant::now() < end, "the healthy file starts");
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert_eq!(status(&r, &[], 0)["failedRunners"][0]["project"], "one");
    // A discovery never runs beside a node:test pass, so the runner lists
    // again when this pass has ended.
    back(&r, "one");
    fs::write(at("go"), "").unwrap();
    let out = run.wait_with_output().unwrap();
    let text = String::from_utf8(out.stdout).unwrap() + str::from_utf8(&out.stderr).unwrap();
    // It covers the recovered file or does not call itself complete.
    let covered = text.contains("2 test files") && text.contains("completed at");
    let code = if covered { 0 } else { 3 };
    assert_eq!(out.status.code(), Some(code), "{text}");
    assert!(covered || !text.contains("completed at"), "{text}");
    r
}

#[test]
fn a_runner_that_recovers_during_a_request_is_not_left_out_of_it() {
    for force in [false, true] {
        let r = recovers_during(force);
        let all = r.cli(&["run", "--all", "--wait", "30000"], 0);
        assert!(all.contains("2 test files"), "{all}");
    }
}

#[test]
fn a_lone_failed_runner_ends_each_command_with_its_reason() {
    let r = mixed("");
    for (args, code) in [
        (&["warmup"][..], 3),
        (&["run", "--all", "--wait", "60000"], 3),
        (&["status", "--wait", "60000", "x.test.mjs"], 3),
        (&["status", "--wait", "60000"], 3),
    ] {
        let start = std::time::Instant::now();
        let text = r.cli(args, code);
        assert!(text.contains(NAMED), "{text}");
        assert!(start.elapsed().as_secs() < 25, "{args:?}: {text}");
    }
    let s = status(&r, &[], 0);
    assert_eq!(s["testFilesListed"], Value::Bool(false));
    assert_eq!(s["failedRunners"][0]["runner"], "vitest");
    assert!(!r.cli(&["status"], 0).contains("still"));
}

#[test]
fn two_failed_runners_are_both_named() {
    let r = mixed(
        r#""nodeTest":[{"name":"app","include":["**/*.test.mjs"]},
        {"name":"old","node":"/nonexistent/node","include":["**/*.old.mjs"]}],"#,
    );
    let all = r.cli(&["run", "--all", "--wait", "20000"], 3);
    incomplete(&all);
    assert!(
        all.contains("the node-test runner of project old could not list"),
        "{all}"
    );
    r.cli(&["status", "--wait", "10000", "x.test.mjs"], 0);
}

#[test]
fn runners_that_list_nothing_are_not_failed() {
    let r = Repo::new();
    r.put(
        "squeal.config.json",
        &config(r#""nodeTest":[{"name":"app","include":["none/*.test.mjs"]}],"#),
    );
    let warm = r.cli(&["warmup"], 3);
    assert!(warm.contains("or `node --test`."), "{warm}");
    assert!(!warm.contains("could not list"), "{warm}");
    assert_eq!(status(&r, &[], 0).get("failedRunners"), None);
}

#[test]
fn repaired_settings_run_at_once() {
    let r = own("", &["one"]);
    let good = fs::read_to_string(r.root.join("squeal.config.json")).unwrap();
    // With no earlier settings a missing key input stops registration.
    for command in [&["run", "--all", "--wait", "30000"][..], &["warmup"]] {
        r.stop();
        r.put("squeal.config.json", r#"{"inputs":7}"#);
        r.cli(&["run", "--all", "--wait", "20000"], 3);
        r.put("squeal.config.json", &good);
        r.cli(command, 0);
    }
}

#[test]
fn a_locked_store_does_not_hold_an_answer_past_its_deadline() {
    let r = own("", &["one"]);
    r.cli(&["run", "--all", "--wait", "30000"], 0);
    r.stop();
    let paths = squeal_store::layout::StorePaths::of(&r.root.join(".git"));
    let db = rusqlite::Connection::open(&paths.store).unwrap();
    db.execute_batch("PRAGMA locking_mode=EXCLUSIVE; BEGIN EXCLUSIVE;")
        .unwrap();
    let start = std::time::Instant::now();
    r.cli(&["run", "--all", "--wait", "10"], 3);
    let took = start.elapsed();
    assert!(took.as_secs() < 3, "{took:?}");
}

#[test]
fn prepared_node_projects_are_skipped_with_one_note_even_across_a_reload() {
    let r = Repo::new();
    let prepared =
        r#"{"name":"prep","include":["p.spec.mjs"],"prepare":{"command":["node","prepare.mjs"]}}"#;
    r.put("p.spec.mjs", "throw Error('not prepared');");
    let key = "squeal.config.json";
    r.put(key, &config(&format!(r#""nodeTest":[{prepared},{APP}],"#)));
    r.cli(&["run", "--all", "--wait", "20000"], 0);
    r.put(key, &config(&format!(r#""nodeTest":[{prepared}],"#)));
    let said = r.cli(&["run", "--all", "--wait", "10000"], 0);
    assert!(
        said.contains("0 test files, 0 already current, 0 run now"),
        "{said}"
    );
    let notes = r.cli(&["status", "--notes"], 0);
    let why = r#"node-test project "prep" has a prepare command, so Squeal does not run its tests in the background; squeal code --base runs the prepare, then them"#;
    assert_eq!(notes.matches(why).count(), 1, "{notes}");
}

#[test]
fn invalid_settings_do_not_stop_the_other_checks_or_repeat_a_problem_after_restart() {
    let r = Repo::new();
    let unknown = r#""runner":{"extra":1,"tierSize":0},"#;
    r.put("squeal.config.json", &config(&format!("{unknown}{NODE}")));
    for _ in 0..2 {
        r.cli(&["start"], 0);
        r.cli(&["run", "--all", "--wait", "20000"], 0);
        let s = status(&r, &[], 0);
        assert_eq!(s["configProblems"].as_array().unwrap().len(), 2);
        assert_eq!(s["ignoredConfig"][0]["key"], "runner.extra");
        assert_eq!(s.get("failedRunners"), None);
        let notes = r.cli(&["status", "--notes"], 0);
        assert_eq!(
            notes.matches("squeal.config.json: unknown key").count(),
            1,
            "{notes}"
        );
        r.cli(&["stop"], 0);
    }
}

#[test]
fn a_bad_trigger_holds_only_its_group_and_names_the_line_in_status() {
    let r = Repo::new();
    let groups = r#""checks":[{"name":"heavy", "runner":"nodeTest", "tests":["slow.test.mjs"],
        "at":"manua"}],"#;
    r.put("squeal.config.json", &config(&format!("{groups}{NODE}")));
    r.put("slow.test.mjs", "throw Error('manual only');");
    // Repo already has one passing file outside this group.
    r.cli(&["start"], 0);
    let s = status(&r, &["--wait", "20000", "x.test.mjs"], 0);
    let why = "squeal.config.json:2: heavy held for manual runs; correct checks[0].at";
    assert_eq!(s["configFallback"], why);
    let text = r.cli(&["status"], 0);
    assert!(text.contains(why) && !text.contains("left out"), "{text}");
    assert_eq!(s["testFileCounts"]["current"], 1);
}
