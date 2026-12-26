//! 032-741. After a restart `status` calls this worktree's own pytest results
//! current, and `run --all` runs none of them.
use super::python::{LIB, Scratch, bed};
use super::*;

const LOOKUP: &str = r#","baseline":{"onStart":"lookup-only"}"#;
const RUNS: &str = "SELECT count(*) FROM runs";
const NEWS: &str = "SELECT count(*) FROM transitions";

/// The daemon stops, and the next one starts after `meanwhile`.
fn restart(main: &Repo, child: &mut std::process::Child, meanwhile: impl FnOnce()) {
    main.stop();
    assert!(child.wait().unwrap().success());
    meanwhile();
    *child = main.start();
}

/// `z` fails here until it has the text `good`, and `lib` breaks the other test.
fn kept((main, peer): (Repo, Repo), lib: [&str; 3], z: &str, good: &str) {
    let mut child = main.start();
    for r in [&main, &peer] {
        r.run(&["run", "--all", "--wait"], 1);
    }
    peer.begin("old");
    peer.after_tools("old");
    main.looked_again();
    let before = [RUNS, NEWS].map(|sql| main.count(sql));
    for _ in 0..2 {
        restart(&main, &mut child, || ());
        for r in [&main, &peer] {
            r.run(&["start"], 0);
            let status = r.run(&["status", "--wait", "20000"], 0);
            let all = "Known failures: 1 (1 test); all 2 test files current";
            assert!(status.contains(all), "{status}");
            let run = r.run(&["run", "--all", "--wait"], 1);
            assert!(run.contains(z), "{run}");
        }
        assert_eq!([RUNS, NEWS].map(|sql| main.count(sql)), before);
    }
    // The failure is no news, its fix is, and so is a new failure.
    let text = peer.after_tools("old") + &peer.at_end("old");
    assert!(!text.contains("-> FAIL"), "{text}");
    put(&peer.root, z, good);
    peer.told_once("old", Repo::after_tools, "FAIL -> PASS");
    put(&peer.root, lib[0], lib[1]);
    peer.told_once("old", Repo::after_tools, "PASS -> FAIL");
    main.stop();
    assert!(child.wait().unwrap().success());
}

fn kept_pytest(container: bool) {
    let good = "def test_alone():\n    assert True\n";
    kept(
        bed(container, "assert False", LOOKUP),
        LIB,
        "test_z.py",
        good,
    );
}

#[test]
fn a_restart_keeps_the_results_of_pytest() {
    kept_pytest(false);
}

#[test]
fn a_restart_keeps_the_results_of_pytest_in_a_container() {
    kept_pytest(true);
}

/// As before 032-741.
fn kept_js(runner: &str) {
    let (main, peer) = super::bed(runner);
    let z = "z.test.mjs";
    let good = fs::read_to_string(main.root.join(z)).unwrap();
    for r in [&main, &peer] {
        put(&r.root, z, &good.replace("=>{}", "=>{throw Error('red')}"));
    }
    kept((main, peer), super::LIB, z, &good);
}

#[test]
fn a_restart_keeps_the_results_of_node_test() {
    kept_js("node:test");
}

#[test]
#[ignore = "requires pnpm install"]
fn a_restart_keeps_the_results_of_vitest() {
    kept_js("vitest");
}

#[test]
#[ignore = "requires pnpm install"]
fn a_restart_keeps_the_results_of_jest() {
    let script =
        "import {installJest} from './test/helpers/jest-env.ts';console.log(installJest(30));";
    let main = Repo::new();
    let out = std::process::Command::new("node")
        .args(["--import", "tsx", "--input-type=module", "-e", script])
        .current_dir(crates())
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    let jest = String::from_utf8(out.stdout).unwrap();
    let jest = Path::new(jest.trim()).join("node_modules/jest");
    let modules = main.root.join("node_modules");
    fs::create_dir_all(&modules).unwrap();
    symlink(jest.canonicalize().unwrap(), modules.join("jest")).unwrap();
    fs::remove_file(main.root.join("x.test.mjs")).unwrap();
    let lib = ["lib.js", "exports.good=false;", "exports.good=true;"];
    for (name, text) in [
        (
            "squeal.config.json",
            r#"{"jest":[{"name":"app","config":"jest.config.js"}],"coverage":{"enabled":false},"complexity":{"enabled":false}}"#,
        ),
        (
            "jest.config.js",
            "module.exports={testEnvironment:'node',testMatch:['<rootDir>/*.test.js']};",
        ),
        ("package.json", r#"{"name":"app","private":true}"#),
        (".gitignore", "node_modules\n"),
        (lib[0], lib[2]),
        (
            "x.test.js",
            "test('uses',()=>{if(!require('./lib.js').good)throw Error('red')});",
        ),
        ("z.test.js", "test('alone',()=>{throw Error('red')});"),
    ] {
        put(&main.root, name, text);
    }
    main.git(&["add", "-A"]);
    main.git(&["commit", "-qm", "tests"]);
    let peer = main.peer();
    kept((main, peer), lib, "z.test.js", "test('alone',()=>{});");
}

/// What changed while the daemon was down runs, here and with its own answer.
#[test]
fn a_change_before_the_restart_runs_what_it_moved() {
    let (main, _peer) = bed(false, "assert True", LOOKUP);
    let t = Scratch(main.home.clone());
    let mut child = main.start();
    main.run(&["run", "--all", "--wait"], 0);
    let files =
        "SELECT count(*) FROM results r JOIN checks c ON c.id=r.check_id WHERE c.kind='file'";
    let conftest = "import pytest\n@pytest.fixture(autouse=True)\ndef broken(): assert False\n";
    let site = t.site();
    let cases: [(&str, PathBuf, &str, i64, i32); 5] = [
        ("source", main.root.join(LIB[0]), LIB[1], 1, 1),
        ("source back", main.root.join(LIB[0]), LIB[2], 0, 0),
        ("package", site.join("extra.py"), "", 2, 0),
        (".pth", site.join("extra.pth"), "# other\n", 2, 0),
        ("conftest", main.root.join("conftest.py"), conftest, 2, 1),
    ];
    for (name, path, text, moved, code) in cases {
        let before = main.count(files);
        restart(&main, &mut child, || fs::write(path, text).unwrap());
        main.run(&["run", "--all", "--wait"], code);
        assert_eq!(main.count(files) - before, moved, "{name}");
    }
    main.stop();
    assert!(child.wait().unwrap().success());
}
