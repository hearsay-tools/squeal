//! 032-957. An edit finds test files without a walk: a run just ended or an
//! earlier edit made them doubtful. A runner that has just started would have
//! to read the whole repository to say what the edit reaches, so it is not
//! asked. The walk that this listing makes says it.
use super::*;
use squeal_scheduler::Kind;
use std::collections::BTreeMap;

/// Stands before the real command. The runner never hears `affected`, and gets
/// the walk of a file only once `hold-<file>` is gone.
const DEAF: &str = r#"
import fs from "node:fs";
import { createInterface } from "node:readline";
import { PassThrough } from "node:stream";
const input = new PassThrough();
const pass = (line) => {
  const call = JSON.parse(line.slice(line.indexOf("{")));
  if (call.m === "affected") return fs.appendFileSync("../asked", "affected\n");
  const file = call.m === "closure" ? call.a[0].path : undefined;
  if (file) fs.appendFileSync("../asked", `walk ${file}\n`);
  const go = () => (file && fs.existsSync(`../hold-${file}`) ? setTimeout(go, 5) : input.write(`${line}\n`));
  go();
};
createInterface({ input: process.stdin }).on("line", pass).on("close", () => input.end());
Object.defineProperty(process, "stdin", { value: input });
process.argv[1] = REAL;
await import(REAL);
"#;

/// `n.mjs` has a namesake and four direct importers, and four more tests
/// reach it by `via.mjs`. The last direct importer takes the longest.
fn listed(name: &str) -> (Scratch, WorktreeEngine) {
    let t = Scratch::new(name);
    t.write(
        "squeal.config.json",
        r#"{"nodeTest":[{"name":"app","include":["*.test.mjs"]}],"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false},"runner":{"tierSize":4}}"#,
    );
    fs::remove_file(t.0.join("repo/a.test.mjs")).unwrap();
    t.write("n.mjs", "export default 1;");
    t.write("via.mjs", "export * from './n.mjs';");
    for (file, import, ms) in [
        ("n", "import './n.mjs';", 0),
        ("own", "", 0),
        ("c0", "import './n.mjs';", 0),
        ("c1", "import './n.mjs';", 0),
        ("c2", "import './n.mjs';", 0),
        ("c3", "import './n.mjs';", 400),
        ("v0", "import './via.mjs';", 0),
        ("v1", "import './via.mjs';", 0),
        ("v2", "import './via.mjs';", 0),
        ("v3", "import './via.mjs';", 0),
    ] {
        let text = format!(
            "import test from 'node:test';{import}test('x',()=>new Promise(r=>setTimeout(r,{ms})));"
        );
        t.write(&format!("{file}.test.mjs"), &text);
    }
    let mut reg = t.reg();
    let real = squeal_json::Value::from(reg.cli.to_str().unwrap()).to_string();
    reg.cli = t.0.join("deaf.mjs");
    fs::write(&reg.cli, DEAF.replace("REAL", &real)).unwrap();
    let mut e = WorktreeEngine::start(reg, Seed::default(), 0).unwrap();
    until(|| {
        pump(&mut e, 0);
        assert!(e.control().problem.is_none(), "{:?}", e.status());
        let s = e.status();
        s.ready && !s.running && s.files.len() == 10 && s.files.iter().all(|f| f.current)
    });
    (t, e)
}

fn asked(t: &Scratch) -> String {
    fs::read_to_string(t.0.join("asked")).unwrap()
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_edit_while_a_walk_is_missing_asks_no_runner_what_it_reaches() {
    let (t, mut e) = listed("unwalked");
    let hold = t.0.join("hold-c3.test.mjs");
    fs::write(&hold, "").unwrap();
    let before = asked(&t).len();
    t.write("n.mjs", "export default 2;");
    e.reconcile();
    // Every walk that the first edit reached is asked for, and one is open.
    until(|| {
        assert!(pump(&mut e, 0).is_none());
        asked(&t)[before..].matches("walk").count() == 9
    });
    let revision = e.status().revision;
    let own = fs::read_to_string(t.0.join("repo/own.test.mjs")).unwrap();
    t.write("own.test.mjs", &format!("{own}//"));
    e.reconcile();
    until(|| {
        assert!(pump(&mut e, 0).is_none());
        e.status().revision > revision
    });
    fs::remove_file(hold).unwrap();
    let files = ["c0", "c1", "c2", "c3", "n", "own", "v0", "v1", "v2", "v3"];
    let paths = e.ledger().paths();
    let ids = files.map(|f| paths.lookup(format!("{f}.test.mjs").as_bytes()));
    let mut edits = BTreeMap::new();
    until(|| {
        for tier in e.active_tiers().filter(|t| t.kind == Kind::Edit) {
            let has = |id| {
                tier.files
                    .iter()
                    .any(|f| format!("Some(PathId({}))", f.path) == id)
            };
            let files = files
                .iter()
                .zip(&ids)
                .filter(|(_, id)| has(format!("{id:?}")));
            edits.insert(tier.id, files.map(|(name, _)| *name).collect::<Vec<_>>());
        }
        pump(&mut e, 0);
        let s = e.status();
        s.ready && !s.running && s.files.iter().all(|f| f.current)
    });
    assert!(!asked(&t).contains("affected"));
    // The edited test and the namesake first, beside direct importers. The one
    // whose walk was missing counts as one too, though it takes the longest.
    // What reaches the source by another module is no edit's run.
    let first = edits.values().next().unwrap();
    assert!(first.contains(&"n") && first.contains(&"own"), "{edits:?}");
    let mut all: Vec<_> = edits.values().flatten().copied().collect();
    all.sort_unstable();
    assert_eq!(all, files[..6]);
    e.shutdown().unwrap();
}
