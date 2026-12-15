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
