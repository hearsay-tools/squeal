use super::scratch;
use squeal_json::{Object, parse};
use squeal_remote::{
    connect::{repository_tree_dir, slot_tree_dir},
    provider::*,
    providers::{
        command::{CommandProvider, parse_acquired},
        ssh::SshProvider,
    },
};
use squeal_worktree::WorktreeEnv;
use std::{fs, sync::atomic::AtomicBool};
fn request(env: &WorktreeEnv) -> MachineRequest<'_> {
    MachineRequest {
        env,
        repository_key: "r",
        worktree_id: "one",
        common_dir: env.root(),
        remote_urls: &[],
        node_version: "v26.13.0",
        log: std::sync::Arc::new(|_| {}),
        claimed: None,
        pool: None,
        slot_index: None,
        cancelled: None,
    }
}
fn config(s: &str) -> Object {
    parse(s).unwrap().as_object().unwrap().clone()
}
#[test]
fn static_machine_preserves_slot_flags_and_reattaches() {
    let tmp = tempfile::tempdir().unwrap();
    let env = scratch(tmp.path());
    let mut r = request(&env);
    let c = config(r#"{"target":"box","args":["-p","123"],"node":"n","cache":"c"}"#);
    assert!(SshProvider.acquire(&r, &c).unwrap().places().tree.is_none());
    r.slot_index = Some(4);
    let m = SshProvider.acquire(&r, &c).unwrap();
    assert_eq!(m.places().tree, Some(slot_tree_dir("c", "r", 4)));
    let mut again = SshProvider.reattach(&record_of(&*m, &r, 1, None), &Object::new(), &env);
    assert_eq!(again.ssh(), m.ssh());
    assert_eq!(again.id(), "box");
    assert_eq!(again.places(), m.places());
    assert_eq!(again.capabilities(), STATIC_CAPABILITIES);
    again.wake(None).unwrap();
    again.sleep().unwrap();
    again.release(ReleaseReason::Unused, None).unwrap();
}
#[test]
fn command_state_survives_claim_and_release() {
    let tmp = tempfile::tempdir().unwrap();
    let env = scratch(tmp.path());
    let mut r = request(&env);
    fs::write(tmp.path().join("hook"),r#"echo "$1 $SQUEAL_WORKTREE_ID $SQUEAL_MACHINE_ID $SQUEAL_MACHINE_STATE $SQUEAL_RELEASE_REASON" >> calls
if [ "$1" = acquire ]; then
 echo booting
 echo '{"v":1,"id":"box","destination":"dev@box","sshArgs":["-i","my key"],"sleepOnIdle":true,"ephemeralHostKey":true,"hasGitRepository":true,"cache":"override","state":{"x":1}}'
fi"#).unwrap();
    let c = config(
        r#"{"node":"n","cache":"c","acquire":["/bin/sh","hook","acquire"],"sleep":["/bin/sh","hook","sleep"],"release":["/bin/sh","hook","release"],"wake":["/bin/sh","hook","wake"]}"#,
    );
    let mut first = CommandProvider.acquire(&r, &c).unwrap();
    assert_eq!(first.id(), "cmd:box");
    assert_eq!(first.ssh().args, ["-i", "my key"]);
    assert_eq!(
        first.places().tree,
        Some(repository_tree_dir("override", "r"))
    );
    assert!(first.capabilities().ephemeral_host_key && first.capabilities().has_git_repository);
    first.sleep().unwrap();
    let record = record_of(&*first, &r, 1, None);
    r.claimed = Some(&record);
    r.worktree_id = "two";
    let again = CommandProvider.acquire(&r, &c).unwrap();
    assert_eq!(again.state(), first.state());
    CommandProvider
        .reattach(&record, &c, &env)
        .release(ReleaseReason::WorktreeRemoved, None)
        .unwrap();
    assert_eq!(
        fs::read_to_string(tmp.path().join("calls")).unwrap(),
        "acquire one   \nsleep one box {\"x\":1} \nwake two box {\"x\":1} \nrelease one box {\"x\":1} worktree-removed\n"
    );
}
#[test]
fn rejects_invalid_answers() {
    for answer in [
        "no JSON",
        r#"{"v":2}"#,
        r#"{"v":1,"id":"x","destination":"-x"}"#,
        r#"{"v":1,"id":"x","destination":"x","sleepOnIdle":0}"#,
    ] {
        assert!(parse_acquired(answer).is_err());
    }
}
#[test]
fn hook_failure_timeout_and_abort() {
    let tmp = tempfile::tempdir().unwrap();
    let env = scratch(tmp.path());
    let mut r = request(&env);
    let c = config(
        r#"{"node":"n","cache":"c","timeoutMs":200,"acquire":["/bin/sh","-c","echo first >&2; echo last >&2; exit 3"]}"#,
    );
    assert!(
        CommandProvider
            .acquire(&r, &c)
            .err()
            .unwrap()
            .to_string()
            .ends_with("exited with code 3: last")
    );
    let c = config(
        r#"{"node":"n","cache":"c","timeoutMs":200,"acquire":["/bin/sh","-c","(sleep 20) & wait"]}"#,
    );
    assert!(
        CommandProvider
            .acquire(&r, &c)
            .err()
            .unwrap()
            .to_string()
            .contains("within 200 ms")
    );
    let c = config(r#"{"node":"n","cache":"c","acquire":["/bin/sh","-c","touch spawned"]}"#);
    let cancel = AtomicBool::new(true);
    r.cancelled = Some(&cancel);
    assert!(
        CommandProvider
            .acquire(&r, &c)
            .err()
            .unwrap()
            .to_string()
            .contains("aborted")
    );
    assert!(!tmp.path().join("spawned").exists());
}
#[test]
fn failed_wake_is_not_proof_of_removal_and_unusable_reattach_fails_every_call() {
    let tmp = tempfile::tempdir().unwrap();
    let env = scratch(tmp.path());
    let r = request(&env);
    let c = config(
        r#"{"node":"n","cache":"c","acquire":["/bin/echo","{\"v\":1,\"id\":\"id\",\"destination\":\"box\"}"],"wake":["/bin/sh","-c","echo missing >&2; exit 1"]}"#,
    );
    let mut machine = CommandProvider.acquire(&r, &c).unwrap();
    assert!(machine.places().tree.is_none());
    let err = machine.wake(None).unwrap_err();
    assert!(!err.is::<MachineGone>());
    assert!(err.to_string().ends_with("code 1: missing"));
    let rec = record_of(&*machine, &r, 1, None);
    let mut bad = squeal_remote::providers::bootstrap::unusable("kind", &rec, "missing record");
    assert_eq!(bad.id(), "cmd:id");
    assert_eq!(bad.ssh().destination, "box");
    assert!(bad.wake(None).is_err());
    assert!(bad.sleep().is_err());
    assert!(bad.release(ReleaseReason::Unused, None).is_err());
}
#[test]
fn hook_json_input_and_bounded_stderr_tail() {
    use squeal_remote::providers::hook::{HookRun, run_hook};
    let tmp = tempfile::tempdir().unwrap();
    let env = scratch(tmp.path());
    let run = |script: &str| {
        run_hook(HookRun {
            name: "test",
            argv: &["/bin/sh".into(), "-c".into(), script.into()],
            env: &env,
            vars: &Default::default(),
            timeout_ms: 2000,
            cancelled: None,
            stdin: br#"{"state":null}"#,
        })
    };
    assert_eq!(run("cat").unwrap(), r#"{"state":null}"#);
    let error = run("printf 'prefix%04005d' 0 >&2; exit 1").unwrap_err();
    assert!(!error.contains("prefix"));
    assert!(error.ends_with(&"0".repeat(4000)));
}
#[test]
fn timed_out_hook_keeps_its_last_diagnostic() {
    let tmp = tempfile::tempdir().unwrap();
    let env = scratch(tmp.path());
    let r = request(&env);
    let c = config(
        r#"{"node":"n","cache":"c","timeoutMs":300,"acquire":["/bin/sh","-c","echo 'waiting for vm' >&2; exec sleep 15"]}"#,
    );
    assert!(
        CommandProvider
            .acquire(&r, &c)
            .err()
            .unwrap()
            .to_string()
            .ends_with("within 300 ms: waiting for vm")
    );
}
