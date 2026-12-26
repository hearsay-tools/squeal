use super::*;

#[test]
fn surrogate_project() {
    if !repo().join("node_modules/vitest").exists() || !isolated("project::surrogate_project") {
        return;
    }
    let tmp = tempfile::tempdir().unwrap();
    let (root, cmd) = checkout(tmp.path(), true);
    fs::write(
        root.join("vitest.config.mjs"),
        r#"export default {test:{name:'proj\ud800'}}"#,
    )
    .unwrap();
    fs::write(
        root.join("a.test.mjs"),
        "import {test} from 'vitest'; test('passes',()=>{});",
    )
    .unwrap();
    let [ts, rs] = record(&root, &cmd);
    let name = &ts["projects"][0]["descriptor"]["project"];
    assert_eq!(to_string(name), r#""proj\ud800""#);
    assert_eq!(&ts["testFiles"][0]["project"], name);
    assert_eq!(&rs["testFiles"][0]["project"], name);
    assert_eq!(&rs["projects"][0]["descriptor"]["project"], name);
}

/// The mark of a project with a longer extension (row 032-700), or no result
/// of the run would have the daemon's key.
#[test]
fn longer_extensions() {
    if !repo().join("node_modules/vitest").exists() || !isolated("project::longer_extensions") {
        return;
    }
    for (extensions, mark) in [("'.web.mjs','.mjs'", true), ("'.mjs','.js'", false)] {
        let tmp = tempfile::tempdir().unwrap();
        let (root, cmd) = checkout(tmp.path(), true);
        fs::write(
            root.join("vitest.config.mjs"),
            format!("export default {{resolve:{{extensions:[{extensions}]}}}}"),
        )
        .unwrap();
        fs::write(
            root.join("a.test.mjs"),
            "import {test} from 'vitest'; test('passes',()=>{});",
        )
        .unwrap();
        let [ts, rs] = record(&root, &cmd)
            .map(|p| p["projects"][0]["descriptor"]["config"]["longerExtensions"].clone());
        assert_eq!(ts, rs);
        assert_eq!(!rs.is_null(), mark);
    }
}

/// The same for a project whose settings lead an import elsewhere (032-718).
#[test]
fn leads_imports() {
    if !repo().join("node_modules/vitest").exists() || !isolated("project::leads_imports") {
        return;
    }
    for (settings, mark) in [
        ("resolve:{tsconfigPaths:true}", true),
        ("plugins:[{name:'own',resolveId(){}}]", true),
        ("resolve:{alias:{cfg:'/x/src/mine.js'}}", true),
        (
            "resolve:{alias:{'@':'/x/src'}},plugins:[{name:'own'}]",
            false,
        ),
    ] {
        let tmp = tempfile::tempdir().unwrap();
        let (root, cmd) = checkout(tmp.path(), true);
        fs::write(
            root.join("vitest.config.mjs"),
            format!("export default {{{settings}}}"),
        )
        .unwrap();
        fs::write(
            root.join("a.test.mjs"),
            "import {test} from 'vitest'; test('passes',()=>{});",
        )
        .unwrap();
        let [ts, rs] = record(&root, &cmd)
            .map(|p| p["projects"][0]["descriptor"]["config"]["leadsImports"].clone());
        assert_eq!(ts, rs);
        assert_eq!(!rs.is_null(), mark, "{settings}");
    }
}

/// Row 032-788: a setup file that a worker evaluates again, marked as well.
#[test]
fn repeats_setup() {
    if !repo().join("node_modules/vitest").exists() || !isolated("project::repeats_setup") {
        return;
    }
    let setup = "setupFiles:['./setup.mjs']";
    for (options, mark) in [
        (format!("isolate:false,{setup}"), true),
        (setup.to_owned(), false),
        (format!("isolate:false,pool:'vmThreads',{setup}"), false),
    ] {
        let tmp = tempfile::tempdir().unwrap();
        let (root, cmd) = checkout(tmp.path(), true);
        fs::write(
            root.join("vitest.config.mjs"),
            format!("export default {{test:{{{options}}}}}"),
        )
        .unwrap();
        fs::write(root.join("setup.mjs"), "").unwrap();
        fs::write(
            root.join("a.test.mjs"),
            "import {test} from 'vitest'; test('passes',()=>{});",
        )
        .unwrap();
        let [ts, rs] = record(&root, &cmd)
            .map(|p| p["projects"][0]["descriptor"]["config"]["repeatsSetup"].clone());
        assert_eq!(ts, rs);
        assert_eq!(!rs.is_null(), mark, "{options}");
    }
}
