use squeal_hooks::before::*;
use squeal_json::{Value, object, parse};
use squeal_text::views::TestFileRef;

const GOLDEN: &str = include_str!("../../../../test/contracts/hooks-before/vectors.jsonl");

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
            .find(|r| r[0] == text)
            .map(|r| r[1].as_str().unwrap().to_owned())
            .or_else(|| Some(text.to_lowercase()))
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
