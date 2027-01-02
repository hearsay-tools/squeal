//! 032-1420. With coverage, a run reports the modules that its worker loaded. A
//! session beside the listing one was not asked for its environment before its
//! first run, so it names the setup file too. The key has that one already.
use super::*;
use squeal_json::Value;

fn row(e: &WorktreeEngine, path: &str) -> Value {
    let rows = e.learned().expect("nothing learned")["observed"].as_array();
    let of = |row: &&Value| row["testFile"]["path"] == path;
    rows.unwrap().iter().find(of).unwrap().clone()
}
fn names(row: &Value, field: &str) -> bool {
    let names = row[field].as_array();
    names.is_some_and(|names| names.iter().any(|n| *n == "setup.mjs"))
}
fn open(t: &Scratch, name: &str) {
    fs::remove_file(t.0.join(format!("{name}.gate"))).unwrap();
}
/// Once it is ready, `a` is asked for by name and runs beside the edited `b`,
/// which has the second session. `known`: the store has the setup file as a read
/// of `b`, as a beta before this one wrote it.
fn fixture(t: &Scratch, known: bool) -> WorktreeEngine {
    coverage(t);
    t.write("setup.mjs", "globalThis.S = 1;");
    t.write(
        "vitest.config.mjs",
        r#"import {appendFileSync} from 'node:fs';
appendFileSync('../starts', `${process.pid}\n`);
export default {test:{cache:false,include:['*.test.mjs'],setupFiles:['./setup.mjs']}};"#,
    );
    let body = |name: &str| {
        let last = "if (globalThis.S !== 1) throw Error(`setup ${globalThis.S}`);\n});";
        test(name).replace("\n});", &format!("\n{last}"))
    };
    for name in ["a", "b", "c"] {
        t.write(&format!("{name}.test.mjs"), &body(name));
        fs::write(t.0.join(format!("{name}.gate")), "").unwrap();
    }
    let mut e = WorktreeEngine::start(with_provider(t), snapshots(known), 0).unwrap();
    ready(&mut e);
    for name in ["b", "c"] {
        t.write(&format!("{name}.test.mjs"), &(body(name) + "\n// edited"));
    }
    e.reconcile();
    ready(&mut e);
    let a = status(&e, "a.test.mjs");
    e.request(&[a.file], 60_000).unwrap();
    e
}
fn coverage(t: &Scratch) {
    discovery::install(t);
    t.write(
        "squeal.config.json",
        r#"{"coverage":{"enabled":true},"runner":{"tierSize":1}}"#,
    );
}
fn with_provider(t: &Scratch) -> Registration {
    let mut reg = t.reg();
    let dist = reg.cli.canonicalize().unwrap();
    let dist = dist.parent().unwrap().parent().unwrap();
    reg.coverage_provider = Some(dist.join("coverage/provider.mjs"));
    reg
}
/// As `prepared`: these first reads are not what the test is about.
fn snapshots(known: bool) -> Seed {
    let observed = ["a", "b", "c"].map(|name| {
        let snapshot = format!("__snapshots__/{name}.test.mjs.snap");
        let setup = (known && name == "b").then(|| Value::from("setup.mjs"));
        let modules = setup.iter().cloned().collect();
        let paths = [snapshot.into()].into_iter().chain(setup).collect();
        object! {
            "testFile"=> object! {"project"=>"", "path"=>format!("{name}.test.mjs")},
            "paths"=>Value::Array(paths),"modules"=>Value::Array(modules),"directories"=>array![]
        }
    });
    Seed {
        observed: Some(object! {"observed"=>Value::Array(observed.into())}),
        ..Seed::default()
    }
}
fn ready(e: &mut WorktreeEngine) {
    until(|| {
        pump(e, 0);
        assert!(e.control().problem.is_none(), "{:?}", e.status());
        e.control().ready
    });
}
fn two_run(t: &Scratch, e: &mut WorktreeEngine) {
    until(|| {
        pump(e, 0);
        t.0.join("a.entered").exists() && t.0.join("b.entered").exists()
    });
}
/// Until no file waits for a run. All have passed then.
fn all_pass(e: &mut WorktreeEngine) {
    until(|| {
        pump(e, 0);
        let c = e.control();
        c.ready && !c.running && e.status().files.iter().all(|f| f.current)
    });
    for file in e.status().files {
        let states = file.known.unwrap().states;
        assert!(
            states.iter().all(|s| s.outcome == Outcome::Pass),
            "{states:?}"
        );
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn the_first_run_of_a_second_session_asks_for_no_listing() {
    for known in [false, true] {
        let t = Scratch::new(if known { "setup-known" } else { "setup-beside" });
        let mut e = fixture(&t, known);
        let keys = |e: &WorktreeEngine| {
            e.status()
                .files
                .into_iter()
                .map(|f| f.key)
                .collect::<Vec<_>>()
        };
        let before = keys(&e);
        two_run(&t, &mut e);
        let hosts = e.status().hosts;
        let epoch = e.ledger().epoch();
        for name in ["b", "c", "a"] {
            until(|| {
                pump(&mut e, 0);
                t.0.join(format!("{name}.entered")).exists()
            });
            open(&t, name);
            let token = pending_result(&mut e);
            let path = format!("{name}.test.mjs");
            let file = &e.pending_run().unwrap().batch.files[0];
            assert_eq!(
                (&*file.file.path, file.decision),
                (&*path, Decision::Accepted)
            );
            let read = row(&e, &path);
            // It is said to be a module all the same, as one that the walk names.
            assert_eq!(names(&read, "modules"), name == "b", "{name}: {read:?}");
            assert!(!names(&read, "paths"), "{name}: {read:?}");
            e.ack(token).unwrap();
            assert_eq!(e.ledger().epoch(), epoch, "listed again for {name}");
        }
        let starts = fs::read_to_string(t.0.join("starts")).unwrap();
        assert_eq!(starts.lines().count(), 2, "both sessions stay");
        assert_eq!(e.status().hosts, hosts);
        assert_eq!(keys(&e), before);
        // It is an input of each test as before.
        t.write("setup.mjs", "globalThis.S = 2;");
        e.reconcile();
        until(|| {
            pump(&mut e, 0);
            !e.control().ready
        });
        ready(&mut e);
        assert!(e.status().files.iter().all(|f| !f.current));
        e.shutdown().unwrap();
    }
}

/// The run has read other bytes than its key holds. So the setup file counts as
/// a read, also if the old bytes are back before the engine looks.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_setup_file_edited_between_the_key_and_the_run_is_a_read() {
    for back in [false, true] {
        let t = Scratch::new(if back { "setup-back" } else { "setup-edited" });
        let mut e = fixture(&t, false);
        // The engine hears of it when it looks the next time: after the run.
        t.write("setup.mjs", "globalThis.S = 2;");
        two_run(&t, &mut e);
        if back {
            t.write("setup.mjs", "globalThis.S = 1;");
        }
        open(&t, "b");
        let token = pending_result(&mut e);
        let b = e.pending_run().unwrap().batch.files[0].clone();
        assert_eq!(b.file.path, "b.test.mjs");
        assert_ne!(b.decision, Decision::Accepted, "{back}: {b:?}");
        let read = row(&e, "b.test.mjs");
        assert!(names(&read, "paths"), "{back}: {read:?}");
        e.ack(token).unwrap();
        open(&t, "a");
        open(&t, "c");
        t.write("setup.mjs", "globalThis.S = 1;");
        e.reconcile();
        all_pass(&mut e);
        e.shutdown().unwrap();
    }
}

/// The setup file of one project, which a test of the other one loads by a name
/// that no walk can tell. Only its own environment would have it in the key.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_setup_file_of_another_project_is_a_read() {
    let t = Scratch::new("setup-other");
    coverage(&t);
    t.write("setup.mjs", "export const s = globalThis.S = 1;");
    t.write(
        "vitest.config.mjs",
        r#"export default {test:{cache:false,projects:[
{test:{name:'one',include:['a.test.mjs'],setupFiles:['./setup.mjs']}},
{test:{name:'two',include:['b.test.mjs']}}]}};"#,
    );
    t.write(
        "a.test.mjs",
        "import {it} from 'vitest';it('a',()=>{if(globalThis.S!==1)throw Error('no setup')});",
    );
    t.write(
        "b.test.mjs",
        "import {it} from 'vitest';it('b',async()=>{const {s}=await import(['.','setup.mjs'].join('/'));if(s!==1)throw Error('wrong')});",
    );
    let mut e = WorktreeEngine::start(with_provider(&t), Seed::default(), 0).unwrap();
    ready(&mut e);
    let files = e.status().files.into_iter().map(|f| f.file);
    e.request(&files.collect::<Vec<_>>(), 60_000).unwrap();
    let mut read = None;
    until(|| {
        e.step(0, 1000).unwrap();
        if let Some((token, write)) = e.pending() {
            if let Write::Results(batch) = write
                && batch.files.iter().any(|f| f.file.path == "b.test.mjs")
            {
                read.get_or_insert_with(|| row(&e, "b.test.mjs"));
            }
            e.ack(token).unwrap();
        }
        let c = e.control();
        c.ready && !c.running && e.status().files.iter().all(|f| f.current)
    });
    let read = read.unwrap();
    assert!(names(&read, "paths"), "{read:?}");
    t.write("setup.mjs", "export const s = globalThis.S = 2;");
    e.reconcile();
    until(|| {
        pump(&mut e, 0);
        !e.control().ready
    });
    ready(&mut e);
    assert!(e.status().files.iter().all(|f| !f.current));
    e.shutdown().unwrap();
}
