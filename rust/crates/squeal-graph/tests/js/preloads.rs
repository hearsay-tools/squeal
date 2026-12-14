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
