//! 032-602: a run that read nothing beyond the walk behind its key is proven
//! by a look at the disk. The worktree is not listed again for it.
use super::lanes::{FAIL, PASS, Watched};
use super::*;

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
    FILES.iter().for_each(|name| hold(t, name));
    let mut w = Watched::new(WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap());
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
    let children = || -> usize {
        let of = |h: &i64| fs::read_to_string(format!("/proc/{h}/task/{h}/children")).unwrap();
        hosts.iter().map(|h| of(h).split_whitespace().count()).sum()
    };
    release(&t, &name);
    until(|| children() == 1);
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
