//! The one fact that no branch asks by name: `walked` in `learn.rs` looks at
//! the walk itself, so the adapters that make the walks are asked here.
use super::bed::*;
use crate::assembly::{
    host::{Host, facts::*},
    *,
};
use squeal_policy::Kind;
use std::{fs, os::unix::fs::symlink, process::Command, sync::Arc, time::Instant};

const PACKAGE: &str = env!("CARGO_MANIFEST_DIR");

/// Every native walk starts as this one, here and in a container.
#[test]
fn a_native_walk_names_no_imports() {
    let home = Home::new();
    let at = At {
        runner: Some(Kind::Pytest),
        place: Place::PytestHere,
    };
    let env = Arc::new(home.registration(at, false).env);
    let listed = listing(&env, "pytest", "p");
    let named = listed.closures[0].imports.is_some();
    assert_eq!(named, runner(Kind::Pytest).closure_names_imports);
}

/// Where the packages of a real Vitest or Jest are.
fn packages(kind: Kind, node: &Path) -> Option<PathBuf> {
    let root = Path::new(PACKAGE).join("../../..");
    match kind {
        Kind::NodeTest | Kind::Pytest => None,
        Kind::Vitest => Some(root.join("node_modules/vitest")),
        Kind::Jest => {
            let script = "import {installJest} from './test/helpers/jest-env.ts'; console.log(installJest(30));";
            let mut install = Command::new(node);
            install.args(["--import", "tsx", "--input-type=module", "-e", script]);
            let out = install.current_dir(root).output().unwrap();
            assert!(
                out.status.success(),
                "{}",
                String::from_utf8_lossy(&out.stderr)
            );
            let at = String::from_utf8(out.stdout).unwrap();
            Some(Path::new(at.trim()).join("node_modules/jest"))
        }
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn what_a_js_walk_names() {
    let node = PathBuf::from(std::env::var_os("SQUEAL_NODE").unwrap());
    for kind in [Kind::Vitest, Kind::NodeTest, Kind::Jest] {
        let at = At {
            runner: Some(kind),
            place: Place::JsHere,
        };
        let home = Home::new();
        home.configure(at, "");
        if let Some(package) = packages(kind, &node) {
            let modules = home.0.join("repo/node_modules");
            fs::create_dir(&modules).unwrap();
            let package = package.canonicalize().unwrap();
            symlink(package, modules.join(kind.id())).unwrap();
        }
        home.write("repo/package.json", r#"{"name":"kit","private":true}"#);
        if kind == Kind::Vitest {
            let config = "export default {test:{include:['*.test.js']}};";
            home.write("repo/vitest.config.mjs", config);
        }
        home.write(
            "repo/jest.config.js",
            "module.exports = {testEnvironment: 'node'};",
        );
        fs::remove_file(home.0.join("bin/node")).unwrap();
        symlink(&node, home.0.join("bin/node")).unwrap();
        let mut reg = home.registration(at, true);
        reg.cli = Path::new(PACKAGE).join("../../../plugins/claude-code/dist/cli/squeal.mjs");
        let config = Config::read(&reg).unwrap();
        let host = config.start(&reg, 0, None).unwrap();
        let Host::Js(mut session) = host else {
            panic!("{kind:?}")
        };
        let budget = Duration::from_secs(60);
        let end = Instant::now() + budget;
        macro_rules! answer {
            ($call:expr) => {{
                let mut call = $call.unwrap();
                loop {
                    if let Some(answer) = call.try_take() {
                        break answer.unwrap();
                    }
                    assert!(Instant::now() < end, "{kind:?}");
                    std::thread::sleep(Duration::from_millis(5));
                }
            }};
        }
        let files = answer!(session.test_files(budget));
        assert_eq!(files.len(), 1, "{kind:?}: {files:?}");
        let walk = answer!(session.closure(&files[0], budget));
        let expected = runner(kind).closure_names_imports;
        assert_eq!(walk.imports.is_some(), expected, "{kind:?}: {walk:?}");
        session.close(budget).unwrap();
    }
}
