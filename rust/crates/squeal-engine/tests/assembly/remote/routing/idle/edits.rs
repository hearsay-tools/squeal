use super::*;

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_first_listing_owes_the_edit_the_other_runner_published_without_it() {
    first_listing(false, &["test_sample.py"], &["test_sample.py"]);
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_edit_that_wakes_a_failed_runner_runs_on_its_first_listing() {
    first_listing(true, &["test_sample.py"], &["test_sample.py"]);
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_repair_alone_does_not_run_the_first_listing() {
    first_listing(false, &[], &[]);
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_first_listing_owes_the_test_that_imports_an_edited_source() {
    first_listing(false, &["lib.py"], &["test_sample.py"]);
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn two_edits_accumulate_and_the_edited_test_goes_before_the_other_reader() {
    first_listing(
        false,
        &["conftest.py", "test_sample.py"],
        &["test_sample.py", "test_other.py"],
    );
}

fn first_listing(sleep: bool, edits: &[&str], expected: &[&str]) {
    let t = Scratch::new("owed-pytest-edit");
    t.write("squeal.config.json",r#"{"nodeTest":[{"name":"app","include":["a.test.mjs"]}],"pytest":[{"name":"py","include":["test_sample.py","test_other.py"]}],"baseline":{"onStart":"lookup-only"}}"#);
    t.write("conftest.py", "# shared\n");
    t.write("lib.py", "def f(): return True\n");
    t.write(
        "test_sample.py",
        "from lib import f\ndef test_case(): assert f()\n",
    );
    t.write("test_other.py", "def test_other(): assert True\n");
    let denial = t.0.join("fail-py-list");
    fs::write(&denial, "").unwrap();
    let clock = Arc::new(AtomicI64::new(0));
    let mut e = machine_with(
        &t,
        clock.clone(),
        object! {
            "files"=>array!["a.test.mjs","test_sample.py","test_other.py"],
            "mixedPython"=>true,"imports"=>true,"graph"=>object!{
                "lib.py"=>array!["test_sample.py"],
                "conftest.py"=>array!["test_sample.py","test_other.py"]
            }
        },
    );
    until(|| {
        assert!(pump(&mut e, 0).is_none());
        e.control().ready && !e.failed_runners().is_empty()
    });
    if sleep {
        clock.store(601, SeqCst);
        until_in(4, || operations(&t).contains("sleep"));
        fs::remove_file(&denial).unwrap();
    }
    for &path in edits {
        let before = e.control().revision;
        let body = fs::read_to_string(t.0.join("repo").join(path)).unwrap();
        t.write(path, &format!("{body}# edited\n"));
        e.reconcile();
        if !sleep {
            // Publish the edit with node:test alone. Only then let pytest list.
            until(|| {
                assert!(pump(&mut e, 100).is_none());
                e.control().ready && e.control().revision > before && !e.failed_runners().is_empty()
            });
        }
    }
    if !sleep {
        fs::remove_file(denial).unwrap();
    }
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
        c.ready && e.failed_runners().is_empty() && !c.running && e.unfinished().next().is_none()
    });
    assert_eq!(e.control().files, 3);
    assert_eq!(ran, expected);
    if sleep {
        assert_eq!(operations(&t), "acquire\nsleep\nwake\n");
    }
    e.shutdown().unwrap();
}
