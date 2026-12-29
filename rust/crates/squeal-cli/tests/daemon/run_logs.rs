//! 032-1131. The log outlives both acknowledgement and daemon shutdown.
use super::*;
use squeal_json::Value;

fn failed(r: &Repo, mut cli: Command, runner: &str) -> (PathBuf, Value) {
    fs::write(r.root.join("x.test.mjs"),format!("import {{test}} from '{runner}'; test('fails here',()=>{{console.log('the output');console.error('the warning');throw Error('test failure');}});")).unwrap();
    let mut child = cli.args(["daemon", "."]).spawn().unwrap();
    r.ready();
    let result = r
        .cli()
        .args(["status", "x.test.mjs", "--wait=15000"])
        .output()
        .unwrap();
    r.shutdown();
    assert!(child.wait().unwrap().success());
    assert_eq!(result.status.code(), Some(1), "{result:?}");
    let output = r
        .cli()
        .args(["why", "fails here", "--include-logs", "--json"])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let why = squeal_json::parse(std::str::from_utf8(&output.stdout).unwrap()).unwrap();
    let log = &why["runLog"];
    let run = r
        .root
        .join(".git/squeal/runs")
        .join(log["runId"].as_str().unwrap());
    (run, log.clone())
}

fn node(away: bool) {
    let r = Repo::new();
    seed(&r.root, &r.runtime);
    let mut cli = r.cli();
    if away {
        cli.env("PATH", remote::configure(&r.root, &r.runtime, "remote"));
    }
    let (run, log) = failed(&r, cli, "node:test");
    if away {
        assert!(r.runtime.join("ssh.log").exists());
    }
    assert_eq!(log["state"], "node-test", "{log}");
    let project = run.join("node-test/app");
    assert_eq!(log["path"], project.join("stdout-0.log").to_str().unwrap());
    for dir in [&run, &run.join("node-test"), &project] {
        assert_eq!(
            dir.symlink_metadata().unwrap().permissions().mode() & 0o777,
            0o700
        );
    }
    let events = fs::read_to_string(project.join("events-0.ndjson")).unwrap();
    assert!(events.contains("the output") && events.contains("the warning"));
    let mut names = vec![];
    for entry in fs::read_dir(project).unwrap() {
        let file = entry.unwrap();
        assert_eq!(file.metadata().unwrap().permissions().mode() & 0o777, 0o600);
        names.push(file.file_name().into_string().unwrap());
    }
    names.sort();
    assert_eq!(
        names,
        [
            "events-0.ndjson",
            "run.json",
            "stderr-0.log",
            "stdout-0.log"
        ]
    );
}

#[test]
fn node_report_and_output_but_not_graphs() {
    node(false);
}

#[test]
fn remote_node_output_comes_back_to_this_clone() {
    node(true);
}

#[test]
#[ignore = "requires pnpm install"]
fn why_reads_vitest_console_after_shutdown() {
    let r = Repo::new();
    seed(&r.root, &r.runtime);
    fs::write(
        r.root.join("squeal.config.json"),
        r#"{"coverage":{"enabled":false}}"#,
    )
    .unwrap();
    fs::write(r.root.join("package.json"), "{}").unwrap();
    let vitest =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../node_modules/vitest");
    std::os::unix::fs::symlink(
        vitest.canonicalize().unwrap(),
        r.root.join("node_modules/vitest"),
    )
    .unwrap();
    let (run, log) = failed(&r, r.cli(), "vitest");
    assert_eq!(log["state"], "present", "{log}");
    let lines = &log["console"]["lines"];
    assert_eq!(lines[0], "[stdout] x.test.mjs: the output", "{lines}");
    assert_eq!(lines[1], "[stderr] x.test.mjs: the warning", "{lines}");
    assert!(run.join("report.json").is_file());
    assert_eq!(fs::read_dir(run).unwrap().count(), 2);
}
