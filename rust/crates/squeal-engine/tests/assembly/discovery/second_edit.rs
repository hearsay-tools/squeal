use super::*;

// 032-548: an edit during a listing neither starts the runner again nor asks
// for walks it cannot have changed.

/// Holds back the walk of the file that `../hold` names. Notes each question.
const HOLD: &str = r#"
import {appendFileSync,existsSync,readFileSync} from 'node:fs';
appendFileSync('../starts', 'S');
const parse = JSON.parse;
JSON.parse = (...a) => {
    const v = parse(...a);
    if (v?.m && 'id' in v) appendFileSync('../questions', v.m + '\n');
    return v;
};
const write = process.stdout.write.bind(process.stdout);
process.stdout.write = (chunk, ...rest) => {
    const line = String(chunk);
    const held = () => existsSync('../hold') && readFileSync('../hold','utf8');
    if (line.startsWith(prefix)) {
        const path = JSON.parse(line.slice(prefix.length)).r?.testFile?.path;
        if (path && path === held()) {
            const timer = setInterval(() => {
                if (path === held()) return;
                clearInterval(timer);
                write(chunk);
            }, 5);
            return true;
        }
        if (path) appendFileSync('../answers', path + '\n');
    }
    return write(chunk, ...rest);
};
await import(bundle);
"#;

fn held(t: &Scratch, hold: &str) -> WorktreeEngine {
    let mut reg = t.reg();
    let bundle = squeal_json::Value::from(reg.cli.to_str().unwrap());
    let prefix = squeal_json::Value::from(squeal_wire::MARKER);
    reg.cli = t.0.join("wrap.mjs");
    fs::write(
        &reg.cli,
        format!("const bundle={bundle}, prefix={prefix};\n{HOLD}"),
    )
    .unwrap();
    fs::write(t.0.join("hold"), hold).unwrap();
    t.write("n.mjs", "export default 1;");
    t.write("m.mjs", "export default 1;");
    t.write(
        "c.test.mjs",
        "import {it} from 'vitest'; import './m.mjs'; it('c',()=>{});",
    );
    start_with(t, reg)
}

/// Steps until the host was asked for this many walks.
fn asked(t: &Scratch, e: &mut WorktreeEngine, count: usize) {
    until(|| {
        pump(e, busy::now());
        assert!(e.control().problem.is_none(), "{:?}", e.status());
        assert!(!e.control().ready);
        fs::read_to_string(t.0.join("calls")).is_ok_and(|s| s.lines().count() >= count)
    });
}

fn edit(t: &Scratch, e: &mut WorktreeEngine, path: &str) {
    let before = e.status().revision;
    t.write(path, &format!("export default {};", before + 10));
    until(|| {
        pump(e, busy::now());
        e.status().revision > before
    });
}

/// The keys of a fresh engine on the same tree.
fn assert_true(t: &Scratch, mut e: WorktreeEngine) {
    let keys = |e: &WorktreeEngine| -> Vec<_> {
        let files = e.status().files;
        files.into_iter().map(|f| (f.file.path, f.key)).collect()
    };
    assert_eq!(fs::read(t.0.join("starts")).unwrap(), b"S");
    let kept = keys(&e);
    assert_eq!(kept.len(), 36);
    e.shutdown().unwrap();
    e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    busy::ready(&mut e);
    assert_eq!(kept, keys(&e));
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_second_edit_asks_only_for_the_walks_both_edits_reach() {
    let t = Scratch::new("second-edit");
    let mut e = held(&t, "");
    busy::ready(&mut e);
    calls(&t);
    fs::write(t.0.join("hold"), "a.test.mjs").unwrap();
    edit(&t, &mut e, "n.mjs");
    asked(&t, &mut e, 1);
    edit(&t, &mut e, "m.mjs");
    fs::write(t.0.join("hold"), "").unwrap();
    busy::ready(&mut e);
    assert_eq!(calls(&t), ["a.test.mjs", "a.test.mjs", "c.test.mjs"]);
    assert_true(&t, e);
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_edit_during_the_first_listing_goes_on_from_the_walks_it_has() {
    let t = Scratch::new("first-edit");
    let mut e = held(&t, "b9.test.mjs");
    // All 36 are asked for and all but the held one answered. The engine then
    // reads what is still in the pipe.
    asked(&t, &mut e, 36);
    until(|| {
        pump(&mut e, busy::now());
        fs::read_to_string(t.0.join("answers")).is_ok_and(|s| s.lines().count() >= 35)
    });
    let read = std::time::Instant::now() + Duration::from_millis(300);
    until(|| {
        pump(&mut e, busy::now());
        std::time::Instant::now() >= read
    });
    let first = fs::read_to_string(t.0.join("calls")).unwrap();
    let questions = || fs::read_to_string(t.0.join("questions")).unwrap();
    let before = questions().len();
    edit(&t, &mut e, "m.mjs");
    fs::write(t.0.join("hold"), "").unwrap();
    busy::ready(&mut e);
    let all = calls(&t);
    let again = &all[first.lines().count()..];
    assert!(again.contains(&"b9.test.mjs".into()), "{again:?}");
    assert!(again.contains(&"c.test.mjs".into()), "{again:?}");
    assert!(!again.contains(&"a.test.mjs".into()), "{again:?}");
    assert!(all.len() < 50, "{again:?}");
    // What the edit reaches is asked last. Before that the runner would read
    // every file for it in one call, and the next edit waits behind it (032-959).
    let questions = questions()[before..].to_owned();
    let (first, last) = (questions.find("affected"), questions.rfind("closure"));
    assert!(first.is_some() && first > last, "{questions}");
    assert_true(&t, e);
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_new_file_during_a_listing_drops_every_walk() {
    let t = Scratch::new("second-add");
    let mut e = held(&t, "");
    busy::ready(&mut e);
    calls(&t);
    fs::write(t.0.join("hold"), "a.test.mjs").unwrap();
    edit(&t, &mut e, "n.mjs");
    asked(&t, &mut e, 1);
    edit(&t, &mut e, "extra.mjs");
    fs::write(t.0.join("hold"), "").unwrap();
    busy::ready(&mut e);
    assert_eq!(calls(&t).len(), 1 + 36);
    assert_true(&t, e);
}
