use super::*;

fn changed_input(edit: impl FnOnce(&Path)) {
    let (_tmp, s) = fixture();
    fs::write(s.root.join("squeal.config.json"),r#"{"pytest":[{"name":"py","include":["test_sample.py"]}],"baseline":{"onStart":"lookup-then-run-missing"},"testCommand":{"denyWhenCurrent":true}}"#).unwrap();
    fs::write(
        s.root.join("test_sample.py"),
        "import colorsys\ndef test_sample(): assert hasattr(colorsys,'rgb_to_hsv')\n",
    )
    .unwrap();
    let (d, id) = register_native(s);
    let pass = settled(&d, &id, 0);
    let g = consumer(&d, "proof");
    edit(&d.root);
    assert!(matches!(before(&d, &id, "proof", &g), Answer::Silent));
    assert_ne!(pass, settled(&d, &id, 1));
    d.shutdown();
}
#[test]
fn added_conftest() {
    changed_input(|root| {
        fs::write(
            root.join("conftest.py"),
            "import pytest\n@pytest.fixture(autouse=True)\ndef broken(): assert False\n",
        )
        .unwrap()
    });
}
#[test]
fn added_shadow() {
    changed_input(|root| fs::write(root.join("colorsys.py"), "# shadows stdlib\n").unwrap());
}
