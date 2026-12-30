//! 032-1227. Files that Git ignores come and go without a word. A list that is
//! kept has to hold against them as well.
use super::super::listing_edits::{HOST, read};
use super::*;

/// Changes that no listing and no watcher tells of, as Git ignores the files.
struct Quiet {
    code: &'static str,
    had: &'static [&'static str],
    change: fn(&Scratch),
    /// A file of an ignored folder is no input any more. The engine sees that
    /// itself and says that the file is gone, which ends every list.
    drops: bool,
}

const QUIET: [Quiet; 10] = [
    Quiet {
        code: "import './pkg/choice'",
        had: &["pkg/choice.js"],
        change: |t| t.write("pkg/choice.mjs", "export default 2;"),
        drops: false,
    },
    // The whole folder is ignored.
    Quiet {
        code: "import './build/choice'",
        had: &["build/choice.js"],
        change: |t| t.write("build/choice.mjs", "export default 2;"),
        drops: true,
    },
    Quiet {
        code: "import '~/gen'",
        had: &["src/gen.js"],
        change: |t| t.write("src/gen.mjs", "export default 2;"),
        drops: false,
    },
    Quiet {
        code: "import './ix'",
        had: &["ix/index.js"],
        change: |t| t.write("ix/index.mjs", "export default 2;"),
        drops: false,
    },
    // What a compiler writes beside its source.
    Quiet {
        code: "import '~/made.js'",
        had: &["src/made.ts"],
        change: |t| t.write("src/made.js", "export default 2;"),
        drops: false,
    },
    Quiet {
        code: "import('./build/late.mjs').catch(()=>0)",
        had: &[],
        change: |t| t.write("build/late.mjs", "export default 2;"),
        drops: false,
    },
    Quiet {
        code: "import './build/goes'",
        had: &["build/goes.mjs", "build/goes.js"],
        change: |t| fs::remove_file(t.0.join("repo/build/goes.mjs")).unwrap(),
        drops: true,
    },
    // Old files at a new place.
    Quiet {
        code: "import('./build/new/x.mjs').catch(()=>0)",
        had: &["build/old/x.mjs"],
        change: |t| {
            let build = t.0.join("repo/build");
            fs::rename(build.join("old"), build.join("new")).unwrap();
        },
        drops: false,
    },
    // An index that is no module: the list names no imports of it.
    Quiet {
        code: "import './data'",
        had: &["data/index.json"],
        change: |t| {
            let repo = t.0.join("repo");
            fs::rename(repo.join("data/index.json"), repo.join("build/a.css")).unwrap();
        },
        drops: true,
    },
    Quiet {
        code: "import './build/data'",
        had: &["build/data/index.json"],
        change: |t| fs::remove_file(t.0.join("repo/build/data/index.json")).unwrap(),
        drops: true,
    },
];

/// Six tests that nothing here concerns, and one for each of `QUIET`. `lists`:
/// a test reads the folders, so their names are watched too.
fn quiet(name: &str, lists: bool) -> Scratch {
    let t = worktree(name);
    let ignored = "node_modules/\nbuild/\npkg/choice.mjs\nsrc/gen.mjs\nix/index.mjs\nsrc/made.js\ndata/index.json\n";
    t.write(".gitignore", ignored);
    let test = |code: &str, run: &str| {
        let head = "import {it} from 'vitest';import fs from 'node:fs'";
        format!("{head};{code};it('works',()=>{{{run}}});")
    };
    for (at, case) in QUIET.iter().enumerate() {
        for path in case.had {
            let json = path.ends_with(".json");
            t.write_deep(path, if json { "{}" } else { "export default 1;" });
        }
        t.write(&format!("u{at}.test.mjs"), &test(case.code, ""));
    }
    let read = if lists {
        "fs.readdirSync('pkg');fs.readdirSync('build')"
    } else {
        ""
    };
    t.write("v.test.mjs", &test("", read));
    t.write("z.test.mjs", &test("", ""));
    t.write("tick.mjs", "export default 0;");
    t
}

const QUIET_TESTS: usize = 6 + QUIET.len() + 2;

/// A new file that everybody hears of has the runner look anew, so it finds
/// these as well. The list of a test that they concern does not outlive that.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_new_file_brings_out_what_git_ignores() {
    for lists in [false, true] {
        let t = quiet(&format!("quiet{lists}"), lists);
        let mut e = start(&t, true);
        let mut before = settled(&mut e, QUIET_TESTS);
        let mut o = Open { t, e };
        for (at, case) in QUIET.iter().enumerate() {
            let own = format!("u{at}.test.mjs");
            (case.change)(&o.t);
            let new = format!("new/f{at}.mjs");
            let (walked, keys) = o.add(&new, "export default 1;", QUIET_TESTS);
            assert!(walked.contains(&own), "{}: {walked:?}", case.code);
            assert_ne!(keys[&own], before[&own], "{}", case.code);
            let others = walked.iter().filter(|p| p.starts_with('t')).count();
            let gone = 6 * usize::from(case.drops);
            assert_eq!(others, gone, "{}: {walked:?}", case.code);
            let again = format!("again/{at}.json");
            o.all_again(&again, &keys, case.code);
            before = keys;
        }
        o.e.shutdown().unwrap();
    }
}

/// The same while the listing for the new file is under way: an edit ends that
/// one, and the next goes on with the lists that it had read already.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_edit_during_a_long_listing_brings_it_out_too() {
    for lists in [false, true] {
        let t = quiet(&format!("held{lists}"), lists);
        fs::write(t.0.join("hold"), "").unwrap();
        let mut reg = t.reg();
        let bundle = squeal_json::Value::from(reg.cli.to_str().unwrap());
        let prefix = squeal_json::Value::from(squeal_wire::MARKER);
        reg.cli = t.0.join("wrap.mjs");
        let host = format!("const bundle={bundle}, prefix={prefix};\n{HOST}");
        fs::write(&reg.cli, host).unwrap();
        std::thread::sleep(Duration::from_millis(100));
        let mut e = WorktreeEngine::start(reg, Seed::default(), 0).unwrap();
        let mut before = settled(&mut e, QUIET_TESTS);
        let mut o = Open { t, e };
        for (at, case) in QUIET.iter().enumerate() {
            let answers = |t: &Scratch, of: &str| {
                let all = read(t, "answers");
                all.lines().filter(|l| l.starts_with(of)).count()
            };
            fs::write(o.t.0.join("answers"), "").unwrap();
            fs::write(o.t.0.join("hold"), "z.test.mjs").unwrap();
            // A name that ends every walk, so that the reading is long.
            o.t.write_deep(&format!("again/{at}.json"), "{}");
            // Else the next change finds it as new as the one after it.
            std::thread::sleep(Duration::from_millis(100));
            o.e.reconcile();
            until_in(30, || {
                pump(&mut o.e, 0);
                answers(&o.t, "") == QUIET_TESTS - 1
            });
            let some = Instant::now() + Duration::from_millis(200);
            until(|| {
                pump(&mut o.e, 0);
                Instant::now() >= some
            });
            (case.change)(&o.t);
            let revision = o.e.status().revision;
            o.t.write("tick.mjs", &format!("export default {};", at + 1));
            o.e.reconcile();
            until(|| {
                pump(&mut o.e, 0);
                o.e.status().revision > revision
            });
            fs::write(o.t.0.join("hold"), "").unwrap();
            let keys = settled(&mut o.e, QUIET_TESTS);
            let own = format!("u{at}.test.mjs");
            assert_ne!(keys[&own], before[&own], "{}", case.code);
            assert!(answers(&o.t, &own) >= 2, "{}", case.code);
            // Once for the name.
            let gone = 6 * usize::from(case.drops);
            assert_eq!(answers(&o.t, "t"), 6 + gone, "{}: kept", case.code);
            before = keys;
        }
        // All are read again, and say what they said.
        o.t.write_deep("again/all.json", "{}");
        let revision = o.e.status().revision;
        o.e.reconcile();
        until(|| {
            pump(&mut o.e, 0);
            o.e.status().revision > revision
        });
        assert_eq!(settled(&mut o.e, QUIET_TESTS), before);
        o.e.shutdown().unwrap();
    }
}
