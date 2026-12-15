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
    assert_eq!(db.read().machines[3].slot_index, Some(0));
}
