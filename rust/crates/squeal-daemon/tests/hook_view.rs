use squeal_daemon::{self as daemon, hook_view::Owner};
#[path = "registration/fixture.rs"]
#[allow(dead_code)]
mod fixture;
use fixture::*;

#[test]
#[ignore = "requires paired Node executables"]
fn pending_inspection_cannot_claim_current() {
    let repo = Repo::live(BLOCK, true);
    let (pool, _) = single_slot(&repo);
    let s = settings(&repo.root);
    let h = pool.start(s.clone()).unwrap();
    let mut wrong = s.clone();
    wrong.env.insert("X".into(), "one".into());
    assert!(Owner::bind(&repo.scratch, &h, &wrong, h.incarnation()).is_err());
    assert!(Owner::bind(&repo.scratch, &h, &s, "prior").is_err());
    let owner = Owner::bind(&repo.scratch, &h, &s, h.incarnation()).unwrap();
    assert_eq!(owner.environment().temp(), h.temp());
    wait(|| h.temp().join("starts").exists());
    let pending = owner.inspect(end()).unwrap();
    assert!(!pending.fresh && !pending.files[0].current);
    assert!(matches!(
        pending.files[0].phase,
        Some(squeal_scheduler::Phase::Running(_))
    ));
    std::fs::write(h.temp().join("go"), "").unwrap();
    h.retire(end()).unwrap();
}
