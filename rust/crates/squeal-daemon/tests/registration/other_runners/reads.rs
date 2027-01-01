//! 032-1347. The walks of pytest and of Jest come without a graph. What they
//! name stays out of the record of reads all the same: `journal/growth/closure`
//! has the rest, with node:test.
use super::*;
use squeal_json::parse;

/// The names that the record of all worktrees has for the only test, after its
/// first run and after an edit of `helper`.
fn recorded(repo: &Repo, h: &Handle, helper: &str, text: &str) -> [Vec<String>; 2] {
    let names = || -> Vec<String> {
        let raw: String = repo.read(|tx| {
            let sql = "SELECT value FROM meta WHERE key='observed.app'";
            tx.query_row(sql, [], |r| r.get(0))
        });
        let files = parse(&raw).unwrap();
        let (_, names) = files.as_object().unwrap().iter().next().unwrap();
        let names = names.as_array().unwrap().iter();
        names.map(|name| name.as_str().unwrap().into()).collect()
    };
    let before = current(h, None);
    let first = names();
    fs::write(repo.root.join(helper), text).unwrap();
    current(h, Some(&before));
    [first, names()]
}

#[test]
fn what_a_walk_of_pytest_names_is_not_recorded() {
    let test = "import importlib\nimport helper\nimportlib.import_module('la' + 'ter')\n\ndef test_works():\n    pass\n";
    let two = Two::new(Pytest, test);
    for name in ["helper.py", "two.py", "three.py", "later.py"] {
        let text = if name == "helper.py" {
            "import two\n"
        } else {
            ""
        };
        fs::write(two.repo.root.join(name), text).unwrap();
    }
    let h = two.start(&two.repo.root);
    let seen = recorded(&two.repo, &h, "helper.py", "import two, three\n");
    end_all([h]);
    assert_eq!(seen, [["later.py"], ["later.py"]]);
}

#[test]
#[ignore = "requires paired Node executables"]
fn what_a_walk_of_jest_names_is_not_recorded() {
    let test = "require('./helper');\nrequire(['./la', 'ter'].join(''));\n\
        const text = require('fs').readFileSync(__dirname + '/data.json', 'utf8');\n\
        test('works', () => { JSON.parse(text); });\n";
    let repo = Repo::init(|root| {
        let write = |name: &str, text: &str| fs::write(root.join(name), text).unwrap();
        fs::create_dir(root.join("node_modules")).unwrap();
        let jest = paid::jest(root.parent().unwrap());
        symlink(jest, root.join("node_modules/jest")).unwrap();
        for (name, text) in [
            (".gitignore", "node_modules\n"),
            ("package.json", r#"{"name":"kit","private":true}"#),
            (
                "jest.config.js",
                "module.exports={testEnvironment:'node',testMatch:['<rootDir>/*.test.js']};",
            ),
            (
                "squeal.config.json",
                r#"{"jest":[{"name":"app","config":"jest.config.js"}],"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#,
            ),
            ("x.test.js", test),
            ("helper.js", "require('./two');\n"),
            ("two.js", ""),
            ("three.js", ""),
            ("later.js", ""),
            ("data.json", "{}"),
        ] {
            write(name, text);
        }
    });
    let (pool, _) = single_slot(&repo);
    let h = pool.start(settings(&repo.root)).unwrap();
    let text = "require('./two');\nrequire('./three');\n";
    let seen = recorded(&repo, &h, "helper.js", text);
    end_all([h]);
    // What is no code stays, also where the walk names it.
    let data = "__snapshots__/x.test.js.snap";
    assert_eq!(seen, [[data, "data.json", "later.js", "package.json"]; 2]);
}
