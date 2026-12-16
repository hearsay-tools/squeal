use squeal_keys::files::ObjectFormat;
use squeal_lint::{
    core::*,
    provider::{eslint::*, *},
};
use std::{
    fs,
    path::{Path, PathBuf},
};

pub(super) fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../..")
        .canonicalize()
        .unwrap()
}
pub(super) fn fixture(package: &str) -> Option<tempfile::TempDir> {
    let source = repo().join("node_modules").join(package);
    if !source.exists() {
        eprintln!("requires pnpm install");
        return None;
    }
    let dir = tempfile::tempdir().unwrap();
    let modules = dir.path().join("node_modules");
    fs::create_dir(&modules).unwrap();
    std::os::unix::fs::symlink(source.canonicalize().unwrap(), modules.join(package)).unwrap();
    fs::write(dir.path().join("package.json"), "{}").unwrap();
    Some(dir)
}
pub(super) fn options(root: &Path) -> EslintOptions {
    EslintOptions::new(
        root,
        "node",
        std::env::vars_os().collect(),
        repo().join("plugins/claude-code/dist/cli/lint-worker.mjs"),
    )
}
fn file(text: &str) -> LintFile {
    LintFile {
        path: "a.js".into(),
        text: text.into(),
        blob: None,
    }
}

#[test]
fn real_eslint_isolates_noise_and_keeps_delta() {
    let Some(dir) = fixture("eslint") else { return };
    fs::write(
        dir.path().join("eslint.config.mjs"),
        r#"
        import {writeSync} from 'node:fs';
        console.log('noise'); console.error('stderr'); writeSync(2, 'raw stderr');
        writeSync(1, 'SQUEAL:wrong:{"type":"failure"}\npartial line');
        export default [{rules:{'no-debugger':'error','no-unused-vars':'warn'}}];"#,
    )
    .unwrap();
    let mut p = EslintProvider::new(options(dir.path()));
    assert_eq!(p.open(ObjectFormat::Sha256).unwrap().provider_version, 6);
    let env = p.refresh(LintRefresh::None).unwrap().environment;
    assert_eq!(env.held["eslint.config.mjs"].others[0].len(), 64);
    assert!(!p.inputs(&["a.js".into()]).unwrap()["a.js"].whole_program);
    let r = p.lint(&[file("debugger;\nconst bad = 1;")]).unwrap();
    assert_eq!(
        r.environment.held["eslint.config.mjs"],
        env.held["eslint.config.mjs"]
    );
    let LintFileResult::Findings(f) = &r.results["a.js"] else {
        panic!("{:?}", r.results)
    };
    assert_eq!(f[0].severity, LintSeverity::Error);
    assert_eq!(f[1].severity, LintSeverity::Warning);
    assert_eq!(f[1].line_hash, line_hash("const bad = 1;"));
    p.close();
}

fn pid(root: &Path) -> String {
    fs::read_to_string(root.join("pid")).unwrap()
}
fn gone(id: &str) {
    assert!(
        !std::process::Command::new("kill")
            .args(["-0", id])
            .output()
            .unwrap()
            .status
            .success(),
        "node {id} survived"
    );
}
const PID: &str =
    "import {writeFileSync} from 'node:fs'; writeFileSync('pid', String(process.pid));";

#[test]
fn load_error_keeps_thread_until_moved_and_refresh_and_drop_reap_it() {
    let Some(dir) = fixture("eslint") else { return };
    let root = dir.path();
    let config = root.join("eslint.config.mjs");
    fs::write(&config, format!("{PID} throw new Error('bad config');")).unwrap();
    let mut p = EslintProvider::new(options(root));
    p.open(ObjectFormat::Sha1).unwrap();
    let first = pid(root);
    for _ in 0..4 {
        assert!(
            p.inputs(&["a.js".into()])
                .unwrap_err()
                .contains("does not load")
        );
        assert_eq!(pid(root), first);
    }
    assert!(matches!(
        p.lint(&[file("")]).unwrap().results["a.js"],
        LintFileResult::Unknown {
            timed_out: false,
            ..
        }
    ));
    // The failed load held package.json; a successful instance load reports moved.
    fs::write(
        config,
        format!("{PID} export default [{{rules:{{'no-debugger':'error'}}}}];"),
    )
    .unwrap();
    p.refresh(LintRefresh::Instance).unwrap();
    let second = pid(root);
    assert_ne!(first, second);
    gone(&first);
    assert!(p.inputs(&["a.js".into()]).unwrap().contains_key("a.js"));
    p.refresh(LintRefresh::Thread).unwrap();
    gone(&second);
    let third = pid(root);
    drop(p);
    gone(&third);
}
fn rule(body: &str) -> String {
    format!(
        r#"{PID}
const rule = {{create(c) {{return {{DebuggerStatement(node) {{{body}}}}};}}}};
export default [{{plugins:{{'react-hooks':{{rules:{{'exhaustive-deps':rule}}}}}},rules:{{'react-hooks/exhaustive-deps':'warn'}}}}];"#
    )
}
#[test]
fn timeouts_reap_and_never_strike_but_worker_exits_do() {
    let Some(dir) = fixture("eslint") else { return };
    let root = dir.path();
    let config = root.join("eslint.config.mjs");
    fs::write(&config, rule("for (;;) {}")).unwrap();
    let mut opts = options(root);
    opts.guard_ms = 300;
    let mut p = EslintProvider::new(opts);
    p.open(ObjectFormat::Sha1).unwrap();
    let lint = |p: &mut EslintProvider| p.lint(&[file("debugger;")]);
    for _ in 0..3 {
        assert!(matches!(
            lint(&mut p).unwrap().results["a.js"],
            LintFileResult::Unknown {
                timed_out: true,
                ..
            }
        ));
        gone(&pid(root));
    }
    fs::write(&config, rule("process.exit(19)")).unwrap();
    for _ in 0..2 {
        assert!(matches!(
            lint(&mut p).unwrap().results["a.js"],
            LintFileResult::Unknown {
                timed_out: false,
                ..
            }
        ));
    }
    let off = lint(&mut p).unwrap_err();
    assert!(off.off.contains("failed 3 times"));
    assert_eq!(p.refresh(LintRefresh::None).unwrap_err(), off);
    fs::write(config, rule("")).unwrap();
    p.refresh(LintRefresh::Instance).unwrap();
    assert_eq!(
        lint(&mut p).unwrap().results["a.js"],
        LintFileResult::Findings(vec![])
    );
    let id = pid(root);
    p.close();
    gone(&id);
}
#[test]
fn real_eslint_rule_anchors_identical_messages_on_line_text() {
    let Some(dir) = fixture("eslint") else { return };
    let body =
        "c.report({node,message:`x Hook (at line ${node.loc.start.line}) change on every render`})";
    fs::write(dir.path().join("eslint.config.mjs"), rule(body)).unwrap();
    let mut p = EslintProvider::new(options(dir.path()));
    p.open(ObjectFormat::Sha1).unwrap();
    let mut findings = |s| {
        let LintFileResult::Findings(f) =
            p.lint(&[file(s)]).unwrap().results.remove("a.js").unwrap()
        else {
            panic!()
        };
        f
    };
    let before = findings("debugger; // a\ndebugger; // b");
    let after = findings("\n\ndebugger; // b");
    assert_ne!(before[1].message, after[0].message);
    assert_eq!(match_findings(&before, &after).removed, [before[0].clone()]);
}

mod lifecycle;

const REPORT: &str = r#"
import { readFileSync, writeSync } from 'node:fs';
const rule = { create(ctx) { return { DebuggerStatement(node) {
  const action = readFileSync('action', 'utf8');
  if (action === 'exit') process.exit(19);
  if (action === 'noise') {
    let n = 0;
    const id = setInterval(() => {
      try { writeSync(1, 'hello!\n'); } catch { /* pipe busy */ }
      if (++n === 50) clearInterval(id);
    }, 1);
  }
  ctx.report({node, message: action === 'cut' ? '🦊'.slice(0, 1) : 'a'.repeat(2 * 1024 * 1024)});
} }; } };
export default [{plugins: {local: {rules: {one: rule}}}, rules: {'local/one': 'error'}}];"#;

fn reports(actions: &[&str]) {
    let Some(dir) = fixture("eslint") else { return };
    let root = dir.path();
    fs::write(root.join("eslint.config.mjs"), REPORT).unwrap();
    let mut opts = options(root);
    opts.start_ms = 1500;
    let mut p = EslintProvider::new(opts);
    p.open(ObjectFormat::Sha1).unwrap();
    let input = LintFile {
        path: "x.js".into(),
        ..file("debugger;")
    };
    for &action in actions {
        fs::write(root.join("action"), action).unwrap();
        let r = p.lint(std::slice::from_ref(&input)).unwrap();
        let LintFileResult::Findings(f) = &r.results["x.js"] else {
            panic!("{action}: {:?}", r.results);
        };
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].line_hash, "9193ae73cb3dd283");
        if action == "cut" {
            assert_eq!(lint_fingerprint(f).as_deref(), Some("e3ae6069a83d39c9"));
            assert_eq!(
                squeal_json::to_string(&f[0].message.clone().into()),
                r#""\ud83e""#
            );
        } else {
            assert!(f[0].message == "a".repeat(2 * 1024 * 1024).as_str());
        }
    }
    // Two deliberate worker exits must both fit in the three-strike budget.
    fs::write(root.join("action"), "exit").unwrap();
    for _ in 0..2 {
        let r = p.lint(std::slice::from_ref(&input)).unwrap();
        assert!(
            matches!(&r.results["x.js"], LintFileResult::Unknown { unknown, timed_out: false } if unknown.contains("exited with code 19"))
        );
    }
}

#[test]
fn real_eslint_concurrent_noise_cannot_split_a_large_reply() {
    for _ in 0..3 {
        reports(&["silent", "noise", "noise", "noise"]);
    }
}

#[test]
fn real_eslint_keeps_truncated_utf16() {
    reports(&["cut"; 3]);
}

#[test]
fn borrowed_eslint_parts_replay_without_rerunning_the_worker() {
    let Some(dir) = fixture("eslint") else { return };
    let root = dir.path();
    let config = "eslint.config.mjs";
    fs::write(
        root.join(config),
        format!("{PID} export default [{{rules:{{'no-debugger':'error'}}}}];"),
    )
    .unwrap();
    super::pass::borrowed::parity(root, config, LintTool::Eslint, || {
        EslintProvider::new(options(root))
    });
    gone(&pid(root));
}
