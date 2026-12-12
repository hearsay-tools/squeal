use squeal_engine::{
    outcomes::*,
    revision::{self, *},
};
use squeal_json::{Value, array, object};
use squeal_keys::{files::ObjectFormat, volatile::TempRoots};
use squeal_store::repos::TestFileRef;
use std::{
    fs,
    path::{Path, PathBuf},
};

struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn report(file: &TestFileRef) -> Value {
    object! {
        "end" => "completed", "durationMs" => 1, "failure" => Value::Null,
        "completedFiles" => array![file.json()], "fileErrors" => array![],
        "results" => array![object!{
            "check" => object!{"kind"=>"test", "project"=>"", "testPath"=>file.path.as_str(), "fullName"=>"works"},
            "outcome"=>"pass", "durationMs"=>1, "errors"=>array![], "location"=>Value::Null
        }]
    }
}

#[test]
fn equal_key_after_a_revert_is_not_stability_evidence() {
    let root =
        Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("revert-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let root = Scratch(root);
    let mut disk = Disk::new(&root.0, ObjectFormat::Sha1, || 100).unwrap();
    let mut ledger = Ledger::default();
    let file = TestFileRef::new("", "test.js");
    let test = ledger.intern(b"test.js").unwrap();
    fs::write(root.0.join("test.js"), "run").unwrap();
    let helper = ledger.intern(b"helper").unwrap();
    let edit = |ledger: &mut Ledger, disk: &mut Disk<'_, _>, bytes| {
        fs::write(root.0.join("helper"), bytes).unwrap();
        let staged = ledger
            .stage(
                disk,
                revision::Batch {
                    trigger: Trigger::Watch,
                    created_at: 10,
                    candidates: vec![Candidate::file(test), Candidate::file(helper)],
                    head: HeadState {
                        head: None,
                        dirty: true,
                        unmerged: None,
                    },
                },
            )
            .unwrap();
        ledger.accept(staged).unwrap();
    };
    edit(&mut ledger, &mut disk, "one");
    let mut results = Outcomes::new("tree", TempRoots::new(&["/tmp"]));
    results
        .start(
            1,
            "run",
            &ledger,
            vec![Selection::new(file.clone(), "key", vec![test, helper])],
        )
        .unwrap();
    edit(&mut ledger, &mut disk, "two");
    edit(&mut ledger, &mut disk, "one");
    let reply = report(&file);
    let batch = results
        .finish(
            1,
            Completion::Report(&reply),
            &ledger,
            &mut disk,
            20,
            |_| Some(Current::local("key")),
        )
        .unwrap();
    assert_eq!(batch.files[0].decision, Decision::Unstable);
    assert!(batch.files[0].states.is_empty());
}
