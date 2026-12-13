use squeal_daemon::{self as daemon, hook_view::Owner};
#[path = "registration/fixture.rs"]
#[allow(dead_code)]
mod fixture;
use fixture::*;

const RED: &str = "import test from 'node:test';test('red',()=>{throw Error('fail')});";

#[test]
#[ignore = "requires paired Node executables"]
fn idle_proof_preserves_publication_and_does_not_run_a_miss() {
    let repo = Repo::live(RED, false);
    let (pool, _) = single_slot(&repo);
    let s = settings(&repo.root);
    let h = pool.start(s.clone()).unwrap();
    let owner = Owner::bind(&repo.scratch, &h, &s, h.incarnation()).unwrap();
    wait(|| h.last().is_ok_and(|o| o.ready));
    let submitted = repo.writer.stats().submitted;
    let cut = owner.published(end()).unwrap().unwrap();
    assert!(cut.evidence().fresh);
    assert!(!cut.evidence().files[0].current);
    assert_eq!(repo.writer.stats().submitted, submitted);
    h.retire(end()).unwrap();
}
