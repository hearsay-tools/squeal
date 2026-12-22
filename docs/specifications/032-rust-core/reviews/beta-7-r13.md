# beta.7 R13

FAIL `bcbec8b419190a12fb1f2cb247f5423f041b2ade`. One proven blocker; no additional should-fix finding. Reviewed `590d00a501..bcbec8b419`, rows 032-523 and 032-525. Prior R9 findings were read, not repeated. The coordinator received B1 immediately and withdrew beta.7. This candidate must not land on main.

## Verification

All product builds and tests below used an isolated Linux x64 Boat sandbox. The candidate checkout's `git write-tree` was `201bbc2fba229450a9e063d1ef78525a7bd58887`; HEAD was the full candidate SHA above. Product checks preceded scratch probes. No full suite or benchmark was run; process 6d replaces the beta benchmark gate. Squeal's local `checks` reports `Test files now: 0`; it does not validate Rust, so focused Cargo checks were necessary.

| Command (repository root unless prefixed `rust/`) | Actual result |
| --- | --- |
| `pnpm install --frozen-lockfile` | `Done in 5.9s using pnpm v12.15.0` |
| `pnpm run lint` | Exit 0; 5561 files, 3 warnings, 2 infos |
| `pnpm run typecheck`; `pnpm run build`; `git diff --exit-code` | All exit 0; no tracked build drift |
| `rust/`: `cargo fmt --all -- --check` | Exit 0 |
| `rust/`: `cargo build --locked -p squeal-cli --bin squeal` | Exit 0 |
| `rust/`: `cargo clippy --locked -p squeal-engine -p squeal-keys -p squeal-daemon --features squeal-daemon/dev-harness --all-targets -- -D warnings` | Exit 0 |

Focused commands in `rust/`, Node 26.13.0; paired Node 22.19.0:

```sh
cargo test --locked -p squeal-keys --test vectors packages
cargo test --locked -p squeal-engine --test keying accept
cargo test --locked -p squeal-engine --test assembly listings -- --include-ignored --test-threads=1
cargo test --locked -p squeal-engine --test assembly remote::routing::regrow -- --include-ignored --test-threads=1
cargo test --locked -p squeal-engine --test assembly discovery -- --include-ignored --test-threads=1
cargo test --locked -p squeal-daemon --features dev-harness --lib registration::faults::publication -- --include-ignored --test-threads=1
```

Output: respectively `11 passed`, `2 passed`, `7 passed`, `6 passed`, `33 passed`, `7 passed`; zero failures. The listings, routed regrow and publication groups also returned `7 passed`, `6 passed`, `7 passed` on Node 22.19.0. A lost local stream did not invalidate the first run: its surviving remote process completed with exit 0.

Exact-candidate CI inspected: [parity 51176330088](https://github.com/hearsay-tools/squeal/actions/runs/51176330088), [CI 51176328196](https://github.com/hearsay-tools/squeal/actions/runs/51176328196) attempt 2, and [packages 51176330423](https://github.com/hearsay-tools/squeal/actions/runs/51176330423) succeeded. [Rust 51176330409](https://github.com/hearsay-tools/squeal/actions/runs/51176330409): arm64 succeeded; x64's known row 528 store-path failure and deferred macOS timing failures remain outside this finding. The packaged Cezar smoke evidence is supplied by the coordinator, not independently repeated here.

## B1: incomplete recursive proof saves and shows an obsolete PASS

**Proven, blocking.** `rust/crates/squeal-engine/src/outcomes/report.rs:300` newly accepts recursive evidence when every directory returned by `listing::below` is held. `rust/crates/squeal-engine/src/listing/views.rs:68` derives that set from file ancestors in `ledger.present()`. An existing empty descendant is absent from it. Its parent listing records its name but does not detect changes inside it.

Reproduction uses the real local Vitest adapter with `inputs:["data/**"]`. Before execution, create `data/empty` and the ordinary nonempty `data/sub/deep`. The test recursively reads `data`, then fails iff the returned names contain `empty/new`.

1. Let the first run learn the listing and the second read it. Hold the second run after the read, create `data/empty/new`, then release it.
2. Observed: `decision=Accepted`, test outcome `Pass`, `current=true`, `same-key=true`.
3. Force execution without changing the final disk. Observed: `decision=Accepted`, test outcome `Fail`.
4. Separately, settle a PASS with no execution running, create the same nested empty directory, then call `confirm_inputs(1000)`. Observed: `confirmed=true current=true same-key=true`. The obsolete PASS remains current even after explicit disk confirmation.

Scratch command: `cargo test --locked -p squeal-engine --test assembly review13_ -- --ignored --nocapture --test-threads=1`. The during-run and between-run assertions fail; a separate removal/rename control passes and refuses obsolete results. The apply-ready three-test patch was preserved in the reviewer's run notes and its absolute path sent privately to the coordinator. No probe edits are committed.

The actual stable TypeScript **0.1.812** bundle has the same hole in both cases. In isolated one-file projects, `status --wait 5000 --json a.test.mjs` returns exit 0, current/pass, revision 0 after the nested mkdir; `run --fast --force --wait 10000` returns exit 1 and current/fail on the unchanged disk. Stable is therefore not a sound reference for this case. The base Rust commit refused recursive evidence altogether; this range newly permits the unsound result to be saved. Process 6d explicitly blocks a **wrong test result**; the vision requires current results to reflect the code state.

Bounded fix: prove every reachable descendant listing, including empty directories, at selection, completion and currentness checks; otherwise refuse to certify the recursive result. Preserve the same barrier on routed lanes. Cover addition, deletion and rename below an empty descendant, during and between runs. Repair row 032-530 is already in progress; it does not remove B1 from this candidate.

## Hooks, rollback, store

`cargo test --locked -j 2 -p squeal-daemon --features dev-harness --lib post_edit_hook_beside_a_flight_refuses_and_leaves_recovery_owed -- --ignored --nocapture --test-threads=1` was repeated with scratch instrumentation that prints the encoded final reply or refusal before the original last assertion. Candidate: **30/30 passed**, no unexpected reply. Base: **25/30 passed**; all five failures reached the last assertion and printed `REVIEW13 FINAL ACTUAL: refusal Busy` (three) or `refusal Unavailable` (two). No duplicate recovery was observed. This assertion can fail on a harmless refusal before the reviewed range. The exact later parity failure on `00c7915afb` remains **unverified** because its reply was not logged. Preserve the actual-reply diagnostic and let the assertion distinguish refusal from repeated news.

Two further `--lib` filters, `direct_slow_requests_once_and_a_lost_vote_leaves_news_owed` and `changed_main_before_offer_keeps_the_wait_and_wakes_once`, each returned `1 passed; 0 failed` (1.45 s and 2.76 s). CLI filters `daemon::budget::blocked_and_healthy_two_second_hooks_exit_inside_the_host_limit` and `daemon::budget::a_blocked_pre_tool_use_leaves_the_owed_failure_for_the_next_hook` each returned `1 passed; 0 failed` (3.27 s and 2.84 s). The later arm64 518 ms silent exit was not reproduced. An early refusal does not vote a report; these controls retain owed news. Its exact CI cause remains unknown, with no proven lost alert.

`update::live::one_execution_through_both_switches`: `1 passed; 0 failed`, 26.70 s. This uses the candidate CLI through TypeScript → Rust → TypeScript, retains one execution, and checks store schema/WAL and saved current results. The initial debug binary exceeded the packer's 256 MiB cap; after stripping debug symbols, the compiled test executable ran directly to avoid Cargo relinking it. Two earlier hook filters accidentally selected zero tests and the first diagnostic did not compile; neither is counted as validation.

## What fits and limits

- Local and routed regrow tests distinguish content edits from structural/configuration changes, and refresh only reached walks after completed runs. Adapter recreation and environment invalidation revoke reuse; publication tests join ongoing listing work and still compare disk afterward.
- The install memo is local to one comparison, keyed by lock location and bytes. Each project still searches for its own lock; the next comparison gets a fresh memo. Package vectors cover shared installs, linked patches, cycles and missing installs. No other wrong-result scenario was proven in this change.
- No store schema or rollback mechanism changed. The new caches are per engine rather than durable shared state. Cross-worktree edits, daemon restart and every symlink/ignored-directory permutation were not independently exhaustively probed. Passing focused cases are not a full-suite claim.
- Accepted slower alerts and R9's existing timing/idle failures are outside this review. No unrelated repairs were made.

Two local `squeal status --wait 60000 docs/specifications/032-rust-core/reviews/beta-7-r13.md` calls returned `Selection: unknown`, `remote dormant`, and `the deadline passed after 60.0 s` (revisions 2 and 3). The last exited 3. No affected-test verdict is claimed. The Boat sandbox was deleted; the deletion operation reports `stage: completed`, `status: completed`.
