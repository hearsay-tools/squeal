"""Disposable paired witness for the nested-file pytest listing retry.

Run once at each pinned commit on GitHub Linux. This adds one named assembly
test and restores both files, including on cargo timeout. The peer is the
existing deterministic protocol stub, not a real pytest process or guest disk.
It accepts every Tree manifest and logs its entries. The production exporter
and receipt producer are real; the test concerns rejecting that receipt before
any recovered run starts. Do not count this as one of the real-binary A/B runs.
"""
import json
import os
from pathlib import Path
import shutil
import subprocess as sp
import time

os.environ["GIT_NO_REPLACE_OBJECTS"] = "1"
os.environ["SQUEAL_NODE"] = shutil.which("node") or "/no/node"
test_path = Path("rust/crates/squeal-engine/tests/assembly/remote/routing/pytest.rs")
peer_path = Path("rust/crates/squeal-engine/tests/assembly/remote/peer.cjs")
original = {path: path.read_text() for path in (test_path, peer_path)}
name = "review1108_nested_tracked_file_allows_pytest_listing_recovery"
source = original[test_path]
start = source.index("#[test]\n#[ignore = \"requires SQUEAL_NODE\"]\nfn routed_pytest_listing_retry_stays_on_the_machine()")
# This is the last test in pytest.rs at both pinned commits.
test = source[start:]
assert test.count("#[test]") == 1, "upstream test layout changed"
test = test.replace("routed_pytest_listing_retry_stays_on_the_machine", name, 1)
old = '    let t = Scratch::new("pyretry");'
assert old in test
test = test.replace(old, r'''    let t = Scratch::new("nested-pyretry");
    fs::create_dir(t.0.join("repo/vendor")).unwrap();
    t.write("vendor/data", "unrelated tracked data\n");
    crate::scratch::git(&t, &["add", "vendor/data"]);
    crate::scratch::git(&t, &["init", "-q", "vendor"]);
    println!("NESTED1108_INPUT tracked=vendor/data nested=vendor/.git testReadsVendor=false");''', 1)
test = test.replace("for restart in [false, true]", "for restart in [false]", 1)
old = '''    // Only the lane's retry can notice this repair. No request or edit.
    fs::remove_file(denied).unwrap();
    until(|| {
        now += 25;
        let Some(b) = pump(&mut e, now) else {
            return false;
        };
        assert_eq!(b.files[0].decision, Decision::Accepted);
        assert_eq!(b.files[0].file.project, "py");
        assert_eq!(b.files[0].remote.as_deref(), Some("box"));
        true
    });
    assert!(e.failed_runners().is_empty());
    assert!(!local.exists());
    e.shutdown().unwrap();'''
assert old in test
test = test.replace(old, r'''    // Only the lane's retry can notice this repair. No request or edit.
    fs::remove_file(denied).unwrap();
    let before_calls = fs::read_to_string(t.0.join("calls")).unwrap();
    let before_starts = before_calls.matches("start pytest").count();
    let began = Instant::now();
    let mut accepted = 0;
    let mut turns = 0;
    while began.elapsed() < Duration::from_secs(12) {
        now += 25;
        turns += 1;
        if let Some(b) = pump(&mut e, now) {
            println!("NESTED1108_BATCH {b:?}");
            for f in &b.files {
                if f.file.project == "py" && f.decision == Decision::Accepted {
                    assert_eq!(f.remote.as_deref(), Some("box"));
                    accepted += 1;
                }
            }
        }
        if accepted > 0 { break; }
        std::thread::sleep(Duration::from_millis(5));
    }
    let failed = e.failed_runners();
    let ledger = e.ledger();
    let nested_hash = ledger.paths().lookup(b"vendor/data").map(|id| ledger.hash(id));
    let calls = fs::read_to_string(t.0.join("calls")).unwrap();
    let starts = calls.matches("start pytest").count();
    println!("NESTED1108_RESULT acceptedPytestBatches={accepted} retryStarts={} turns={turns} elapsedMs={} ledgerVendor={nested_hash:?} failed={failed:?}", starts - before_starts, began.elapsed().as_millis());
    for line in calls.lines().filter(|line| line.contains("review1108-tree")) {
        println!("NESTED1108_MANIFEST {line}");
    }
    assert!(!local.exists());
    e.shutdown().unwrap();
    assert!(accepted > 0, "pytest never recovered with an unchanged nested tracked file: {failed:?}");
    assert!(failed.is_empty(), "{failed:?}");''', 1)
if os.environ.get("REVIEW_LATE"):
    name = "review1108_new_opaque_member_with_preserved_index_recovers"
    test = test.replace("review1108_nested_tracked_file_allows_pytest_listing_recovery", name, 1)
    old = "    fs::remove_file(denied).unwrap();"
    new = r'''    // Add an opaque Git member after the ordinary edit and failure have settled.
    t.write("vendor/later", "new unrelated tracked member\n");
    crate::scratch::git(&t, &["add", "vendor/later"]);
    e.reconcile();
    let reconcile_began = Instant::now();
    while reconcile_began.elapsed() < Duration::from_millis(150) {
        now += 1;
        let _ = pump(&mut e, now);
        std::thread::sleep(Duration::from_millis(2));
    }
    let id = e.ledger().paths().lookup(b"vendor/later");
    println!("LATE1108_BEFORE_REPAIR later={id:?} current={:?}", e.status().files);
    fs::remove_file(denied).unwrap();'''
    assert old in test
    test = test.replace(old, new, 1)
peer = original[peer_path]
old = '  if (m === "tree") return reply({ missing: [] });'
assert old in peer
peer = peer.replace(old, '''  if (m === "tree") {
    const entries = a[0];
    const nested = entries.filter((entry) => entry.path === "vendor/data");
    log(`review1108-tree entries=${entries.length} vendor=${JSON.stringify(nested)}`);
    return reply({ missing: [] });
  }''', 1)

command = ["cargo", "test", "--locked", "-j", "4", "-p", "squeal-engine", "--test", "assembly", name, "--", "--ignored", "--nocapture", "--test-threads=1"]
sha = sp.check_output(["git", "rev-parse", "HEAD"], text=True).strip()
print("NESTED1108_COMMAND", json.dumps({"sha": sha, "command": command, "peer": "deterministic protocol stub; Tree accepted, no materialized guest"}), flush=True)
began = time.monotonic()
try:
    test_path.write_text(source + "\n" + test)
    peer_path.write_text(peer)
    try:
        result = sp.run(command, cwd="rust", timeout=150)
        print("NESTED1108_EXIT", json.dumps({"sha": sha, "exit": result.returncode, "elapsedSeconds": round(time.monotonic() - began, 3)}), flush=True)
    except sp.TimeoutExpired:
        print("NESTED1108_EXIT", json.dumps({"sha": sha, "result": "TIMEOUT_UNVERIFIED", "elapsedSeconds": round(time.monotonic() - began, 3)}), flush=True)
finally:
    for path, content in original.items():
        path.write_text(content)
