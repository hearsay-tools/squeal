use super::*;
use squeal_graph::js::PackageImport;

fn entries(packages: &[PackageImport]) -> Vec<(&str, &str, bool)> {
    packages
        .iter()
        .map(|p| (p.from.as_str(), p.name.as_str().unwrap(), p.manifest))
        .collect()
}

#[test]
fn installed_scoped_manifest_unresolved_workspace_and_builtins() {
    let t = tree(&[
        (
            "test/a.ts",
            r#"import 'node:fs/promises';import 'path';import 'ext';import 'ext/sub.js';
            import '@s/p/x.js'; import m from 'ext/package.json' with {type:'json'};
            import type {T} from 'types-only';import 'ws';import 'not-installed';"#,
        ),
        ("node_modules/ext/package.json", r#"{"main":"lib.js"}"#),
        ("node_modules/ext/lib.js", "import 'indirect'"),
        ("node_modules/ext/sub.js", ""),
        ("node_modules/@s/p/x.js", ""),
        ("packages/ws/package.json", r#"{"main":"entry.js"}"#),
        ("packages/ws/entry.js", "import 'node:test';"),
    ]);
    std::os::unix::fs::symlink("../packages/ws", t.path().join("node_modules/ws")).unwrap();
    let graph = Graph::new(t.path(), ".", TSX, &["test/a.ts"]).unwrap();
    let paths = graph.closure("test/a.ts").unwrap().paths;
    assert!(!paths.iter().any(|p| p.contains("node_modules")));
    assert!(paths.contains(&"packages/ws/entry.js".into()));
    let p = graph.packages("test/a.ts").unwrap();
    assert_eq!(p.builtins, ["fs", "path", "test"]);
    assert_eq!(
        entries(&p.imports),
        [
            ("", "ext", false),
            ("", "@s/p", false),
            ("", "ext", true),
            ("test", "not-installed", false)
        ]
    );
}

#[test]
fn package_identity_comes_from_last_install_not_written_alias() {
    let t = tree(&[
        (
            "tsconfig.json",
            r#"{"compilerOptions":{"paths":{"vendored":["./vendor/node_modules/ext/index.js"]}}}"#,
        ),
        (
            "test/a.ts",
            r#"import 'vendored';import '../node_modules/@s/p/node_modules/q/index.js';
            import '../node_modules/.bin/tool.js'; import '../node_modules/ext/package.json';"#,
        ),
        ("vendor/node_modules/ext/index.js", ""),
        ("node_modules/@s/p/node_modules/q/index.js", ""),
        ("node_modules/.bin/tool.js", ""),
        ("node_modules/ext/package.json", "{}"),
    ]);
    let graph = Graph::new(t.path(), ".", TSX, &["test/a.ts"]).unwrap();
    let p = graph.packages("test/a.ts").unwrap();
    assert_eq!(p.builtins, ["module"]);
    assert_eq!(
        entries(&p.imports),
        [
            ("vendor", "ext", false),
            ("node_modules/@s/p", "q", false),
            ("", "ext", true)
        ]
    );
}

#[test]
fn runner_packages_deduplicate_across_preloads_not_tests() {
    let t = tree(&[
        ("test.ts", "import 'node:test'; import './helper.ts';"),
        ("helper.ts", "import 'deep';"),
        ("setup.ts", "import 'setup-pkg'; import 'node:assert'"),
        ("node_modules/setup-pkg/index.js", ""),
        ("node_modules/deep/index.js", ""),
    ]);
    let mut graph = Graph::new(
        t.path(),
        ".",
        &[
            "--import=tsx",
            "--import=./setup.ts",
            "--require=setup-pkg",
            "--loader=@s/p/x.js",
        ],
        &["test.ts"],
    )
    .unwrap();
    let env = graph.environment_packages();
    assert_eq!(env.builtins, ["assert"]);
    assert_eq!(
        entries(&env.imports),
        [
            ("", "setup-pkg", false),
            ("", "@s/p", false),
            ("", "tsx", false)
        ]
    );
    assert_eq!(entries(&env.runner), entries(&env.imports));
    assert_eq!(
        entries(&graph.packages("test.ts").unwrap().imports),
        [("", "deep", false)]
    );
    write(t.path(), "helper.ts", "import 'setup-pkg';");
    graph.invalidate(&[changed("helper.ts", Change::Change)]);
    assert_eq!(
        entries(&graph.packages("test.ts").unwrap().imports),
        [("", "setup-pkg", false)]
    );
}
