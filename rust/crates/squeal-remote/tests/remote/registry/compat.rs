use super::*;
use squeal_remote::lease::*;
use std::{fs, process::Command};
#[test]
fn frozen_reader_keeps_pooled_records_slots_and_unknown_providers() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("registry");
    let db = Registry::new(&path);
    let mut m = machine();
    m.lease = None;
    m.pool = Some("cloud".into());
    db.record(m.clone()).unwrap();
    m.provider = "proxmox".into();
    m.id = "guest".into();
    db.record(m).unwrap();
    for pool in ["lan", "cloud"] {
        db.claim_slot(
            SlotClaimant::new(pool, "repo", "w", dir.path()),
            LeaseClock {
                now: 10,
                here: "here",
                daemon_live: &|_| Liveness::Unknown,
            },
            || Some(2),
        )
        .unwrap();
    }
    let before = fs::read(&path).unwrap();
    let raw = squeal_json::parse(std::str::from_utf8(&before).unwrap()).unwrap();
    let rows = raw["machines"].as_array().unwrap();
    assert_eq!(raw["v"], 1);
    assert_eq!(rows.len(), 4);
    assert_eq!(rows[2]["id"], "slot:lan:0");
    assert_eq!(rows[3]["pool"], "cloud");
    assert_eq!(rows[3]["slotIndex"], 0);
    assert_eq!(rows[3]["lease"]["leaseSeenAt"], 10);
    // Rust-only CI doesn't install Node. When available use Node's native TS loader
    // against the actual frozen source (no pnpm install or tsx dependency).
    let typescript = Command::new("node")
        .args(["-p", "!!process.features.typescript"])
        .output();
    match typescript {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return,
        Ok(result) if result.status.success() && result.stdout == b"false\n" => return,
        _ => {}
    }
    let result = Command::new("node")
        .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../../.."))
        .args([
            "--input-type=module",
            "-e",
            r#"
 import * as frozen from './test/runner-host/remote/registry-0.1.670.ts';
 import assert from 'node:assert/strict';
 const path=process.argv[1], records=frozen.readMachines670(path);
 assert.equal(records.length,4);
 const clock={here:'here', now:36000000, daemonLive:()=> 'absent'};
 for(const row of records.slice(1)) {
   assert.equal(frozen.shareable(row),false);
   assert.equal(frozen.pickForClaim(records,row,clock),undefined);
   assert.deepEqual(frozen.evictions(records,row,{keep:0,keepHours:1},clock),[]);
 }
 frozen.write670(path, rows=>rows);
 "#,
        ])
        .arg(&path)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(before, fs::read(&path).unwrap());
    assert_eq!(db.read().machines[3].slot_index, Some(0.));
}

#[test]
fn js_v1_occupants_fence_the_slot_through_locked_rewrites() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("v1");
    let db = Registry::new(&path);
    let clock = |now| LeaseClock {
        now,
        here: "here",
        daemon_live: &|_| Liveness::Alive,
    };
    db.claim_slot(
        SlotClaimant::new("p", "repo", "A", "/a".as_ref()),
        clock(10),
        || Some(1),
    )
    .unwrap();
    let seed = fs::read_to_string(&path).unwrap();
    for (from, to) in [
        ("10", "10"),
        (
            r#""leaseSeenAt": 10"#,
            r#""leaseSeenAt": 10, "extra":"foo""#,
        ),
        (r#""leaseSeenAt": 10"#, r#""leaseSeenAt": 10.0"#),
        (r#""leaseSeenAt": 10"#, r#""leaseSeenAt": 10.5"#),
        (r#""createdAt": 10"#, r#""createdAt": 1e1"#),
        (r#""template": """#, r#""template": "\ud800""#),
        (r#""v": 1"#, r#""v": 1.0"#),
        (r#""A""#, r#""\ud800""#),
        (r#""/a""#, r#""/a\ud800""#),
    ] {
        assert!(seed.contains(from));
        fs::write(&path, seed.replace(from, to)).unwrap();
        let rows = db.read().machines;
        assert_eq!(slots_of(&rows, "p", clock(11)).len(), 1, "{to}");
        let next = db
            .claim_slot(
                SlotClaimant::new("p", "repo", "B", "/b".as_ref()),
                clock(11),
                || Some(1),
            )
            .unwrap();
        assert!(
            matches!(
                next,
                SlotClaim::Full {
                    leased: 1,
                    max_leases: 1
                }
            ),
            "{to}"
        );
        assert_eq!(db.read().machines.len(), 1);
    }
}

#[test]
fn no_op_rewrite_preserves_v1_js_units_and_numbers_like_node() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("v1");
    let db = Registry::new(&path);
    let source = r#"{"v":1.0,"machines":[{"provider":"agent37","id":"box\udfff","pool":"p\ud800","scope":"\udfff","worktreeId":"w\ud800","worktreeRoot":"/a\ud800","repositoryKey":"\udfff","destination":"\udfff","sshArgs":["\ud800"],"places":{"node":"\udfff","cache":"\ud800","tree":"\ud800"},"capabilities":{},"status":"sleeping","createdAt":1e1,"lastUsedAt":10.5,"detachedAt":10.25,"template":"\ud800","lastWorktreeId":"w\ud800","lease":{"worktreeId":"w\ud800","worktreeRoot":"/a\ud800","scope":"\ud800","leaseSeenAt":10.75,"extra":"foo"},"ext":{"text":"\udfff"}}]}"#;
    fs::write(&path, source).unwrap();
    db.change(|rows| assert_eq!(rows.len(), 1)).unwrap();
    let written = fs::read(&path).unwrap();
    let mut node = Command::new("node");
    let result = node
        .args([
            "-e",
            "console.log(JSON.stringify(JSON.parse(process.argv[1]),null,2))",
            source,
        ])
        .output();
    if matches!(&result,Err(e) if e.kind()==std::io::ErrorKind::NotFound) {
        return;
    }
    let result = result.unwrap();
    assert!(result.status.success());
    assert_eq!(written, result.stdout);
}

#[test]
fn fractional_heartbeat_is_not_rounded_up_at_the_ttl() {
    let raw = OLD.replace(r#""lastUsedAt":2"#, r#""lastUsedAt":10.75"#);
    let m = with_defaults(&squeal_json::parse(&raw).unwrap()).unwrap();
    let clock = LeaseClock {
        now: LEASE_TTL_MS + 11,
        here: "here",
        daemon_live: &|_| panic!(),
    };
    assert!(held_by(&m, clock).is_none());
    assert!(
        held_by(
            &m,
            LeaseClock {
                now: clock.now - 1,
                ..clock
            }
        )
        .is_some()
    );
}

#[test]
fn exact_template_and_fractional_use_choose_the_right_share() {
    let raw = OLD.replace(r#""region":"eu""#, r#""region":"\ud800""#);
    let mut older = with_defaults(&squeal_json::parse(&raw).unwrap()).unwrap();
    assert!(!older.template.is_well_formed());
    older.lease = None;
    older.last_used_at = 2.1;
    let mut newer = older.clone();
    newer.last_used_at = 2.2;
    newer.id = "newer".into();
    let mut other = newer.clone();
    other.template = "�/vm".into();
    other.id = "replacement".into();
    let rows = [other, older, newer];
    let who = Claimant {
        worktree_id: "x",
        worktree_root: "/x".as_ref(),
        group: group_of(&rows[1]),
    };
    let clock = LeaseClock {
        now: 3,
        here: "here",
        daemon_live: &|_| panic!(),
    };
    assert_eq!(pick_for_claim(&rows, who, clock).unwrap().id, "newer");
}
