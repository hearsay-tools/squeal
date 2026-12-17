# Wave 10c-2 performance repair R2 (032-321)

FAIL 1d9687440561bc6e361c49755c292e7e1f66e102

1 proven blocker, 0 should-fix, 0 nits. B1 passes in isolation but its short exit bound also reaches three failing native hook proofs. B2, B3 and S1 are closed.

## Verification

`export GIT_NO_REPLACE_OBJECTS=1`. `git rev-parse HEAD` returned the SHA above here and on boat.dev, matching `origin/cand/032w10c2-perf-r2`. `git status --short` empty before and after verification. `git diff --check 0eb2f89602..HEAD` clean. Read the ten changed paths under `rust/` plus the R1 findings and task amendment (+350/-37 across 12 files). No changes to TS `src/`, plugin dist, benchmarks, manifests, lockfile, CLI or board. No new top-level test binary or unsafe code.

- Node 26.13.0, pnpm 12.15.0: `pnpm install --frozen-lockfile`, `pnpm run lint` (5,525 files, 3 warnings and 2 infos in unchanged TS tests, no fixes), `pnpm run typecheck`, `pnpm run build`: exit 0, no drift.
- Both Node 26.13.0 and 22.19.0: `pnpm run check:private` (967 added lines in 30 files over `149427085d`), `pnpm run check:private 0eb2f89602` (350 in 12), `pnpm run check:board` (161 files, 325 open and Triage rows): ok. Sandbox denylist skipped. Private material CI 49955713480 passed.
- Both orders with the named Node first on PATH and in `SQUEAL_NODE`, the other in `SQUEAL_PEER_NODE`, `SQUEAL_REAL_HOSTS=1`, `RUST_TEST_THREADS=1`, Rust 1.100.1, `~/.cargo/bin/cargo` from `rust/`: `cargo fmt --check`, `cargo clippy --locked -j 2 --features squeal-daemon/daemon-allocator --all-targets -- -D warnings`, `cargo build --locked -j 2 -p squeal-cli` exit 0. `cargo tree --locked -p squeal-cli`: identical 519 lines, no daemon, engine, code-pass, lint, openssl, native-tls, aws-lc-rs, tokio, reqwest or hyper.

`cargo test --locked -j 2` with the following arguments (`D` = `-p squeal-daemon --features daemon-allocator`). Counts **per Node**, 0 failures:

| Selection | Passed | Ignored |
| --- | ---: | ---: |
| `-p squeal-engine --test assembly -- container::lifetime groups::batch remote::routing quiet proof --include-ignored --test-threads=1` | 74 | 0 |
| `D --test hook_protocol -- live::proof::linked_worktrees_survive_owner_loss --ignored --test-threads=1` | 1 | 0 |
| `D --test daemon_service -- --include-ignored` (including real user scope) | 163 | 0 |
| `D --lib -- lane host_idle_minutes host_retirement idle` | 43 | 15 |
| `D --lib -- watch_reconciliation_preserves_host_idle_but_an_edit_restarts_it --ignored --test-threads=1` | 1 | 0 |

`gh run list --commit <sha>` and `gh run view ... --log-failed`: Rust parity 49955713363 attempt 1 passed Clone daemon on both pairings but **failed Native hook processes** (below). Rust 49955713536 passed Ubuntu x64 and ARM. macOS 26 attempt 4 pending at review. Earlier macOS failures were outside this delta (`tests/launch/steps.rs:53` attempts 1 and 3, `squeal-exec/tests/collect.rs:257` attempt 2). No TS CI run listed.

`squeal checks` and two `squeal status --wait 60000 <12 paths>` reads: revision 0, remote dormant, selection unknown, no affected verdict. The Rust checks above are outside that coverage. No full suite or benchmark run by this reviewer. Scratch roots only. No `~/.squeal` on the sandbox before or after. Deleted `bx_mqz8hqhx`; `boat list` showed `sandboxes: []`.

## Blocker

### R2-B1 (proven): the owner-loss timer also retires the native hook peer

Paths below start at `rust/crates/squeal-daemon/`. `tests/live/fixture.rs:17,125-134` writes `daemon.unusedExitMinutes: 0.05` into the shared seed before cloning. `tests/hook_process.rs:16-18` imports that same file as `producer`. `tests/hook_process/fixture.rs:76` calls `producer::linked` for the native hook family. This is not a private timer for the owner-loss test.

`tests/hook_process/history.rs:82-85` edits the surviving peer after the handoff or wait. For example, `history/idle.rs:494-542` spends a 3,000 ms budget after the peer is already current. The engine's unused deadline can already be due when the edit settles. `src/registration/drive.rs:336-339` can quiet it on that acknowledgement. `Pair::produced` (`tests/hook_process/fixture.rs:213-237`) polls passive status for `current=true` and checks a live host. Quiet history cannot satisfy that predicate. The special refresh in `tests/live/proof.rs:60-76` does not apply here.

`gh run view 49955713363 --attempt 1 --log-failed`: 88 passed, 3 failed on the first pairing (Node 22.19.0 primary). All three hit `fixture.rs:215` on the linked root. All showed revision 1, ready, `idleDue=true`, `quiet=true`, no host PIDs and `current=false` despite a settled revision-1 result with 1 pass and 1 fail. This is a fixture regression, not evidence that the runner lost a failure.

**Fix:** restore the original `linked(tmp)` policy for hook consumers. Pass a short-bound config to a separate seed helper only from `linked_worktrees_survive_owner_loss`, before the seed commit. Keep the 20 s bound and the current-result and live-process assertions. Do not refresh the peer to make these passive checks pass. On both Node pairings rerun the `hook_protocol` selection above and:

```sh
cargo test --locked -j 2 -p squeal-daemon --features daemon-allocator --test hook_process -- \
  history::arrival::lost_live_vote history::arrival::private_to_peer_to_engine \
  history::idle::peer_trim_then_live_timeout --ignored --test-threads=1
```

## What fits

- **B1, owner-loss proof:** 7.42 s on Node 26 and 6.80 s on Node 22. Four competing `ensure` calls still require one launch. Quiet and PID disappearance must both occur within the same 20 s. A result retired on ack must reappear unchanged and current after refresh. Stale revision 4 still contributes no results, interrupted revision 6 contributes none, and restart checks the new incarnation, restored peer result and cleanup.
- **B2:** `squeal-engine/src/assembly/host/admission.rs:43-57,99-128,175-188` classifies current, changed, genuine error and expiry/cancellation in the worker. On expiry the owner consumes the received or queued reply before stopping the probe, checks the token and withdraws only on negative evidence. Only a genuine error records `last_loss`. `confirm.rs:43-84` and `registration/drive/refresh.rs:15-25,47-61` preserve timeout and wake reconciliation when withdrawal lost readiness. Both queued healthy and slow live probes retained the host. An external Rust driver linked to the clean build also tested image replacement and consent revocation through direct abandonment at 300 ms and through normal receive at 1,100 ms (1 s probe cap, 8 s caller). Both receive cases returned `TimedOut`. All four gave `ready=false`, `current=false` and a changed pending pass on the next step. Only revocations recorded `allow-container`.
- **B3:** `registration/drive.rs:304-343` keeps the origin through transient non-readiness. Revision, withdrawal, event or policy identity changes reset it, as do runs, pending coverage, active commands and refresh, including first-turn completion. Readiness gates closing, and `WorktreeEngine::quiet` still refuses runnable work. The separate watch-clock test edits at 30 s and retires at 90/150 s. The ordinary lib filter ignores it, hence the explicit run.
- **S1:** `src/service/NOTES.md:50-55,113-125` matches the two private server forms, CPU sizing, 3 s consumer sweep and independent host and engine timers. Positive minutes override the default including `--quiet-ms`, null uses it and zero disables only the host timer.

I also started eight scratch `squeal-dev serve` roots with one passing node:test file each. After registration I read only `status ... files` at 4, 14, 34, 55, 66, 95, 115 and 127 s. All stayed at revision 0. Both Node versions gave the same observations. Quiet meant no host PID, the original process gone from `/proc`, and no current claim.

| `runner.hostIdleMinutes` | Observed on both pins |
| --- | --- |
| `1` | Same PID through 55 s, quiet by 66 s, `idleDue=false` |
| `null` | Same PID through 115 s, quiet by 127 s, `idleDue=false` |
| `0` | Same PID and current through 127 s |
| `0` plus `daemon.unusedExitMinutes: 0.15` | Quiet by 14 s, `idleDue=true` |

The first external probe tried to register before Ready and received `Unavailable`. The completed probe waited for Ready. No candidate edits.

## Next wave

Isolate B1, run the two selections on both pairings and require new exact-SHA CI and narrow review. No other repair requested. The coordinator owns the pending 032-321 comparison via `bench/boat-run.sh`: TS `ace84ed8f3eb094a23aca0bf28fb20aa36366dfe` against the repaired SHA, `ref,wt-3,wt-6` and separate `size-l`, 24 steps, 3 repeats, code, coverage and oxlint. Check matched work, push delivery, idle retirement and SQLite integrity before scoring.
