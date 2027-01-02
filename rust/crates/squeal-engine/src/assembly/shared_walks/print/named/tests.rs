//! Each way in which an import leads to a file that its name is not near. Then a
//! file comes, or changes, that takes it over, and no file of the walk does.
use super::super::{Aliases, Printed, Rules, tests::Repo};
use super::*;

/// The module, its project folder, and the aliases.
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

fn repo(name: &str, case: &Case) -> Repo {
    let r = Repo::empty(name);
    for (path, text) in [
        ("package.json", "{}"),
        ("app/package.json", r#"{"name":"app"}"#),
        (LED, "export default 1;"),
        (MODULE, case.import),
    ]
    .iter()
    .chain(case.files)
    {
        r.write(path, text);
    }
    for (path, to) in case.links {
        r.link(path, to);
    }
    r
}

fn print(r: &Repo, aliases: &str) -> Decided<Printed> {
    let aliases = Aliases::of(&format!(r#"[{{"alias":[{aliases}]}}]"#));
    let rules = Rules {
        project: "app",
        folder: "app",
        aliases: &aliases,
        targets: &[],
    };
    let mut tree = Tree::new(&r.0)?;
    tree.whole()?;
    tree.print([MODULE, LED], [], [MODULE, LED], &rules)
}

const RATES: (&str, &str) = (
    "app/rates/package.json",
    r#"{"name":"rates","main":"../far/target.mjs"}"#,
);

/// All are sure, so the print has to be another one.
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
];

#[test]
fn whatever_an_import_can_mean_is_in_the_print() {
    for (n, case) in WAYS.iter().enumerate() {
        let what = case.what;
        let r = repo(&format!("way-{n}"), case);
        let before = print(&r, case.aliases).unwrap();
        assert!(before.sure, "{what}");
        assert_eq!(
            before.print,
            print(&r, case.aliases).unwrap().print,
            "{what}"
        );
        std::thread::sleep(std::time::Duration::from_millis(20));
        r.write(case.comes.0, case.comes.1);
        let after = print(&r, case.aliases).unwrap();
        assert_ne!(before.print, after.print, "{what}");
        // Or a runner that started before would seem to have seen it.
        assert!(after.changed > before.changed, "{what}");
    }
}

#[test]
fn what_cannot_be_told_is_not_sure() {
    type Unsure = (
        &'static str,
        &'static str,
        &'static [(&'static str, &'static str)],
    );
    let unsure: &[Unsure] = &[
        ("a template text", "import(`../${name}.mjs`);", &[]),
        (
            "a source that does not parse",
            "import '../rates'; const;",
            &[],
        ),
        ("a path out of the worktree", "import '../../../x';", &[]),
        ("a place of this machine", "import '/tmp/x.mjs';", &[]),
        ("a file by its address", "import 'file:///x.mjs';", &[]),
        ("a name that is written in code", "import './%61.mjs';", &[]),
        ("an alias by an expression", "import '@x/rates';", &[]),
        (
            "a folder by the old pattern",
            "import '#old/rates';",
            &[("app/package.json", r##"{"imports":{"#old/":"./"}}"##)],
        ),
        (
            "a folder with a pattern of several targets",
            "import '../rates';",
            &[(
                "app/rates/package.json",
                r#"{"exports":{"./*":["./a/*.js","./b/*.js"]}}"#,
            )],
        ),
    ];
    let aliases = r#"["/^@x\\/(.*)$/","app/$1"]"#;
    for (n, (what, import, files)) in unsure.iter().enumerate() {
        let case = Case {
            import,
            files,
            ..DEFAULT
        };
        let r = repo(&format!("unsure-{n}"), &case);
        let one = print(&r, aliases).unwrap();
        assert!(!one.sure, "{what}");
        // It can still be taken over, and is made here again.
        assert_eq!(one.print, print(&r, aliases).unwrap().print, "{what}");
    }
    let sure = [
        "import 'node:fs'; import 'react'; import '@s/none/x'; import '#none';",
        "import './later'; import '../also/later.mjs';",
        "import(name); require(name);",
        "// import `../${x}`\n'../../../x';",
    ];
    for (n, import) in sure.iter().enumerate() {
        let case = Case { import, ..DEFAULT };
        let r = repo(&format!("sure-{n}"), &case);
        assert!(print(&r, aliases).unwrap().sure, "{import}");
    }
}

#[test]
fn what_is_no_script_names_nothing() {
    let of = |path: &str, text: &[u8]| of(path, text.to_vec());
    let none = Some(vec![]);
    assert_eq!(of("a.json", b"{\"a\":\"import './x'\"}"), none);
    assert_eq!(of("a.css", b".a{color:red}"), none);
    assert_eq!(of("a.css", b"@import './x.css';"), None);
    assert_eq!(of("a.module.CSS", b".a{composes:b from './x.css'}"), None);
    assert_eq!(of("a.png", &[0xff, 0xfe]), none);
    assert_eq!(of("a.mjs", &[0xff, 0xfe]), None);
    assert_eq!(of("a.sql", b"select 1 from a;"), none);
    // Vite reads it as a script.
    assert_eq!(of("a.es", b"import './x';"), Some(vec!["./x".into()]));
}
