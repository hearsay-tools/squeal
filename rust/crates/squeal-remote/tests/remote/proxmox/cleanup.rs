use super::{
    guest::{answer, fast, login, record, request, writes},
    mock::Mock,
};
use squeal_remote::{provider::RemoteMachineProvider, providers::bootstrap::BootstrapAborted};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

#[test]
fn cancel_clone_stops_upid_and_only_purges_our_random_name() {
    for ours in [false, true] {
        let exit = Arc::new(AtomicBool::new(false));
        let signal = exit.clone();
        let mut name = "someone-else".to_string();
        let p = Mock::new(move |r| {
            if r.contains("/clone ") {
                if ours {
                    name = r
                        .split_once("&hostname=")
                        .unwrap()
                        .1
                        .split('&')
                        .next()
                        .unwrap()
                        .into();
                }
                signal.store(true, Ordering::Release);
            }
            if r.contains("/config ") {
                return Mock::ok(&format!(r#"{{"hostname":"{name}"}}"#));
            }
            if r.contains("/current ") {
                return Mock::ok(r#"{"status":"stopped"}"#);
            }
            answer(r)
        });
        let mut c = p.config();
        c.insert("guestType", "lxc");
        let env = p.env();
        let mut req = request(&env);
        req.cancelled = Some(&exit);
        let err = fast().acquire(&req, &c).err().unwrap();
        assert!(err.is::<BootstrapAborted>());
        let w = writes(&p);
        assert!(w[1].starts_with("DELETE /api2/json/nodes/pve2/tasks/UPID%3A"));
        assert_eq!(w.iter().any(|r| r.contains("/lxc/100?purge=1")), ours);
        assert_eq!(w.len(), if ours { 3 } else { 2 });
    }
}

#[test]
fn failed_start_and_interrupted_bootstrap_purge_fresh_not_claimed() {
    for (claimed, interrupt) in [(false, false), (false, true), (true, false), (true, true)] {
        let exit = Arc::new(AtomicBool::new(false));
        let signal = exit.clone();
        let p = Mock::new(move |r| {
            if claimed && r.contains("/current ") {
                return Mock::ok(r#"{"status":"stopped"}"#);
            }
            if !interrupt && r.contains("/status/start ") {
                return Mock::reply("500 start failed", "");
            }
            if interrupt && r.contains("network-get-interfaces") {
                signal.store(true, Ordering::Release);
            }
            answer(r)
        });
        let env = login(&p);
        let claim = record(&p, &env, "qemu");
        let mut req = request(&env);
        req.cancelled = Some(&exit);
        req.claimed = claimed.then_some(&claim);
        let err = fast().acquire(&req, &p.config()).err().unwrap();
        if interrupt {
            assert!(err.is::<BootstrapAborted>())
        } else {
            assert!(err.to_string().contains("start failed"))
        }
        let w = writes(&p);
        if claimed {
            assert_eq!(w.len(), 1);
            assert!(w[0].contains("/status/start "));
        } else {
            assert!(w[w.len() - 2].contains("/status/stop "));
            assert!(w.last().unwrap().contains("/100?purge=1 "));
        }
    }
}

#[test]
fn vmid_collision_advances_id_and_configuration_and_power_locks_retry_in_place() {
    let mut clone = true;
    let mut config = true;
    let mut start = true;
    let p = Mock::new(move |r| {
        if r.contains("/clone ") && std::mem::take(&mut clone) {
            return Mock::reply("500 VM already exists", "");
        }
        if r.contains("/config ") && std::mem::take(&mut config) {
            return Mock::ok(r#""UPID:locked""#);
        }
        if r.contains("locked/status") {
            return Mock::ok(r#"{"status":"stopped","exitstatus":"can't lock file"}"#);
        }
        if r.contains("/status/start ") && std::mem::take(&mut start) {
            return Mock::reply("500 is locked", "");
        }
        answer(r)
    });
    let env = login(&p);
    let m = fast().acquire(&request(&env), &p.config()).unwrap();
    assert_eq!(m.id(), "proxmox:pve2:qemu:101");
    let w = writes(&p);
    for path in ["900/clone ", "101/config ", "101/status/start "] {
        assert_eq!(w.iter().filter(|r| r.contains(path)).count(), 2);
    }
    assert!(p.received().iter().any(|r| r.contains("/nextid?vmid=101")));
}

#[test]
fn retry_only_races_with_bounded_attempts() {
    for race in [true, false] {
        let p = Mock::new(move |r| {
            if !race && r.contains("/clone ") {
                return Mock::reply("403 Permission check failed", "");
            }
            if r.contains("/tasks/") {
                return Mock::ok(r#"{"status":"stopped","exitstatus":"CT 900 is locked"}"#);
            }
            answer(r)
        });
        let mut c = p.config();
        c.insert("guestType", "lxc");
        assert!(fast().acquire(&request(&p.env()), &c).is_err());
        assert_eq!(writes(&p).len(), if race { 6 } else { 1 });
    }
}

#[test]
fn vanished_claim_forgets_old_key_before_replacement() {
    let p = Mock::new(|r| {
        if r.contains("/pools/") {
            Mock::ok(r#"{"members":[]}"#)
        } else {
            answer(r)
        }
    });
    let env = login(&p);
    let claim = record(&p, &env, "qemu");
    let mut req = request(&env);
    req.claimed = Some(&claim);
    fast().acquire(&req, &p.config()).unwrap();
    assert!(writes(&p)[0].contains("/clone "));
    let path = claim.state.unwrap();
    assert!(!std::path::Path::new(path["knownHostsPath"].as_str().unwrap()).exists());
}
