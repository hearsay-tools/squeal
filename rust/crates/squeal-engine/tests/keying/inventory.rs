use super::*;

#[test]
fn closure_is_the_view_list_not_the_stability_union() {
    let mut t = Fixture::new();
    t.write("setup", "shared");
    t.environments[0]
        .runner
        .files
        .extend(["setup".into(), "env/".into()]);
    t.write("data.txt", "declared");
    t.policy.insert("inputs", array!["*.txt"]);
    t.policy.insert(
        "runtimeFiles",
        array![object! {"tests"=>array!["a"],"project"=>"app","paths"=>array!["runtime"]}],
    );
    t.add(
        "a",
        &[
            "z",
            "./",
            "\u{e000}",
            "😀",
            "a",
            "dir/",
            "node_modules/x",
            ".git",
            "./z",
        ],
    );
    t.pass();
    let index = t.index();
    let key = index.get(&t.ledger, &file("a")).unwrap();
    for name in ["setup", "bun.lock", "runtime"] {
        assert!(key.inputs.contains(&t.id(name)));
    }
    assert!(key.listings.iter().any(|(id, _)| *id == Some(t.id("env"))));
    assert_eq!(
        key.closure_paths(&t.ledger).unwrap(),
        ["./", ".git", "a", "data.txt", "dir/", "z", "😀", "\u{e000}"]
    );
}
