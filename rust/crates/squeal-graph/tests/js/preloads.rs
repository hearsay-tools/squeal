use super::*;

#[test]
fn reference_keeps_preload_and_test_manifests_separate() {
    let root = fixture("reference");
    let file = "packages/demo/test/unit/title.test.ts";
    let graph = Graph::new(
        &root,
        "packages/demo",
        &["--import", "../../scripts/preload.mjs", "--import", "tsx"],
        &[file],
    )
    .unwrap();
    let c = graph.preload_closure();
    assert!(c.complete);
    assert_eq!(
        c.paths,
        [
            "package.json",
            "packages/demo/package.json",
            "scripts/lib/marker.mjs",
            "scripts/preload.mjs"
        ]
    );
    assert_eq!(
        graph.closure(file).unwrap().paths,
        [
            "package.json",
            "packages/demo/package.json",
            "packages/demo/src/title.ts",
            file,
            "packages/util/package.json",
            "packages/util/src/index.ts"
        ]
    );
}

#[test]
fn workspace_preload_resolves_from_cwd() {
    let root = fixture("monorepo");
    let file = "packages/app/test/extends.test.ts";
    let graph = Graph::new(
        &root,
        "packages/app",
        &["--import=@mono/setup", "--import=tsx"],
        &[file],
    )
    .unwrap();
    assert!(graph.notes().is_empty());
    assert_eq!(
        graph.affected(&["packages/setup/helper.mjs"]).transitive,
        [file]
    );
    assert!(
        graph
            .preload_closure()
            .paths
            .contains(&"packages/setup/index.mjs".into())
    );
    assert!(
        graph
            .environment_packages()
            .runner
            .iter()
            .all(|p| p.name == "tsx")
    );
}

#[test]
fn loader_options_missing_preload_and_transitive_hook_warning() {
    use squeal_graph::js::{INPUTS_HINT, read_loader_chain};
    let t = tree(&[
        ("app/a.js", ""),
        ("app/setup.mjs", "import './hook.mjs'"),
        ("app/hook.mjs", "import 'module'; import './setup.mjs'"),
        (
            "node_modules/external/package.json",
            r#"{"main":"entry.js"}"#,
        ),
        ("node_modules/external/entry.js", ""),
    ]);
    let argv = [
        "--conditions",
        "custom",
        "-C=tsx",
        "--import=tsx/esm",
        "--import=./setup.mjs",
        "-r",
        "external",
        "--experimental-loader",
        "@s/loader/index.js",
        "--import",
        "./absent.mjs",
        "--require",
    ];
    let chain = read_loader_chain(&argv);
    assert!(chain.tsx);
    assert_eq!(chain.conditions, ["custom", "tsx"]);
    assert_eq!(chain.preloads.len(), 3);
    assert!(chain.preloads[1].require);
    assert!(!chain.preloads[1].path);
    let graph = Graph::new(t.path(), "app", &argv, &["app/a.js"]).unwrap();
    let notes = graph.notes();
    assert_eq!(notes.len(), 3);
    assert!(notes[0].contains("unrecognized loader \"@s/loader/index.js\""));
    assert!(notes[1].contains("unrecognized loader \"external\""));
    assert!(
        notes[2].contains("preload \"app/setup.mjs\" imports node:module through \"app/hook.mjs\"")
    );
    assert!(notes[2].contains(INPUTS_HINT));
    let c = graph.preload_closure();
    assert!(!c.complete);
    assert_eq!(c.incomplete, ["preload \"./absent.mjs\" does not resolve"]);
    assert!(c.paths.contains(&"app/absent.mjs".into()));
    assert!(!c.paths.iter().any(|p| p.contains("node_modules")));
    let env = graph.environment_packages();
    assert_eq!(env.builtins, ["module"]);
    assert_eq!(
        env.runner
            .iter()
            .map(|p| (p.from.as_str(), p.name.as_str().unwrap()))
            .collect::<Vec<_>>(),
        [("app", "external"), ("app", "@s/loader"), ("app", "tsx")]
    );
    assert_eq!(graph.affected(&["app/absent.mjs"]).transitive, ["app/a.js"]);
}

#[test]
fn path_loader_falls_back_to_node_and_unknown_fingerprint() {
    let t = tree(&[("a.js", "")]);
    let graph = Graph::new(t.path(), ".", &["--loader=./hook.js"], &["a.js"]).unwrap();
    assert_eq!(graph.environment_packages().builtins, ["module"]);
    assert_eq!(
        graph.notes(),
        [
            "node-test: unrecognized loader \"./hook.js\" in argv or NODE_OPTIONS; resolving with Node's own rules"
        ]
    );
}

#[test]
fn file_url_preload_decodes_the_path() {
    let t = tree(&[
        ("a.ts", ""),
        ("dir/setup file.mjs", "import './marker.mjs';"),
        ("dir/marker.mjs", ""),
    ]);
    let url = format!(
        "file://{}/dir/setup%20file.mjs",
        t.path().canonicalize().unwrap().display()
    );
    let graph = Graph::new(t.path(), ".", &["--import", &url], &["a.ts"]).unwrap();
    let c = graph.preload_closure();
    assert!(c.complete, "{c:?}");
    assert_eq!(c.paths, ["dir/marker.mjs", "dir/setup file.mjs"]);
}
