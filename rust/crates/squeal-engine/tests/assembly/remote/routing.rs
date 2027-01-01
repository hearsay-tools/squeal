use super::*;
use squeal_json::{Value, to_string};
use std::os::unix::fs::PermissionsExt;

fn script(path: &std::path::Path, body: &str) {
    fs::write(path, format!("#!/bin/sh\n{body}\n")).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}
fn lane(target: &str, loss: &str) -> Value {
    object! {"target"=>target,"runners"=>"all","planning"=>"remote","whenLost"=>loss,"lanes"=>"all","environmentMode"=>"remote-key","diskCheck"=>object!{"enabled"=>false}}
}
fn setup(t: &Scratch, entry: Value, peer: Value) -> WorktreeEngine {
    with_capacity(t, entry, peer, None)
}
fn with_capacity(
    t: &Scratch,
    entry: Value,
    peer: Value,
    seat: Option<&squeal_scheduler::capacity::Admission>,
) -> WorktreeEngine {
    configured(t, entry, peer, seat, t.reg())
}
fn configured(
    t: &Scratch,
    entry: Value,
    peer: Value,
    seat: Option<&squeal_scheduler::capacity::Admission>,
    reg: Registration,
) -> WorktreeEngine {
    let home = &t.0;
    let config = home.join(".config/squeal");
    fs::create_dir_all(&config).unwrap();
    let named = |target| {
        let Value::Object(mut v) = lane(target, "not-run") else {
            unreachable!()
        };
        v.insert("maxLeases", 1);
        if target != "box"
            && let Some(tier) = peer.get("tier")
        {
            v.insert("lanes", array![tier.clone()]);
        }
        Value::Object(v)
    };
    let pools = object! {"repositories"=>object!{home.join("repo").to_str().unwrap()=>entry},"pools"=>object!{"a"=>named("down"),"b"=>named("box"),"c"=>named("refused")}};
    fs::write(config.join("pools.json"), to_string(&pools)).unwrap();
    with_peer(t, peer, seat, reg, |_| {})
}
fn with_peer(
    t: &Scratch,
    peer: Value,
    seat: Option<&squeal_scheduler::capacity::Admission>,
    reg: Registration,
    configure: impl FnOnce(&mut squeal_remote::daemon_lane::DaemonOptions),
) -> WorktreeEngine {
    seeded_peer(t, peer, seat, reg, Seed::default(), configure)
}
fn seeded_peer(
    t: &Scratch,
    peer: Value,
    seat: Option<&squeal_scheduler::capacity::Admission>,
    mut reg: Registration,
    seed: Seed,
    configure: impl FnOnce(&mut squeal_remote::daemon_lane::DaemonOptions),
) -> WorktreeEngine {
    let home = &t.0;
    fs::write(home.join("peer.cjs"), include_str!("peer.cjs")).unwrap();
    fs::write(home.join("peer.json"), to_string(&peer)).unwrap();
    let ssh = home.join("ssh");
    script(
        &ssh,
        r#"cd "$HOME" || exit 1
for cmd; do :; done
echo ssh >> ssh-tries
while [ -f hold-ssh ]; do /bin/sleep 0.02; done
if [ -f no-ssh ]; then echo 'Connection refused' >&2; exit 255; fi
if [ -f no-node ]; then echo 'node: not found' >&2; exit 127; fi
case "$cmd" in
 *' runner-host '*)
   if [ -f no-runner ]; then exit 1; fi
   if [ -x ./delay ]; then ./delay | node peer.cjs; else exec node peer.cjs; fi;;
 *) PATH="$PATH:/bin:/usr/bin" exec sh -c "$cmd";;
esac"#,
    );
    let probe = home.join("probe");
    let env = &reg.env;
    script(
        &probe,
        &format!(
            r#"if [ "$4" = "$HOME/repo" ] && [ "$3" = runner-host ]; then
 echo "$5" >> "$HOME/local"
 if [ -f "$HOME/block" ]; then echo $$ > "$HOME/pid"; exec /bin/sleep 8; fi
 if [ -f "$HOME/local-peer" ]; then cd "$HOME" && exec node peer.cjs; fi
fi
exec '{}' "$@""#,
            env.session_node().unwrap().display()
        ),
    );
    let mut vars = env.vars().clone();
    vars.insert("XDG_RUNTIME_DIR".into(), home.as_os_str().into());
    reg.env = WorktreeEnv::new(
        env.root().into(),
        env.temp().into(),
        env.home().into(),
        env.git().into(),
        Some(probe),
        vars,
    )
    .unwrap();
    let mut e = WorktreeEngine::start(reg, seed, 0).unwrap();
    if let Some(seat) = seat {
        e.remote_capacity(seat.handoff());
    }
    let fail_pass = home.join("fail-pass");
    let refuse_pass = home.join("refuse-pass");
    e.configure_remote(|o| {
        o.log = Arc::new(|l| eprintln!("{l}"));
        o.start_host = Arc::new(move |mut opts| {
            let dest = &opts.launch.target.destination;
            if dest == "refused" || refuse_pass.exists() {
                return Err(squeal_remote::connect::Error::RemoteRefusal(
                    "refused".into(),
                ));
            }
            if dest == "down" || fail_pass.exists() {
                return Err("offline".into());
            }
            opts.launch.target.ssh = Some(ssh.clone());
            squeal_remote::connect::start_remote_host(opts)
        });
        configure(o);
    })
    .unwrap();
    e
}
fn single() -> Value {
    object! {"files"=>array!["a.test.mjs"]}
}
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn wait_stack_probes_before_binding() {
    for start in ["on-demand", "eager"] {
        let t = Scratch::new(start);
        let mut e = setup(
            &t,
            object! {"stack"=>array!["a","b"],"whenFull"=>"wait","start"=>start},
            single(),
        );
        let r = e.remote().unwrap();
        r.wake();
        assert!(r.summary().contains("pool b:"), "{}", r.summary());
        assert_eq!(result(&mut e, 0).files[0].remote.as_deref(), Some("box"));
        assert_eq!(slots(&t), 1);
        e.shutdown().unwrap();
        assert_eq!(slots(&t), 0);
    }
}
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn lazy_local_opens_only_for_fallback() {
    for target in ["box", "down"] {
        let t = Scratch::new(target);
        let Value::Object(mut entry) =
            lane(target, if target == "down" { "local" } else { "not-run" })
        else {
            unreachable!()
        };
        entry.insert("start", "on-demand");
        entry.insert("listWhenDormant", false);
        let mut e = setup(&t, entry.into(), single());
        assert!(e.remote().unwrap().dormant());
        assert!(!t.0.join("local").exists());
        e.wake_remote(true).unwrap();
        let b = result(&mut e, 0);
        assert_eq!(b.files[0].decision, Decision::Accepted, "{b:?}");
        let starts = fs::read_to_string(t.0.join("local")).unwrap_or_default();
        assert_eq!(starts.lines().count(), usize::from(target == "down"));
        e.shutdown().unwrap();
    }
}

fn slots(t: &Scratch) -> usize {
    let machines = squeal_remote::registry::read_machines_at(&squeal_remote::prune::registry_path(
        &t.reg().env,
    ));
    assert!(machines.problem.is_none());
    machines
        .machines
        .iter()
        .filter(|m| squeal_remote::lease::slot::is_slot(m))
        .count()
}
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn wait_stack_refusal_does_not_spill() {
    let t = Scratch::new("refusal");
    let e = setup(
        &t,
        object! {"stack"=>array!["c","b"],"whenFull"=>"wait","start"=>"on-demand"},
        single(),
    );
    let r = e.remote().unwrap();
    r.wake();
    assert!(
        r.summary().contains("pool c:") && r.summary().contains("refused"),
        "{}",
        r.summary()
    );
    assert!(!t.0.join("calls").exists());
    e.shutdown().unwrap();
    assert_eq!(slots(&t), 0);
}
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn vitest_group_owns_a_different_host() {
    vitest_pass("suite", "group:suite:vitest", false)
}
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn vitest_slow_pass_closes_even_on_cancel() {
    vitest_pass("slow", "slow:vitest", true)
}
fn vitest_pass(group: &str, lane_id: &str, cancel: bool) {
    let t = Scratch::new("vitest");
    if group == "slow" {
        t.write("squeal.config.json",r#"{"slow":{"include":["**/a.test.mjs"]},"coverage":{"enabled":false},"baseline":{"onStart":"lookup-then-run-missing"}}"#);
    } else {
        t.write("squeal.config.json",r#"{"checks":[{"name":"suite","runner":"vitest","at":"stop"}],"coverage":{"enabled":false},"baseline":{"onStart":"lookup-then-run-missing"}}"#);
    }
    let mut e = setup(
        &t,
        lane("box", "not-run"),
        object! {"files"=>array!["a.test.mjs"],"cancel"=>cancel},
    );
    e.wake_remote(true).unwrap();
    until(|| {
        pump(&mut e, 0);
        assert!(e.control().problem.is_none(), "{:?}", e.status());
        e.control().ready
    });
    assert_eq!(e.request_groups(&[group.into()]).unwrap(), 1);
    if cancel {
        until(|| {
            pump(&mut e, 0);
            fs::read_to_string(t.0.join("calls")).is_ok_and(|s| s.contains(" run "))
        });
        e.cancel().unwrap();
    }
    let b = result(&mut e, 0);
    if cancel {
        assert_eq!(b.end, End::Cancelled, "{b:?}");
    } else {
        assert_eq!(b.files[0].remote.as_deref(), Some("box"), "{b:?}");
    }
    assert_closed(&t, lane_id);
    e.shutdown().unwrap();
}
fn assert_closed(t: &Scratch, lane_id: &str) {
    let calls = fs::read_to_string(t.0.join("calls")).unwrap();
    let mut ids = calls
        .lines()
        .filter(|l| l.contains("start vitest"))
        .map(|l| l.split(' ').next().unwrap());
    let fast = ids.next().unwrap();
    let pass = ids.next().expect(&calls);
    assert_ne!(fast, pass);
    assert!(calls.contains(&format!("{pass} run {lane_id}")), "{calls}");
    assert!(
        calls.contains(&format!("{pass} close")) && !calls.contains(&format!("{fast} close")),
        "{calls}"
    );
}
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn jest_remote_needs_no_local_install() {
    let t = Scratch::new("jest");
    t.write("squeal.config.json",r#"{"jest":[{"name":"app","config":"jest.config.cjs"}],"baseline":{"onStart":"lookup-then-run-missing"}}"#);
    let mut e = setup(&t, lane("box", "not-run"), single());
    e.wake_remote(true).unwrap();
    let b = result(&mut e, 0);
    assert_eq!(b.files[0].remote.as_deref(), Some("box"), "{b:?}");
    assert!(!t.0.join("local").exists());
    e.shutdown().unwrap();
}
#[path = "routing/after_run.rs"]
mod after_run;
#[path = "routing/backoff.rs"]
mod backoff;
#[path = "routing/contract.rs"]
mod contract;
#[path = "routing/discovery.rs"]
mod discovery;
#[path = "routing/edit_cut.rs"]
mod edit_cut;
#[path = "routing/env_files.rs"]
mod env_files;
#[path = "routing/first_part.rs"]
mod first_part;
#[path = "routing/lanes.rs"]
mod lanes;
#[path = "routing/listing_edits.rs"]
mod listing_edits;
#[path = "routing/listings.rs"]
mod listings;
#[path = "routing/long_steps.rs"]
mod long_steps;
#[path = "routing/proof.rs"]
mod proof;
#[path = "routing/pytest.rs"]
mod pytest;
#[path = "routing/regrow.rs"]
mod regrow;

#[path = "routing/abort.rs"]
mod abort;
#[path = "routing/capacity.rs"]
mod capacity;
#[path = "routing/hosted.rs"]
mod hosted;
#[path = "routing/idle.rs"]
mod idle;
#[path = "routing/narrow_edits.rs"]
mod narrow_edits;
#[path = "routing/passes.rs"]
mod passes;
#[path = "routing/provisional.rs"]
mod provisional;
#[path = "routing/refused.rs"]
mod refused;
#[path = "routing/waits.rs"]
mod waits;
#[path = "routing/width.rs"]
mod width;

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn remote_cancel_receipts() {
    for delivered in [false, true] {
        remote_cut(false, Some(delivered));
        remote_cut(true, Some(delivered));
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn stop_during_remote_admission() {
    remote_cut(false, None);
    remote_cut(true, None);
}

fn remote_cut(split: bool, receipt: Option<bool>) {
    let t = Scratch::new("receipt");
    t.write("b.test.mjs", "export default 1;");
    let files = if split {
        // A group runs both placements in a single tier, in local-first order.
        t.write("squeal.config.json",r#"{"checks":[{"name":"suite","runner":"vitest","at":"edit"}],"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false},"remote":{"alwaysLocal":["**/a.test.mjs"]}}"#);
        fs::write(t.0.join("local-peer"), "").unwrap();
        array!["a.test.mjs", "b.test.mjs"]
    } else {
        array!["b.test.mjs"]
    };
    if receipt.is_none() {
        fs::write(t.0.join("wait-admission"), "").unwrap();
    }
    let e = setup(
        &t,
        lane("box", "not-run"),
        object! {"files"=>files,"cancel"=>receipt.is_some(),"delivered"=>receipt.unwrap_or(false)},
    );
    e.wake_remote(true).unwrap();
    crate::cancel::routed::cut(&t, e, split, receipt);
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn node_test_stop_before_completion() {
    held_node_test(700);
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn node_test_stop_before_grace_expires() {
    held_node_test(3500);
}

fn held_node_test(ms: u64) {
    let t = Scratch::new("held");
    t.write(
        "a.test.mjs",
        &format!(
            r#"import test from 'node:test';
import {{writeFileSync}} from 'node:fs';
test('holds', async () => {{
    writeFileSync({}, '');
    await new Promise(resolve => setTimeout(resolve, {ms}));
    writeFileSync({}, '');
}});"#,
            Value::from(t.0.join("seen").to_str().unwrap()),
            Value::from(t.0.join("done").to_str().unwrap()),
        ),
    );
    crate::cancel::routed::held_node_test(&t, loopback(&t, "node-test", "remote"));
}
