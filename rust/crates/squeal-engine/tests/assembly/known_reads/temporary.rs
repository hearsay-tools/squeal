//! 032-1076. A module that a run made in the temporary folder has another name
//! each time. It is in no key unless a link of the project leads there, so the
//! run that loaded it needs no new listing.
use super::*;
use std::os::unix::fs::symlink;

/// No `import()` with a computed name: its walk would not be complete.
const LOAD: &str = "const load=process.getBuiltinModule('module').createRequire(import.meta.url);";

/// `c` loads a module that it writes into `folder`, a JS expression.
fn loads(name: &str, folder: &str) -> Scratch {
    let folder = folder.to_owned();
    project(name, move |name| match name {
        "c" => format!(
            "const at={folder}+'/m'+process.pid+'.cjs';\
             fs.writeFileSync(at,'module.exports=1;');{LOAD}load(at);fs.rmSync(at);"
        ),
        _ => String::new(),
    })
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_module_that_a_run_made_in_the_temporary_folder_asks_for_no_listing() {
    let t = loads(
        "known-temporary",
        "fs.mkdtempSync((await import('node:os')).tmpdir()+'/squeal-known-')",
    );
    let (mut w, steps) = keyed(&t);
    assert_eq!(steps, 0);
    // The run after an edit loads another one, and its result counts at once.
    t.write("c.mjs", "export default 2;");
    w.until("the edit", |w| w.said("c.test.mjs").len() == 2);
    let steps = w.e.key_steps();
    w.settled();
    assert_eq!(w.said("c.test.mjs"), [PASS, FAIL]);
    assert_eq!(w.e.key_steps(), steps);
    assert_eq!(ran(&t).len(), 6);
    w.e.shutdown().unwrap();
}

/// Its name is kept all the same: once a link of the project leads to the
/// folder, nobody can say if the file there is the one that the test had.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_link_to_that_folder_costs_the_test_its_result() {
    let t = loads("known-led", "process.cwd()+'/../made'");
    let made = t.0.join("made");
    fs::create_dir(&made).unwrap();
    let (mut w, steps) = keyed(&t);
    assert_eq!(steps, 0);
    symlink(&made, t.0.join("repo/link")).unwrap();
    let kept = |w: &Watched| {
        let status = w.e.status();
        let current = status.files.into_iter().filter(|f| f.current);
        let current: Vec<_> = current.map(|f| f.file.path.clone()).collect();
        (w.e.control().ready && !w.e.control().running).then_some(current)
    };
    let others = ["a", "b", "d", "e"].map(|name| format!("{name}.test.mjs"));
    w.until("the link", |w| kept(w).is_some_and(|kept| kept == others));
    w.e.shutdown().unwrap();
}

/// With the link there from the start the run shows it, and the listing after
/// it says why the test keeps no result.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_module_behind_a_link_still_asks_for_a_listing() {
    let t = loads("known-behind", "process.cwd()+'/../made'");
    let made = t.0.join("made");
    fs::create_dir(&made).unwrap();
    symlink(&made, t.0.join("repo/link")).unwrap();
    let mut w = Watched::new(WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap());
    w.until("the others", |w| {
        let seen = |name: &str| !w.said(&format!("{name}.test.mjs")).is_empty();
        FILES.iter().all(|name| seen(name)) && w.e.control().ready && !w.e.control().running
    });
    assert!(
        w.said("c.test.mjs")
            .iter()
            .all(|s| s.0 != Decision::Accepted)
    );
    let status = w.e.status();
    let mut files = status.files.iter();
    assert!(!files.find(|f| f.file.path == "c.test.mjs").unwrap().current);
    w.e.shutdown().unwrap();
}

/// A module that somebody else keeps outside the worktree, and that another one
/// replaces between two runs. Nothing tells of that, with or without a listing:
/// the result stays, and the next run sees what is there then. Where the project
/// has a link that leads outside, the test keeps no result (032-880).
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_shared_module_outside_is_what_each_run_finds() {
    for link in [None, Some("made"), Some("far")] {
        let name = format!("known-shared-{}", link.unwrap_or("none"));
        let body = format!("{LOAD}if(load(process.cwd()+'/../made/m.cjs')!==1)throw Error('m');");
        let t = project(&name, move |name| match name {
            "c" => body.clone(),
            _ => String::new(),
        });
        let made = |n: u8| fs::write(t.0.join("made/m.cjs"), format!("module.exports={n};"));
        fs::create_dir(t.0.join("made")).unwrap();
        fs::create_dir(t.0.join("far")).unwrap();
        made(1).unwrap();
        if let Some(to) = link {
            symlink(t.0.join(to), t.0.join("repo/link")).unwrap();
        }
        let mut w = Watched::new(WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap());
        let quiet = |w: &Watched| w.e.control().ready && !w.e.control().running;
        w.until("all", |w| {
            let seen = |name: &str| !w.said(&format!("{name}.test.mjs")).is_empty();
            FILES.iter().all(|name| seen(name)) && quiet(w)
        });
        let before = w.said("c.test.mjs");
        made(2).unwrap();
        w.e.reconcile();
        let end = Instant::now() + Duration::from_millis(700);
        w.until("nothing", |w| Instant::now() > end && quiet(w));
        assert_eq!(w.said("c.test.mjs"), before, "{link:?}");
        for (n, text) in [(2, "// b"), (1, "// c")] {
            made(n).unwrap();
            t.write("c.mjs", &format!("export default 1;{text}"));
            let had = w.said("c.test.mjs").len();
            w.until("the edit", |w| w.said("c.test.mjs").len() > had && quiet(w));
        }
        let kept = |outcome| match link {
            None => (Decision::Accepted, Some(outcome)),
            Some(_) => (Decision::Seen, Some(outcome)),
        };
        let mut all = w.said("c.test.mjs");
        if link.is_some() {
            // The run that found the module, before its key could speak of it.
            assert_eq!(all.remove(0), (Decision::Stale, None));
        }
        let wanted = [Outcome::Pass, Outcome::Fail, Outcome::Pass].map(kept);
        assert_eq!(all, wanted, "{link:?}");
        let status = w.e.status();
        let row = status.files.iter().find(|f| f.file.path == "c.test.mjs");
        assert_eq!(row.unwrap().current, link.is_none());
        w.e.shutdown().unwrap();
    }
}
