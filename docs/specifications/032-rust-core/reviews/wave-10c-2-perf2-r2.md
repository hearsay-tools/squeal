# 032-321: Wave 10c-2 Perf Repair v2 re-review

Verdict: PASS

Candidate: `589370dcc9ca2e7d6053d074fc869fbda963a160` (`cand/032w10c2-perf2-r1`)

Base: `3177fe364615a5b1f2a49aa2f0199866bd289836`. Repair delta: `527e28cb82..589370dcc9`.

Zero blockers, one should-fix, no nits. B1-B4 and S1 closed. **Not ready to land:** exact-SHA Rust parity is red on a separate test assumption below.

## Independent verification

- `GIT_NO_REPLACE_OBJECTS=1 git rev-parse HEAD` matched here and in both boat.dev checkouts. `git diff --check 3177fe3646..589370dcc9` exited 0, no output. No schema, manifest, dependency or lockfile change.
- Node 26.13.0, pnpm 12.15.0: `pnpm install --frozen-lockfile`, `pnpm run lint` (5,519 files, 3 warnings, 2 infos), `pnpm run typecheck`, `pnpm run build`: exit 0. `git status -sb` showed only detached HEAD.
- Cargo 1.100.1 in `rust/`: `cargo fmt --check`, `cargo tree --locked -p squeal-cli` (0 daemon, engine, code-pass, lint, openssl, openssl-sys, native-tls, aws-lc-rs, tokio, reqwest or hyper matches), `cargo clippy --locked --features squeal-daemon/daemon-allocator --all-targets -- -D warnings`, `cargo build --locked -j 2 -p squeal-cli --bin squeal`: exit 0.
- `squeal checks` listed 0 test files. `squeal status --wait 60000 <changed Rust paths>` timed out at revision 0, remote dormant, selection unknown. The same wait for the review path timed out at revision 1. Used direct Cargo targets. No full Vitest suite or local benchmark.
- `gh run list --commit 589370dcc9ca2e7d6053d074fc869fbda963a160`: Rust 50002495480 and Private material 50002495446 passed. Rust parity 50002495499 failed in Clone daemon. No full-suite result listed.

`cargo test --locked -j 2` on boat.dev, Node 26.13.0 then 22.19.0, reversing `SQUEAL_NODE` and `SQUEAL_PEER_NODE` with matching PATH, `SQUEAL_REAL_HOSTS=1`, built `SQUEAL_BIN`. Counts per Node. `D` = `-p squeal-daemon --features daemon-allocator`. Serial tests, `--include-ignored` for assembly, daemon targets and focused library cases. Skipped `launch::process::real_scope_` and `dev_hook::pair::respond`.

| Arguments | Result |
| --- | --- |
| `-p squeal-scheduler -p squeal-code-pass` | Scheduler 58 passed; code-pass 44 passed, 1 ignored |
| `--release -p squeal-code-pass size_l -- --ignored --nocapture` | 1 passed |
| `-p squeal-engine --test assembly` | 181 passed, including 9 discovery cases |
| `D --test daemon_service` | 164 passed, 1 filtered on 4 CPUs |
| `D --test daemon_service -- wide_all wide_named --ignored --test-threads=1` | 2 passed each on 2 CPUs and with `taskset -c 0,1` and `taskset -c 0` on 4 CPUs |
| `D --lib -- same_revision_republication clean_registered_head unchanged_refresh replacement_at_cleanup coverage_commits_between` | 5 passed. `clean_registered_head` also passed 5 more runs per Node. `superseded_analysis` and `replacement_at_cleanup` both passed on 2 CPUs |
| `D --test hook_process`, `D --test hook_protocol` | 91 and 63 passed respectively (1 protocol case filtered). See earlier attempts below |
| `D --test store_and_engine -- kit:: published::idle_failure --ignored --test-threads=1 --nocapture` | 2 passed. K1-K10: 66 PASS, 3 KNOWN (Vitest K4/K5/K10, 011 C12), 0 FAIL, 0 UNEXPECTED PASS |

Earlier hook attempts: on 4 CPUs (15% CPU steal sampled), Node 26 `hook_process` had 85/91 passes. Failures involved peer trim, display limits, peer Stop, private RecordWait, linked End and OpenCode wake. On 2 CPUs all six passed, but the private waiter snapshot hit `DatabaseBusy` (`tests/hook_process/endings.rs:143`); the next run passed 91/91. Node 22 passed 91/91 on both hosts. Its 4-CPU `hook_protocol` saw `ensure: Unavailable` (`tests/live/fixture.rs:74`) and five poisoned-lock failures. The 2-CPU run passed 63/63. Attribution to this delta **unverified**.

## What fits

- **B1.** Only a complete report with all selected files, no startup failure and no `notRun` can take the shortcut. Live JS recheck remains part of the flight. Relisting, recreation or an unclean end revokes reuse. An empty crash records Unknown only after withdrawing readiness. In a separate scratch probe using the assembly helpers, moved the external provider at Ready with runtime observation off. Both Nodes returned `Crashed Unknown`, refused immediate confirmation, then re-keyed before the second ordinary request. `Completed Accepted` was current only at the new key: `efb884ee` to `ea1d913d` on 26, `bca1018b` to `ce1f9a56` on 22. Forced reconciliation retained the new key and current result. The clean repeat made 0 closure calls.
- **B2.** `Turn::offer` reduces a permanently impossible multi-file backlog/turn to one slot. `width::allocate` truncates to one file only with a known insufficient full width. Temporary shortage waited for all three workers. Both 51-file waits ran 51 one-file, one-worker tiers at limit 1. At limit 3 both first tiers used three workers and more than four files. The explicit ceiling still bounds the floor. Broad selection uses total size, not shrinking misses.
- **B3.** Only consuming the ordered prefix resets the stall timer. Wire allowance is 32 budgets; a stalled session retires without queuing Close behind the blocked gate. Repeated the original 30 s probe outside the checkout: 32 serialized 1,100 ms transforms reached Ready in 35.712/35.672 s (26/22). A 90 s transform timed out after 29.998/29.994 s from first transform start.
- **B4.** Standalone `Pass::run` acknowledges publication before cleanup. `RunError::Cleanup` carries the committed report. Trigger abort left one live and one reserved row; same-revision retries counted once. Daemon `Code::published` saves the moved set, earliest wake and source ack before cleanup. The replacement test injects `Interrupted` at that boundary, checks 250/5,000 ms wakes and retries both reads. The separate lane test verifies actual generation rollback. A replacement keeps the consumer and discards stale status. CRAP reads committed progress before reserved cleanup; standalone judgment has no deferred cleanup.
- **S1 and Stop.** `Handle::evidence` changed the stamp with equal revision and files. The old proof failed confirmation and Pi still required recorded-only text. A changed fast comparison requests reconciliation to drain hints before Confirm. The Stop fixture in `slow/evidence.rs` is unchanged. No-op Refresh, Fresh and Checkpoint still skipped closures.

Release `size_l` maximum holds, ms, 4,000 files. All below the test's 200 ms ceiling and 250 ms budget. Publication exceeded the 100 ms target.

| Node | Pass publish | CRAP publish | Publish rollback | Stage | Cleanup |
| --- | ---: | ---: | ---: | ---: | ---: |
| 26.13.0 | 134.208 | 119.637 | 81.904 | 12.468 | 14.804 |
| 22.19.0 | 157.824 | 121.085 | 102.125 | 15.738 | 19.046 |

## Should-fix and next inputs

**Proven test regression, not a product blocker:** `rust/crates/squeal-daemon/tests/registration/live.rs:90`. `D --test store_and_engine -- writer_delay_blocks_refresh --ignored` reproduced CI on both Nodes. The test gates an unrelated writer job, changes nothing and expects `h.refresh(false, short())` to time out. It got `Ok` with `ready:true, pending:false`. The specified idle fast path (`src/registration/drive.rs:227-242`) now needs no publication in this case. This does not show a pending engine write was bypassed. Make a real tracked change after the gate activates, then retain the timeout, pending, retirement and replacement assertions. Require green exact-SHA CI before landing.

Paired benchmark **unverified** for this SHA. Coordinator: `bench/boat-run.sh --ref ace84ed8f3 --rust 589370dcc9ca2e7d6053d074fc869fbda963a160 --steps 24 --repeat 3 --profile oxlint` with `--cells ref,wt-3,wt-6` and separately `--cells size-l`, on boat.dev only.
