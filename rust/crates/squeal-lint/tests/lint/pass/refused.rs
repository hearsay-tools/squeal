//! 032-1225: a config was saved again while the tool ran, so the call counts for
//! nothing. What the next pass looks at, and what the agent is told then: the
//! same as if the refused pass had never been.
use super::groups::Chance;
use super::meanwhile::{asking, names, outcomes, put, sees, there_and_back};
use super::starts::{CONFIG, TOOL, Tree, every};
use super::*;

const NEW: &str = "new.d.js";

#[derive(Clone, Copy, Debug, PartialEq)]
enum At {
    /// The tool is asked which files it lints, before anything is keyed. It is
    /// asked for a file whose name does not tell, as `NEW`.
    Files,
    /// It lints: the keys are there.
    Lint,
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Restart {
    No,
    Pass,
    /// It lists its worktree anew: all is as changed at this revision.
    Daemon,
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Meanwhile {
    Nothing,
    Deleted,
    Repaired,
}

/// Its answer is in the text: `bad` is a finding.
fn tree(plugin: bool) -> Tree {
    let mut names = names();
    names.push("plugin.mjs".into());
    let known = r#"echo "{\"number_of_files\":$#,\"diagnostics\":[]}""#;
    let read = r#"found=
    for a; do ! grep -q bad "$a" || found="$found,{\"message\":\"no\",\"code\":\"r\",\"severity\":\"error\",\"filename\":\"$a\"}"; done
    echo "{\"number_of_files\":$#,\"diagnostics\":[${found#,}]}""#;
    let tool = (TOOL.replace("    sleep .1\n", "").replace(known, read))
        .replace("debug) ", "debug) [ ! -f ../asking ] || . ../asking; ");
    assert!(tool.contains(read) && tool.contains("../asking"));
    let t = Tree::of(names, &tool, |ox| ox);
    if plugin {
        write(&t, CONFIG, r#"{"jsPlugins":["./plugin.mjs"]}"#);
        write(&t, "f005.js", "1;");
        fs::write(t.dir.path().join("during"), seen(&t)).unwrap();
    }
    t
}
fn seen(t: &Tree) -> String {
    sees(&t.dir.path().join("repo/f005.js"))
}
fn write(t: &Tree, name: &str, text: &str) {
    fs::write(t.dir.path().join("repo").join(name), text).unwrap();
}
fn remove(t: &mut Tree, name: &str) {
    fs::remove_file(t.dir.path().join("repo").join(name)).unwrap();
    t.names.retain(|n| n != name);
}
/// The daemon has another pass and another tool, and the same store.
fn restart(t: &mut Tree) {
    let root = t.dir.path().join("repo");
    let mut options = OxlintOptions::new(
        &root,
        t.dir.path().join("wrapper"),
        std::env::vars_os().collect(),
        t.dir.path(),
    );
    options.env.remove(std::ffi::OsStr::new("VP_VERSION"));
    t.pass = LintPass::new(
        LintPassOptions::new(&root, "w", LintTool::Oxlint, ObjectFormat::Sha1, 26),
        t.db.clone(),
        OxlintProvider::new(options),
    );
}
fn policy_of(moment: LintMoment) -> LintPolicy {
    let mut lint = every();
    if moment != LintMoment::Edit {
        lint.groups.push(LintGroup {
            name: "review".into(),
            tools: vec![LintTool::Oxlint],
            at: moment,
        });
    }
    lint
}
/// The agent commits all of it, or the pause is there.
fn release_all(t: &Tree, source: &mut LintRevision, moment: LintMoment) {
    source.pause_in = 0;
    if moment == LintMoment::Commit {
        let scope = lint_scope("w", LintTool::Oxlint);
        release(&t.db.lock().unwrap(), &scope, &source.files).unwrap();
    }
}
/// Refuses the next call of its kind.
fn arm(t: &Tree, at: At, plugin: bool) {
    let [_, saved] = there_and_back(CONFIG);
    match at {
        At::Files => fs::write(t.dir.path().join("asking"), saved).unwrap(),
        At::Lint => {
            let seen = if plugin { seen(t) } else { String::new() };
            fs::write(t.dir.path().join("during"), format!("{seen}\n{saved}")).unwrap();
        }
    }
}
fn disarm(t: &Tree, plugin: bool) {
    let _ = fs::remove_file(t.dir.path().join("asking"));
    let _ = fs::remove_file(t.dir.path().join("during"));
    if plugin {
        fs::write(t.dir.path().join("during"), seen(t)).unwrap();
    }
}

#[derive(Clone, Copy, Debug)]
struct Case {
    moment: LintMoment,
    plugin: bool,
    at: At,
    /// How often the call is refused.
    times: u32,
    restart: Restart,
    meanwhile: Meanwhile,
}
type News = Vec<(String, LintChange, i64)>;
impl Case {
    /// The news since the edit, and the files with a finding at the end.
    fn run(self) -> (News, Vec<String>) {
        let mut t = tree(self.plugin);
        let lint = policy_of(self.moment);
        // One finding is known from the first pass, the agent made the other.
        write(&t, "f001.js", "bad;");
        let mut source = t.revision(1, &[CONFIG]);
        release_all(&t, &mut source, self.moment);
        t.pass.run(&source, &lint).unwrap();
        write(&t, "f002.js", "bad;");
        let mut source = t.revision(2, &["f002.js"]);
        release_all(&t, &mut source, self.moment);
        t.pass.run(&source, &lint).unwrap();
        assert_eq!(outcomes(&t.db, LintOutcome::Fail), ["f001.js", "f002.js"]);
        let before = t.db.lock().unwrap().last_id("w").unwrap();

        write(&t, "f003.js", "bad;");
        write(&t, NEW, "1;");
        t.names.push(NEW.into());
        let mut changes = vec![(3, "f003.js".to_owned()), (3, NEW.to_owned())];
        let mut source = t.revision(3, &["f003.js", NEW]);
        for n in 0..self.times {
            arm(&t, self.at, self.plugin);
            if self.at == At::Lint {
                release_all(&t, &mut source, self.moment);
            }
            let report = t.pass.run(&source, &lint).unwrap();
            assert_eq!((report.failed, report.untaken), (None, true), "{self:?}");
            assert_eq!(report.wake_at, Some(3000 + (1000 << n)), "{self:?}");
            assert_eq!((report.linted, report.hits), (0, 0), "{self:?}");
            // Before the keying no answer is known to be current.
            let waiting: &[_] = match self.at {
                At::Files => &t.names[..20],
                At::Lint => &["f003.js".into(), NEW.into()],
            };
            assert_eq!(outcomes(&t.db, LintOutcome::Pending), waiting, "{self:?}");
            disarm(&t, self.plugin);
        }

        let n = match self.meanwhile {
            Meanwhile::Nothing => 3,
            Meanwhile::Deleted => {
                changes.extend(["f003.js", "f001.js"].map(|name| (4, name.into())));
                remove(&mut t, "f003.js");
                remove(&mut t, "f001.js");
                4
            }
            Meanwhile::Repaired => {
                changes.extend(["f003.js", "f002.js"].map(|name| (4, name.into())));
                write(&t, "f003.js", "1; // now");
                write(&t, "f002.js", "1; // now");
                4
            }
        };
        if self.restart != Restart::No {
            restart(&mut t);
        }
        if self.restart == Restart::Daemon {
            changes = t.names.iter().map(|name| (n, name.clone())).collect();
            changes.push((n, CONFIG.into()));
        }
        let mut source = t.revision(n, &[]);
        source.changes = changes;
        // What is known needs no pause and no commit.
        source.pause_in = 200;
        let report = t.pass.run(&source, &lint).unwrap();
        assert_eq!((report.failed, report.untaken), (None, false), "{self:?}");
        for name in outcomes(&t.db, LintOutcome::Pending) {
            let edited = ["f002.js", "f003.js", NEW].contains(&name.as_str());
            assert!(edited, "{self:?} {name}");
        }
        release_all(&t, &mut source, self.moment);
        for _ in 0..2 {
            let report = t.pass.run(&source, &lint).unwrap();
            assert_eq!((report.failed, report.untaken), (None, false), "{self:?}");
        }
        let count = outcomes(&t.db, LintOutcome::Pass).len() + self.failing(&t).len();
        assert_eq!(count, t.names.len() - 1, "{self:?}");
        let told = t.db.lock().unwrap().after("w", before).unwrap();
        let mut news: News = (told.into_iter().map(|r| r.transition))
            .map(|t| (t.check.path, t.change, t.revision))
            .collect();
        news.sort_by(|a, b| a.0.cmp(&b.0));
        (news, self.failing(&t))
    }
    fn failing(self, t: &Tree) -> Vec<String> {
        outcomes(&t.db, LintOutcome::Fail)
    }
    /// Each event between a refusal and the next pass (NOTES.md of the registration).
    fn all(moment: LintMoment, plugin: bool) {
        for (restart, meanwhile) in [
            (Restart::No, Meanwhile::Nothing),
            (Restart::No, Meanwhile::Deleted),
            (Restart::No, Meanwhile::Repaired),
            (Restart::Pass, Meanwhile::Nothing),
            (Restart::Pass, Meanwhile::Repaired),
            (Restart::Daemon, Meanwhile::Nothing),
            (Restart::Daemon, Meanwhile::Deleted),
            (Restart::Daemon, Meanwhile::Repaired),
        ] {
            let never = |restart| {
                let case = Case {
                    moment,
                    plugin,
                    at: At::Lint,
                    times: 0,
                    restart,
                    meanwhile,
                };
                case.run()
            };
            let (told, failing) = never(Restart::No);
            let of = |kind| told.iter().filter(|(_, c, _)| c.kind == kind).count();
            match meanwhile {
                Meanwhile::Nothing => {
                    assert_eq!(told.len(), 1, "{told:?}");
                    assert_eq!(of(LintChangeKind::PassToFail), 1, "{told:?}");
                    assert_eq!(failing, ["f001.js", "f002.js", "f003.js"]);
                }
                Meanwhile::Deleted => assert_eq!(failing, ["f002.js"]),
                Meanwhile::Repaired => {
                    assert_eq!((told.len(), of(LintChangeKind::FailToPass)), (1, 1));
                    assert_eq!(failing, ["f001.js"]);
                }
            }
            let anew = never(restart);
            for at in [At::Files, At::Lint] {
                let most = if restart == Restart::No { 2 } else { 1 };
                for times in 1..=most {
                    let case = Case {
                        moment,
                        plugin,
                        at,
                        times,
                        restart,
                        meanwhile,
                    };
                    // A new daemon tells no news of what it did not key. Here it is keyed.
                    let keyed = at == At::Lint && meanwhile == Meanwhile::Nothing;
                    let expected = if keyed {
                        (told.clone(), failing.clone())
                    } else {
                        anew.clone()
                    };
                    assert_eq!(case.run(), expected, "{case:?}");
                }
            }
        }
    }
}

#[test]
fn a_refused_call_changes_no_news() {
    Case::all(LintMoment::Edit, false);
}
#[test]
fn a_refused_call_changes_no_news_with_a_plugin_that_reads_a_file() {
    Case::all(LintMoment::Edit, true);
}
#[test]
fn a_refused_call_changes_no_news_of_a_group_that_waits_for_a_pause() {
    Case::all(LintMoment::Pause, false);
}
#[test]
fn a_refused_call_changes_no_news_of_a_group_that_waits_for_a_commit() {
    Case::all(LintMoment::Commit, false);
}

/// The other config was never keyed, and the old answers hold for the old one.
/// No pause and no commit is needed to see them again.
#[test]
fn answers_that_waited_for_another_config_are_there_again_with_the_old_one() {
    for moment in [LintMoment::Edit, LintMoment::Pause, LintMoment::Commit] {
        let lint = policy_of(moment);
        for (name, anew) in [(CONFIG, false), ("base.json", false), ("base.json", true)] {
            let what = format!("{moment:?} {name} {anew}");
            let mut t = asking("config");
            let asking = t.dir.path().join("asking");
            let mut source = t.revision(1, &[CONFIG]);
            release_all(&t, &mut source, moment);
            t.pass.run(&source, &lint).unwrap();
            assert_eq!(outcomes(&t.db, LintOutcome::Pass), names(), "{what}");
            // The commits are over: no release of them is left.
            t.pass.run(&source, &lint).unwrap();
            put(&t, name, 2);
            fs::write(&asking, &there_and_back(name)[1]).unwrap();
            let mut source = t.revision(2, &[name]);
            source.pause_in = 200;
            let report = t.pass.run(&source, &lint).unwrap();
            assert!(report.untaken, "{what}");
            assert_eq!(outcomes(&t.db, LintOutcome::Pending), names(), "{what}");
            fs::remove_file(asking).unwrap();
            put(&t, name, 0);
            if anew {
                restart(&mut t);
            }
            let mut source = t.revision(3, &[name]);
            source.pause_in = 200;
            let report = t.pass.run(&source, &lint).unwrap();
            assert_eq!((report.linted, report.hits), (0, 20), "{what}");
            assert_eq!(outcomes(&t.db, LintOutcome::Pass), names(), "{what}");
            let told = t.db.lock().unwrap().after("w", 0).unwrap();
            assert!(told.is_empty(), "{what}: {told:?}");
        }
    }
}

/// While all wait, whoever reads the store sees a full re-lint. The files that
/// really waited in the backlog stand in the cursor, also after more refusals and
/// a restart, and are the quiet list again after the retry.
#[test]
fn the_files_that_wait_for_the_retry_are_on_the_quiet_list_and_the_real_list_comes_back() {
    let gate = LintGate {
        pending: false,
        busy: None,
        limit: 1.0,
        cause: LintWaitCause::Queue,
    };
    for anew in [false, true] {
        let mut t = asking("config");
        let asking = t.dir.path().join("asking");
        let list = |t: &Tree, name: &str| {
            let raw = (t.db.lock().unwrap()).meta(&format!("lint-{name}:w:oxlint"));
            let raw = raw.unwrap().unwrap_or("null".into());
            squeal_json::parse(&raw).unwrap()
        };
        let all = squeal_json::Value::from(names());
        // The backlog has no room: only the edited files get an answer.
        let run = |t: &mut Tree, n: i64, changed: &[&str]| {
            let mut source = t.revision(n, changed);
            source.refused = Some(gate);
            t.pass.run(&source, &every()).unwrap()
        };
        run(&mut t, 1, &[CONFIG]);
        assert_eq!(list(&t, "quiet"), all);
        run(&mut t, 2, &["f003.js", "f004.js"]);
        let real = list(&t, "quiet");
        assert_eq!(real.as_array().unwrap().len(), 18);

        fs::write(&asking, &there_and_back("base.json")[1]).unwrap();
        for n in 3..6 {
            put(&t, "base.json", n);
            if anew {
                restart(&mut t);
            }
            assert!(run(&mut t, n, &["base.json", "f004.js"]).untaken);
            assert_eq!(outcomes(&t.db, LintOutcome::Pending), names());
            assert_eq!(list(&t, "quiet"), all, "{n}");
            assert_eq!(list(&t, "cursor")["refused"]["quiet"], real, "{n}");
        }
        fs::remove_file(&asking).unwrap();
        put(&t, "base.json", 0);
        assert!(!run(&mut t, 6, &["base.json"]).untaken);
        assert_eq!(list(&t, "quiet"), real);
        assert!(list(&t, "cursor")["refused"].is_null());
        assert_eq!(outcomes(&t.db, LintOutcome::Pass), ["f003.js", "f004.js"]);
        assert!(t.db.lock().unwrap().after("w", 0).unwrap().is_empty());
    }
}

/// The news of any row of edits, refusals and restarts add up to the findings
/// that are there: none is missing, and none is told twice.
#[test]
fn the_news_add_up_to_the_findings_whatever_was_refused() {
    let mut refused = [0, 0];
    for seed in 0..36 {
        let mut chance = Chance(seed);
        let moment = [LintMoment::Edit, LintMoment::Pause, LintMoment::Commit][seed as usize % 3];
        let lint = policy_of(moment);
        let mut t = tree(false);
        let mut source = t.revision(1, &[CONFIG]);
        release_all(&t, &mut source, moment);
        t.pass.run(&source, &lint).unwrap();
        let mut changes = vec![];
        for n in 2..16 {
            for _ in 0..chance.below(3) {
                let name = match chance.below(3) {
                    0 => format!("n{n}.d.js"),
                    _ => format!("f{:03}.js", chance.below(6)),
                };
                changes.push((n, name.clone()));
                let there = t.names.contains(&name);
                if there && chance.below(4) == 0 {
                    remove(&mut t, &name);
                    continue;
                }
                let kind = if chance.below(2) == 0 { "bad" } else { "good" };
                write(&t, &name, &format!("{kind}; // {}", chance.below(3)));
                if !there {
                    t.names.push(name);
                }
            }
            if chance.below(5) == 0 {
                restart(&mut t);
            }
            let mut source = t.revision(n, &[]);
            source.changes = changes.clone();
            source.pause_in = 200;
            if chance.below(2) == 0 {
                release_all(&t, &mut source, moment);
            }
            let at = [None, Some(At::Files), Some(At::Lint)][chance.below(3) as usize];
            if let Some(at) = at {
                arm(&t, at, false);
            }
            let report = t.pass.run(&source, &lint).unwrap();
            assert_eq!(report.off, None, "{seed} {n}");
            if report.untaken || report.failed.is_some() {
                refused[usize::from(at == Some(At::Lint))] += 1;
            }
            disarm(&t, false);
        }
        let mut source = t.revision(16, &[]);
        source.changes = changes;
        release_all(&t, &mut source, moment);
        for _ in 0..2 {
            t.pass.run(&source, &lint).unwrap();
        }
        let mut told: Vec<String> = vec![];
        for r in t.db.lock().unwrap().after("w", 0).unwrap() {
            let LintTransition { check, change, .. } = r.transition;
            for _ in change.removed {
                let at = told.iter().position(|name| *name == check.path);
                told.remove(at.unwrap_or_else(|| panic!("{seed}: {}", check.path)));
            }
            told.extend(change.added.iter().map(|_| check.path.clone()));
        }
        told.sort();
        let text = |name: &str| fs::read_to_string(t.dir.path().join("repo").join(name)).unwrap();
        let bad = t.names.iter().filter(|name| text(name).contains("bad"));
        let mut bad: Vec<_> = bad.cloned().collect();
        bad.sort();
        assert_eq!(told, bad, "{seed} {moment:?}");
        assert_eq!(outcomes(&t.db, LintOutcome::Fail).len(), bad.len());
        assert!(outcomes(&t.db, LintOutcome::Pending).is_empty(), "{seed}");
    }
    assert!(refused.iter().all(|&n| n > 50), "{refused:?}");
}
