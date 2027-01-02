//! What a mark may rest on, and what not.
use super::super::{Printed, Rules, tests::Repo};
use super::*;
use std::{thread::sleep, time::Duration};

/// The module, and the aliases.
struct Case {
    what: &'static str,
    import: &'static str,
    files: &'static [(&'static str, &'static str)],
    links: &'static [(&'static str, &'static str)],
    aliases: &'static str,
    /// It takes the import over. Or one more link.
    comes: (&'static str, &'static str),
}

const DEFAULT: Case = Case {
    what: "",
    import: "",
    files: &[],
    links: &[],
    aliases: "",
    comes: ("", ""),
};
const LED: &str = "app/far/target.mjs";
const MODULE: &str = "app/src/a.mjs";

fn repo(name: &str, module: (&str, &str), files: &[(&str, &str)], links: &[(&str, &str)]) -> Repo {
    let r = Repo::empty(name);
    let first = [
        ("package.json", "{}"),
        ("app/package.json", r#"{"name":"app"}"#),
        (LED, "export default 1;"),
        module,
    ];
    for (path, text) in first.iter().chain(files) {
        r.write(path, text);
    }
    for (path, to) in links {
        r.link(path, to);
    }
    r
}

/// As the runner says it, which read the files as they are now.
fn module(r: &Repo, path: &str, led: &[&str]) -> Arc<FileImports> {
    let bytes = fs::read(r.0.join(path)).unwrap_or_default();
    Arc::new(FileImports {
        path: path.into(),
        sha1: squeal_keys::digest::sha1_hex(&[&bytes]),
        static_paths: led.iter().map(|p| (*p).into()).collect(),
        dynamic: vec![],
    })
}

fn settings(aliases: &str) -> String {
    format!(
        r#"[{{"extensions":[".mjs",".js",".mts",".ts",".jsx",".tsx",".json"],"dedupe":[],"mainFields":[],
        "conditions":["node","development|production"],"externalConditions":["node","module-sync"],
        "preserveSymlinks":false,"alias":[["/^\\/?@vite\\/env/","/node_modules/vite/dist/client/env.mjs"]{aliases}]}},"public",[]]"#
    )
}

fn print(r: &Repo, settings: &str, path: &str, led: &[&str]) -> Decided<Printed> {
    let rules = Rules {
        targets: &[],
        doubted: !is_plain(settings),
    };
    let mut tree = Tree::new(&r.0)?;
    tree.whole()?;
    let modules = [module(r, path, led)];
    tree.print([path], [].into_iter(), &modules, &rules)
}

const RATES: (&str, &str) = (
    "app/rates/package.json",
    r#"{"name":"rates","main":"../far/target.mjs"}"#,
);

/// No mark may rest on one of these. Each had a hole, or can have one: `comes` takes
/// the import over, and a mark that believed the old list would hide it.
const WAYS: &[Case] = &[
    Case {
        what: "a file beside a folder that leads out of itself",
        import: "export {default} from '../rates';",
        files: &[RATES],
        comes: ("app/rates.mjs", ""),
        ..DEFAULT
    },
    Case {
        what: "the same by a dynamic import",
        import: "const a = await import('../rates');",
        files: &[RATES],
        comes: ("app/rates.ts", ""),
        ..DEFAULT
    },
    Case {
        what: "the same by require",
        import: "const a = require('../rates');",
        files: &[RATES],
        comes: ("app/rates.js", ""),
        ..DEFAULT
    },
    Case {
        what: "the same with a query",
        import: "import a from '../rates?raw';",
        files: &[RATES],
        comes: ("app/rates.mjs", ""),
        ..DEFAULT
    },
    Case {
        what: "the same with a slash at the end",
        import: "export * from '../rates/';",
        files: &[RATES],
        comes: ("app/rates.mjs", ""),
        ..DEFAULT
    },
    Case {
        what: "a script name that means a source",
        import: "import a from '../rates.js';",
        files: &[("app/rates.js/package.json", RATES.1)],
        comes: ("app/rates.ts", ""),
        ..DEFAULT
    },
    Case {
        what: "a manifest that leads elsewhere",
        import: "import '../rates';",
        files: &[RATES],
        comes: (RATES.0, r#"{"main":"./own.mjs"}"#),
        ..DEFAULT
    },
    Case {
        what: "a manifest field that comes before",
        import: "import '../rates';",
        files: &[(
            "app/rates/package.json",
            r#"{"main":"../far/target.mjs","jsnext:main":"./late.mjs"}"#,
        )],
        comes: ("app/rates/late.mjs", ""),
        ..DEFAULT
    },
    Case {
        what: "a folder by a manifest by a manifest",
        import: "import '../rates';",
        files: &[
            ("app/rates/package.json", r#"{"main":"../other"}"#),
            ("app/other/package.json", r#"{"main":"../far/target.mjs"}"#),
        ],
        comes: ("app/other.mjs", ""),
        ..DEFAULT
    },
    Case {
        what: "the folder of the module itself",
        import: "import '.';",
        files: &[("app/src/package.json", r#"{"main":"../far/target.mjs"}"#)],
        comes: ("app/src/package.json", r#"{"main":"./b.mjs"}"#),
        ..DEFAULT
    },
    Case {
        what: "the root of the worktree",
        import: "import '../..';",
        files: &[("package.json", r#"{"main":"./app/far/target.mjs"}"#)],
        comes: ("package.json", r#"{"main":"./b.mjs"}"#),
        ..DEFAULT
    },
    Case {
        what: "a folder behind a link, from where it is",
        import: "import '../near';",
        files: &[
            ("deep/er/rates/package.json", r#"{"main":"../out"}"#),
            (
                "deep/er/out/package.json",
                r#"{"main":"../../../app/far/target.mjs"}"#,
            ),
        ],
        links: &[("app/near", "../deep/er/rates")],
        comes: ("deep/er/out.mjs", ""),
        ..DEFAULT
    },
    Case {
        what: "a file through a link to a folder",
        import: "import '../near/rates';",
        files: &[(
            "deep/er/rates/package.json",
            r#"{"main":"../../../app/far/target.mjs"}"#,
        )],
        links: &[("app/near", "../deep/er")],
        comes: ("deep/er/rates.mjs", ""),
        ..DEFAULT
    },
    Case {
        what: "from the root of the project",
        import: "import '/rates';",
        files: &[RATES],
        comes: ("app/rates.mjs", ""),
        ..DEFAULT
    },
    Case {
        what: "through an alias for a folder",
        import: "import '@/rates';",
        files: &[RATES],
        aliases: r#"["@","app"]"#,
        comes: ("app/rates.mjs", ""),
        ..DEFAULT
    },
    Case {
        what: "through an alias that ends with a slash",
        import: "import '~/rates';",
        files: &[RATES],
        aliases: r#"["~/","app/"]"#,
        comes: ("app/rates.mjs", ""),
        ..DEFAULT
    },
    Case {
        what: "through an alias for a path from the module",
        import: "import 'rates';",
        files: &[RATES],
        aliases: r#"["rates","../rates"]"#,
        comes: ("app/rates.mjs", ""),
        ..DEFAULT
    },
    Case {
        what: "through an alias for a package",
        import: "import 'rates/x';",
        files: &[
            ("packages/p/package.json", r#"{"name":"p"}"#),
            (
                "packages/p/x/package.json",
                r#"{"main":"../../../app/far/target.mjs"}"#,
            ),
        ],
        links: &[("node_modules/p", "../packages/p")],
        aliases: r#"["rates","p"]"#,
        comes: ("packages/p/x.mjs", ""),
    },
    Case {
        what: "a name of the manifest",
        import: "import '#rates';",
        files: &[
            RATES,
            (
                "app/package.json",
                r##"{"imports":{"#rates":{"default":"./rates"}}}"##,
            ),
        ],
        comes: ("app/rates.mjs", ""),
        ..DEFAULT
    },
    Case {
        what: "a pattern of the manifest",
        import: "import '#own/rates';",
        files: &[
            RATES,
            ("app/package.json", r##"{"imports":{"#own/*":"./*"}}"##),
        ],
        comes: ("app/rates.mjs", ""),
        ..DEFAULT
    },
    Case {
        what: "a name of the manifest for a package",
        import: "import '#p/x';",
        files: &[
            ("app/package.json", r##"{"imports":{"#p/*":"p/*"}}"##),
            ("packages/p/package.json", r#"{"name":"p"}"#),
            (
                "packages/p/x/package.json",
                r#"{"main":"../../../app/far/target.mjs"}"#,
            ),
        ],
        links: &[("node_modules/p", "../packages/p")],
        comes: ("packages/p/x.mjs", ""),
        ..DEFAULT
    },
    Case {
        what: "a package of the worktree that leads out of itself",
        import: "import 'p';",
        files: &[
            ("packages/p/package.json", r#"{"main":"../out"}"#),
            (
                "packages/out/package.json",
                r#"{"main":"../../app/far/target.mjs"}"#,
            ),
        ],
        links: &[("node_modules/p", "../packages/p")],
        comes: ("packages/out.mjs", ""),
        ..DEFAULT
    },
    Case {
        what: "the main of a package, which is a folder",
        import: "import '@s/p';",
        files: &[
            ("packages/p/package.json", r#"{"main":"./lib"}"#),
            (
                "packages/p/lib/package.json",
                r#"{"main":"../../../app/far/target.mjs"}"#,
            ),
        ],
        links: &[("node_modules/@s/p", "../../packages/p")],
        comes: ("packages/p/lib.mjs", ""),
        ..DEFAULT
    },
    Case {
        what: "a pattern of a package",
        import: "import 'p/rates';",
        files: &[
            (
                "packages/p/package.json",
                r#"{"exports":{"./*":"./lib/*.js"}}"#,
            ),
            (
                "packages/p/lib/rates.js/package.json",
                r#"{"main":"../../../../app/far/target.mjs"}"#,
            ),
        ],
        links: &[("node_modules/p", "../packages/p")],
        comes: ("packages/p/lib/rates.ts", ""),
        ..DEFAULT
    },
    Case {
        what: "the package of the module by its name",
        import: "import 'app/rates';",
        files: &[RATES],
        comes: ("app/rates.mjs", ""),
        ..DEFAULT
    },
    Case {
        what: "a name that begins with a dot, and is no path",
        import: "import '.config/x';",
        files: &[("app/src/.config/x.mjs", "")],
        comes: ("app/src/.config/x", ""),
        ..DEFAULT
    },
    Case {
        what: "a path of the machine, as Vite writes it",
        import: "import '/@fs/w/app/rates';",
        files: &[RATES],
        comes: ("app/rates.mjs", ""),
        ..DEFAULT
    },
    Case {
        what: "a file that the manifest leads elsewhere for a browser",
        import: "import './b.mjs';",
        files: &[
            ("app/src/b.mjs", ""),
            (
                "app/package.json",
                r#"{"browser":{"src/b.mjs":"far/target.mjs"}}"#,
            ),
        ],
        comes: ("app/far/target.mjs", "1;"),
        ..DEFAULT
    },
    Case {
        what: "a manifest that is a link",
        import: "import '#rates';",
        files: &[
            RATES,
            ("deep/own.json", r##"{"imports":{"#rates":"./rates"}}"##),
        ],
        links: &[("app/src/package.json", "../../deep/own.json")],
        comes: ("deep/rates.mjs", ""),
        ..DEFAULT
    },
    Case {
        what: "a name of the manifest for a package beside the module",
        import: "import '#p';",
        files: &[("app/package.json", r##"{"imports":{"#p":"p"}}"##)],
        comes: ("app/src/node_modules/p/package.json", "{}"),
        ..DEFAULT
    },
    Case {
        what: "a package whose nearer folder has no manifest",
        import: "import 'p';",
        files: &[
            ("node_modules/p/package.json", "{}"),
            ("app/node_modules/p/index.js", ""),
        ],
        comes: ("app/node_modules/p/package.json", "{}"),
        ..DEFAULT
    },
];

#[test]
fn no_mark_rests_on_an_import_of_another_kind() {
    for (n, case) in WAYS.iter().enumerate() {
        let what = case.what;
        let r = repo(
            &format!("way-{n}"),
            (MODULE, case.import),
            case.files,
            case.links,
        );
        let comma = if case.aliases.is_empty() { "" } else { "," };
        let settings = settings(&format!("{comma}{}", case.aliases));
        // Whatever the runner says of it.
        for led in [&[LED][..], &[], &["app/src/b.mjs"]] {
            assert!(
                print(&r, &settings, MODULE, led).unwrap().proof.is_none(),
                "{what}"
            );
        }
        r.write(case.comes.0, case.comes.1);
        for led in [&[LED][..], &[]] {
            let after = print(&r, &settings, MODULE, led).unwrap().proof;
            // With its manifest it is a package like any other.
            assert!(after.is_none() || case.comes.1 == "{}", "{what}");
        }
    }
    let others = [
        ("a template text", "import(`../${name}.mjs`);"),
        ("a text and more", "import('../a/' + name);"),
        ("a text and more in brackets", "import(('../a/') + name);"),
        ("a source that does not parse", "import './b.mjs'; const;"),
        ("a path out of the worktree", "import '../../../x';"),
        ("a place of this machine", "import '/tmp/x.mjs';"),
        ("a file by its address", "import 'file:///x.mjs';"),
        ("a name in code", "import './%62.mjs';"),
        ("a name of a runner", "import 'virtual:x';"),
        ("nothing there", "import './none';"),
        ("no package", "import 'none';"),
        ("a package by two names", "import '@/p';"),
        ("a style", "import './b.css';"),
        ("a path with a turn", "import './x/../b.mjs';"),
        ("other letters", "import './B.mjs';"),
        ("a query", "import './b.mjs?x';"),
        ("a path by require without its ending", "require('./b');"),
    ];
    let files = [("app/src/b.mjs", ""), ("app/src/b.css", "")];
    for (n, (what, import)) in others.iter().enumerate() {
        let r = repo(&format!("other-{n}"), (MODULE, import), &files, &[]);
        for led in [&["app/src/b.mjs"][..], &["app/src/b.css"], &[]] {
            assert!(
                print(&r, &settings(""), MODULE, led)
                    .unwrap()
                    .proof
                    .is_none(),
                "{what}"
            );
        }
    }
}

/// The import, the files, and where it leads. Then each of these comes alone.
type Kinds = (
    &'static str,
    &'static [&'static str],
    Option<&'static str>,
    &'static [&'static str],
);
const KINDS: &[Kinds] = &[
    (
        "import './b.js';",
        &["app/src/b.js"],
        Some("app/src/b.js"),
        &[],
    ),
    (
        "require('./b.js');",
        &["app/src/b.js"],
        Some("app/src/b.js"),
        &[],
    ),
    (
        "export * from './b.js';",
        &["app/src/b.tsx"],
        Some("app/src/b.tsx"),
        &["app/src/b.js", "app/src/b.ts"],
    ),
    (
        "import './b.mjs';",
        &["app/src/b.mts"],
        Some("app/src/b.mts"),
        &["app/src/b.mjs"],
    ),
    (
        "import('../far/b.x');",
        &["app/far/b.x.ts"],
        Some("app/far/b.x.ts"),
        &[
            "app/far/b.x",
            "app/far/b.x.mjs",
            "app/far/b.x.js",
            "app/far/b.x.mts",
        ],
    ),
    (
        "import './b';",
        &["app/src/b/index.ts"],
        Some("app/src/b/index.ts"),
        &[
            "app/src/b.mjs",
            "app/src/b.json",
            "app/src/b/package.json",
            "app/src/b/index.mjs",
            "app/src/b/index.js",
        ],
    ),
    (
        "import 'p/sub';",
        &["node_modules/p/package.json"],
        None,
        &[
            "app/node_modules/p/package.json",
            "app/src/node_modules/p/package.json",
        ],
    ),
    (
        "import '@s/p';",
        &["node_modules/@s/p/package.json"],
        None,
        &["app/src/node_modules/@s/p/package.json"],
    ),
    (
        "import 'fs/promises';",
        &[],
        None,
        &[
            "node_modules/fs/package.json",
            "app/node_modules/fs/package.json",
        ],
    ),
    ("import 'node:fs';", &[], None, &[]),
    ("import(name); // `./x${1}`", &[], None, &[]),
];

#[test]
fn a_mark_sees_every_file_that_can_take_an_import_over() {
    const PATH: &str = "app/src/a.ts";
    for (n, (import, files, led, comes)) in KINDS.iter().enumerate() {
        let files: Vec<_> = files.iter().map(|f| (*f, "{}")).collect();
        let led: Vec<_> = led.iter().copied().collect();
        let begin = |i: usize| repo(&format!("kind-{n}-{i}"), (PATH, import), &files, &[]);
        let print = |r: &Repo, led: &[&str]| print(r, &settings(""), PATH, led).unwrap().proof;
        let r = begin(0);
        assert!(print(&r, &led).is_some(), "{import}");
        // A runner that says anything else is not understood.
        assert!(print(&r, &[LED]).is_none(), "{import}");
        for (i, path) in comes.iter().enumerate() {
            let r = begin(i);
            let before = print(&r, &led).unwrap();
            sleep(Duration::from_millis(20));
            r.write(path, "{}");
            let what = format!("{import} {path}");
            // The old list. Where the lists name no path, it can be the new one too.
            match print(&r, &led) {
                Some(after) => {
                    assert!(led.is_empty(), "{what}");
                    assert_ne!(before.digest, after.digest, "{what}");
                    // A runner that started before did not see it.
                    assert!(after.changed > before.changed, "{what}");
                }
                None => assert!(!led.is_empty(), "{what}"),
            }
            // The new list, if it is known what the file is.
            let next = print(&r, &[path]);
            assert!(
                next.is_none_or(|next| next.changed > before.changed),
                "{what}"
            );
        }
    }
}

#[test]
fn a_package_that_changes_gives_another_proof() {
    let files = [
        (".store/node_modules/p/package.json", r#"{"version":"1"}"#),
        ("node_modules/.pnpm/p@1/node_modules/p/package.json", "{}"),
    ];
    let link = [("node_modules/p", ".pnpm/p@1/node_modules/p")];
    let r = repo("package", (MODULE, "import 'p';"), &files, &link);
    let print = || print(&r, &settings(""), MODULE, &[]).unwrap().proof;
    let before = print().unwrap();
    r.write(
        "node_modules/.pnpm/p@1/node_modules/p/package.json",
        r#"{"exports":"./x.js"}"#,
    );
    assert_ne!(before.digest, print().unwrap().digest);
    // A folder of the worktree, whose files are none of a package.
    r.link("node_modules/p", "../app");
    assert!(print().is_none());
}

#[test]
fn a_setting_that_a_project_gives_leaves_no_mark() {
    assert!(is_plain(&settings("")));
    for (from, to) in [
        ("\".mjs\",", ""),
        ("\"dedupe\":[]", "\"dedupe\":[\"p\"]"),
        ("\"mainFields\":[]", "\"mainFields\":[\"main\"]"),
        ("[\"node\",\"dev", "[\"node\",\"own\",\"dev"),
        (",\"module-sync\"", ",\"own\""),
        ("Symlinks\":false", "Symlinks\":true"),
        ("\"preserve", "\"tsconfigPaths\":true,\"preserve"),
        ("/node_modules/vite", "src/vite"),
        ("\"dedupe\":[],", ""),
    ] {
        let changed = settings("").replacen(from, to, 1);
        assert_ne!(changed, settings(""), "{from}");
        assert!(!is_plain(&changed), "{to}");
    }
    for none in ["", "{}", "[]", "[\"public\"]"] {
        assert!(!is_plain(none), "{none}");
    }
    assert!(!is_plain(&settings(r#",["@","src"]"#)));
}
