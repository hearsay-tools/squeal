use super::*;
use squeal_graph::js::AffectedPaths;

#[test]
fn cycles_multiword_reverse_index_and_preload_precedence() {
    let t = tree(&[
        ("a.ts", "import './b.ts'"),
        ("b.ts", "import './a.ts'; import './leaf.ts'"),
        ("leaf.ts", ""),
        ("pre.ts", "import './setup.ts'"),
        ("setup.ts", ""),
    ]);
    let names: Vec<_> = (0..135).map(|i| format!("test/{i:03}.ts")).collect();
    let tests: Vec<_> = names.iter().map(String::as_str).collect();
    for (i, file) in tests.iter().enumerate() {
        let source = match i % 3 {
            0 => "import '../leaf.ts'",
            1 => "import '../a.ts'",
            _ => "import '../b.ts'",
        };
        write(t.path(), file, source);
    }
    let graph = Graph::new(t.path(), ".", &["--import=./pre.ts"], &tests).unwrap();
    let direct = names.iter().step_by(3).cloned().collect::<Vec<_>>();
    let transitive = names
        .iter()
        .filter(|name| !direct.contains(name))
        .cloned()
        .collect();
    assert_eq!(
        graph.affected(&["leaf.ts"]),
        AffectedPaths { direct, transitive }
    );
    let all = graph.affected(&["setup.ts", tests[130]]);
    assert_eq!(all.direct, [tests[130]]);
    assert_eq!(all.transitive.len(), 134);
    assert!(!all.transitive.contains(&names[130]));
    assert_eq!(
        graph.closure(tests[1]).unwrap().paths,
        ["a.ts", "b.ts", "leaf.ts", tests[1]]
    );
}

#[test]
fn structural_and_content_edits_match_cold_builds() {
    let t = tree(&[
        ("package.json", r#"{"name":"lib","exports":"./one.ts"}"#),
        ("tsconfig.json", r#"{"extends":"./settings"}"#),
        (
            "settings.json",
            r#"{"compilerOptions":{"paths":{"alias":["./foo"]}}}"#,
        ),
        ("test.ts", "import 'alias';import 'lib';import './x.js'"),
        ("x.ts", "import './old.ts'"),
        ("old.ts", ""),
        ("foo.ts", ""),
        ("one.ts", ""),
        ("two.ts", ""),
        ("new.ts", ""),
    ]);
    let root = t.path();
    let open = || Graph::new(root, ".", TSX, &["test.ts"]).unwrap();
    let mut graph = open();
    let mut previous = graph.closure("test.ts").unwrap();
    let mut refresh = |graph: &mut Graph, changes: &[InvalidatedPath]| {
        graph.invalidate(changes);
        let current = graph.closure("test.ts").unwrap();
        assert_ne!(current, previous);
        let cold = open();
        assert_eq!(current, cold.closure("test.ts").unwrap());
        assert_eq!(graph.imports_of("test.ts"), cold.imports_of("test.ts"));
        previous = current;
    };
    fs::remove_file(root.join("x.ts")).unwrap();
    refresh(&mut graph, &[changed("x.ts", Change::Delete)]);
    assert_eq!(graph.affected(&["x.ts"]).direct, ["test.ts"]);
    write(root, "x.ts", "import './old.ts'");
    refresh(&mut graph, &[changed("x.ts", Change::Add)]);
    fs::remove_file(root.join("foo.ts")).unwrap();
    write(root, "foo/index.ts", "");
    refresh(
        &mut graph,
        &[
            changed("foo.ts", Change::Delete),
            changed("foo/index.ts", Change::Add),
        ],
    );
    write(
        root,
        "package.json",
        r#"{"name":"lib","exports":"./two.ts"}"#,
    );
    refresh(&mut graph, &[changed("package.json", Change::Change)]);
    assert_eq!(graph.affected(&["two.ts"]).direct, ["test.ts"]);
    write(
        root,
        "settings.json",
        r#"{"compilerOptions":{"paths":{"alias":["./new.ts"]}}}"#,
    );
    refresh(&mut graph, &[changed("settings.json", Change::Change)]);
    assert_eq!(graph.affected(&["settings.json"]).direct, ["test.ts"]);
    write(root, "x.ts", "import './one.ts'");
    refresh(&mut graph, &[changed("x.ts", Change::Change)]);
    assert!(graph.affected(&["old.ts"]).transitive.is_empty());
    assert_eq!(graph.affected(&["one.ts"]).transitive, ["test.ts"]);
    write(
        root,
        "tsconfig.json",
        r#"{"compilerOptions":{"baseUrl":"."}}"#,
    );
    write(root, "alias.ts", "");
    refresh(
        &mut graph,
        &[
            changed("tsconfig.json", Change::Change),
            changed("alias.ts", Change::Add),
        ],
    );
}

#[test]
fn cached_parses_survive_nonmatching_add_and_listing_change() {
    let t = tree(&[
        ("a.mjs", "import './b.mjs'"),
        ("b.mjs", "import './old.mjs'"),
        ("old.mjs", ""),
        ("new.mjs", ""),
    ]);
    let mut graph = Graph::new(t.path(), ".", &[], &["a.mjs"]).unwrap();
    let before = graph.imports_of("a.mjs");
    // As in the cost test, structural changes re-resolve from cached parses.
    // Unannounced bytes distinguish a reparse from a re-resolution.
    write(t.path(), "b.mjs", "import './new.mjs'");
    write(t.path(), "other.mjs", "import './b.mjs'");
    graph.invalidate(&[changed("other.mjs", Change::Add)]);
    assert_eq!(graph.imports_of("a.mjs"), before);
    graph.invalidate(&[changed("b.mjs", Change::Change)]);
    graph.set_test_files(&["other.mjs"]);
    assert_eq!(
        graph.closure("other.mjs").unwrap().paths,
        ["b.mjs", "new.mjs", "other.mjs"]
    );
    assert!(graph.imports_of("a.mjs").is_empty());
    assert_eq!(
        graph.closure("a.mjs").unwrap_err(),
        "node-test graph: a.mjs is not a test file of this project"
    );
    assert!(graph.packages("a.mjs").is_err());
    assert_eq!(graph.affected(&["new.mjs"]).transitive, ["other.mjs"]);
}

#[test]
fn same_edges_still_update_dynamic_walk_and_diagnostics() {
    let t = tree(&[("a.js", "import './b.js'"), ("b.js", "")]);
    let mut graph = Graph::new(t.path(), ".", &[], &["a.js"]).unwrap();
    assert!(graph.closure("a.js").unwrap().complete);
    write(t.path(), "a.js", "import('./b.js');require(name)");
    graph.invalidate(&[changed("a.js", Change::Change)]);
    assert_eq!(graph.imports_of("a.js")[0].dynamic, ["b.js"]);
    assert!(!graph.closure("a.js").unwrap().complete);
    assert_eq!(graph.packages("a.js").unwrap().builtins, ["module"]);
}

#[test]
fn bare_directory_index_is_probed_and_precedes_suffixed_indexes() {
    let t = tree(&[
        ("package.json", r#"{"type":"module"}"#),
        ("t.ts", "import './a'"),
        ("a/other.ts", ""),
    ]);
    let open = || Graph::new(t.path(), ".", TSX, &["t.ts"]).unwrap();
    let mut graph = open();
    let check = |graph: &Graph, target: Option<&str>| {
        let closure = graph.closure("t.ts").unwrap();
        assert!(closure.complete && closure.incomplete.is_empty());
        if let Some(path) = target {
            assert_eq!(closure.paths, [path, "package.json", "t.ts"]);
        } else {
            assert_eq!(
                closure.paths,
                [
                    "a.cjs",
                    "a.cts",
                    "a.js",
                    "a.json",
                    "a.mjs",
                    "a.mts",
                    "a.ts",
                    "a.tsx",
                    "a/index",
                    "a/index.cjs",
                    "a/index.cts",
                    "a/index.js",
                    "a/index.json",
                    "a/index.mjs",
                    "a/index.mts",
                    "a/index.ts",
                    "a/index.tsx",
                    "a/package.json",
                    "package.json",
                    "t.ts",
                ]
            );
        }
        let affected = graph.affected(&["a/index"]);
        assert!(affected.transitive.is_empty());
        if target == Some("a/index.ts") {
            assert!(affected.direct.is_empty());
        } else {
            assert_eq!(affected.direct, ["t.ts"]);
        }
    };
    check(&graph, None);
    for (path, kind, expected) in [
        ("a/index", Change::Add, Some("a/index")),
        ("a/index.ts", Change::Add, Some("a/index")),
        ("a/index", Change::Delete, Some("a/index.ts")),
        ("a/index", Change::Add, Some("a/index")),
        ("a/index.ts", Change::Delete, Some("a/index")),
        ("a/index", Change::Delete, None),
    ] {
        if kind == Change::Delete {
            fs::remove_file(t.path().join(path)).unwrap();
        } else {
            write(t.path(), path, "module.exports=1;");
        }
        graph.invalidate(&[changed(path, kind)]);
        check(&open(), expected);
        check(&graph, expected);
    }
}

#[test]
fn slash_after_braces_preserves_paths_reasons_and_reverse_edges() {
    let t = tree(&[
        ("package.json", r#"{"type":"module"}"#),
        ("t.ts", "import './facade.js'"),
        ("facade.js", "export const view = <div />"),
        ("x.ts", ""),
    ]);
    let open = || Graph::new(t.path(), ".", TSX, &["t.ts"]).unwrap();
    let mut graph = open();
    let via_facade = &["facade.js", "package.json", "t.ts", "x.ts"];
    let direct = &["package.json", "t.ts", "x.ts"];
    let mut edit = |path: &str, source: &str, paths: &[&str], reasons: &[&str]| {
        write(t.path(), path, source);
        graph.invalidate(&[changed(path, Change::Change)]);
        for g in [&graph, &open()] {
            let closure = g.closure("t.ts").unwrap();
            assert_eq!(closure.paths, paths, "{source}");
            assert_eq!(closure.incomplete, reasons, "{source}");
            assert_eq!(closure.complete, reasons.is_empty());
            let affected = g.affected(&["x.ts"]);
            let hit = paths.contains(&"x.ts").then_some("t.ts");
            assert_eq!(affected.direct, hit.filter(|_| path == "t.ts").as_slice());
            assert_eq!(
                affected.transitive,
                hit.filter(|_| path == "facade.js").as_slice()
            );
        }
    };
    for tail in [
        "export const view = <div />",
        "export const view = <div id={id} />",
        "export const view = <div {...props} />",
        "const a=; if (ok) {} /import(fake)/.test(s);",
    ] {
        let src = format!(r#"import "./x.js"; {tail}"#);
        edit("facade.js", &src, via_facade, &[]);
    }
    for regex in [r#"/["]/"#, "/[}]/", "/import(fake)/"] {
        let prefix = r#"import "./x.js"; export const view = <div />;"#;
        let src = format!("{prefix} foo()\n{{}} {regex}.test(s);");
        edit("facade.js", &src, via_facade, &[]);
    }
    let jsx = "export const view = <div id={id} />; import(expr); const c = <br />;";
    let reason = "import() with a computed specifier at facade.js:1:38";
    let without_x = &["facade.js", "package.json", "t.ts"];
    edit("facade.js", jsx, without_x, &[reason]);
    // A grammar error alone must not remove an existing direct edge.
    edit("t.ts", "import './x.js';", direct, &[]);
    edit("t.ts", r#"import "./x.js"; const a="#, direct, &[]);
    for block in ["foo()\n{}", "interface C {}", "export interface C {}"] {
        let src = format!(r#"import "./x.js"; const a=; {block} /["]/.test(s);"#);
        edit("t.ts", &src, direct, &[]);
    }
    let object = "const a=; const b = { if: 1 } / import(expr) / 2;";
    let reason = "import() with a computed specifier at t.ts:1:33";
    edit("t.ts", object, &["t.ts"], &[reason]);
    for call in ["require", "require.resolve"] {
        let src = format!("const a=; const b = {{ if: 1 }} / {call}(expr) / 2;");
        edit("t.ts", &src, &["t.ts"], &[]);
    }
    for expr in super::parse::EXPRESSION_BODIES {
        let src = format!("const a=; const b = {expr} / import(expr) / 2;");
        edit("t.ts", &src, &["t.ts"], &[]);
    }
}
