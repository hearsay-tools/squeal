//! 032-1209: oxlint reads its files by path, so a call can report on bytes that
//! are gone again when it ends. Here the real one does, in a running daemon.
use super::*;
use std::os::unix::fs::PermissionsExt;

/// Holds the armed lint call before oxlint reads, and again before it returns.
const NODE: &str = r#"#!/bin/sh
case " $* " in *" --format "*) ;; *) exec NODE_BIN "$@" ;; esac
echo "$*" >> ../all_calls
[ -f ../arm ] || exec NODE_BIN "$@"
: > ../entered
while [ ! -f ../read ]; do /bin/sleep .005; done
echo "$*" >> ../armed_calls
NODE_BIN "$@" > ../report
code=$?
: > ../done
while [ ! -f ../return ]; do /bin/sleep .005; done
/bin/cat ../report
exit "$code"
"#;

#[test]
fn review4_daemon_atomic() {
    assert_eq!(went_and_came("note.txt.tmp.1", "save"), ["pass-to-fail"]);
}
const PLUGIN: &str = "import { readdirSync } from 'node:fs';
export default { meta: { name: 'local' }, rules: { d: { create: (context) => ({
  DebuggerStatement(node) {
    if (!readdirSync('.').some(p => p.startsWith('note.txt.tmp.'))) context.report({ node, message: 'no-debugger' });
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
    let rules = if name == "note.txt.tmp.1" {
        r#"{"jsPlugins":["./local.mjs"],"rules":{"no-debugger":"off","local/d":"error"}}"#
    } else {
        r#"{"rules":{"no-debugger":"error"}}"#
    };
    if !name.starts_with("../") {
        fs::write(root.join(".oxlintrc.json"), rules).unwrap();
    }
    fs::write(root.join("subject.js"), "export default 0;").unwrap();
    let out = |name: &str| root.with_file_name(name);
    let mut settings = settings(root);
    let node = NODE.replace("NODE_BIN", settings.node.to_str().unwrap());
    fs::write(out("node"), node).unwrap();
    fs::set_permissions(out("node"), fs::Permissions::from_mode(0o700)).unwrap();
    settings.node = out("node");
    fs::write(root.join("note.txt"), "before").unwrap();
    fs::write(root.join("change.txt"), "before").unwrap();
    std::thread::sleep(std::time::Duration::from_millis(100));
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
            None => fs::rename(root.join(name), root.join("note.txt")).unwrap(),
        }
        // A new revision, also when nothing in the worktree changed.
        let note = root.join("change.txt");
        fs::write(&note, fs::read_to_string(&note).unwrap_or_default() + "x").unwrap();
        if name=="subject.js" {std::thread::sleep(std::time::Duration::from_millis(100));}
        h.refresh(false, end()).unwrap().observation.revision
    };
    fs::write(out("arm"), "").unwrap();
    let first=edit("subject.js", Some("debugger;"));
    wait(|| out("entered").exists());
    let old = fs::read_to_string(root.join(name)).ok();
    let second=edit(name, Some(between));
    fs::write(out("read"), "").unwrap();
    wait(|| out("done").exists());
    let report = fs::read_to_string(out("report")).unwrap();
    assert!(!report.contains("no-debugger"), "{report}");
    let third=edit(name, old.as_deref());
    eprintln!("REVISIONS {first} {second} {third}");
    assert!(first < second && second < third);
    fs::remove_file(out("arm")).unwrap();
    fs::write(out("return"), "").unwrap();
    settled(third);
    let actual=h.last().unwrap().analysis[1];
    let rows=writer::snapshot(&repo.scratch, StoreKind::Lint, |tx| {
        tx.prepare("SELECT c.path,s.outcome,s.judged_revision FROM states s JOIN checks c ON s.check_id=c.id WHERE c.path='subject.js'")?
            .query_map([], |r| Ok((r.get::<_, String>(0)?,r.get::<_, String>(1)?,r.get::<_,i64>(2)?)))?
            .collect::<rusqlite::Result<Vec<_>>>()
    });
    let fresh=std::process::Command::new(std::env::var_os("SQUEAL_NODE").unwrap()).arg(std::env::var_os("OXBIN").unwrap()).args(["--format","json","--threads","1","--","subject.js"]).current_dir(root).output().unwrap();
    let oracle=String::from_utf8(fresh.stdout).unwrap();
    eprintln!("CALLS {}", fs::read_to_string(out("all_calls")).unwrap());
    eprintln!("DAEMON report={report} status={actual:?} rows={rows:?} fresh={oracle}");
    assert!(oracle.contains("no-debugger"));
    assert_eq!(actual.fail,1);
    let kinds = writer::snapshot(&repo.scratch, StoreKind::Lint, |tx| {
        tx.prepare("SELECT kind FROM transitions")?
            .query_map([], |r| r.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()
    });
    assert!(!h.retire(end()).unwrap().failed);
    kinds.unwrap()
}
