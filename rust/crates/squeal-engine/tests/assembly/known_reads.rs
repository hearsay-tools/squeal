//! 032-602: a run that read nothing beyond the walk behind its key is proven
//! by a look at the disk. The worktree is not listed again for it.
use super::contract::children;
use super::lanes::{FAIL, PASS, Watched};
use super::*;
#[path = "known_reads/ended.rs"]
mod ended;
#[path = "known_reads/temporary.rs"]
mod temporary;

const FILES: [&str; 5] = ["a", "b", "c", "d", "e"];

/// node:test files that each import a module, say that they run and wait
/// while `hold-<name>` is there. `body` runs in the test itself.
fn project(name: &str, body: impl Fn(&str) -> String) -> Scratch {
    let t = Scratch::new(name);
    t.write(
        "squeal.config.json",
        r#"{"nodeTest":[{"name":"node","include":["*.test.mjs"]}],"runner":{"tierSize":2},"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#,
    );
    let at = |f: String| squeal_json::Value::from(t.0.join(f).to_str().unwrap()).to_string();
    for name in FILES {
        t.write(&format!("{name}.mjs"), "export default 1;");
        t.write(
            &format!("{name}.test.mjs"),
            &format!(
                "import test from 'node:test';import n from './{name}.mjs';import fs from 'node:fs';
test('works',async()=>{{fs.appendFileSync({},'{name}\\n');{}
while(fs.existsSync({}))await new Promise(r=>setTimeout(r,5));
if(n!==1)throw Error('wrong');}});",
                at("ran".into()),
                body(name),
                at(format!("hold-{name}")),
            ),
        );
    }
    t
}
fn hold(t: &Scratch, name: &str) {
    fs::write(t.0.join(format!("hold-{name}")), "").unwrap();
}
fn release(t: &Scratch, name: &str) {
    fs::remove_file(t.0.join(format!("hold-{name}"))).unwrap();
}
fn ran(t: &Scratch) -> Vec<String> {
    let text = fs::read_to_string(t.0.join("ran")).unwrap_or_default();
    text.lines().map(str::to_owned).collect()
}
/// How often the whole worktree was keyed from the first run to the last result.
fn keyed(t: &Scratch) -> (Watched, u64) {
    keyed_after(t, Seed::default())
}
fn keyed_after(t: &Scratch, seed: Seed) -> (Watched, u64) {
    FILES.iter().for_each(|name| hold(t, name));
    let mut w = Watched::new(WorktreeEngine::start(t.reg(), seed, 0).unwrap());
    w.until("two run", |_| ran(t).len() == 2);
    let before = w.e.key_steps();
    FILES.iter().for_each(|name| release(t, name));
    w.settled();
    let steps = w.e.key_steps() - before;
    for name in FILES {
        assert_eq!(w.said(&format!("{name}.test.mjs")), [PASS]);
    }
    (w, steps)
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn first_runs_that_read_only_their_walks_key_nothing_again() {
    let t = project("known-walk", |_| String::new());
    let (mut w, steps) = keyed(&t);
    assert_eq!(steps, 0);
    // The reads count all the same: the edit reaches its test and no other.
    t.write("c.mjs", "export default 2;");
    w.until("the edit", |w| w.said("c.test.mjs").len() == 2);
    w.settled();
    assert_eq!(w.said("c.test.mjs"), [PASS, FAIL]);
    assert_eq!(ran(&t).len(), 6);
    w.e.shutdown().unwrap();
}

/// `c` loads the module of another test by a name that no walk can tell. It is
/// an input of `c` from then on. (`discovery.rs` has a file that is read.)
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_module_beyond_the_walk_becomes_an_input() {
    let t = project("known-beyond", |name| match name {
        "c" => "await import(['.','a.mjs'].join('/'));".into(),
        _ => String::new(),
    });
    let (mut w, steps) = keyed(&t);
    assert!(steps > 0);
    t.write("a.mjs", "export default 2;");
    w.until("both", |w| {
        ["a", "c"]
            .iter()
            .all(|n| w.said(&format!("{n}.test.mjs")).len() == 2)
    });
    w.settled();
    assert_eq!(w.said("a.test.mjs"), [PASS, FAIL]);
    assert_eq!(w.said("c.test.mjs"), [PASS, PASS]);
    w.e.shutdown().unwrap();
}

/// The store knows that `c` loaded `a.mjs`, but not what its walk names, as the
/// stable release writes it. So the run of `c` grows the record of it, but by
/// nothing that its key does not have (032-1031). `more`: it also loads what
/// neither of the two names.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_read_that_is_recorded_already_asks_for_no_listing() {
    for more in [false, true] {
        let label = if more { "known-more" } else { "known-held" };
        // No `import()` with a computed name: its walk would not be complete.
        let load = "const load=process.getBuiltinModule('module').createRequire(import.meta.url);";
        let t = project(label, |name| match (name, more) {
            ("c", false) => format!("{load}load('./a.mjs');"),
            ("c", true) => format!("{load}load('./a.mjs');load('./b.mjs');"),
            _ => String::new(),
        });
        let seed = Seed {
            observed: Some(squeal_json::object! {"observed" => squeal_json::array![
                squeal_json::object! {
                    "testFile" => squeal_json::object! {"project" => "node", "path" => "c.test.mjs"},
                    "paths" => squeal_json::array!["a.mjs"],
                    "modules" => squeal_json::array!["a.mjs"],
                    "directories" => squeal_json::array![]
                }
            ]}),
            ..Default::default()
        };
        let (mut w, steps) = keyed_after(&t, seed);
        assert_eq!(steps > 0, more, "{steps} listings, more: {more}");
        // What the store knew and what the run found both stay inputs.
        for (n, name) in ["a", "b"].iter().enumerate() {
            let reached = n == 0 || more;
            let before = w.said("c.test.mjs").len();
            t.write(&format!("{name}.mjs"), "export default 2;");
            w.until("the edit", |w| {
                w.said(&format!("{name}.test.mjs")).len() == 2
                    && w.said("c.test.mjs").len() == before + usize::from(reached)
            });
            w.settled();
            assert_eq!(w.said(&format!("{name}.test.mjs")), [PASS, FAIL]);
        }
        w.e.shutdown().unwrap();
    }
}

/// The run of `b` began before an edit, so it needs a listing of its own.
/// That one finds nothing new, and `c`, which ran meanwhile, needs none.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_listing_that_found_nothing_is_no_doubt_about_another_run() {
    let t = project("known-look", |_| String::new());
    ["a", "b", "c", "d"].iter().for_each(|name| hold(&t, name));
    let mut w = Watched::new(WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap());
    w.until("two run", |_| ran(&t).len() == 2);
    let first = ran(&t);
    t.write("e.mjs", "export default 2;");
    w.until("the edit", |w| !w.said("e.test.mjs").is_empty());
    release(&t, &first[0]);
    w.until("the third", |w| {
        w.said(&format!("{}.test.mjs", first[0])).len() == 1 && ran(&t).len() == 4
    });
    let third = ran(&t)[3].clone();
    release(&t, &first[1]);
    w.until("the second", |w| {
        w.said(&format!("{}.test.mjs", first[1])).len() == 1 && w.e.control().ready
    });
    let before = w.e.key_steps();
    release(&t, &third);
    w.until("the third result", |w| {
        !w.said(&format!("{third}.test.mjs")).is_empty()
    });
    assert_eq!(w.e.key_steps(), before);
    assert_eq!(w.said(&format!("{third}.test.mjs")), [PASS]);
    let last = ["a", "b", "c", "d"]
        .iter()
        .find(|n| !ran(&t).contains(&n.to_string()));
    release(&t, last.copied().unwrap_or("d"));
    w.settled();
    w.e.shutdown().unwrap();
}

/// An edit between the end of a run and its save is found by the one look.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_edit_at_the_end_of_a_run_refuses_its_result() {
    let t = project("known-late", |_| String::new());
    FILES.iter().for_each(|name| hold(&t, name));
    let mut w = Watched::new(WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap());
    w.until("two run", |_| ran(&t).len() == 2);
    let name = ran(&t)[0].clone();
    let file = format!("{name}.test.mjs");
    let hosts = w.e.status().hosts;
    release(&t, &name);
    until(|| children(&hosts) == 1);
    t.write(&format!("{name}.mjs"), "export default 2;");
    w.until("its next run", |w| w.said(&file).contains(&FAIL));
    assert!(!w.said(&file).contains(&PASS), "{:?}", w.said(&file));
    FILES
        .iter()
        .filter(|n| **n != name)
        .for_each(|n| release(&t, n));
    w.settled();
    w.e.shutdown().unwrap();
}

/// Two files run. The module of one is edited, and once put back again, and the
/// look at the end of the other run is not its own: its old run still counts
/// for nothing.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_edit_during_two_runs_refuses_the_one_that_loaded_it() {
    for reverted in [false, true] {
        let t = project(if reverted { "known-back" } else { "known-two" }, |_| {
            String::new()
        });
        FILES.iter().for_each(|name| hold(&t, name));
        let mut w = Watched::new(WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap());
        w.until("two run", |_| ran(&t).len() == 2);
        let [other, edited] = <[String; 2]>::try_from(ran(&t)).unwrap();
        let module = format!("{edited}.mjs");
        let start = w.e.control().revision;
        t.write(&module, "export default 2;");
        w.until("the edit", |w| w.e.control().revision == start + 1);
        if reverted {
            t.write(&module, "export default 1;");
            w.until("the way back", |w| w.e.control().revision == start + 2);
        }
        release(&t, &other);
        w.until("the other result", |w| {
            !w.said(&format!("{other}.test.mjs")).is_empty()
        });
        for name in FILES.iter().filter(|n| **n != other) {
            release(&t, name);
        }
        w.settled();
        let file = format!("{edited}.test.mjs");
        let fresh = if reverted { PASS } else { FAIL };
        assert_eq!(w.said(&file), [(Decision::Stale, None), fresh]);
        let runs = ran(&t).iter().filter(|n| **n == edited).count();
        assert_eq!(runs, 2, "reverted {reverted}");
        w.e.shutdown().unwrap();
    }
}

/// What happens to the files while `a` runs, or after its process ended and
/// before its result is saved. No new listing follows a clean run, so the look
/// at its end has to find each of these by itself.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Meanwhile {
    TestAdded,
    TestRemoved,
    TestRenamed,
    CaseAdded,
    MissingImportAdded,
}
use Meanwhile::*;

/// `a` passes while no `later.mjs` is there.
fn meanwhile(what: Meanwhile, ended: bool) {
    let label = format!(
        "{what:?} {}",
        if ended { "after the end" } else { "during" }
    );
    let t = project(
        &format!("known-{}", label.replace(' ', "-")),
        |name| match (name, what) {
            ("a", MissingImportAdded) => {
                "if(await import('./later.mjs').catch(()=>null))throw Error('later');".into()
            }
            _ => String::new(),
        },
    );
    FILES.iter().for_each(|name| hold(&t, name));
    let mut w = Watched::new(WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap());
    w.until("two run", |_| ran(&t).len() == 2);
    // Whatever runs beside `a` ends last.
    assert!(ran(&t).contains(&"a".to_string()), "{:?}", ran(&t));
    let hosts = w.e.status().hosts;
    if ended {
        release(&t, "a");
        until(|| children(&hosts) == 1);
        hold(&t, "a");
    }
    let old = t.0.join("repo/a.test.mjs");
    let text = fs::read_to_string(&old).unwrap();
    match what {
        TestAdded => t.write("z.test.mjs", &text),
        TestRemoved => fs::remove_file(&old).unwrap(),
        TestRenamed => fs::rename(&old, t.0.join("repo/z.test.mjs")).unwrap(),
        CaseAdded => t.write("a.test.mjs", &format!("{text}\ntest('more',()=>{{}});")),
        MissingImportAdded => t.write("later.mjs", "export default 1;"),
    }
    if ended {
        // The clock of the watch stands still, so it reports nothing: only the
        // look between the end of the run and its save can find the change.
        let clock = super::discovery::busy::now();
        let seen = w.e.control().revision;
        until(|| {
            w.batches.extend(pump(&mut w.e, clock));
            !w.batches.is_empty() || w.e.control().revision > seen
        });
        assert!(w.said("a.test.mjs").iter().all(|s| *s != PASS), "{label}");
    }
    FILES.iter().for_each(|name| {
        let _ = fs::remove_file(t.0.join(format!("hold-{name}")));
    });
    let after = match what {
        TestAdded | TestRenamed => "z.test.mjs",
        TestRemoved => "e.test.mjs",
        _ => "a.test.mjs",
    };
    let accepted = |w: &Watched, path: &str| {
        let said = w.said(path);
        (said.into_iter())
            .filter(|s| s.0 == Decision::Accepted)
            .collect::<Vec<_>>()
    };
    w.until(&label, |w| !accepted(w, after).is_empty());
    w.settled();
    let fresh = match what {
        TestAdded | CaseAdded => vec![PASS],
        TestRemoved | TestRenamed => vec![],
        MissingImportAdded => vec![FAIL],
    };
    assert_eq!(accepted(&w, "a.test.mjs"), fresh, "{label}");
    for name in &FILES[1..] {
        assert_eq!(accepted(&w, &format!("{name}.test.mjs")), [PASS], "{label}");
    }
    let new = matches!(what, TestAdded | TestRenamed);
    assert_eq!(
        accepted(&w, "z.test.mjs"),
        vec![PASS; new.into()],
        "{label}"
    );
    let listed = w.e.status().files;
    let has = |path: &str| listed.iter().any(|f| f.file.path == path);
    assert_eq!(
        has("a.test.mjs"),
        !matches!(what, TestRemoved | TestRenamed)
    );
    assert_eq!(has("z.test.mjs"), new);
    if what == CaseAdded {
        let cases = |path: &str| {
            let files = w.batches.iter().flat_map(|b| &b.files);
            let of = files.filter(|f| f.file.path == path && f.decision == Decision::Accepted);
            of.map(|f| f.states.len()).collect::<Vec<_>>()
        };
        assert_eq!(cases("a.test.mjs"), [cases("b.test.mjs")[0] + 1]);
    }
    w.e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn what_moved_during_a_run_is_found_at_its_end() {
    for what in [
        TestAdded,
        TestRemoved,
        TestRenamed,
        CaseAdded,
        MissingImportAdded,
    ] {
        meanwhile(what, false);
        meanwhile(what, true);
    }
}

/// A folder and a file that only the run reads, so no walk names them. Vitest
/// reports such reads; node:test reports the modules that it loaded, as in the
/// stable, and a test that reads more names it in `inputs`.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn what_only_the_run_read_is_no_known_read() {
    for (name, read, path) in [
        (
            "folder",
            "fs.readdirSync('./folder').length",
            "folder/two.txt",
        ),
        (
            "file",
            "fs.readFileSync('./folder/one.txt','utf8').length",
            "folder/one.txt",
        ),
    ] {
        for during in [true, false] {
            let t = super::lanes::both(&format!("known-only-{name}-{during}"), "");
            fs::create_dir(t.0.join("repo/folder")).unwrap();
            t.write("folder/one.txt", "1");
            let at = |f: &str| squeal_json::Value::from(t.0.join(f).to_str().unwrap()).to_string();
            t.write(
                "v.spec.mjs",
                &format!(
                    "import {{it}} from 'vitest';import fs from 'node:fs';
it('works',{{timeout:60000}},async()=>{{const n={read};fs.appendFileSync({},'v\\n');
while(fs.existsSync({}))await new Promise(r=>setTimeout(r,5));if(n!==1)throw Error('wrong');}});",
                    at("ran"),
                    at("hold-v")
                ),
            );
            if during {
                hold(&t, "v");
            }
            let mut w = Watched::new(WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap());
            w.until("it runs", |_| ran(&t).len() == 1);
            if !during {
                w.until("its result", |w| !w.said("v.spec.mjs").is_empty());
                w.settled();
            }
            let before = w.said("v.spec.mjs").len();
            t.write(path, "22");
            if during {
                release(&t, "v");
            }
            // The old result counts for nothing. When the file runs again is the
            // scheduler's matter: as catch-up it waits for a quiet worktree.
            let withdrawn = |w: &Watched| {
                let files = w.e.status().files;
                files
                    .iter()
                    .any(|f| f.file.path == "v.spec.mjs" && !f.current)
            };
            w.until("the refusal", |w| {
                w.said("v.spec.mjs").len() > before || (!during && withdrawn(w))
            });
            let said = w.said("v.spec.mjs");
            assert_eq!(said.contains(&PASS), !during, "{name}: {said:?}");
            assert!(withdrawn(&w) || said.contains(&FAIL), "{name}: {said:?}");
            w.e.shutdown().unwrap();
        }
    }
}

/// An edit can come when the runner has listed its files again and has not
/// said its environment yet. The next scan must not know them twice.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_edit_at_any_moment_of_a_listing_leaves_each_file_once() {
    let t = project("known-twice", |_| String::new());
    let mut w = Watched::new(WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap());
    w.settled();
    let mut wait = Duration::ZERO;
    for i in 0..40 {
        // What another worktree saw is a reason to list again, without an edit.
        let row = squeal_json::object! {"project"=>"node","paths"=>squeal_json::array![format!("env{i}")]};
        let seen = squeal_json::object! {"environmentObserved"=>squeal_json::array![row]};
        assert!(w.e.merge_shared(Some(&seen), &[]).unwrap());
        let end = Instant::now() + wait;
        while Instant::now() < end && w.e.discovered_closures() == 0 {
            w.batches.extend(pump(&mut w.e, discovery::busy::now()));
        }
        // The walks follow the environment, so stay just before the first one.
        wait = match w.e.discovered_closures() {
            0 => wait + Duration::from_micros(700),
            _ => wait.saturating_sub(Duration::from_micros(500)),
        };
        t.write("a.mjs", &format!("export default 1;// {i}"));
        w.e.reconcile();
        w.settled();
        assert_eq!(w.e.status().last_loss, None, "{i}");
        assert_eq!(w.e.status().files.len(), FILES.len());
    }
    w.e.shutdown().unwrap();
}
