//! 032-1173. The bytes a test replaces are not evidence for its own run
//! when the runtime rule applies. A runner import is always evidence.
use super::{nested_repository::git, repo::Repo};
use std::fs;

const WRITE: &str =
    "fs.writeFileSync('data.json',JSON.stringify(Date.now()));fs.readFileSync('data.json');";
const RUN: &[&str] = &["run", "browser", "a.test.mjs", "--wait", "15000"];

fn repo(path: &str, creates: bool, body: &str, node: bool) -> Repo {
    let r = Repo::new();
    let (from, runner, project, more) = if node {
        (
            "node:test",
            "nodeTest",
            "app",
            r#""nodeTest":[{"name":"app","include":["*.test.mjs"]}],"#,
        )
    } else {
        r.only_vitest("maxWorkers:2", "");
        ("vitest", "vitest", "", "")
    };
    r.put(
        "squeal.config.json",
        &format!(
            r#"{{{more}
        "baseline":{{"onStart":"lookup-only"}}, "coverage":{{"enabled":false}},
        "complexity":{{"enabled":false}}, "observe":{{"runtimeInputs":true}},
        "checks":[{{"name":"browser","runner":"{runner}","at":"manual"}}],
        "runtimeFiles":[{{"project":"{project}","tests":["**/a.test.mjs"],
          "paths":["{path}"],"createdByRun":{creates}}}]}}"#
        ),
    );
    r.put("dep.mjs", "export const value = true;");
    r.put("a.test.mjs", &format!("import {{test}} from '{from}'; import fs from 'node:fs'; import {{value}} from './dep.mjs'; test('works',()=>{{fs.appendFileSync('../runs','x'); if(!value)throw Error('wrong'); {body}}});"));
    if !creates {
        r.put("data.json", "0");
    }
    git(&r, &r.root, &["add", "."]);
    git(&r, &r.root, &["commit", "-qm", "fixture"]);
    r
}
fn runs(r: &Repo) -> usize {
    fs::read(r.root.join("../runs")).unwrap().len()
}
#[track_caller]
fn full(r: &Repo, line: &str) {
    let text = r.cli(&["status", "--full"], 0);
    assert!(text.contains(line), "{text}");
}

#[test]
#[ignore = "requires pnpm install"]
fn rewrite_and_an_external_edit_ignore_only_the_bytes() {
    let r = repo("data.json", false, WRITE, false);
    r.cli(RUN, 0);
    assert_eq!(runs(&r), 1);
    r.put("data.json", "7");
    r.cli(RUN, 0);
    assert_eq!(runs(&r), 1);
    full(
        &r,
        "Runtime file: data.json (observed bytes excluded by policy) [:a.test.mjs]",
    );
    fs::remove_file(r.root.join("data.json")).unwrap();
    // The run at the missing key brings it back. The previous pass applies again.
    r.cli(RUN, 0);
    assert_eq!(runs(&r), 2);
}

#[test]
#[ignore = "requires pnpm install"]
fn conflict_keeps_the_import_and_its_bytes() {
    let r = repo("dep.mjs", true, "", false);
    r.cli(RUN, 0);
    assert_eq!(runs(&r), 1);
    full(
        &r,
        "Runtime file conflict: dep.mjs (runner import, snapshot or unresolved candidate) [:a.test.mjs]",
    );
    r.put("dep.mjs", "export const value = false;");
    r.cli(RUN, 1);
    assert_eq!(runs(&r), 2);
}

#[test]
#[ignore = "requires pnpm install"]
fn missing_at_first_and_made_by_the_run() {
    let r = repo("data.json", true, WRITE, false);
    r.cli(RUN, 0);
    assert_eq!(runs(&r), 1);
}

#[test]
#[ignore = "requires pnpm install"]
fn still_missing_at_the_end() {
    let r = repo("data.json", true, "", false);
    r.cli(RUN, 3);
    assert_eq!(runs(&r), 1);
    full(
        &r,
        "a.test.mjs: ran, nothing recorded: runtime files declared createdByRun were missing or not regular files when the run ended (data.json) (paths: data.json)",
    );
}

#[test]
#[ignore = "requires pnpm install"]
fn an_ordinary_read_is_still_unproven() {
    let r = repo("other.json", false, WRITE, false);
    r.cli(RUN, 3);
    assert_eq!(runs(&r), 3);
    full(&r, "inputs changed during 3 runs in a row");
}

#[test]
fn node_test_rewrite() {
    let r = repo("data.json", false, WRITE, true);
    r.cli(RUN, 0);
    assert_eq!(runs(&r), 1);
}

#[test]
#[ignore = "requires pnpm install"]
fn a_rule_in_one_project_does_not_cover_the_other() {
    let r = repo("data.json", false, WRITE, false);
    r.put("vitest.config.mjs", "export default {test:{projects:['left','right'].map(name=>({test:{name,include:['*.test.mjs']}}))}};");
    let config = fs::read_to_string(r.root.join("squeal.config.json")).unwrap();
    r.put(
        "squeal.config.json",
        &config.replace(r#""project":"""#, r#""project":"left""#),
    );
    r.cli(RUN, 3);
    let output = r
        .cmd(env!("CARGO_BIN_EXE_squeal"))
        .args(["status", "--json", "a.test.mjs"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(3), "{output:?}");
    let status = squeal_json::parse(std::str::from_utf8(&output.stdout).unwrap()).unwrap();
    let rows = status["selection"]["testFiles"].as_array().unwrap();
    assert_eq!(rows.len(), 2);
    for row in rows {
        assert_eq!(
            row["state"] == "current",
            row["project"] == "left",
            "{row:?}"
        );
    }
    full(
        &r,
        "Runtime file: data.json (observed bytes excluded by policy) [left:a.test.mjs]",
    );
    assert_eq!(runs(&r), 4);
}

#[test]
#[ignore = "requires pnpm install"]
fn a_folder_glob_and_a_missing_file_without_created_by_run() {
    let r = repo("data.json", false, WRITE, false);
    fs::remove_file(r.root.join("data.json")).unwrap();
    fs::create_dir(r.root.join("unit")).unwrap();
    let body = fs::read_to_string(r.root.join("a.test.mjs")).unwrap();
    fs::remove_file(r.root.join("a.test.mjs")).unwrap();
    r.put("unit/a.test.mjs", &body.replace("./dep.mjs", "../dep.mjs"));
    r.put(
        "vitest.config.mjs",
        "export default {test:{include:['unit/*.test.mjs']}};",
    );
    r.cli(&["run", "browser", "unit/a.test.mjs", "--wait", "15000"], 0);
    assert_eq!(runs(&r), 2);
}

#[test]
fn unmatched_rule_is_not_reported_as_an_applied_exclusion() {
    let r = repo("data.json", false, "", true);
    let config = fs::read_to_string(r.root.join("squeal.config.json")).unwrap();
    r.put(
        "squeal.config.json",
        &config.replace("**/a.test.mjs", "unit/*.test.mjs"),
    );
    r.cli(RUN, 0);
    full(
        &r,
        r#"runtimeFiles: project "app", tests unit/*.test.mjs: no current reader"#,
    );
}

#[test]
#[ignore = "requires pnpm install"]
fn a_reader_with_both_kinds_of_input_still_rejects_an_ordinary_write() {
    let body = format!(
        "{WRITE} fs.writeFileSync('plain.txt',String(Date.now())); fs.readFileSync('plain.txt');"
    );
    let r = repo("data.json", false, &body, false);
    r.put("plain.txt", "0");
    r.cli(RUN, 3);
    assert_eq!(runs(&r), 3);
    full(&r, "inputs changed during 3 runs in a row");
}

#[test]
fn a_rename_over_the_input_is_not_a_new_name() {
    let body = "fs.writeFileSync('new',String(Date.now()));fs.renameSync('new','data.json');fs.readFileSync('data.json');";
    let r = repo("data.json", false, body, true);
    r.cli(RUN, 0);
    assert_eq!(runs(&r), 1);
}

// 032-1160 and 032-1173: one run, one write batch, two kinds of runtime path.
#[test]
#[ignore = "requires pnpm install"]
fn a_created_output_and_an_excluded_rewrite_can_share_a_run() {
    let body =
        format!("{WRITE} fs.writeFileSync('made',String(Date.now())); fs.readFileSync('made');");
    let r = repo("data.json", false, &body, false);
    let config = fs::read_to_string(r.root.join("squeal.config.json")).unwrap();
    r.put("squeal.config.json", &config.replace(r#""runtimeFiles":["#,
        r#""runtimeFiles":[{"project":"","tests":["a.test.mjs"],"paths":["made"],"createdByRun":true},"#));
    r.cli(RUN, 0);
    assert_eq!(runs(&r), 1);
    full(
        &r,
        "Runtime file: made (observed bytes excluded by policy) [:a.test.mjs]",
    );
}

#[test]
fn a_remote_run_makes_the_file_there() {
    let r = repo("data.json", true, WRITE, true);
    r.put("a.test.mjs", &format!("import {{test}} from 'node:test'; import fs from 'node:fs'; test('makes',()=>{{{WRITE}}});"));
    git(&r, &r.root, &["commit", "-qam", "without counter"]);
    let home = r.root.parent().unwrap();
    let path = crate::daemon::remote::configure(&r.root, home, "remote");
    let pools = home.join(".config/squeal/pools.json");
    let settings = fs::read_to_string(&pools).unwrap();
    fs::write(
        &pools,
        settings.replace(
            r#""planning":"remote""#,
            r#""planning":"remote","environmentMode":"remote-key""#,
        ),
    )
    .unwrap();
    let out = r
        .cmd(env!("CARGO_BIN_EXE_squeal"))
        .env("PATH", path)
        .args(RUN)
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    assert!(home.join("ssh.log").exists());
    assert!(!r.root.join("data.json").exists());
}
