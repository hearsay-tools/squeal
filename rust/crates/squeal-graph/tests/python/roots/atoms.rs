use super::{UV_PROJECT, derive_roots, write};
use squeal_graph::python::{ChangeKind, InvalidatedPath, PytestGraph, PytestGraphOptions};

#[test]
fn unused_atoms_gate_editable_roots_cold_and_after_invalidation() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    let path = "pyproject.toml";
    write(&root, "test.py", "import hidden");
    write(&root, "src/hidden.py", "import foo");
    write(&root, "foo.py", "");
    let cold = || PytestGraph::new(PytestGraphOptions::new(&root, &["test.py"])).unwrap();
    let mut graph = cold();
    let mut check = |value: &str, error: Option<&str>| {
        write(&root, path, &format!("{UV_PROJECT}{value}\n"));
        let roots = derive_roots(&root);
        let notes: Vec<_> = error
            .map(|e| {
                format!(
                    "{} does not parse: Invalid TOML document: {e}",
                    root.join(path).display()
                )
            })
            .into_iter()
            .collect();
        assert_eq!(roots.notes, notes, "{value}");
        let mut paths = vec!["hidden.py", "hidden/__init__.py"];
        let mut affected = Vec::new();
        if error.is_none() {
            assert_eq!(roots.pth_paths, [root.join("src")]);
            paths.insert(0, "foo.py");
            paths.push("src/hidden.py");
            affected.push("test.py");
        } else {
            assert!(roots.pth_paths.is_empty() && roots.mapped.is_empty());
        }
        graph.invalidate(&[InvalidatedPath {
            path,
            kind: ChangeKind::Change,
        }]);
        for g in [&mut cold(), &mut graph] {
            assert_eq!(
                g.notes(),
                notes
                    .iter()
                    .map(|n| format!("pytest: {n}"))
                    .collect::<Vec<_>>()
            );
            let plugin = g.plugin_closure(&["hidden"]);
            assert_eq!(plugin.paths, paths);
            assert!(plugin.complete && plugin.incomplete.is_empty());
            let test = g.closure("test.py").unwrap();
            assert_eq!(test.paths, [paths.as_slice(), &["test.py"]].concat());
            assert!(test.complete && test.incomplete.is_empty());
            assert_eq!(g.affected(&["foo.py"]).transitive, affected);
        }
    };
    for (bad, good) in [
        ("2023-01-32", "2023-02-29"),
        ("2023-00-10", "2024-04-31"),
        ("2023-13-01", "1900-02-29"),
    ] {
        check(&format!("number = {bad}"), Some("invalid date"));
        check(&format!("number = {good}"), None);
    }
    for time in ["24:00", "12:60", "12:00:60", "2024-01-01T10:00+24:00"] {
        check(&format!("number = {time}"), Some("invalid date"));
    }
    check(
        "number = 123blah",
        Some("illegal character in numeric literal"),
    );
    check(
        "number = [{ nested = 123blah }]",
        Some("illegal character in numeric literal"),
    );
    for value in ["1__0", "1._2", "1e_1", "0x_1"] {
        check(&format!("number = {value}"), Some("illegal underscore"));
    }
    check(
        "number = 1_.1",
        Some("illegal character in numeric literal"),
    );
    check("number = 1_", Some("unfinished numeric value"));
    let valid = r##"
number = +1_234 # metadata does not affect the layout
bases = [0, -0, 9_007_199_254_740_991, 0xDEAD_BEEF, 0o7_55, 0b10_01]
floats = [-0.5, 1_000.0_25e+0_2, +1E-5, 0e0, inf, +inf, -inf, nan, +nan, -nan]
local = {day = 2000-02-29, times = [07:32, 07:32:00.123456], enabled = false}
stamps = [1979-05-27T07:32:00Z, 1979-05-27 07:32:00.999-07:00, 2024-01-01t00:00:01z,
          1979-05-27T07:32:00, 2024-01-01T22:30+01:30]
continued = """first\
    second"""
text = ["123blah", '0xg', "escaped \x41\e", { nested = [true, "#", "}"] }]
"##;
    check(valid, None);
}
