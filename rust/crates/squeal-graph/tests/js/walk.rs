use super::*;
use squeal_keys::digest::sha1_hex;

#[test]
fn walk_omits_leaves_and_absences_and_prefers_static() {
    let file = "test/a.mjs";
    let source = "import '../x.mjs';import '../data.json' with {type:'json'}; import('../x.mjs'); import('../d.mjs');import('../gone.mjs')";
    let t = tree(&[
        (file, source),
        ("x.mjs", "export {y} from './y.mjs'"),
        ("data.json", "{}"),
        ("d.mjs", ""),
        ("y.mjs", "export const y = 2"),
    ]);
    let mut graph = Graph::new(t.path(), ".", &[], &[file]).unwrap();
    let walk = graph.imports_of(file);
    assert_eq!(
        walk.iter().map(|w| w.path.as_str()).collect::<Vec<_>>(),
        ["d.mjs", file, "x.mjs", "y.mjs"]
    );
    assert_eq!(walk[1].sha1, sha1_hex(&[source.as_bytes()]));
    assert_eq!(walk[1].static_paths, ["data.json", "x.mjs"]);
    assert_eq!(walk[1].dynamic, ["d.mjs"]);
    assert_eq!(walk[2].static_paths, ["y.mjs"]);
    assert_eq!(graph.affected(&["gone.mjs"]).direct, [file]);
    write(t.path(), "x.mjs", "export const x = 1;");
    graph.invalidate(&[changed("x.mjs", Change::Change)]);
    let walk = graph.imports_of(file);
    assert_eq!(walk.len(), 3);
    assert_eq!(walk[2].sha1, sha1_hex(&[b"export const x = 1;"]));
    assert!(walk[2].static_paths.is_empty());
}

#[test]
fn globs_match_one_directory_and_escape_regex_syntax() {
    let t = tree(&[
        (
            "a.ts",
            r#"import(`./p/a+${x}-${y}.js`); import(`./${dir}/miss.js`); import(`pkg/${p}`);"#,
        ),
        ("p/a+1-2.js", ""),
        ("p/a+3-4.tsx", ""),
        ("p/a+5-6.ts", ""),
        ("p/a12.js", ""),
        ("p/sub/a+1-2.js", ""),
    ]);
    let graph = Graph::new(t.path(), ".", TSX, &["a.ts"]).unwrap();
    let c = graph.closure("a.ts").unwrap();
    assert!(!c.complete);
    assert_eq!(
        c.incomplete,
        [
            "import(`./*/miss.js`) in a.ts has no static glob",
            "import(`pkg/*`) in a.ts has no static glob"
        ]
    );
    assert_eq!(
        graph.imports_of("a.ts")[0].dynamic,
        ["p/a+1-2.js", "p/a+3-4.tsx", "p/a+5-6.ts"]
    );
    assert_eq!(graph.packages("a.ts").unwrap().builtins, ["module"]);
}

#[test]
fn incomplete_closures_sort_reasons_but_retain_listing_order() {
    let t = tree(&[
        ("a.ts", "import './bad.ts'; import(x)"),
        ("bad.ts", "import {"),
        ("b.ts", "import './a.ts';"),
        ("ok.ts", ""),
    ]);
    let graph = Graph::new(t.path(), ".", TSX, &["b.ts", "ok.ts", "a.ts"]).unwrap();
    let bad = graph.incomplete_closures();
    assert_eq!(bad.len(), 2);
    assert_eq!(bad[0].0, "b.ts");
    assert_eq!(bad[1].0, "a.ts");
    assert_eq!(bad[0].1, bad[1].1);
    assert_eq!(
        bad[0].1,
        [
            "bad.ts does not parse as a module: Parse error bad.ts:1:9",
            "import() with a computed specifier at a.ts:1:20"
        ]
    );
    assert!(graph.closure("ok.ts").unwrap().complete);
}

#[test]
fn computed_commonjs_fixture_has_exact_reason_and_unknown_package() {
    let file = "packages/legacy/test/computed.test.ts";
    let graph = Graph::new(fixture("monorepo"), "packages/legacy", TSX, &[file]).unwrap();
    assert_eq!(
        graph.closure(file).unwrap().incomplete,
        ["require() with a computed specifier at packages/legacy/test/computed.test.ts:7:16"]
    );
    assert_eq!(
        graph.packages(file).unwrap().builtins,
        ["assert", "module", "test"]
    );
}

#[test]
fn commonjs_directory_main_and_node_extensions() {
    let t = tree(&[
        ("a.cjs", "require('./dir'); require('./x')"),
        ("dir/package.json", r#"{"main":"entry.js"}"#),
        ("dir/entry.js", ""),
        ("x.js", ""),
        ("x.ts", ""),
    ]);
    let graph = Graph::new(t.path(), ".", &[], &["a.cjs"]).unwrap();
    assert_eq!(
        graph.closure("a.cjs").unwrap().paths,
        ["a.cjs", "dir/entry.js", "dir/package.json", "x.js"]
    );
}
