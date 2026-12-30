//! 032-1209: oxlint reads its files by path, so a call can report on bytes that
//! are gone again when it ends. Here the real one does, in a running daemon.
use super::*;
use std::os::unix::fs::PermissionsExt;

/// Holds the armed lint call before oxlint reads, and again before it returns.
const NODE: &str = r#"#!/bin/sh
case " $* " in *" --format "*) ;; *) exec NODE_BIN "$@" ;; esac
[ -f ../arm ] || exec NODE_BIN "$@"
: > ../entered
while [ ! -f ../read ]; do /bin/sleep .005; done
NODE_BIN "$@" > ../report
code=$?
: > ../done
while [ ! -f ../return ]; do /bin/sleep .005; done
/bin/cat ../report
exit "$code"
"#;

#[test]
#[ignore = "requires paired Node executables and pnpm install"]
fn a_failure_that_went_and_came_during_a_lint_call_stays_a_failure() {
    let news = went_and_came("subject.js", "export default 2;");
    assert_eq!(news, ["pass-to-fail"]);
}

#[test]
#[ignore = "requires paired Node executables and pnpm install"]
fn a_rule_that_went_and_came_during_a_lint_call_still_fails() {
    went_and_came(".oxlintrc.json", r#"{"rules":{"no-debugger":"off"}}"#);
}

#[test]
#[ignore = "requires paired Node executables and pnpm install"]
fn a_config_that_came_and_went_above_the_root_does_not_hide_a_failure() {
    went_and_came("../.oxlintrc.json", r#"{"rules":{"no-debugger":"off"}}"#);
}

#[test]
#[ignore = "requires paired Node executables and pnpm install"]
fn a_name_that_a_plugin_saw_for_a_moment_does_not_hide_a_failure() {
    went_and_came("tsconfig.json", "{}");
}

/// The name goes by a rename onto `note.txt`, as editors save.
#[test]
#[ignore = "requires paired Node executables and pnpm install"]
fn a_save_that_a_plugin_saw_does_not_hide_a_failure() {
    let news = went_and_came("note.txt.tmp", "save");
    assert_eq!(news, ["pass-to-fail"]);
}

/// Reports the violation, unless it sees one of the names.
const PLUGIN: &str = "import { existsSync } from 'node:fs';
export default { meta: { name: 'local' }, rules: { d: { create: (context) => ({
  DebuggerStatement(node) {
    if (!['tsconfig.json', 'note.txt.tmp'].some((p) => existsSync(p))) context.report({ node, message: 'no-debugger' });
  },
}) } } };";

/// `subject.js` gets a violation. While oxlint reads, `name` says `between`.
/// Returns the news once the last revision is settled as a failure.
fn went_and_came(name: &str, between: &str) -> Vec<String> {
    let repo = eslint("edit");
    let root = &repo.root;
    let config = root.join("squeal.config.json");
    let text = fs::read_to_string(&config).unwrap();
    fs::write(&config, text.replace("\"eslint\"", "\"oxlint\"")).unwrap();
    let package = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../node_modules/oxlint");
    let package = package.canonicalize().unwrap();
    symlink(package, root.join("node_modules/oxlint")).unwrap();
    fs::remove_file(root.join("eslint.config.mjs")).unwrap();
    fs::write(root.join("local.mjs"), PLUGIN).unwrap();
    let rules = if ["tsconfig.json", "note.txt.tmp"].contains(&name) {
        r#"{"jsPlugins":["./local.mjs"],"rules":{"no-debugger":"off","local/d":"error"}}"#
    } else {
        r#"{"rules":{"no-debugger":"error"}}"#
    };
    if !name.starts_with("../") {
        fs::write(root.join(".oxlintrc.json"), rules).unwrap();
    }
    fs::write(root.join("subject.js"), "export default 0;").unwrap();
    // What is new when the provider loads, or when a call starts, proves nothing.
    let old = || std::thread::sleep(std::time::Duration::from_millis(100));
    for name in ["note.txt", "change.txt"] {
        fs::write(root.join(name), "before").unwrap();
    }
    old();
    let out = |name: &str| root.with_file_name(name);
    let mut settings = settings(root);
    let node = NODE.replace("NODE_BIN", settings.node.to_str().unwrap());
    fs::write(out("node"), node).unwrap();
    fs::set_permissions(out("node"), fs::Permissions::from_mode(0o700)).unwrap();
    settings.node = out("node");
    let (pool, _capacity) = single_slot(&repo);
    let h = pool.start(settings).unwrap();
    h.refresh(false, end()).unwrap();
    let settled = |rev| {
        wait(|| {
            let progress = h.last().unwrap().analysis[1];
            assert!(!progress.problem, "{progress:?}");
            progress.revision == Some(rev) && !progress.pending
        })
    };
    settled(0);
    let edit = |name: &str, text: Option<&str>| {
        match text {
            Some(text) => fs::write(root.join(name), text).unwrap(),
            None if name.ends_with(".tmp") => {
                fs::rename(root.join(name), root.join("note.txt")).unwrap()
            }
            None => fs::remove_file(root.join(name)).unwrap(),
        }
        // A new revision, also when nothing in the worktree changed.
        let note = root.join("change.txt");
        fs::write(&note, fs::read_to_string(&note).unwrap() + "x").unwrap();
        old();
        h.refresh(false, end()).unwrap().observation.revision
    };
    fs::write(out("arm"), "").unwrap();
    assert_eq!(edit("subject.js", Some("debugger;")), 1);
    wait(|| out("entered").exists());
    let old = fs::read_to_string(root.join(name)).ok();
    assert_eq!(edit(name, Some(between)), 2);
    fs::write(out("read"), "").unwrap();
    wait(|| out("done").exists());
    let report = fs::read_to_string(out("report")).unwrap();
    assert!(!report.contains("no-debugger"), "{report}");
    assert_eq!(edit(name, old.as_deref()), 3);
    fs::remove_file(out("arm")).unwrap();
    fs::write(out("return"), "").unwrap();
    settled(3);
    assert_eq!(h.last().unwrap().analysis[1].fail, 1);
    let kinds = writer::snapshot(&repo.scratch, StoreKind::Lint, |tx| {
        tx.prepare("SELECT kind FROM transitions")?
            .query_map([], |r| r.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()
    });
    assert!(!h.retire(end()).unwrap().failed);
    kinds.unwrap()
}
