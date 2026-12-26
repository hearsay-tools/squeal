use super::*;

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_first_listing_owes_the_edit_the_other_runner_published_without_it() {
    let t = Scratch::new("owed-pytest-edit");
    t.write("squeal.config.json",r#"{"nodeTest":[{"name":"app","include":["a.test.mjs"]}],"pytest":[{"name":"py","include":["test_sample.py"]}],"baseline":{"onStart":"lookup-only"}}"#);
    t.write("test_sample.py", "def test_case(): assert False\n");
    let denial = t.0.join("fail-py-list");
    fs::write(&denial, "").unwrap();
    let mut e = machine(&t, Arc::default());
    until(|| {
        assert!(pump(&mut e, 0).is_none());
        e.control().ready && !e.failed_runners().is_empty()
    });
    let before = e.control().revision;
    t.write("test_sample.py", "def test_case(): assert True\n");
    e.reconcile();
    until(|| {
        assert!(pump(&mut e, 100).is_none());
        e.control().ready && e.control().revision > before && !e.failed_runners().is_empty()
    });
    fs::remove_file(denial).unwrap();
    let mut now = 100;
    let mut ran = vec![];
    until(|| {
        now += 100;
        if let Some(batch) = pump(&mut e, now) {
            for f in batch.files {
                assert_eq!(f.remote.as_deref(), Some("cmd:one"));
                ran.push(f.file.path);
            }
        }
        let c = e.control();
        c.ready && e.failed_runners().is_empty() && !c.running && !c.settling
    });
    assert_eq!(ran, ["test_sample.py"]);
    e.shutdown().unwrap();
}
