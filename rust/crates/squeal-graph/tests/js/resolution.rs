use super::*;

#[test]
fn edge_fixture_has_every_runtime_form_and_no_types() {
    let root = fixture("edge");
    let file = "test/forms.test.ts";
    let graph = Graph::new(&root, &root, TSX, &[file]).unwrap();
    let c = graph.closure(file).unwrap();
    assert_eq!(
        c.paths,
        [
            "lib/package.json",
            "lib/src/index.ts",
            "lib/src/sub.ts",
            "package.json",
            "src/barrel.ts",
            "src/data.json",
            "src/dir/index.ts",
            "src/dynamic-literal.ts",
            "src/extensionless.ts",
            "src/hash/target.ts",
            "src/js-means-ts.ts",
            "src/legacy-dep.cjs",
            "src/legacy.cjs",
            "src/paths-target.ts",
            "src/plugins/alpha.ts",
            "src/plugins/beta.ts",
            "src/reexported.ts",
            file,
            "tsconfig.json"
        ]
    );
    assert!(!c.complete);
    assert_eq!(
        c.incomplete,
        ["import() with a computed specifier at test/forms.test.ts:44:30"]
    );
    assert!(graph.notes().is_empty());
}

#[test]
fn node_requires_explicit_esm_extensions() {
    let root = fixture("edge");
    let file = "test/forms.test.ts";
    let graph = Graph::new(&root, &root, &[], &[file]).unwrap();
    let paths = graph.closure(file).unwrap().paths;
    for path in ["src/barrel.ts", "src/js-means-ts.js", "src/extensionless"] {
        assert!(paths.contains(&path.to_owned()), "{paths:?}");
    }
    for path in [
        "src/js-means-ts.ts",
        "src/extensionless.ts",
        "src/paths-target.ts",
        "tsconfig.json",
    ] {
        assert!(!paths.contains(&path.to_owned()));
    }
}

#[test]
fn inherited_paths_and_workspace_conditions() {
    let root = fixture("monorepo");
    let app = "packages/app/test/extends.test.ts";
    let graph = Graph::new(&root, root.join("packages/app"), TSX, &[app]).unwrap();
    assert_eq!(
        graph.closure(app).unwrap().paths,
        [
            "packages/app/package.json",
            "packages/app/src/x.ts",
            app,
            "packages/app/tsconfig.json",
            "tsconfig.base.json"
        ]
    );
    let file = "packages/legacy/test/dual.test.ts";
    let graph = Graph::new(&root, root.join("packages/legacy"), TSX, &[file]).unwrap();
    assert_eq!(
        graph.affected(&["packages/dual/src/cjs.cjs"]).direct,
        [file]
    );
    assert!(
        graph
            .affected(&["packages/dual/src/esm.mjs"])
            .direct
            .is_empty()
    );
}

#[test]
fn absent_alias_targets_are_direct_probes_not_imports() {
    let t = tree(&[
        ("test/a.ts", "import '../src/miss.js'"),
        ("package.json", "{}"),
        ("src/existing.ts", ""),
    ]);
    let graph = Graph::new(t.path(), ".", TSX, &["test/a.ts"]).unwrap();
    let paths = graph.closure("test/a.ts").unwrap().paths;
    assert_eq!(
        paths,
        [
            "package.json",
            "src/miss.js",
            "src/miss.js.cjs",
            "src/miss.js.cts",
            "src/miss.js.js",
            "src/miss.js.json",
            "src/miss.js.mjs",
            "src/miss.js.mts",
            "src/miss.js.ts",
            "src/miss.js.tsx",
            "src/miss.ts",
            "src/miss.tsx",
            "src/package.json",
            "test/a.ts",
            "test/package.json"
        ]
    );
    assert_eq!(graph.affected(&["src/miss.ts"]).direct, ["test/a.ts"]);
    assert!(graph.imports_of("test/a.ts")[0].static_paths.is_empty());
}

#[test]
fn cwd_config_applies_outside_its_directory_with_queries_cycles_and_fallbacks() {
    use squeal_graph::js::{GraphOptions, read_loader_chain};
    let t = tree(&[
        (
            "run/tsconfig.json",
            r#"{ // comment
          "extends": ["@x/config", "../base", "./nope",],
          "compilerOptions": { "paths": {"*": ["missing/*"], "@a/*":["fallback/*"], "@a/x/*":["absent/*","*.ts"],"@a/z":["z.ts"], "fs":["shadow.ts"] },},
        }"#,
        ),
        (
            "node_modules/@x/config/tsconfig.json",
            r#"{"compilerOptions":{"baseUrl":"."}}"#,
        ),
        (
            "base.json",
            r#"{"extends":"./run/tsconfig.json", /* override */ "compilerOptions":{"baseUrl":"./lib"}}"#,
        ),
        (
            "lib/tsconfig.json",
            r#"{"compilerOptions":{"paths":{"*":["wrong"]}}}"#,
        ),
        (
            "lib/test.ts",
            "import '@a/z?q=1'; import '@a/x/y'; require('@a/k?q'); import 'fs'; import 'node:path';",
        ),
        ("lib/z.ts", ""),
        ("lib/y.ts", ""),
        ("lib/fallback/k.ts", ""),
        ("lib/shadow.ts", ""),
    ]);
    for (cwd, tsconfig_path) in [("run", None), (".", Some("run/tsconfig.json".into()))] {
        let graph = Graph::with_options(
            t.path(),
            cwd,
            read_loader_chain(TSX),
            GraphOptions {
                tsconfig_path,
                ..Default::default()
            },
            &["lib/test.ts"],
        )
        .unwrap();
        assert_eq!(
            graph.closure("lib/test.ts").unwrap().paths,
            [
                "base.json",
                "lib/fallback/k.ts",
                "lib/shadow.ts",
                "lib/test.ts",
                "lib/y.ts",
                "lib/z.ts",
                "run/tsconfig.json"
            ]
        );
        assert_eq!(graph.packages("lib/test.ts").unwrap().builtins, ["path"]);
    }
}

#[test]
fn conditions_follow_static_format_but_not_dynamic_imports() {
    let t = tree(&[
        (
            "package.json",
            r##"{"name":"self","imports":{"#x":"./h.ts"},"exports":{".":{"development":"./dev.ts","import":"./esm.ts","require":"./cjs.ts"}}}"##,
        ),
        ("a.ts", "import 'self'; import('#x?q'); import('self');"),
        ("dev.ts", ""),
        ("esm.ts", ""),
        ("cjs.ts", ""),
        ("h.ts", ""),
    ]);
    let graph = Graph::new(t.path(), ".", TSX, &["a.ts"]).unwrap();
    let walk = graph.imports_of("a.ts");
    assert_eq!(walk[0].static_paths, ["cjs.ts"]);
    assert_eq!(walk[0].dynamic, ["esm.ts", "h.ts"]);
    let dev = Graph::new(
        t.path(),
        ".",
        &["--import=tsx/esm", "-C=development"],
        &["a.ts"],
    )
    .unwrap();
    assert_eq!(
        dev.closure("a.ts").unwrap().paths,
        ["a.ts", "dev.ts", "h.ts", "package.json"]
    );
}

#[test]
fn aliased_extensions_pairs_and_custom_extension_order() {
    use squeal_graph::js::{GraphOptions, read_loader_chain};
    let t = tree(&[
        (
            "a.ts",
            "import './b.js'; import './c.mjs'; import './d.cjs'; import './e'",
        ),
        ("b.tsx", ""),
        ("b.js", ""),
        ("c.mts", ""),
        ("d.cts", ""),
        ("e.ts", ""),
        ("e.js", ""),
    ]);
    let graph = Graph::new(t.path(), ".", TSX, &["a.ts"]).unwrap();
    assert_eq!(
        graph.closure("a.ts").unwrap().paths,
        ["a.ts", "b.tsx", "c.mts", "d.cts", "e.ts"]
    );
    assert_eq!(
        graph.notes(),
        [
            r#"node-test: "b.js" and "b.tsx" both exist; tsx loads either one depending on the importer, Squeal assumes "b.tsx" (unsupported layout)"#
        ]
    );
    let options = GraphOptions {
        extensions: Some(vec![".js".into(), ".ts".into()]),
        extension_alias: Some(vec![]),
        ..Default::default()
    };
    let custom =
        Graph::with_options(t.path(), ".", read_loader_chain(TSX), options, &["a.ts"]).unwrap();
    assert_eq!(custom.imports_of("a.ts")[0].static_paths, ["b.js", "e.js"]);
}

#[test]
fn failed_cross_scope_lookups_keep_target_manifest_for_every_importer() {
    let t = tree(&[
        ("a/package.json", "{}"),
        ("b/package.json", "{}"),
        ("a/one.ts", "import '../b/not-there.js';"),
        ("a/two.ts", "import '../b/not-there.js';"),
    ]);
    let graph = Graph::new(t.path(), ".", TSX, &["a/one.ts", "a/two.ts"]).unwrap();
    assert_eq!(
        graph.affected(&["b/package.json"]).direct,
        ["a/one.ts", "a/two.ts"]
    );
}
