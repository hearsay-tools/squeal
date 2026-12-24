PASS 7dab5780cda2d592653b5ec93a20d233d8cd5efc

# Combined beta.65 SessionStart review

Reviewed the combined tree `46f7f141e1..7dab5780cda2d592653b5ec93a20d233d8cd5efc` (`cand/0.2.0-beta.65`), covering rows 593/540, 595/596 and 597. The conflict resolution in `rust/crates/squeal-cli/src/hook/provider.rs` was included in the review. No product files were changed. The build source was verified with `git rev-parse`/`git show` at `7dab5780cda2d592653b5ec93a20d233d8cd5efc`.

## Verification

All probes ran in an isolated boat.dev sandbox with `GIT_NO_REPLACE_OBJECTS=1`, using Node 22.19.0 and 26.13.0. The candidate Rust binary was built from the exact candidate tree.

| Check | Result |
| --- | --- |
| `cargo build -p squeal-cli` | Passed; only the existing `unused_mut` warning in `squeal-daemon/src/service/pool.rs`. |
| `cargo test -p squeal-cli --test cli lifecycle:: -- --nocapture` | 45 passed, 0 failed on the candidate. |
| `cargo test -p squeal-cli --test cli daemon:: -- --nocapture` | 83 passed, 0 failed on the candidate. |
| Concurrent SessionStart matrix (2, 4 and 8 sessions; main-store write held 0.3, 1 and 3.5 s) | Every case on both Nodes registered every session exactly once. At 3.5 s, the session-start hook returned within its bounded budget and the follow-up hook supplied the registration; no duplicate consumer rows were created. |
| Hook wall timing under the 3.5 s lock | Direct Rust invocation measured 1.808–1.813 s for the 1.8 s internal budget. Node-wrapper measurements were about 1.85–1.96 s under parallel load. This includes scheduling/process overhead; the hook did not exceed the 2 s host limit. Recorded as a timing note, not a correctness failure. |
| Candidate SessionStart beside a beta.52 daemon (published-tag source build), 1 and 8 concurrent sessions | On both Nodes each session received exactly one foreign-daemon sentence naming beta.52 and beta.65. No retry loop was sent to the foreign daemon and no command hung. In a fresh clone where the beta.52 daemon served only this worktree, candidate `stop` exited 0 with `Squeal daemon stopped ...; \`squeal stop --until-start\` keeps it stopped ...`; the socket disappeared and the beta.52 `status` then reported the worktree stopped. |
| `squeal stop` interleaved with 2, 4 and 8 starts while the store was held | Stop won: it returned in roughly 46–115 ms, removed the socket and left no registration behind; starts did not hang and a later start recovered. The stop command reported `daemon refused request: Busy` (exit 1) while starts were still in flight, an existing stop/start status-reporting limitation recorded as a note. |
| Node 22.19.0 and 26.13.0 focused tests | Both Node paths passed the lifecycle and daemon suites above; no Node-specific divergence appeared. |

Squeal's local `checks` declares no test files in this review worktree; `status --wait` therefore returned that the remote was dormant and supplied no affected-test verdict. The Rust suites and command probes were run because Squeal does not cover this Rust test suite. No full suite, release CI or benchmark was run; those remain coordinator/CI work.

## Assessment

The three changes compose correctly at the startup boundary. A busy store is retried only for the current session and only until the hook budget; when little time remains, the absent worktree is registered once without recreating an ended or replaced session. The foreign-version path is identified once and does not apply the retry protocol to a daemon that cannot understand it. Concurrent starts converge on one daemon and one consumer row per session. A stop mark remains authoritative in the interleavings tested, and the next hook can restore the owed registration after a bounded startup refusal.

No blocking finding. Exact SHA verdict: **PASS**.
