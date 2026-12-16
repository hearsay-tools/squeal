use super::*;
use squeal_daemon::writer;
use squeal_store::StoreKind;
use std::{os::unix::fs::symlink, path::Path};

fn delayed(trigger: &str) {
    let tmp = repo();
    let path = tmp.path().join("repo").canonicalize().unwrap();
    let root = path.to_str().unwrap();
    fs::create_dir(path.join("node_modules")).unwrap();
    let package = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../node_modules/oxlint");
    symlink(
        package.canonicalize().unwrap(),
        path.join("node_modules/oxlint"),
    )
    .unwrap();
    fs::write(path.join("package.json"), "{}").unwrap();
    fs::write(path.join(".gitignore"), "node_modules/\n").unwrap();
    fs::write(
        path.join(".oxlintrc.json"),
        r#"{"rules":{"no-debugger":"error"}}"#,
    )
    .unwrap();
    fs::write(
        path.join("squeal.config.json"),
        format!(
            r#"{{
        "nodeTest":[{{"name":"app","include":["**/*.test.mjs"]}}],
        "coverage":{{"enabled":false}},
        "lint":{{"enabled":true,"tools":["oxlint"],"include":["*.js"]}},
        "checks":[{{"name":"check","lint":true,"at":"{trigger}"}}]
    }}"#
        ),
    )
    .unwrap();
    if trigger == "commit" {
        fs::write(path.join("unrelated.js"), "debugger; // unrelated").unwrap();
        git(&path, &["add", "unrelated.js"]);
        git(&path, &["commit", "-qm", "earlier commit"]);
    }
    fs::write(path.join("case.js"), "debugger;").unwrap();
    let d = Daemon::init(&path);
    let registration = d.register(root, None, false);
    let id = registration["registration"].as_str().unwrap();
    let status = || d.call("status", &[root, id]);
    wait(|| {
        let s = status();
        let lint = &s["observation"]["lint"];
        assert_ne!(lint["problem"].as_bool(), Some(true), "{s:?}");
        lint["revision"] == 0
            && lint["pending"].as_bool() == Some(trigger == "commit")
            && lint["wakeAt"].is_null()
    });
    if trigger == "commit" {
        git(&path, &["add", "case.js"]);
        git(&path, &["commit", "-qm", "release lint"]);
        d.call("refresh", &[root, id]);
    }
    wait(|| {
        let s = status();
        let lint = &s["observation"]["lint"];
        assert_ne!(lint["fail"], 2, "unchanged HEAD blob was released: {s:?}");
        lint["fail"] == 1 && lint["pending"].as_bool() == Some(trigger == "commit")
    });
    if trigger == "pause" {
        // Changing scope without touching the source retires its last state.
        fs::write(path.join(".gitignore"), "node_modules/\ncase.js\n").unwrap();
        wait(|| {
            let s = status();
            let o = &s["observation"];
            o["revision"] == 1
                && o["lint"]["revision"] == 1
                && o["lint"]["fail"] == 0
                && o["code"]["revision"] == 1
        });
        for (kind, sql) in [
            (
                StoreKind::Code,
                "SELECT count(*) FROM files WHERE path='case.js'",
            ),
            (
                StoreKind::Lint,
                "SELECT count(*) FROM states s JOIN checks c ON c.id=s.check_id WHERE path='case.js'",
            ),
        ] {
            assert_eq!(
                writer::snapshot(&d.scratch, kind, |tx| tx
                    .query_row(sql, [], |r| r.get::<_, i64>(0)))
                .unwrap(),
                0
            );
        }
    }
    d.shutdown();
}

#[test]
#[ignore = "requires paired Node executables and pnpm install"]
fn idle_pause_and_git_ignore_change() {
    delayed("pause");
}

#[test]
#[ignore = "requires paired Node executables and pnpm install"]
fn head_movement_releases_the_committed_blob() {
    delayed("commit");
}
