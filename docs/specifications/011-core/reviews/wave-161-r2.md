# Wave 161 re-review: scratch and checkpoint repairs (#382)

Reviewed at `19df317e0b41213153f45dafb36837d2b8d610a3` on 2026-12-22, with `GIT_NO_REPLACE_OBJECTS=1`. `git rev-parse HEAD` matched the requested commit; the initial worktree was clean. Only this review file is changed.

| Change, shipped separately | Reviewed repair | Verdict | Blocking | Should-fix | Nits |
| --- | --- | --- | --- | --- | --- |
| 032-526 | `f6edc7934b..a5914eca42`, whole beta `8d26db0af5..a5914eca42` | **PASS** | 0 | 0 | 0 |
| 011-500 | unchanged `3e95f3840a`, repair `19df317e0b` | **PASS** | 0 | 0 | 0 |

This is the bounded re-review of B1 and B2 in `31faa2d3c6:docs/specifications/011-core/reviews/wave-161.md`. The contract remains `fe5d84d79e:docs/specifications/011-core/tasks/wave-161.md` and the same commit's 005 D1 amendment of 2026-12-22. The later decisions in the brief govern: disk evidence at `send_prepared`, scratch gone at judgment, accepted scan cost, and abandonment of owed checkpoints without proof, including upgrades.

## Verification

Commands below ran from `rust/`, on the pinned clean candidate. Cargo used the coordinator's reserved reusable target directory, `--locked -j 8`, Node 26.13.0 for `SQUEAL_NODE`, and Node 24.22.1 for `SQUEAL_PEER_NODE`. Test concurrency was two. Every fixture daemon used a temporary HOME and repository and was stopped. No full suite ran.

| Command | Actual result |
| --- | --- |
| `timeout 240 cargo test --locked -j 8 -p squeal-engine --lib listing::scratch -- --test-threads=2` | 7 passed; exit 0 |
| `timeout 240 cargo test --locked -j 8 -p squeal-engine --test assembly scratch:: -- --ignored --test-threads=2` | 13 passed; exit 0 |
| `timeout 240 cargo test --locked -j 8 -p squeal-daemon --features daemon-allocator --lib checkpoint::tests -- --ignored --test-threads=2` | 3 passed; exit 0 |
| `timeout 240 cargo test --locked -j 8 -p squeal-cli --test cli run::newer_revision -- --test-threads=2` | 16 passed; exit 0 |
| `timeout 240 cargo test --locked -j 8 -p squeal-cli --test cli run::owed -- --test-threads=2` | 18 passed, including all 16 `owed_selection` cases; exit 0 |
| `timeout 60 cargo fmt --check -p squeal-engine -p squeal-watch -p squeal-cli -p squeal-daemon` | No output; exit 0 |
| `timeout 240 cargo clippy --locked -j 8 -p squeal-engine -p squeal-watch -p squeal-cli -p squeal-daemon --all-targets -- -D warnings` | Finished successfully; exit 0 |

**57 targeted Rust tests passed.** `<session squeal> checks` lists the repository's JavaScript checks, with no Rust coverage. `<session squeal> status --wait 60000 rust/crates/squeal-engine/src/listing/scratch.rs rust/crates/squeal-daemon/src/registration/drive/checkpoint/owed.rs` exited 3:

```text
No verdict: no test file's closure holds rust/crates/squeal-engine/src/listing/scratch.rs; no test file's closure holds rust/crates/squeal-daemon/src/registration/drive/checkpoint/owed.rs.
Worktree: known failures 0; not current: 140 of 2913 test files (140 unknown); remote dormant
```

Those unrelated JavaScript checks are not claimed current. Cargo supplies the targeted Rust evidence. No repository-wide TypeScript checks, full suite, `update::` tests, CI, benchmark or Node-floor comparison ran in this re-review. CI and the paired benchmark remain unverified, as allowed by the brief. The supplied scan measurements, 21 ms at 2,721 directories and 126 ms at 20,221, are accepted inputs, not independently repeated measurements.

Live probes used the `fix2` bundle: its manifest names the pinned SHA and its executable matches manifest SHA-256 `f75e9d9dcbe2c230b530fc9bca727fe4e7de685b42edc03c894bc35c7e864406`. The stable comparison directly invokes the preserved 0.1.812 JavaScript CLI; `--version` printed `0.1.812`.

[Published probe sources and actual command output](/p/squeal/tasks/9592a2c7-ae95-449f-84aa-2ad5fe096a71/files?artifact=dab9e6b0-9950-44df-a809-afd93b5c1cc4). Probe wrappers print command exit codes; their own exit 0 is not a claim that every child command succeeded. Expected failing direct tests and the deliberately failed transaction are recorded below. An initial stable invocation needed an explicit `start`; the corrected stable comparison completed successfully.

## B1 resolved: pre-existing names are no longer launch absence

The original `empty-directory.py` probe now returns exit 1 from both `run tests --wait 20000` requests. The first request reruns after the test removes the pre-existing directory and records the real failing assertion. The second request reuses that failure, not PASS. Text reports one known failure; JSON agrees; direct Vitest exits 1. This closes the original unsupported-PASS counterexample.

The repair's `listing/scratch.rs` reads actual directory entries. Git's names only exclude candidates; they never prove absence. Source tracing and the seven unit tests cover empty directory chains, special entries, nested checkouts, links, unreadable directories, bounds and folded names. Removing the `twice` directory's view also makes its descendants unreachable to `Stood::missing`: the component walk must first obtain that missing parent view. A directory not read to completion grants no absence evidence. Bounds therefore lose opportunities to accept scratch rather than invent absent names.

`assembly/run/launch.rs` initializes `launch: None`. Both direct and claim-gated local sends converge on `claims.rs::send_prepared`, where the read occurs after the claim and cancellation checks and before the host call. The delayed-claim assembly test passes. Routed runs have no local scratch proof. The result is additionally refused if the topmost component missing in the snapshot remains on disk at judgment. The assembly tests cover retained files, retained directories and another test reading retained scratch.

### Accepted concurrent-writer limit, with a reproduced unsupported PASS

This qualification matters to the PASS verdict. The snapshot is not atomic across the worktree and it does not prove which process supplied a scratch input. A live probe created an ignored `cache/input` after `cache/` was enumerated, while the launch walk continued through other directories. An inotify close event triggered the external writer. The test read `secret`, rewrote the file and removed it. The candidate saved PASS, reused it with zero queued files, and reported both checks current. Direct Vitest then failed with `ENOENT`. The stored run completed and both stored results were `pass`; the learned closure omitted `cache/input`.

I initially sent this as a blocker. At the coordinator's request I tested the other end of the same window: the test first signals an external gate, then the external process creates `cache/input`, and only then may the test read, rewrite and remove it. Creation is therefore after the send and after test execution begins. Results:

| Variant | First request | Second request | JSON | Direct Vitest afterwards |
| --- | --- | --- | --- | --- |
| During directory scan, fix2 | PASS, exit 0 | 0 queued, exit 0 | 2 current checks | `ENOENT`, exit 1 |
| After execution begins, fix2 | PASS, exit 0 | 0 queued, exit 0 | 2 current checks | `ENOENT`, exit 1 |
| After execution begins, stable 0.1.812 | PASS, exit 0 | 0 queued, exit 0 | 2 current checks | `ENOENT`, exit 1 |

The blocker is **withdrawn**, and this is an accepted limit, following the clarified review scope. Rechecking directories would shorten this concurrent-writer interval; it would not close it or establish ownership of the bytes. No counterexample independent of a concurrent external writer was found in the repair. `listing/NOTES.md:155` states this plainly: another process may “create the same name after its directory was read and before the run's own write.” That wording explicitly includes the scan-time case. The launch evidence must be understood with that stated exception, not as an atomic filesystem snapshot.

## B2 resolved: restart cannot replace the original covered set

The original `owed-selection.py` probe now leaves the checkpoint **abandoned at requested revision 0** after its sole test file is deleted while the daemon is stopped. It retains the original test identity in `test_files`. `status --json` reports no completed full-suite checkpoint and `atCurrentRevision: false`, rather than the original false current full-suite claim. This closes B2.

`checkpoint/owed.rs` saves the original lane, resolved policy and sorted project/path/key selection as a digest. It compares the rebuilt selection only after publication and keying settle. This includes files that were already current and therefore never queued. A missing proof, changed selection or changed settings abandons the original row and joined lanes without moving their revision. A valid completion still uses the existing newest-revision guard in `store::finish`. No schema or legacy checkpoint row shape changes; the additional proof lives inside existing progress metadata.

The digest covers settings outside file keys through the complete resolved policy object, and the fast/full lane explicitly. File keys already contain producer runtime identity, allowlisted environment values, resolved runner configuration, dependencies and declared/observed runtime inputs (`keying/identity.rs`, `keying/reads/build.rs`, `keying/reads.rs`, `squeal-keys/src/environment.rs`). No newly omitted execution input was found. This is not a promise about environment variables outside the project's allowlist.

Forced resume requires each selected file to have either remaining debt or a saved request run, exclusively. Saved run IDs are written only after verifying a durable run with the owning checkpoint and worktree IDs. Current results must still match those run IDs before completion. The targeted tests cover a missing forced receipt, two successive orderly restarts, already-current files, changed settings, added/removed/renamed tests, changed inputs, old progress without proof and joined lanes. The existing newer-revision tests also passed, including changed-and-reverted inputs, forced attribution, final revision text/JSON and late completion guards.

Two additional live probes exercise the repair boundary:

- Change an allowlisted environment value while the forced checkpoint is owed, leaving files unchanged. Restart abandons the checkpoint; no full-suite completion is reported.
- Install a SQLite trigger intended to fail the abandonment update. Restart exits 1; the checkpoint stays open and the progress value is byte-for-byte unchanged. Remove the trigger and restart again: the checkpoint ends abandoned. The writer fingerprints the schema, including triggers, so this probe establishes fail-closed startup and retained proof, not a failure after consumption executed. Post-consumption failure injection remains unverified. Source tracing establishes that consumption and close share one explicitly rolled-back writer transaction; the successful-resume path dispatches only after the writer acknowledges commit (`Slot::Opening`, `Request::poll`, `writer/transaction.rs`).

## Inputs for integration

Both previously blocking findings are resolved. No fix wave is requested. Preserve the conservative treatment of absent/old owed proof and the distinction between requested and completed checkpoint revisions. Preserve the documented concurrent-writer exception and the deliberate refusal of scratch left behind. The accepted lint-group behavior is unchanged.

This PASS applies to the pinned repairs, with the reproduced limit above. The later beta.7 rebase, candidate CI and required release benchmark still need their own evidence before release.
