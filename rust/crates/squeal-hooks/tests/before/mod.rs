use squeal_hooks::before::*;
use squeal_json::{Value, object, parse};
use squeal_text::views::TestFileRef;

const GOLDEN: &str = include_str!("../../../../../test/contracts/hooks-before/vectors.jsonl");

fn command_value(c: Command) -> Value {
    fn paths(v: Vec<String>) -> Value {
        if v.is_empty() { Value::Null } else { v.into() }
    }
    match c {
        Command::Vitest(filters) => object! {"runner"=>"vitest","filters"=>filters},
        Command::Node { project, files } => {
            object! {"runner"=>"node-test","project"=>project,"files"=>paths(files)}
        }
        Command::Pytest { project, paths: p } => {
            object! {"runner"=>"pytest","project"=>project,"paths"=>paths(p)}
        }
        Command::Jest {
            project,
            dir,
            paths: p,
        } => object! {"runner"=>"jest","project"=>project,"dir"=>dir,"paths"=>paths(p)},
    }
}

const NODE: NodeProject = NodeProject {
    name: "unit",
    cwd: None,
    node: None,
    argv: &["--import", "tsx"],
    include: &["*.js"],
    has_env: false,
};
const PY: Project = Project {
    name: "svc",
    dir: "/repo/svc",
    real_dir: "/repo/svc",
    args: &["-p", "plug"],
    has_env: false,
};
const WEB: Project = Project {
    name: "web",
    dir: "/repo/web",
    real_dir: "/repo/web",
    args: &[],
    has_env: false,
};
fn context(cwd: &str) -> Context<'_> {
    Context {
        root: "/repo",
        cwd,
        scripts: &[
            ("test", "npx vitest run"),
            ("fast", "vitest run math"),
            ("bad", "vitest run"),
            ("prebad", "echo"),
            ("both", "vitest run && test"),
        ],
        node: &[NODE],
        pytest: &[Python {
            project: PY,
            environment: Some("/repo/svc/.venv"),
        }],
        jest: &[Jest {
            project: WEB,
            discoverable: true,
            filtered: false,
            scripts: &[("test", "jest --ci")],
        }],
    }
}
/// The project without a name matches its filters from the worktree.
const HERE: &[(String, String)] = &[(String::new(), String::new())];
struct Facts<'a> {
    row: &'a Value,
    header: &'a Value,
}
impl Matching for Facts<'_> {
    fn jest(&self, pattern: &str, absolute: &str) -> Option<bool> {
        self.row["regex"]
            .as_array()?
            .iter()
            .find(|r| r[0] == pattern && r[1] == absolute)?[2]
            .as_bool()
    }
    fn lower(&self, text: &str) -> Option<String> {
        self.header["lower"]
            .as_array()?
            .iter()
            .chain(self.row["lower"].as_array()?)
            .find(|r| r[0] == text)
            .map(|r| r[1].as_str().unwrap().to_owned())
    }
}
#[test]
fn grammar_and_selection() {
    let mut rows = GOLDEN.lines().map(|line| parse(line).unwrap());
    let header = rows.next().unwrap();
    let files: Vec<_> = header["listing"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| TestFileRef::decode(v, "file").unwrap())
        .collect();
    let mut count = 0;
    for row in rows.filter(|r| !r["here"].is_null()) {
        count += 1;
        let cwd = match row["here"].as_str().unwrap() {
            "root" => "/repo",
            "svc" => "/repo/svc",
            "web" => "/repo/web",
            _ => panic!(),
        };
        let command = recognize(row["text"].as_str().unwrap(), &context(cwd));
        let facts = Facts {
            row: &row,
            header: &header,
        };
        let listing = Listing {
            files: &files,
            configured: &["unit", "svc", "web"],
            omitted: row["omitted"].as_i64().map(|n| n as usize),
            vitest_excludes: false,
            filters_from: HERE,
            matching: &facts,
        };
        let selected = command.as_ref().and_then(|c| resolve(c, "/repo", &listing));
        assert_eq!(
            command.map(command_value).unwrap_or(Value::Null),
            row["command"],
            "grammar {count}"
        );
        assert_eq!(
            selected
                .map(|s| Value::from(s.iter().map(|&i| i as i64).collect::<Vec<_>>()))
                .unwrap_or(Value::Null),
            row["selected"],
            "selection {count}"
        );
    }
    assert_eq!(count, 94);
}

mod decisions;

#[test]
fn reject_wrong_cwd_ambiguous_projects_and_hidden_arguments() {
    let mut ctx = context("/repo/svc");
    let py = Python {
        project: PY,
        environment: None,
    };
    ctx.pytest = std::slice::from_ref(&py);
    assert!(recognize(".venv/bin/pytest -p plug test_a.py", &ctx).is_none());
    assert!(recognize("pytest -p plug test_a.py", &ctx).is_some());
    let two = [
        Python {
            project: PY,
            environment: None,
        },
        Python {
            project: Project { name: "api", ..PY },
            environment: None,
        },
    ];
    ctx.pytest = &two;
    assert!(recognize("pytest -p plug test_a.py", &ctx).is_none());
    ctx.pytest = &[Python {
        project: Project {
            has_env: true,
            ..PY
        },
        environment: None,
    }];
    assert!(recognize("pytest -p plug test_a.py", &ctx).is_none());
    ctx.cwd = "/repo-sibling";
    ctx.pytest = &[Python {
        project: Project {
            real_dir: "/repo-sibling",
            ..PY
        },
        environment: None,
    }];
    assert!(recognize("pytest -p plug test_a.py", &ctx).is_none());
    ctx.cwd = "/repo";
    ctx.node = &[
        NodeProject {
            cwd: Some("sub"),
            ..NODE
        },
        NodeProject {
            has_env: true,
            ..NODE
        },
    ];
    assert!(recognize("node --import tsx --test a.js", &ctx).is_none());
    ctx.node = &[NodeProject {
        node: Some("/bin/project-node"),
        ..NODE
    }];
    assert!(recognize("/bin/project-node --import tsx --test a.js", &ctx).is_some());
    for (discoverable, filtered, has_env, valid) in [
        (true, false, false, true),
        (false, false, false, false),
        (true, true, false, false),
        (true, false, true, false),
    ] {
        let here = Jest {
            project: Project {
                has_env,
                args: &["-x"],
                ..WEB
            },
            discoverable,
            filtered,
            scripts: &[("test", "jest -x"), ("posttest", "more")],
        };
        let ctx = Context {
            jest: std::slice::from_ref(&here),
            ..context("/repo/web")
        };
        assert_eq!(recognize("jest -x src/b.ts", &ctx).is_some(), valid);
        assert!(recognize("jest src/b.ts", &ctx).is_none());
        assert!(recognize("pnpm test", &ctx).is_none());
    }
}

#[test]
fn ordinary_jest_matches_dots_on_code_units_and_declines_unknown_patterns() {
    assert_eq!(Ordinary.jest("a.ts", "/repo/A.ts"), Some(true));
    assert_eq!(Ordinary.jest("a.ts", "/repo/a\nts"), Some(false));
    assert_eq!(Ordinary.jest("a.ts", "/repo/a😀ts"), Some(false));
    assert_eq!(Ordinary.jest("a..ts", "/repo/a😀ts"), Some(true));
    for p in ["[ac].ts", "a+.ts", "b(.ts"] {
        assert_eq!(Ordinary.jest(p, "/repo/a.ts"), None);
    }
}
