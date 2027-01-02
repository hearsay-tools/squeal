//! 032-1413. A runner keeps what it has read and where an import led it. What
//! changes while it runs, and nothing tells it of, is not in its walks, but in
//! the print that is made afterwards. The next daemon must not believe those.
use super::*;

struct Late {
    what: &'static str,
    /// Before the first daemon starts.
    has: &'static [(&'static str, &'static str)],
    /// Git ignores this, so nothing tells the daemon.
    change: fn(&Path),
    /// A new file beside the edit has every test file listed again.
    whole: bool,
}

const BUILT: (&str, &str) = (
    "src/s0.mjs",
    "import './all.mjs';import v from './built';export default v;",
);

const CASES: [Late; 4] = [
    Late {
        what: "a build writes built.js beside built.ts",
        has: &[BUILT, ("src/built.ts", "export default 1;")],
        change: |at| fs::write(at.join("src/built.js"), "export default 2;").unwrap(),
        whole: false,
    },
    Late {
        what: "a build writes index.js beside index.ts",
        has: &[BUILT, ("src/built/index.ts", "export default 1;")],
        change: |at| fs::write(at.join("src/built/index.js"), "export default 2;").unwrap(),
        whole: false,
    },
    Late {
        what: "a nearer node_modules folder",
        has: &[
            (
                "src/s0.mjs",
                "import './all.mjs';import v from 'own';export default v;",
            ),
            (
                "packages/one/package.json",
                r#"{"name":"own","type":"module","main":"index.js"}"#,
            ),
            ("packages/one/index.js", "export default 1;"),
            (
                "packages/two/package.json",
                r#"{"name":"own","type":"module","main":"index.js"}"#,
            ),
            ("packages/two/index.js", "export default 2;"),
        ],
        change: |at| {
            fs::create_dir(at.join("src/node_modules")).unwrap();
            let link = at.join("src/node_modules/own");
            std::os::unix::fs::symlink("../../packages/two", link).unwrap();
        },
        whole: false,
    },
    Late {
        what: "a tool writes the tsconfig that ours extends",
        has: &[
            (
                "src/s0.mjs",
                "import './all.mjs';import v from './built.ts';export default v;",
            ),
            ("tsconfig.json", r#"{"extends":"./dist/tsconfig.json"}"#),
            ("dist/tsconfig.json", "{}"),
            (
                "src/built.ts",
                "import {x} from './types';export default 1;",
            ),
            ("src/types.ts", "export interface X{a:1}\nexport const x=1;"),
        ],
        change: |at| {
            let text = r#"{"compilerOptions":{"verbatimModuleSyntax":true}}"#;
            fs::write(at.join("dist/tsconfig.json"), text).unwrap();
        },
        whole: true,
    },
];

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn what_the_runner_did_not_hear_of_is_asked_for_by_the_next_daemon() {
    let mut wrong = vec![];
    for (n, late) in CASES.iter().enumerate() {
        let (t, store) = (worktree(&format!("late-{n}")), Arc::new(Store::default()));
        let repo = t.0.join("repo");
        t.write(
            ".gitignore",
            "node_modules\nsrc/*.js\nsrc/built/*.js\ndist/\n",
        );
        for dir in ["src/built", "dist", "packages/one", "packages/two"] {
            if late.has.iter().any(|(path, _)| path.starts_with(dir)) {
                fs::create_dir_all(repo.join(dir)).unwrap();
            }
        }
        for (path, text) in late.has {
            t.write(path, text);
        }
        if late
            .has
            .iter()
            .any(|(path, _)| path.starts_with("packages/"))
        {
            let link = repo.join("node_modules/own");
            std::os::unix::fs::symlink("../packages/one", link).unwrap();
        }
        // The one file of the first daemon that stays as it was.
        t.write(
            "t5.test.mjs",
            "import {it} from 'vitest';it('works',()=>{});",
        );
        let (mut e, said) = start(&t, Some(&store));
        let old = confirmed(&mut e);
        until_in(10, || said.all().iter().any(|l| l.contains("as made here")));
        said.has("6 of 6 marked as made here");
        (late.change)(&repo);
        std::thread::sleep(Duration::from_millis(100));
        t.write("src/all.mjs", "export default 11;");
        if late.whole {
            t.write("src/more.mjs", "export default 1;");
        }
        e.reconcile();
        until_in(30, || {
            pump(&mut e, 0);
            let files = e.status().files.into_iter();
            files.filter(|f| old[&f.file.path] != f.key).count() == 5
        });
        settled(&mut e);
        until_in(30, || {
            pump(&mut e, 0);
            e.quiet().unwrap()
        });
        // It says how many it marks once more, whatever it finds.
        until_in(10, || {
            let all = said.all();
            all.iter().filter(|l| l.contains("as made here")).count() > 1
        });
        e.shutdown().unwrap();
        let (mut e, next) = start(&t, Some(&store));
        let keys = confirmed(&mut e);
        e.shutdown().unwrap();
        let own = alone(&t);
        if keys != own {
            wrong.push(late.what);
        }
        println!("{}: {:?} {:?}", late.what, said.all(), next.all());
    }
    assert!(wrong.is_empty(), "an old walk is believed: {wrong:#?}");
}
