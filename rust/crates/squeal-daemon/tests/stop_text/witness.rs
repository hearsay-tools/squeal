use super::*;
use squeal_daemon::results;
use squeal_engine::{
    assembly::PendingRun,
    outcomes::{Completion as Completed, Current, Outcomes, Selection},
    revision::{Batch, Candidate, Disk, HeadState, Ledger, Trigger},
};
use squeal_json::{Value, array, object};
use squeal_keys::files::ObjectFormat;
use squeal_store::repos::TestFileRef;

// Real per-file result witnesses at 1. No engine tracks the later edit.
pub(super) fn failures(n: usize) -> Rig {
    let r = Rig::new();
    let root = r.env.root();
    fs::write(
        root.join("squeal.config.json"),
        CHECKS.replace(
            "\"maxHolds\":2",
            r#""maxHolds":2,"blockOnKnownFailures":true,"requireFullSuite":true"#,
        ),
    )
    .unwrap();
    let mut disk = Disk::new(root, ObjectFormat::Sha1, || 4_000_000_000_000).unwrap();
    let mut ledger = Ledger::default();
    let mut out = Outcomes::new(
        &r.pin.key().identity().worktree_id,
        TempRoots::new(&["/tmp"]),
    );
    let mut files = vec![];
    let mut candidates = vec![];
    let mut results = vec![];
    let mut completed = vec![];
    for path in ["a", "b"] {
        let file = TestFileRef::new("app", path);
        let input = ledger.intern(path.as_bytes()).unwrap();
        fs::write(root.join(path), "original").unwrap();
        candidates.push(Candidate::file(input));
        completed.push(file.json());
        files.push(Selection::new(file, "K", vec![input]));
        for i in 0..n {
            results.push(object! {
                "check"=>object!{"kind"=>"test","project"=>"app","testPath"=>path,"fullName"=>format!("red{i}")},
                "outcome"=>"fail","durationMs"=>1,"location"=>Value::Null,
                "errors"=>array![object!{"name"=>"Error","message"=>"bad","stack"=>"broken","location"=>Value::Null,"diff"=>Value::Null}]
            });
        }
    }
    let staged = ledger
        .stage(
            &mut disk,
            Batch {
                trigger: Trigger::Watch,
                created_at: 5,
                head: HeadState {
                    head: None,
                    dirty: true,
                    unmerged: None,
                },
                candidates,
            },
        )
        .unwrap();
    ledger.accept(staged).unwrap();
    out.start(1, "run", &ledger, files).unwrap();
    let reply = object! {"end"=>"completed","durationMs"=>1,"failure"=>Value::Null,"completedFiles"=>completed,"fileErrors"=>array![],"results"=>results};
    let batch = out
        .finish(1, Completed::Report(&reply), &ledger, &mut disk, 25, |_| {
            Some(Current::local("K"))
        })
        .unwrap();
    let captured = results::Captured::try_from(PendingRun {
        batch,
        started_at: 10,
        log_dir: root,
    })
    .unwrap();
    write(
        &r.writers,
        StoreKind::Main,
        Job::new("root", Priority::Edit, move |tx| {
            results::apply(tx, &captured)?;
            Ok(())
        }),
    );
    r.sql(
        StoreKind::Main,
        "INSERT INTO revisions VALUES('@id',2,45,NULL,0,'watch','[]');
        UPDATE main.test_file_keys SET pending=NULL;
        UPDATE meta SET value='2' WHERE key='refined.@id'",
    );
    fs::write(root.join("a"), "unwatched").unwrap();
    r
}
