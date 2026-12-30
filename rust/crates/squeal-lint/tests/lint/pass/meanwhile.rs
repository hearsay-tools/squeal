//! 032-1225: what a pass keeps of a lint call when something was written while
//! the tool ran. `../during` runs inside the call of the script tool.
use super::starts::{CONFIG, TOOL, Tree, every};
use super::*;
use std::sync::atomic::{AtomicBool, Ordering};

fn names() -> Vec<String> {
    (0..20).map(|i| format!("f{i:03}.js")).collect()
}
fn outcomes(db: &SharedLintStore, outcome: LintOutcome) -> Vec<String> {
    let db = db.lock().unwrap();
    let states = db.states("w", Default::default()).unwrap();
    let states = states.into_iter().filter(|s| s.outcome == outcome);
    states.map(|s| s.check.path).collect()
}
/// The file has its old text after the tool ran: another one was there meanwhile,
/// or it was only saved again. Nobody can tell the two apart.
fn there_and_back(name: &str) -> [String; 2] {
    ["echo '{}'", "cat ../kept"]
        .map(|text| format!("cp {name} ../kept; {text} > {name}; cat ../kept > {name}"))
}
/// The plugin reads the file `read` in the call.
fn sees(read: &Path) -> String {
    let blob = blob_hash(&fs::read(read).unwrap(), ObjectFormat::Sha1);
    let seen = format!(r#""reads":[["{}",["{blob}"]]]"#, read.display());
    let seen = format!(r#"{{{seen},"unobserved":[],"started":null,"uncaught":null}}"#);
    format!(r#"echo '{seen}' > "$SQUEAL_OXLINT_OBSERVE""#)
}

#[test]
fn a_file_that_was_written_during_the_call_and_is_as_before_is_asked_again() {
    for write in there_and_back("f003.js") {
        let mut t = Tree::of(names(), TOOL, |ox| ox);
        let during = t.dir.path().join("during");
        fs::write(&during, &write).unwrap();
        let report = t.pass.run(&t.revision(1, &[CONFIG]), &every()).unwrap();
        assert_eq!((report.failed, report.off), (None, None), "{write}");
        assert_eq!(report.wake_at, Some(2000), "{write}");
        assert_eq!(outcomes(&t.db, LintOutcome::Pending), ["f003.js"]);
        assert_eq!(outcomes(&t.db, LintOutcome::Pass).len(), 19, "{write}");
        fs::remove_file(during).unwrap();
        let report = t.pass.run(&t.revision(1, &[]), &every()).unwrap();
        assert_eq!((report.linted, report.wake_at), (1, None), "{write}");
        assert_eq!(outcomes(&t.db, LintOutcome::Pass).len(), 20, "{write}");
    }
}

#[test]
fn a_config_that_was_written_during_the_call_and_is_as_before_leaves_no_answer() {
    for write in there_and_back(CONFIG) {
        let mut t = Tree::of(names(), TOOL, |ox| ox);
        let during = t.dir.path().join("during");
        fs::write(&during, &write).unwrap();
        let report = t.pass.run(&t.revision(1, &[CONFIG]), &every()).unwrap();
        assert_eq!((report.failed, report.untaken), (None, true), "{write}");
        // No other revision needs to come: Git may ignore a config.
        assert_eq!(report.wake_at, Some(2000), "{write}");
        assert_eq!(outcomes(&t.db, LintOutcome::Pending), names(), "{write}");
        fs::remove_file(during).unwrap();
        let report = t.pass.run(&t.revision(1, &[]), &every()).unwrap();
        assert_eq!((report.linted, report.failed), (20, None), "{write}");
        assert_eq!(report.wake_at, None, "{write}");
    }
}

/// The agent is told of the finding as if nobody had touched the config.
#[test]
fn a_config_that_is_as_before_does_not_take_the_news_of_an_edit() {
    const FINDING: &str = r#"
echo "{\"number_of_files\":$#,\"diagnostics\":[{\"message\":\"no\",\"code\":\"r\",\"severity\":\"error\",\"filename\":\"f003.js\"}]}"
exit"#;
    let [there, saved] = there_and_back(CONFIG);
    for plugin in [false, true] {
        let mut news = vec![];
        for write in ["", &there, &saved] {
            let what = format!("{plugin}: {write}");
            let mut files = names();
            files.push("plugin.mjs".into());
            let mut t = Tree::of(files, TOOL, |ox| ox);
            let root = t.dir.path().join("repo");
            let during = t.dir.path().join("during");
            let seen = if plugin {
                let config = r#"{"jsPlugins":["./plugin.mjs"]}"#;
                fs::write(root.join(CONFIG), config).unwrap();
                sees(&root.join("f005.js"))
            } else {
                String::new()
            };
            fs::write(&during, &seen).unwrap();
            let report = t.pass.run(&t.revision(1, &[CONFIG]), &every()).unwrap();
            assert_eq!((report.linted, report.failed), (20, None), "{what}");
            fs::write(root.join("f003.js"), "2;").unwrap();
            let source = t.revision(2, &["f003.js"]);
            if !write.is_empty() {
                fs::write(&during, format!("{seen}\n{write}\n{FINDING}")).unwrap();
                let report = t.pass.run(&source, &every()).unwrap();
                assert_eq!((report.linted, report.failed), (0, None), "{what}");
                assert_eq!(report.wake_at, Some(3000), "{what}");
                assert_eq!(outcomes(&t.db, LintOutcome::Pending), ["f003.js"]);
                assert_eq!(outcomes(&t.db, LintOutcome::Pass).len(), 19, "{what}");
            }
            fs::write(&during, format!("{seen}\n{FINDING}")).unwrap();
            let report = t.pass.run(&source, &every()).unwrap();
            assert_eq!((report.linted, report.wake_at), (1, None), "{what}");
            assert_eq!(outcomes(&t.db, LintOutcome::Fail), ["f003.js"], "{what}");
            let told = t.db.lock().unwrap().after("w", 0).unwrap();
            assert_eq!(told.len(), 1, "{what}");
            news.push(told);
        }
        assert!(news.iter().all(|told| *told == news[0]), "{news:?}");
    }
}

/// `../asking` runs when the tool is asked for the config (`config`) or for the
/// files (`debug`), before anything is keyed. `CONFIG` extends `base.json`.
fn asking(kind: &str) -> Tree {
    let does = if kind == "config" { "echo" } else { "printf" };
    let hook = format!("{kind}) [ ! -f ../asking ] || . ../asking; {does}");
    let tool = TOOL.replace(&format!("{kind}) {does}"), &hook);
    assert_ne!(tool, TOOL);
    let mut files = names();
    files.push("base.json".into());
    let t = Tree::of(files, &tool, |ox| ox);
    put(&t, CONFIG, 0);
    put(&t, "base.json", 0);
    t
}
fn put(t: &Tree, name: &str, n: i64) {
    let extends = if name == CONFIG {
        r#""extends":["./base.json"],"#
    } else {
        ""
    };
    let text = format!(r#"{{{extends}"rules":{{}},"n":{n}}}"#);
    fs::write(t.dir.path().join("repo").join(name), text).unwrap();
}

#[test]
fn a_config_that_was_written_before_the_keying_and_is_as_before_is_keyed_later() {
    for (kind, name) in [
        ("config", CONFIG),
        ("config", "base.json"),
        ("debug", CONFIG),
        ("debug", "base.json"),
    ] {
        for write in there_and_back(name) {
            let what = format!("{kind} {write}");
            let mut t = asking(kind);
            let asking = t.dir.path().join("asking");
            // First without any keying, then with an older one.
            for n in 1..=2 {
                put(&t, name, n);
                fs::write(&asking, &write).unwrap();
                let source = t.revision(n, &[name]);
                let report = t.pass.run(&source, &every()).unwrap();
                assert_eq!((report.failed, report.off), (None, None), "{what}");
                assert_eq!((report.linted, report.untaken), (0, true), "{what}");
                assert_eq!(report.wake_at, Some(n * 1000 + 1000), "{what}");
                // The answers of the older one are not current.
                let waiting = if n == 1 { vec![] } else { names() };
                assert_eq!(outcomes(&t.db, LintOutcome::Pending), waiting, "{what}");
                assert!(outcomes(&t.db, LintOutcome::Pass).is_empty(), "{what}");
                fs::remove_file(&asking).unwrap();
                let report = t.pass.run(&source, &every()).unwrap();
                assert_eq!((report.linted, report.wake_at), (20, None), "{what}");
                assert_eq!(outcomes(&t.db, LintOutcome::Pass).len(), 20, "{what}");
            }
        }
    }
}

#[test]
fn an_edit_waits_when_a_config_was_written_before_the_keying() {
    let [_, write] = there_and_back("base.json");
    let mut t = asking("debug");
    let root = t.dir.path().join("repo");
    t.pass.run(&t.revision(1, &[CONFIG]), &every()).unwrap();
    // The tool is asked whether it lints the new one: its name does not tell.
    fs::write(root.join("f003.js"), "2;").unwrap();
    fs::write(root.join("new.d.js"), "2;").unwrap();
    t.names.push("new.d.js".into());
    fs::write(root.join("../asking"), write).unwrap();
    let source = t.revision(2, &["f003.js", "new.d.js"]);
    let report = t.pass.run(&source, &every()).unwrap();
    assert_eq!((report.failed, report.untaken), (None, true));
    assert_eq!(outcomes(&t.db, LintOutcome::Pending), ["f003.js"]);
    assert_eq!(outcomes(&t.db, LintOutcome::Pass).len(), 19);
    fs::remove_file(root.join("../asking")).unwrap();
    let report = t.pass.run(&source, &every()).unwrap();
    assert_eq!((report.linted, report.wake_at), (2, None));
    assert_eq!(outcomes(&t.db, LintOutcome::Pass).len(), 21);
}

/// The other config was never keyed, and the old answers hold for the old one.
#[test]
fn answers_that_waited_for_another_config_are_there_again_with_the_old_one() {
    for name in [CONFIG, "base.json"] {
        let mut t = asking("config");
        let asking = t.dir.path().join("asking");
        t.pass.run(&t.revision(1, &[CONFIG]), &every()).unwrap();
        put(&t, name, 2);
        fs::write(&asking, &there_and_back(name)[1]).unwrap();
        let report = t.pass.run(&t.revision(2, &[name]), &every()).unwrap();
        assert!(report.untaken, "{name}");
        assert_eq!(outcomes(&t.db, LintOutcome::Pending), names(), "{name}");
        fs::remove_file(asking).unwrap();
        put(&t, name, 0);
        let report = t.pass.run(&t.revision(3, &[name]), &every()).unwrap();
        assert_eq!((report.linted, report.hits), (0, 20), "{name}");
        assert_eq!(outcomes(&t.db, LintOutcome::Pass).len(), 20, "{name}");
        let told = t.db.lock().unwrap().after("w", 0).unwrap();
        assert!(told.is_empty(), "{name}: {told:?}");
    }
}

/// As a watcher that writes the same bytes all the time. The revision stays.
#[test]
fn what_is_written_in_every_call_is_asked_again_ever_more_rarely() {
    // `f019.js` is in the last call of the pass: a good one ends the row.
    for name in [CONFIG, "f019.js"] {
        let mut t = Tree::of(names(), TOOL, |ox| ox);
        let during = t.dir.path().join("during");
        let [_, same] = there_and_back(name);
        fs::write(&during, &same).unwrap();
        let source = t.revision(1, &[CONFIG]);
        let mut pause = || {
            let report = t.pass.run(&source, &every()).unwrap();
            report.wake_at.map(|at| at - source.now)
        };
        let pauses: Vec<_> = (0..8).map_while(|_| pause()).collect();
        let longer = [1000, 2000, 4000, 8000, 16000, 32000, 32000, 32000];
        assert_eq!(pauses, longer, "{name}");
        fs::remove_file(&during).unwrap();
        assert_eq!(pause(), None, "{name}");
        assert_eq!(outcomes(&t.db, LintOutcome::Pass).len(), 20, "{name}");
        // The next time it begins with a short one.
        let other = t.dir.path().join("repo").join(name);
        fs::write(other, if name == CONFIG { "{}" } else { "2;" }).unwrap();
        fs::write(&during, &same).unwrap();
        let report = t.pass.run(&t.revision(2, &[name]), &every()).unwrap();
        assert_eq!(report.wake_at, Some(3000), "{name}");
    }
}

/// The owner of the store has a newer revision, in which `edited` was written.
struct Late {
    db: SharedLintStore,
    late: AtomicBool,
    edited: &'static str,
    /// The pass can hear of it before it stores the answer.
    told: bool,
}
impl LintBackend for Late {
    fn snapshot(&self, read: LintQuery<'_>) -> rusqlite::Result<()> {
        self.db.snapshot(read)
    }
    fn commit(&self, batch: LintBatch) -> rusqlite::Result<()> {
        let hit = batch.needs().is_none_or(|n| n.reach(self.edited));
        if self.late.load(Ordering::Acquire) && hit {
            return Err(rusqlite::Error::InvalidQuery);
        }
        self.db.commit(batch)
    }
    fn written(&self) -> std::collections::HashSet<String> {
        let told = self.told && self.late.load(Ordering::Acquire);
        told.then(|| self.edited.to_owned()).into_iter().collect()
    }
}

impl Late {
    /// A pass in the worktree of `t` as it is now, and its first revision.
    fn pass(
        t: &Tree,
        edited: &'static str,
        told: bool,
        others: &[&str],
    ) -> (Arc<Self>, LintPass<OxlintProvider>, LintRevision) {
        let root = t.dir.path().join("repo");
        let late = Arc::new(Self {
            db: t.db.clone(),
            late: AtomicBool::new(false),
            edited,
            told,
        });
        let mut options = OxlintOptions::new(
            &root,
            t.dir.path().join("wrapper"),
            std::env::vars_os().collect(),
            t.dir.path(),
        );
        options.env.remove(std::ffi::OsStr::new("VP_VERSION"));
        let pass = LintPass::with_backend(
            LintPassOptions::new(&root, "w", LintTool::Oxlint, ObjectFormat::Sha1, 26),
            late.clone(),
            OxlintProvider::new(options),
        );
        let mut paths: Vec<_> = t.names.iter().map(String::as_str).collect();
        paths.push(CONFIG);
        paths.extend(others);
        (late, pass, revision(&root, 1, &paths, CONFIG))
    }
    /// The first call has its permit and starts. From here on `source` is an old one.
    fn during(
        &self,
        pass: &mut LintPass<OxlintProvider>,
        source: &LintRevision,
    ) -> rusqlite::Result<LintPassReport> {
        let report = pass.run_admitted(
            source,
            &every(),
            || self.late.load(Ordering::Acquire),
            |_| {
                self.late.store(true, Ordering::Release);
                Ok::<_, LintGate>(())
            },
        );
        self.late.store(false, Ordering::Release);
        report
    }
}

#[test]
fn a_late_call_is_kept_unless_one_of_its_inputs_was_written() {
    let file = r#"{"rules":{"no-debugger":"error"},"extends":["./base.json"]}"#;
    let import = r#"{"plugins":["import"],"extends":["./base.json"]}"#;
    let cases = [
        ("note.txt", file, true),
        // Not one of the 16 files of the call.
        ("f019.js", file, true),
        // One of them, which takes no other answer with it.
        ("f003.js", file, true),
        (CONFIG, file, false),
        ("base.json", file, false),
        ("package.json", file, false),
        ("sub/.env", file, false),
        // What a rule of this plugin reads is not known.
        ("note.txt", import, false),
    ];
    let told = cases.into_iter().map(|case| (case, true));
    // It comes between the look at what was written and the store.
    let late = [(("f003.js", file, false), false)];
    for ((edited, config, kept), told) in told.chain(late) {
        let t = Tree::of(names(), TOOL, |ox| ox);
        let root = t.dir.path().join("repo");
        fs::write(root.join(CONFIG), config).unwrap();
        fs::write(root.join("base.json"), "{}").unwrap();
        let (late, mut pass, source) = Late::pass(&t, edited, told, &["base.json"]);
        let report = late.during(&mut pass, &source);
        let passed = outcomes(&t.db, LintOutcome::Pass);
        let what = format!("{edited} beside {config}: {report:?}");
        if !kept {
            assert!(report.is_err() && passed.is_empty(), "{what}");
            continue;
        }
        assert!(report.unwrap().interrupted, "{what}");
        let mut answered = names()[..16].to_vec();
        answered.retain(|name| name != edited);
        assert_eq!(passed, answered, "{what}");
        let report = pass.run(&source, &every()).unwrap();
        let left = 20 - answered.len();
        assert_eq!((report.linted, report.failed), (left, None), "{what}");
    }
}

/// Its rule looks into `f005.js` for the answer of each file.
#[test]
fn a_written_file_that_the_plugin_was_seen_to_read_takes_the_whole_call_with_it() {
    // In the second round it was seen in an earlier call, and is not linted itself.
    const ASKED: [&str; 3] = ["f001.js", "f002.js", "f006.js"];
    let cases = [("f005.js", false), ("f005.js", true), ("f006.js", true)];
    for (edited, known) in cases {
        let t = Tree::of(names(), TOOL, |ox| ox);
        let root = t.dir.path().join("repo");
        let config = r#"{"jsPlugins":["./plugin.mjs"]}"#;
        fs::write(root.join(CONFIG), config).unwrap();
        fs::write(root.join("plugin.mjs"), "").unwrap();
        let during = sees(&root.join("f005.js"));
        fs::write(t.dir.path().join("during"), during).unwrap();
        let (late, mut pass, mut source) = Late::pass(&t, edited, true, &["plugin.mjs"]);
        if known {
            let report = pass.run(&source, &every()).unwrap();
            assert_eq!((report.linted, report.failed), (20, None));
            for name in ASKED {
                fs::write(root.join(name), "2;").unwrap();
            }
            let paths: Vec<_> = source.files.iter().map(|(path, _)| path.as_str()).collect();
            let changes = ASKED.map(|name| (2, name.to_owned())).to_vec();
            source = LintRevision {
                changes,
                ..revision(&root, 2, &paths, "")
            };
        }
        let asked = if known { ASKED.len() } else { 20 };
        let report = late.during(&mut pass, &source);
        let what = format!("{edited}, {known}: {report:?}");
        let kept = report.map_or(0, |report| report.linted);
        assert_eq!(kept, if edited == "f006.js" { 2 } else { 0 }, "{what}");
        let report = pass.run(&source, &every()).unwrap();
        assert_eq!(
            (report.linted, report.failed),
            (asked - kept, None),
            "{what}"
        );
    }
}
