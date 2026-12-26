//! 032-613 beside 032-767: a package that is a link to a folder outside is
//! followed, so its test keeps results. Any other folder that is a link is not,
//! so a test that imports through one keeps none. Neither costs the other one.
use super::linked_folders::{npm, package, with_vitest, write};
use super::linked_modules::Clock;
use super::*;
use Outcome::{Fail, Pass};
use std::os::unix::fs::symlink;

const RIGHT: &str = "export default 1;";
const WRONG: &str = "export default 2;";

fn spec(from: &str) -> String {
    format!("import n from '{from}';test('v',()=>expect(n).toBe(1));")
}
/// The last outcome of a file that has run, and if it keeps its results.
fn row(e: &WorktreeEngine, path: &str) -> Option<(Outcome, bool)> {
    let view = e.status_view();
    let row = view.file_details().find(|r| r.file.path == path)?;
    let saved = match row.saving {
        Saving::Yes => true,
        Saving::Never(why) => {
            assert!(why.contains("behind the linked folder sub"), "{why}");
            false
        }
        _ => return None,
    };
    let known = row.file.known.filter(|_| row.file.current == saved)?;
    Some((known.states[0].outcome, saved))
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_linked_package_keeps_results_beside_a_linked_folder_that_keeps_none() {
    let t = with_vitest("linked-beside");
    // Without an import of Vitest, whose own folder is a link here.
    let config = "export default {resolve:{preserveSymlinks:true},\
        test:{globals:true,include:['*.spec.mjs']}};";
    t.write("vitest.config.mjs", config);
    for (name, from) in [
        ("a", "dep"),
        ("deep", "dep/deep.js"),
        ("b", "./sub/x.mjs"),
        ("plain", "./n.mjs"),
    ] {
        t.write(&format!("{name}.spec.mjs"), &spec(from));
    }
    t.write("n.mjs", RIGHT);
    write(&t.0.join("repo/real/x.mjs"), RIGHT);
    symlink("real", t.0.join("repo/sub")).unwrap();
    let dep = t.0.join("dep");
    package(&dep, "dep", RIGHT);
    write(&dep.join("deep.js"), RIGHT);
    npm(&t.0.join("repo"), "dep");
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    let mut clock = Clock::new();
    let ends = |e: &mut WorktreeEngine, clock: &Clock, a: Outcome, deep: Outcome| {
        let wanted = [("a", a), ("deep", deep), ("plain", Pass)];
        let begun = Instant::now();
        until(|| {
            pump(e, clock.now());
            let late = begun.elapsed() > Duration::from_secs(11);
            assert!(!late, "{:?}", e.status());
            let c = e.control();
            let saved = |&(name, outcome): &(&str, Outcome)| {
                row(e, &format!("{name}.spec.mjs")) == Some((outcome, true))
            };
            c.ready && !c.running && wanted.iter().all(saved)
        });
        assert_eq!(row(e, "b.spec.mjs"), Some((Pass, false)));
    };
    ends(&mut e, &clock, Pass, Pass);
    for (file, text, a, deep) in [
        ("index.js", WRONG, Fail, Pass),
        ("deep.js", WRONG, Fail, Fail),
        ("index.js", RIGHT, Pass, Fail),
        ("deep.js", RIGHT, Pass, Pass),
    ] {
        write(&dep.join(file), text);
        clock.pass();
        ends(&mut e, &clock, a, deep);
    }
    e.shutdown().unwrap();
}
