//! 032-1413. What one worktree has and another has not, though Git calls both the
//! same: files that Git ignores, links, and plugins that read either. Nothing is
//! confirmed by chance here, so a walk that is taken over counts as it is.
use super::*;

/// What becomes of the walks that the first worktree made.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Walks {
    /// They stand here, all of them.
    Taken,
    /// At least that of the first test does not, so it is made here.
    Seen,
    /// None is ever shared.
    Own,
    /// They are taken over, and then all of them are made here too.
    AskedFor,
}
use Walks::*;

struct Case {
    what: &'static str,
    /// In both worktrees.
    both: fn(&Scratch),
    /// Only in the second one.
    here: fn(&Scratch),
    walks: Walks,
}

fn first_test(t: &Scratch, code: &str) {
    let code = format!("import {{it}} from 'vitest';{code};it('works',()=>{{}});");
    t.write("t0.test.mjs", &code);
}
fn link(t: &Scratch, to: &str) {
    let link = t.0.join("repo/node_modules/own");
    let _ = fs::remove_file(&link);
    std::os::unix::fs::symlink(to, link).unwrap();
}
/// A package of the workspace, by what it is built to.
fn package(t: &Scratch) {
    first_test(t, "import 'own'");
    for name in ["own", "other"] {
        let manifest = r#"{"name":"own","main":"dist/index.js"}"#;
        t.write(&format!("packages/{name}/package.json"), manifest);
        t.write(&format!("packages/{name}/index.js"), "export default 1;");
    }
    link(t, "../packages/own");
}
/// The configuration, with a text for `more`.
fn config(t: &Scratch, more: &str) {
    let text = format!(
        "import {{existsSync}} from 'node:fs';const at=import.meta.dirname;
         const pick=()=>at+'/src/s'+(existsSync(at+'/made/two')?2:1)+'.mjs';
         export default {{{more},test:{{cache:false,include:['*.test.mjs'],maxWorkers:2}}}};"
    );
    t.write("vitest.config.mjs", &text);
    for n in 0..TESTS {
        let name = format!("t{n}.test.mjs");
        let code = format!("import {{it}} from 'vitest';import './src/s{n}';it('works',()=>{{}});");
        t.write(&name, &code);
    }
    first_test(t, "import '#pick'");
}

const CASES: &[Case] = &[
    Case {
        what: "nothing",
        both: |_| {},
        here: |_| {},
        walks: Taken,
    },
    Case {
        what: "a file that no import can mean",
        both: |_| {},
        here: |t| t.write("made/other.mjs", "export default 1;"),
        walks: Taken,
    },
    Case {
        what: "a script that a build left beside its source",
        both: |t| {
            first_test(t, "import './src/built'");
            t.write("src/built.ts", "export default 1;");
        },
        here: |t| t.write("src/built.js", "export default 1;"),
        walks: Seen,
    },
    Case {
        what: "a file of one's own that the code loads if it is there",
        both: |t| first_test(t, "import('./made/local.mjs').catch(()=>0)"),
        here: |t| t.write("made/local.mjs", "export default 1;"),
        walks: Seen,
    },
    Case {
        what: "a generated file with other imports",
        both: |t| {
            first_test(t, "import './made/client.mjs'");
            t.write("made/client.mjs", "import '../src/s1.mjs';");
        },
        here: |t| t.write("made/client.mjs", "import '../src/s2.mjs';"),
        walks: Seen,
    },
    Case {
        what: "a folder that is not fetched here",
        both: |t| {
            first_test(t, "import('./made/module/a.mjs').catch(()=>0)");
            t.write("made/module/a.mjs", "export default 1;");
        },
        here: |t| fs::remove_dir_all(t.0.join("repo/made/module")).unwrap(),
        walks: Seen,
    },
    Case {
        what: "a package of the workspace that is built here",
        both: package,
        here: |t| t.write("packages/own/dist/index.js", "export default 1;"),
        walks: Seen,
    },
    Case {
        what: "a package that is linked to another folder here",
        both: package,
        here: |t| link(t, "../packages/other"),
        walks: Seen,
    },
    Case {
        what: "a tsconfig that a tool makes",
        both: |t| {
            first_test(t, "import './src/uses.ts'");
            t.write(
                "src/uses.ts",
                "import {x} from './s1.mjs';export const y=1;",
            );
            t.write("tsconfig.json", r#"{"extends":"./made/tsconfig.json"}"#);
            t.write("made/tsconfig.json", "{}");
        },
        here: |t| {
            let text = r#"{"compilerOptions":{"verbatimModuleSyntax":true}}"#;
            t.write("made/tsconfig.json", text);
        },
        walks: Seen,
    },
    Case {
        what: "a folder that a glob lists",
        both: |t| {
            first_test(t, "import './src/all-made.mjs'");
            let glob = "export default import.meta.glob('../made/*.mjs');";
            t.write("src/all-made.mjs", glob);
        },
        here: |t| t.write("made/one.mjs", "export default 1;"),
        walks: Seen,
    },
    Case {
        what: "an alias that the configuration takes from an ignored file",
        both: |t| config(t, "resolve:{alias:{'#pick':pick()}}"),
        here: |t| t.write("made/two", ""),
        walks: Seen,
    },
    Case {
        what: "a plugin that gives settings by an ignored file",
        both: |t| {
            let plugin = "plugins:[{name:'mine',config:()=>({resolve:{alias:{'#pick':pick()}}})}]";
            config(t, plugin);
        },
        here: |t| t.write("made/two", ""),
        walks: Seen,
    },
    Case {
        what: "a plugin that leads an import by an ignored file",
        both: |t| {
            let plugin = "plugins:[{name:'mine',resolveId:id=>id==='#pick'?pick():null}]";
            config(t, plugin);
        },
        here: |t| t.write("made/two", ""),
        walks: Own,
    },
    Case {
        what: "a plugin that changes how another one leads an import",
        both: |t| {
            let plugin = "plugins:[{name:'mine',configResolved(c){
                const alias=c.plugins.find(p=>p.name==='alias'),old=alias.resolveId;
                const next=old?.handler??old;
                alias.resolveId=async function(id,...rest){
                  return id==='./src/pick.mjs'?pick():next?.call(this,id,...rest);};}}]";
            config(t, plugin);
            // No name that an alias leads: nothing of it is missed anywhere.
            t.write("src/pick.mjs", "export default 1;");
            first_test(t, "import './src/pick.mjs'");
        },
        here: |t| t.write("made/two", ""),
        walks: AskedFor,
    },
];

/// The keys of all tests, once the worktree rests, and how many walks are still
/// those of another one.
fn listed(t: &Scratch, store: Option<&Arc<Store>>, walks: Walks) -> (Keys, usize, Said) {
    let (mut e, said) = start(t, store);
    e.sample_walks(0);
    let keys = sampled::rests(&mut e);
    if store.is_some_and(|s| s.is_empty()) && walks != Own {
        until_in(10, || said.all().iter().any(|l| l.contains("stored for")));
    }
    let left = e.unconfirmed();
    e.shutdown().unwrap();
    (keys, left, said)
}
type Keys = BTreeMap<String, String>;

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn what_only_this_worktree_has_is_seen_or_asked_for() {
    let mut wrong = vec![];
    for (n, case) in CASES.iter().enumerate() {
        let mut is = |good: bool, what: String| {
            if !good {
                wrong.push(format!("{}: {what}", case.what));
            }
        };
        let of = |name: &str| {
            let t = worktree(&format!("only-{n}-{name}"));
            t.write(
                "squeal.config.json",
                r#"{"baseline":{"onStart":"lookup-only"},"coverage":{"enabled":false}}"#,
            );
            t.write(".gitignore", "node_modules/\nmade/\ndist/\nsrc/built.js\n");
            (case.both)(&t);
            t
        };
        let (a, b, store) = (of("a"), of("b"), Arc::new(Store::default()));
        (case.here)(&b);
        let (there, ..) = listed(&a, Some(&store), case.walks);
        let (own, ..) = listed(&b, None, case.walks);
        // Or the case shows nothing.
        let differ = there != own;
        is(differ == (case.walks != Taken), format!("differ {differ}"));

        let (here, left, said) = listed(&b, Some(&store), case.walks);
        is(
            here == own,
            "the lists are not those of this worktree".into(),
        );
        let all = said.all();
        let taken = all.iter().any(|l| l.contains("6 taken over from"));
        let whole = matches!(case.walks, Taken | AskedFor);
        is(taken == whole, format!("{all:?}"));
        let right = match case.walks {
            Taken => left == TESTS,
            AskedFor => left == 0,
            _ => left < TESTS,
        };
        is(right, format!("{left} are still of another one"));
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
