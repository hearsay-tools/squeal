//! 032-560. The first keys look for the first time at the directories that
//! globs and earlier runs name. That alone asks for no list again. What
//! happened on disk after the runner read it, and before that look, does.
use super::*;
use squeal_engine::outcomes::Outcome;

/// Step until every file was walked and the pass that ends the listing waits
/// for its writer: the runner has read all, the engine no directory yet.
fn listed(t: &Scratch, e: &mut WorktreeEngine) -> i64 {
    let mut asked = 0;
    until(|| {
        e.step(now(), 1000).unwrap();
        let Some((token, write)) = e.pending() else {
            return false;
        };
        let pass = matches!(write, Write::Revision(_));
        if asked == 0 {
            let calls = fs::read_to_string(t.0.join("calls")).unwrap_or_default();
            asked = usize::from(calls.lines().count() == TESTS);
        }
        if pass && asked == 1 {
            return true;
        }
        e.ack(token).unwrap();
        false
    });
    let host = e.status().hosts[0];
    e.ack(e.pending().unwrap().0).unwrap();
    host
}

/// Before the runs, which can ask for a walk again.
fn keyed(e: &mut WorktreeEngine) -> Walks {
    let mut walks = Walks::new();
    until(|| {
        if e.control().ready {
            return true;
        }
        e.step(now(), 1000).unwrap();
        if let Some((token, write)) = e.pending() {
            note(e, write, &mut walks);
            e.ack(token).unwrap();
        }
        false
    });
    walks
}

fn walked(t: &Scratch) -> [usize; 2] {
    let calls = calls(t);
    ["g", "p"].map(|k| calls.iter().filter(|c| c.starts_with(k)).count())
}

fn start(t: &Scratch, seed: Seed) -> WorktreeEngine {
    WorktreeEngine::start(t.reg(), seed, 0).unwrap()
}

/// An earlier run of this file read the folder.
fn read(path: &str, dir: &str) -> Seed {
    Seed {
        observed: Some(squeal_json::object! {"observed"=>squeal_json::array![
            squeal_json::object! {
                "testFile"=>squeal_json::object!{"project"=>"", "path"=>path},
                "paths"=>squeal_json::array![],
                "directories"=>squeal_json::array![dir]
            }
        ]}),
        ..Seed::default()
    }
}

/// Settle, and compare the keys and the runs with a runner that starts now.
/// The runs publish again only if they read what no walk names.
fn as_fresh(t: &Scratch, e: &mut WorktreeEngine, mut walks: Walks) -> [String; 3] {
    settle(e, &mut walks);
    let found = seen(t);
    assert_eq!((walks, found.clone()), fresh(t));
    found
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_folder_that_only_a_run_read_asks_for_nothing_again() {
    let t = project("read");
    t.write("src/index.mjs", "export const found = {};");
    let mut e = start(&t, read("p0.test.mjs", "src/parts"));
    let host = listed(&t, &mut e);
    keyed(&mut e);
    assert_eq!(e.status().hosts, [host]);
    assert_eq!(walked(&t), [3, 3]);
    e.shutdown().unwrap();
}

/// Also if somebody asks again between the keys and the look.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_folder_that_a_glob_lists_asks_for_its_readers_again() {
    for again in [false, true] {
        let t = project(if again { "again" } else { "glob" });
        let mut e = start(&t, read("p0.test.mjs", "src"));
        let host = listed(&t, &mut e);
        if again {
            e.step(now(), 1000).unwrap();
            assert!(e.pending().is_none());
            e.reconcile();
        }
        let walks = keyed(&mut e);
        assert_eq!(e.status().hosts, [host], "{again}");
        assert_eq!(walked(&t), [6, 3], "{again}");
        as_fresh(&t, &mut e, walks);
        e.shutdown().unwrap();
    }
}

/// The runner had expanded the glob and the engine had not looked yet.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_ignored_file_after_the_glob_was_expanded() {
    let t = project("expanded");
    let mut e = start(&t, Seed::default());
    listed(&t, &mut e);
    t.write("src/parts/a.gen.mjs", "export default 3;");
    let found = as_fresh(&t, &mut e, Walks::new());
    assert!(found[0].contains("a.gen"), "{found:?}");
    e.shutdown().unwrap();
}

/// Its import failed when the runner walked. The key names the path, and so
/// would hold a file that the walk knows nothing of. Runs are not observed
/// here: what they load would mend it later.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_ignored_file_after_its_import_failed() {
    for moved in [false, true] {
        let t = project(if moved { "moved-in" } else { "missing" });
        t.write(
            "squeal.config.json",
            r#"{"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false},"observe":{"runtimeInputs":false}}"#,
        );
        t.write(
            "p0.test.mjs",
            "import {it} from 'vitest';import './src/out/late.gen.mjs';it('p',()=>{});",
        );
        t.write("src/deep.mjs", "");
        // The folder can be older than the listing. Its place is not.
        let out = t.0.join(if moved { "out" } else { "repo/src/out" });
        let make = || {
            fs::create_dir(&out).unwrap();
            fs::write(out.join("late.gen.mjs"), "import '../deep.mjs';").unwrap();
        };
        if moved {
            make();
        }
        let mut e = start(&t, Seed::default());
        listed(&t, &mut e);
        if moved {
            fs::rename(&out, t.0.join("repo/src/out")).unwrap();
        } else {
            make();
        }
        let mut walks = Walks::new();
        settle(&mut e, &mut walks);
        assert!(walks["p0.test.mjs"].contains(&"src/deep.mjs".into()));
        assert_eq!((walks, seen(&t)), fresh(&t));
        e.shutdown().unwrap();
    }
}

/// An install ends while the first listing runs, in the usual new worktree.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_package_that_was_installed_meanwhile() {
    let t = project("install");
    t.write(
        "src/via.mjs",
        "export {found} from 'late';import './index.mjs';",
    );
    let mut e = start(&t, read("p0.test.mjs", "src/parts"));
    let host = listed(&t, &mut e);
    fs::create_dir(t.0.join("repo/node_modules/late")).unwrap();
    t.write(
        "node_modules/late/package.json",
        r#"{"name":"late","version":"1.0.0","type":"module","main":"i.js"}"#,
    );
    t.write(
        "node_modules/late/i.js",
        "export const found = ['installed'];",
    );
    t.write(
        "node_modules/.package-lock.json",
        r#"{"lockfileVersion":3,"packages":{"node_modules/late":{"version":"1.0.0"}}}"#,
    );
    let found = as_fresh(&t, &mut e, Walks::new());
    assert_eq!(found[0], "[\"installed\"]");
    assert_ne!(e.status().hosts, [host]);
    e.shutdown().unwrap();
}

/// The runner has read its configuration once, and Git ignores this part.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_ignored_part_of_the_configuration_changed_meanwhile() {
    let t = project("config");
    let config = fs::read_to_string(t.0.join("repo/vitest.config.mjs")).unwrap();
    let config = config.replace("test:{", "define:{VALUE:JSON.stringify(value)},test:{");
    t.write(
        "vitest.config.mjs",
        &format!("import value from './value.gen.mjs';{config}"),
    );
    t.write("value.gen.mjs", "export default 'old';");
    t.write("src/index.mjs", "export const found = [VALUE];");
    let mut e = start(&t, read("p0.test.mjs", "src/parts"));
    listed(&t, &mut e);
    t.write("value.gen.mjs", "export default 'new';");
    assert_eq!(as_fresh(&t, &mut e, Walks::new())[0], "[\"new\"]");
    e.shutdown().unwrap();
}

/// Its result and its alert arrive once, wherever in the listing the edit falls.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_edit_during_the_first_listing_is_judged_once() {
    for gap in [false, true] {
        let t = project(if gap { "edit-gap" } else { "edit-walk" });
        let mut e = start(&t, read("p0.test.mjs", "src"));
        if gap {
            listed(&t, &mut e);
        } else {
            until(|| {
                pump(&mut e, now());
                fs::read_to_string(t.0.join("calls")).is_ok_and(|c| c.contains('g'))
            });
        }
        t.write("src/via.mjs", "throw Error('edited');");
        e.reconcile();
        let (mut results, mut alerts) = (0, 0);
        until(|| {
            if let Some(batch) = pump(&mut e, now()) {
                for f in batch.files.iter().filter(|f| f.file.path == "g0.test.mjs") {
                    results += usize::from(f.decision == Decision::Accepted);
                    alerts += f.transitions.len();
                }
            }
            let s = e.status();
            s.ready && !s.running && s.files.len() == TESTS && s.files.iter().all(|f| f.current)
        });
        assert_eq!((results, alerts), (1, 1), "{gap}");
        let outcome = |p: &str| {
            let files = e.status().files;
            let file = files.into_iter().find(|f| f.file.path == p).unwrap();
            file.known.unwrap().states[0].outcome
        };
        assert_eq!(outcome("g0.test.mjs"), Outcome::Fail, "{gap}");
        assert_eq!(outcome("p0.test.mjs"), Outcome::Pass, "{gap}");
        e.shutdown().unwrap();
    }
}

/// The readers of the glob are asked for again, and the runner dies.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_runner_lost_while_it_answers_again() {
    let t = project("lost");
    let mut e = start(&t, read("p0.test.mjs", "src"));
    let host = listed(&t, &mut e);
    t.write("src/parts/a.gen.mjs", "export default 3;");
    calls(&t);
    until(|| {
        pump(&mut e, now());
        fs::read_to_string(t.0.join("calls")).is_ok_and(|c| c.contains('g'))
    });
    let kill = Command::new("/bin/kill")
        .args(["-9", &host.to_string()])
        .status();
    assert!(kill.unwrap().success());
    let mut walks = Walks::new();
    until(|| {
        pump(&mut e, now());
        e.status().hosts.first().is_some_and(|h| *h != host) && e.control().ready
    });
    e.reconcile();
    settle(&mut e, &mut walks);
    assert_eq!((walks, seen(&t)), fresh(&t));
    e.shutdown().unwrap();
}

/// A second listing of an edit's own test, here for a refresh before it runs,
/// names no more than the first. That is not the list for the rest (032-677).
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_first_part_that_is_listed_twice_is_not_taken_for_the_whole() {
    let t = project("twice");
    let mut reg = t.reg();
    reg.whole_listing = 3;
    let mut e = WorktreeEngine::start(reg, Seed::default(), 0).unwrap();
    let test = fs::read_to_string(t.0.join("repo/g0.test.mjs")).unwrap();
    until(|| {
        pump(&mut e, now());
        !e.status().hosts.is_empty()
    });
    t.write("g0.test.mjs", &format!("{test}\n// edited"));
    e.reconcile();
    let partial = |e: &mut WorktreeEngine| {
        until(|| {
            e.step(now(), 1000).unwrap();
            let Some((token, write)) = e.pending() else {
                return false;
            };
            let listed = matches!(write, Write::Inventory(_));
            assert!(!listed || e.partial_inventory(), "listed everything");
            e.ack(token).unwrap();
            listed
        });
    };
    partial(&mut e);
    e.reconcile();
    partial(&mut e);
    as_fresh(&t, &mut e, Walks::new());
    e.shutdown().unwrap();
}

const VALUE: &str = "src/value.gen.mjs";

/// The store of a stopped daemon, whose tests load a file that Git ignores.
fn stopped(name: &str) -> (Scratch, Seed) {
    let t = project(name);
    t.write(VALUE, "export default 'old';");
    t.write(
        "src/index.mjs",
        "import value from './value.gen.mjs';export const found = [value];",
    );
    let mut e = start(&t, Seed::default());
    keyed(&mut e);
    let ledger = e.ledger();
    let row = |id| {
        let name = ledger.paths().require(id).unwrap().to_vec();
        (name, ledger.record(id).unwrap().clone())
    };
    let rows: Vec<_> = ledger.present().map(row).collect();
    assert!(rows.iter().any(|r| r.0 == VALUE.as_bytes()));
    let seed = Seed {
        revision: ledger.number(),
        rows,
        ..Seed::default()
    };
    e.shutdown().unwrap();
    fs::remove_file(t.0.join("calls")).unwrap();
    (t, seed)
}
/// Another file with these bytes, written well before a runner starts.
fn replaced(t: &Scratch, text: &str) {
    t.write("copy", text);
    fs::rename(t.0.join("repo/copy"), t.0.join("repo").join(VALUE)).unwrap();
    std::thread::sleep(Duration::from_millis(2_300));
}

/// 032-676: packages that were installed again while the daemon was stopped,
/// or a store that was moved. The runner read what the store knows.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_ignored_file_that_was_replaced_by_its_copy_keeps_the_runner() {
    let (t, seed) = stopped("copy");
    replaced(&t, "export default 'old';");
    let mut e = start(&t, seed);
    let host = listed(&t, &mut e);
    let walks = keyed(&mut e);
    assert_eq!(e.status().hosts, [host]);
    assert_eq!(as_fresh(&t, &mut e, walks)[0], "[\"old\"]");
    e.shutdown().unwrap();
}

/// An edit's own test still comes before the rest.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_ignored_file_that_was_replaced_by_its_copy_keeps_the_first_part() {
    let (t, seed) = stopped("copy-first");
    replaced(&t, "export default 'old';");
    let mut reg = t.reg();
    reg.whole_listing = 3;
    let mut e = WorktreeEngine::start(reg, seed, 0).unwrap();
    until(|| {
        pump(&mut e, now());
        e.ledger().head().is_some()
    });
    let test = fs::read_to_string(t.0.join("repo/g0.test.mjs")).unwrap();
    t.write("g0.test.mjs", &format!("{test}\n// edited"));
    e.reconcile();
    until(|| {
        pump(&mut e, now());
        e.partial_inventory() || e.control().ready
    });
    assert!(e.partial_inventory(), "listed everything");
    assert_eq!(as_fresh(&t, &mut e, Walks::new())[0], "[\"old\"]");
    e.shutdown().unwrap();
}

/// The runner holds other bytes than the store and the disk have by now, also
/// if the file says that it is as old as before.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_ignored_file_that_was_put_back_after_the_runner_read_it() {
    for dated in [false, true] {
        let (t, seed) = stopped(if dated { "back-dated" } else { "back" });
        replaced(&t, "export default 'new';");
        let mut e = start(&t, seed);
        let host = listed(&t, &mut e);
        let file = t.0.join("repo").join(VALUE);
        let before = fs::metadata(&file).unwrap().modified().unwrap();
        t.write(VALUE, "export default 'old';");
        if dated {
            let file = fs::File::options().write(true).open(&file).unwrap();
            file.set_modified(before).unwrap();
        }
        assert_eq!(
            as_fresh(&t, &mut e, Walks::new())[0],
            "[\"old\"]",
            "{dated}"
        );
        assert_ne!(e.status().hosts, [host], "{dated}");
        e.shutdown().unwrap();
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_ignored_file_that_changed_while_the_daemon_was_stopped() {
    let (t, seed) = stopped("changed");
    replaced(&t, "export default 'new';");
    let mut e = start(&t, seed);
    listed(&t, &mut e);
    assert_eq!(as_fresh(&t, &mut e, Walks::new())[0], "[\"new\"]");
    e.shutdown().unwrap();
}
