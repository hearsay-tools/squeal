//! 032-361 G5: which remote grants size the next remote backlog tier
//! (TS `lane.ts`: background runs or permitted named batches, not edits).
use super::{peer::peer, real::*, *};
use squeal_json::object;
use squeal_remote::lane::*;
use squeal_remote::settings::RemoteTier;

struct Entitled(bool);
impl Permits for Entitled {
    fn away(&self) {}
    fn back(&self, _: &RunRequest) -> Option<Option<usize>> {
        panic!("no local fallback in this control");
    }
    fn sizes_remote_grant(&self) -> bool {
        self.0
    }
}

fn promoted(env: &squeal_worktree::WorktreeEnv, id: &str, batch: bool) -> RunRequest {
    let mut run = RunRequest::new(
        object! {"background"=>false,"timeoutMs"=>15000,"runId"=>id},
        env.temp().join(id),
    );
    run.permits = Some(Arc::new(Entitled(batch)));
    run
}

#[test]
fn a_named_batch_grant_is_kept_and_an_ordinary_edit_does_not_overwrite_it() {
    let d = tempfile::tempdir().unwrap();
    let env = setup(d.path());
    let mut o = peer(
        &env,
        r#"
 if(m==='admit'){token=a[0].token;return reply({grant:fs.existsSync('three')?3:2})}
 "#,
    );
    o.config.lanes = vec![RemoteTier::Background, RemoteTier::Edit];
    let lane = Lane::new(o);
    let out = lane
        .run(&[file()], &promoted(&env, "batch-1", true))
        .unwrap();
    assert_eq!(out["remote"], "box", "{out}");
    assert_eq!(lane.remote_grant(), Some(2), "a permitted named batch");
    std::fs::write(env.home().join("three"), "").unwrap();
    let out = lane
        .run(&[file()], &promoted(&env, "edit-1", false))
        .unwrap();
    assert_eq!(out["remote"], "box", "{out}");
    assert_eq!(
        lane.remote_grant(),
        Some(2),
        "an ordinary edit does not size it"
    );
    lane.run(&[file()], &request(&env, "backlog-1")).unwrap();
    assert_eq!(lane.remote_grant(), Some(3), "a background run does");
    lane.close().unwrap();
}
