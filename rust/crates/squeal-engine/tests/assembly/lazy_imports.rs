//! 032-1031: an `import()` with a plain name is an input as any other. An edit
//! withdraws the tests that it reaches, not each test with such an import.
use super::*;

/// Each test reaches `routes.mjs`, which can load `page.mjs`. Only `a` can load
/// `own.mjs`. No test ever does.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_edit_withdraws_only_what_it_reaches_beside_lazy_imports() {
    let t = Scratch::new("lazy");
    t.write(
        "routes.mjs",
        "export default 1;export const page=()=>import('./page.mjs');",
    );
    for name in ["page", "own", "plain"] {
        t.write(&format!("{name}.mjs"), "export default 1;");
    }
    for name in ["a", "b", "c", "d", "e", "f", "g", "h"] {
        let own = match name {
            "a" => "export const own=()=>import('./own.mjs');",
            "b" => "import './plain.mjs';",
            _ => "",
        };
        t.write(
            &format!("{name}.test.mjs"),
            &format!("import './routes.mjs';{own}"),
        );
    }
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    let ready = |e: &mut WorktreeEngine| {
        until(|| {
            pump(e, 0);
            e.control().ready
        })
    };
    ready(&mut e);
    assert_eq!(e.status().files.len(), 8);
    let mut after = |module: &str, n: u8| {
        t.write(module, &format!("export default 2;//{n}"));
        assert!(!e.confirm_inputs(1000).unwrap());
        let files = e.pending_withdrawal();
        let files = files.map(|f| f.into_iter().map(|f| f.path).collect::<Vec<_>>());
        ready(&mut e);
        files
    };
    assert_eq!(after("plain.mjs", 1).unwrap(), ["b.test.mjs"]);
    // What a test only may load is an input too.
    assert_eq!(after("own.mjs", 2).unwrap(), ["a.test.mjs"]);
    // It reaches more than a quarter of them.
    assert_eq!(after("page.mjs", 3), None);
    assert_eq!(after("plain.mjs", 4).unwrap(), ["b.test.mjs"]);
    e.shutdown().unwrap();
}
