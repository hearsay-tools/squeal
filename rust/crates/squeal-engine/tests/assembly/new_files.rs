//! 032-1227. A new file ends only the walks that it can lead elsewhere, with a
//! real Vitest. Before, every test file was read again for each new file.
use super::shared_walks::worktree;
use super::*;
use std::collections::{BTreeMap, BTreeSet};

#[path = "new_files/quiet.rs"]
mod quiet;

/// Notes every walk that the runner is asked for.
const HOST: &str = r#"
import {appendFileSync} from 'node:fs';
const parse = JSON.parse;
JSON.parse = (...a) => {
    const v = parse(...a);
    if (v?.m === 'closure' && 'id' in v) appendFileSync('../walks', v.a[0].path + '\n');
    return v;
};
await import(bundle);
"#;

struct Open {
    t: Scratch,
    e: WorktreeEngine,
}

type Keys = BTreeMap<String, String>;

fn start(t: &Scratch, noted: bool) -> WorktreeEngine {
    // A file of so short before counts as one that came after the walks.
    std::thread::sleep(Duration::from_millis(100));
    let mut reg = t.reg();
    if noted {
        let bundle = squeal_json::Value::from(reg.cli.to_str().unwrap());
        reg.cli = t.0.join("wrap.mjs");
        fs::write(&reg.cli, format!("const bundle={bundle};\n{HOST}")).unwrap();
    }
    WorktreeEngine::start(reg, Seed::default(), 0).unwrap()
}

/// Until each of these tests has a result at its key.
#[track_caller]
fn settled(e: &mut WorktreeEngine, tests: usize) -> Keys {
    until_in(30, || {
        pump(e, 0);
        let s = e.status();
        assert!(s.problem.is_none(), "{s:?}");
        s.ready && !s.running && s.files.len() == tests && s.files.iter().all(|f| f.current)
    });
    let files = e.status().files.into_iter();
    files.map(|f| (f.file.path, f.key)).collect()
}

impl Open {
    /// Six tests, and these files beside theirs.
    fn new(name: &str, more: &[(&str, &str)]) -> (Self, Keys) {
        let t = worktree(name);
        for (path, text) in more {
            t.write_deep(path, text);
        }
        let mut e = start(&t, true);
        let tests = 6 + (more.iter().filter(|(p, _)| p.starts_with("u"))).count();
        let keys = settled(&mut e, tests);
        (Self { t, e }, keys)
    }
    /// Which tests were walked for this new file, and the keys after it.
    #[track_caller]
    fn add(&mut self, path: &str, text: &str, tests: usize) -> (BTreeSet<String>, Keys) {
        fs::write(self.t.0.join("walks"), "").unwrap();
        self.t.write_deep(path, text);
        // As `start` does, and as a watcher waits for more.
        std::thread::sleep(Duration::from_millis(100));
        let before = self.e.status().revision;
        self.e.reconcile();
        until(|| {
            pump(&mut self.e, 0);
            self.e.status().revision > before
        });
        let keys = settled(&mut self.e, tests);
        let walks = fs::read_to_string(self.t.0.join("walks")).unwrap();
        (walks.lines().map(str::to_owned).collect(), keys)
    }
    /// Every walk is read again for this file, and says what it said before.
    #[track_caller]
    fn all_again(&mut self, path: &str, keys: &Keys, why: &str) {
        let (walked, now) = self.add(path, "{}", keys.len());
        assert_eq!(walked.len(), keys.len(), "{why}");
        let moved: Vec<_> = keys.iter().filter(|(t, key)| now[*t] != **key).collect();
        assert!(moved.is_empty(), "{why}: kept wrongly: {moved:?}");
    }
    /// A new start on the same files has the same keys.
    #[track_caller]
    fn ends_as_a_new_start(mut self, tests: usize) {
        let have = settled(&mut self.e, tests);
        self.e.shutdown().unwrap();
        let mut cold = start(&self.t, false);
        assert_eq!(have, settled(&mut cold, tests));
        cold.shutdown().unwrap();
    }
}

impl Scratch {
    fn write_deep(&self, path: &str, text: &str) {
        let at = self.0.join("repo").join(path);
        fs::create_dir_all(at.parent().unwrap()).unwrap();
        self.write(path, text);
    }
}

fn set(all: &[&str]) -> BTreeSet<String> {
    all.iter().map(|&s| s.to_owned()).collect()
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_new_file_has_only_those_tests_walked_that_it_can_change() {
    let late =
        "import {it} from 'vitest';import('./src/late.mjs').catch(()=>0);it('works',()=>{});";
    let (mut o, keys) = Open::new("new-file", &[("u0.test.mjs", late)]);
    // Nothing imports it, not even by a name that led nowhere.
    let (walked, now) = o.add("src/other.mjs", "export default 1;", 7);
    assert_eq!((walked, &now), (set(&[]), &keys));
    // In a folder that is new too.
    let (walked, now) = o.add("src/deep/er/other.mjs", "export default 1;", 7);
    assert_eq!((walked, &now), (set(&[]), &keys));
    // `~/s1` could mean it, and still means `s1.mjs`.
    let (walked, now) = o.add("src/s1.js", "export default 1;", 7);
    assert_eq!((walked, &now), (set(&["t1.test.mjs"]), &keys));
    // `~/s2` means it from now on. The runner does not vouch for the walk of a
    // module without an ending, so each new file has it read again.
    let (walked, _) = o.add("src/s2", "export default 1;", 7);
    assert_eq!(walked, set(&["t2.test.mjs"]));
    // The import that led nowhere.
    let (walked, now) = o.add("src/late.mjs", "export default 1;", 7);
    assert_eq!(walked, set(&["t2.test.mjs", "u0.test.mjs"]));
    assert_ne!(now["u0.test.mjs"], keys["u0.test.mjs"]);
    // A test is listed, though every walk was kept.
    let test = "import {it} from 'vitest';import '~/other';it('works',()=>{});";
    let (walked, _) = o.add("new.test.mjs", test, 8);
    assert_eq!(walked, set(&["new.test.mjs", "t2.test.mjs"]));
    // A setting ends every walk, as before.
    let (walked, _) = o.add("src/package.json", r#"{"type":"module"}"#, 8);
    assert_eq!(walked.len(), 8);
    o.ends_as_a_new_start(8);
}

/// The edited test is keyed and runs before all others are listed, also when
/// none of them has to be walked again.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn beside_a_new_file_the_edited_test_goes_first() {
    let t = worktree("new-file-first");
    std::thread::sleep(Duration::from_millis(100));
    let mut reg = t.reg();
    reg.whole_listing = 2;
    let mut e = WorktreeEngine::start(reg, Seed::default(), 0).unwrap();
    let before = settled(&mut e, 6);
    let edit = |n: usize| {
        let test = format!("import {{it}} from 'vitest';it('works {n}',()=>{{}});");
        t.write("t0.test.mjs", &test);
        std::thread::sleep(Duration::from_millis(100));
    };
    let mut last = before["t0.test.mjs"].clone();
    for n in 0..3 {
        t.write_deep(&format!("src/other{n}.mjs"), "export default 1;");
        edit(n);
        e.reconcile();
        until(|| {
            pump(&mut e, 0);
            assert!(e.status().problem.is_none());
            let files = e.status().files;
            files
                .iter()
                .any(|f| f.file.path == "t0.test.mjs" && f.key != last)
        });
        assert!(e.partial_inventory(), "{n}: all were listed first");
        let now = settled(&mut e, 6);
        let others = |keys: &Keys| keys.clone().split_off("t1");
        assert_eq!(others(&now), others(&before));
        last = now["t0.test.mjs"].clone();
    }
    // An edit alone is one listing, as before.
    edit(3);
    e.reconcile();
    until(|| {
        pump(&mut e, 0);
        assert!(!e.partial_inventory());
        let files = e.status().files;
        files
            .iter()
            .any(|f| f.file.path == "t0.test.mjs" && f.key != last)
    });
    settled(&mut e, 6);
    e.shutdown().unwrap();
}

/// The ways of a test to name a file that is not there yet. After each file all
/// walks are read again, which shows one that was kept wrongly. (A new start is
/// no measure here: it does not know what earlier runs looked for in vain.)
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn every_way_to_name_a_file_sees_it_come() {
    let of = |code: &str| {
        format!("import {{it,vi}} from 'vitest';vi.setConfig({{}});{code};it('works',()=>{{}});")
    };
    let cases: &[(&str, &[&str])] = &[
        ("vi.mock('./n/mock.mjs',()=>({}))", &["n/mock.mjs"]),
        (
            "await vi.importActual('./n/actual.mjs').catch(()=>0)",
            &["n/actual.mjs"],
        ),
        (
            "try{require.resolve('./n/resolved.mjs')}catch{}",
            &["n/resolved.mjs"],
        ),
        (
            "try{require('./n/required')}catch{}",
            &["n/required.js", "n/required"],
        ),
        (
            "try{require('./n/folder')}catch{}",
            &["n/folder/x.js", "n/folder/index.js"],
        ),
        ("new URL('./n/url.mjs',import.meta.url)", &["n/url.mjs"]),
        // A file, where a folder answers.
        ("await import('./n/both')", &["n/both.js"]),
        // A folder, where nothing does.
        (
            "import('./n/none').catch(()=>0)",
            &["n/none/x.mjs", "n/none/index.mjs"],
        ),
        // Another package of the repository, by a pattern and by its name.
        (
            "import('@w/p/one').catch(()=>0)",
            &["packages/p/src/one.mjs"],
        ),
        ("import('@w/p').catch(()=>0)", &["packages/p/main.mjs"]),
        // A name behind a link.
        ("import('./linked/late.mjs').catch(()=>0)", &["n/late.mjs"]),
        // A folder is listed.
        ("import.meta.glob('./g/*.mjs')", &["g/a.mjs", "g/b.mjs"]),
        ("import '~/chain.mjs'", &["src/later.mjs"]),
        // Of an alias that leads nowhere the runner tells no path.
        ("import('~/behind').catch(()=>0)", &["src/behind.mjs"]),
        // The source of a script that another ending had answered for.
        ("import '~/user.ts'", &["src/twin.ts"]),
    ];
    let mut more = vec![
        ("n/both/index.js".to_owned(), "export default 1;".to_owned()),
        ("src/chain.mjs".into(), "import('./later.mjs').catch(()=>0);".into()),
        (
            "packages/p/package.json".into(),
            r#"{"name":"@w/p","type":"module","exports":{".":["./main.mjs","./old.mjs"],"./*":"./src/*.mjs"}}"#.into(),
        ),
        ("packages/p/old.mjs".into(), "export default 1;".into()),
        ("src/user.ts".into(), "import './twin.js';".into()),
        ("src/twin.js.jsx".into(), "export default 1;".into()),
    ];
    for (at, (code, _)) in cases.iter().enumerate() {
        more.push((format!("u{at:02}.test.mjs"), of(code)));
    }
    let t = worktree("ways");
    for (path, text) in &more {
        t.write_deep(path, text);
    }
    let link = |to: &str, at: &str| {
        std::os::unix::fs::symlink(to, t.0.join("repo").join(at)).unwrap();
    };
    fs::create_dir_all(t.0.join("repo/node_modules/@w")).unwrap();
    link("../../packages/p", "node_modules/@w/p");
    link("n", "linked");
    let tests = 6 + cases.len();
    let mut e = start(&t, true);
    settled(&mut e, tests);
    let mut o = Open { t, e };
    for (code, files) in cases {
        for path in *files {
            let (walked, keys) = o.add(path, "module.exports = 1;", tests);
            // The six others name nothing here. A name beside a folder of the
            // same name ends all walks: the folder can hold a link.
            let others = walked.iter().filter(|p| p.starts_with('t')).count();
            let all = if *path == "n/both.js" { 6 } else { 0 };
            assert_eq!(others, all, "{code}: {path}: {walked:?}");
            let again = format!("again/{}.json", path.replace('/', "-"));
            o.all_again(&again, &keys, &format!("{code}: {path}"));
        }
    }
    o.e.shutdown().unwrap();
}

/// An alias can take a name that is none of a package: one of Node's modules, one
/// with a scheme, a path. The runner tells nothing then of where it led.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_alias_for_what_is_no_package_sees_its_file_come() {
    let cases = [
        ("path/later", "src/own/later.mjs"),
        ("node:util/later", "src/util/later.mjs"),
        ("app:later", "src/app/later.mjs"),
        (".gen/later", "src/gen/later.mjs"),
        ("./made/later", "src/made/later.mjs"),
        ("/top/later", "src/top/later.mjs"),
        ("#in/later", "src/in/later.mjs"),
    ];
    let t = worktree("names");
    t.write(
        "vitest.config.mjs",
        r"const src=import.meta.dirname+'/src';
          export default {resolve:{alias:[{find:'~',replacement:src},
            {find:'path',replacement:src+'/own'},{find:'node:util',replacement:src+'/util'},
            {find:/^app:/,replacement:src+'/app/'},{find:/^\.gen\//,replacement:src+'/gen/'},
            {find:/^\.\/made\//,replacement:src+'/made/'},
            {find:/^\/top\//,replacement:src+'/top/'},{find:/^#in\//,replacement:src+'/in/'}]},
            test:{cache:false,include:['*.test.mjs'],maxWorkers:2}};",
    );
    for (at, (name, file)) in cases.iter().enumerate() {
        t.write_deep(&file.replace("later", "old"), "export default 1;");
        let code = format!("import('{name}').catch(()=>0)");
        let test = format!("import {{it}} from 'vitest';{code};it('works',()=>{{}});");
        t.write(&format!("u{at}.test.mjs"), &test);
    }
    let tests = 6 + cases.len();
    let mut e = start(&t, true);
    settled(&mut e, tests);
    let (mut o, mut wrong) = (Open { t, e }, vec![]);
    for (at, (name, file)) in cases.iter().enumerate() {
        let (_, kept) = o.add(file, "export default 1;", tests);
        // This one ends every walk.
        let (_, again) = o.add(&format!("again/{at}.json"), "{}", tests);
        if kept != again {
            wrong.push(*name);
        }
    }
    o.e.shutdown().unwrap();
    assert!(wrong.is_empty(), "kept wrongly: {wrong:?}");
}

/// The engine heard of the test, and an edit ended the listing before the
/// runner had said which tests there are.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_new_test_is_listed_whenever_an_edit_ends_the_listing() {
    for steps in 0..8 {
        let (mut o, _) = Open::new(&format!("ended{steps}"), &[]);
        let test = "import {it} from 'vitest';it('works',()=>{});";
        o.t.write("new.test.mjs", test);
        let before = o.e.status().revision;
        o.e.reconcile();
        until(|| {
            pump(&mut o.e, 0);
            o.e.status().revision > before
        });
        for _ in 0..steps {
            pump(&mut o.e, 0);
            std::thread::sleep(Duration::from_millis(3));
        }
        o.t.write("src/s1.mjs", "export default 7;");
        o.e.reconcile();
        o.ends_as_a_new_start(7);
    }
}
