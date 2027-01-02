//! 032-1413. A runner keeps what it has read and where an import led it. What
//! changes while it runs, and nothing tells it of, is not in its walks, but in
//! the print that is made afterwards. The next daemon must not believe those.
use super::*;

type Files = &'static [(&'static str, &'static str)];
struct Late {
    what: &'static str,
    /// What the first test file imports. All lead to `src/core.ts`.
    from: &'static str,
    /// Before the first daemon starts.
    has: Files,
    /// Git ignores these, so nothing tells the daemon.
    gets: Files,
    /// A new file beside the edit has every test file listed again.
    whole: bool,
    /// Its list gets a mark. Otherwise the next daemon asks anyway.
    marked: bool,
}

const BUILT: &str = "import {one} from '../src/core';export default one;";
const TYPES: &str = "import {one} from './core';import {x} from './types';export default one;";
const PACKAGE: &str = r#"{"name":"own","type":"module","main":"index.js"}"#;

const CASES: [Late; 5] = [
    Late {
        what: "a build writes built.js beside built.ts",
        from: "./src/built",
        has: &[("src/built.ts", BUILT)],
        gets: &[("src/built.js", "export default 2;")],
        whole: false,
        marked: true,
    },
    Late {
        what: "a build writes index.js beside index.ts",
        from: "./built",
        has: &[("built/index.ts", BUILT)],
        gets: &[("built/index.js", "export default 2;")],
        whole: false,
        marked: true,
    },
    Late {
        what: "a build writes index.mjs beside index.js",
        from: "./built",
        has: &[("built/index.js", BUILT)],
        gets: &[("built/index.mjs", "export default 2;")],
        whole: false,
        marked: true,
    },
    Late {
        what: "a nearer node_modules folder",
        from: "./src/user.ts",
        has: &[
            ("src/user.ts", "import v from 'own';export default v;"),
            ("packages/one/package.json", PACKAGE),
            (
                "packages/one/index.js",
                "import {one} from '../../src/core';export default one;",
            ),
        ],
        gets: &[
            ("src/node_modules/own/package.json", PACKAGE),
            ("src/node_modules/own/index.js", "export default 2;"),
        ],
        whole: false,
        marked: false,
    },
    Late {
        what: "a tool writes the tsconfig that ours extends",
        from: "./src/built",
        has: &[
            ("tsconfig.json", r#"{"extends":"./dist/tsconfig.json"}"#),
            ("dist/tsconfig.json", "{}"),
            ("src/built.ts", TYPES),
            ("src/types.ts", "export interface X{a:1}\nexport const x=1;"),
        ],
        gets: &[(
            "dist/tsconfig.json",
            r#"{"compilerOptions":{"verbatimModuleSyntax":true}}"#,
        )],
        whole: true,
        marked: false,
    },
];

fn put(t: &Scratch, files: Files) {
    for (path, text) in files {
        let at = t.0.join("repo").join(path);
        fs::create_dir_all(at.parent().unwrap()).unwrap();
        t.write(path, text);
    }
}

/// Goes on without an answer after so long, and says so.
fn within(seconds: u64, mut ready: impl FnMut() -> bool) -> bool {
    let end = Instant::now() + Duration::from_secs(seconds);
    while Instant::now() < end {
        if ready() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(4));
    }
    false
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn what_the_runner_did_not_hear_of_is_asked_for_by_the_next_daemon() {
    let mut wrong = vec![];
    for (n, late) in CASES.iter().enumerate() {
        let (t, store) = (plain(&format!("late-{n}")), Arc::new(Store::default()));
        let ignored = "node_modules\nsrc/*.js\nbuilt/*.js\nbuilt/*.mjs\ndist/\n";
        // The index that is there from the start is not ignored.
        let own = "!built/index.js\n";
        let keeps = late.has.iter().any(|(path, _)| *path == "built/index.js");
        t.write(
            ".gitignore",
            &format!("{ignored}{}", if keeps { own } else { "" }),
        );
        t.write("src/core.ts", "export const one=1;");
        put(&t, late.has);
        if late.from == "./src/user.ts" {
            let link = t.0.join("repo/node_modules/own");
            std::os::unix::fs::symlink("../packages/one", link).unwrap();
        }
        let test = "import {it,expect} from 'vitest';import v from 'FROM';it('works',()=>expect(v).toBeTruthy());";
        t.write("t0.test.mjs", &test.replace("FROM", late.from));
        let (mut e, said) = start(&t, Some(&store));
        let old = confirmed(&mut e);
        until_in(10, || said.all().iter().any(|l| l.contains("as made here")));
        let marked = if late.marked { 6 } else { 5 };
        said.has(&format!("{marked} of 6 marked as made here"));
        put(&t, late.gets);
        std::thread::sleep(Duration::from_millis(100));
        t.write("src/core.ts", "export const one=1;// edited");
        if late.whole {
            t.write("src/more.ts", "export const more=1;");
        }
        // A walk that is asked for beside the edit is not kept at all.
        std::thread::sleep(Duration::from_millis(200));
        e.reconcile();
        until_in(30, || {
            pump(&mut e, 0);
            let mut files = e.status().files.into_iter();
            files.any(|f| f.file.path == "t0.test.mjs" && old[&f.file.path] != f.key)
        });
        let rested = within(30, || {
            pump(&mut e, 0);
            e.quiet().unwrap()
        });
        // It says how many it marks once more, whatever it finds.
        let marked = |l: &&String| l.contains("as made here");
        let again = within(10, || said.all().iter().filter(marked).count() > 1);
        e.shutdown().unwrap();
        let (mut e, next) = start(&t, Some(&store));
        let keys = confirmed(&mut e);
        e.shutdown().unwrap();
        println!(
            "{}: rested {rested}, marked again {again}, {:#?} {:#?}",
            late.what,
            said.all(),
            next.all()
        );
        if keys != alone(&t) {
            wrong.push(late.what);
        }
    }
    assert!(wrong.is_empty(), "an old walk is believed: {wrong:#?}");
}
