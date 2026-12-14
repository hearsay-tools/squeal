# Wave 7q-a independent review: 032-267 to 032-269

FAIL ac61dff48162eb212c48ee07f27c506f9052e544

Two proven blockers: an exit-code regression and a failed Rust gate. One should-fix, two nits. No proven Slow runtime regression. Do not land this SHA.

## Verification

`export GIT_NO_REPLACE_OBJECTS=1`. `git rev-parse HEAD origin/cand/032w7qa` printed the verdict SHA twice. `git diff --shortstat b02f0f5bca..HEAD`: 151 files changed, 1286 insertions, 9449 deletions. `git diff --check b02f0f5bca..HEAD` and `git status --short`: empty. C, D and H below mean `rust/crates/squeal-{cli,daemon,hooks}` respectively.

- Linux x64, Node 26.13.0. `pnpm install --frozen-lockfile`: done in 286 ms, pnpm 12.15.0. `pnpm run lint`: 5483 files, 3 warnings, 2 infos, no fixes. `pnpm run typecheck`: exit 0. To keep the build outside the worker tree: `git clone --shared --no-checkout . <temp>`, `git checkout --detach <verdict SHA>`, `git rev-parse HEAD`, `pnpm install --frozen-lockfile`, `pnpm run build` in the clone: same SHA, exit 0, `git status --short` empty before and after.
- `~/.codex/plugins/data/squeal-hearsay/bin/squeal checks`: 0 listed, no Cargo coverage. `status --wait 60000` twice on D `src/service/private/wait.rs`, D `src/socket/pair.rs`, H `src/shell/mod.rs`, C `src/main.rs`: revision 0, “Selection: unknown, not empty”, remote dormant, no verdict. Ran Cargo under `squeal hold --`. After drafting, `status --wait 60000` returned on quiet: no test affected by the review at revision 1. No local full suite.
- `gh run list --commit $(git rev-parse HEAD)` and `gh run view 49272674882 --log-failed`: Rust attempt 1 failed on macOS 26 (B2). Ubuntu x64 and ARM passed. Private material 49272674928 passed. Rust parity 49272674999 in progress at review: CLI parity, host probes, hook fixture drift, shims and engine step passed. Daemon and native process matrix not verified complete. No ordinary TypeScript CI run listed for this SHA.
- No launcher benchmark job or result. [Phase 3a](../status.md) keeps the paired launcher comparison for Wave 10. The shipping launcher would run TypeScript, not this scratch path. No timing claim.

Focused commands in `rust/`, `SQUEAL_BIN` unset. Node pairs below are absolute `SQUEAL_NODE` and `SQUEAL_PEER_NODE` paths, versions 26.13.0 and 22.19.0. Counts exclude nested child output.

```sh
c=~/.cargo/bin/cargo
"$c" fmt --check                                      # exit 0
"$c" tree --locked -p squeal-cli --depth 1            # worktree, no daemon or hooks
"$c" test --locked -j 2 -p squeal-hooks --test shell  # 18 passed
"$c" test --locked -j 2 -p squeal-cli --test version  # 2 passed
"$c" test --locked -j 2 -p squeal-cli --bin squeal    # 8 passed
d() { "$c" test --locked -j 2 -p squeal-daemon --features daemon-allocator "$@"; }
d --bin squeal-dev -- provider::slow --test-threads=1  # 3 passed
# 26/22
d --test dev_hook                                      # 34 passed, 1 ignored helper
d --lib --test hook_process -- arrival:: --include-ignored --test-threads=1 # 11 + 2 passed
d --test invocation -- slow --test-threads=1           # 4 passed
# 22/26
d --test pair -- --test-threads=2                      # 11 passed
d --lib --test hook_process -- private_hold_requires_an_active_pair_at_commit history::waiting::private --ignored --test-threads=1 # 1 + 3 passed
# Linux control for B2
d --lib -- slow_record_cannot_invalidate_fast_during_git registered_fast_rotates_then_offers_only_on_the_original_epoch retired_epoch_and_arriving_engine_cannot_resume_fast --test-threads=3 # 3 passed
```

## Blockers

### B1 [proven] Unsupported `hook` can panic instead of exiting 2

C `src/main.rs:32-34`. Row 032-268 requires “`squeal hook ...` exits 2 as an unsupported command”. The removed early `args_os()` path accepted an OS path without decoding it. Now `std::env::args()` decodes **every** argument before rejecting the command. A legal Unix filename need not be UTF-8. Reproduced from the repository root in Bash:

```sh
rust/target/debug/squeal hook; echo $?  # 2
rust/target/debug/squeal hook --scratch $'/tmp/\xff' codex session-start; echo $?
# thread 'main' ... panicked ... library/std/src/env.rs:877:51:
# called `Result::unwrap()` on an `Err` value: "/tmp/\xFF"
# 101
```

Both stdout streams were empty. The second stderr is a panic, not the unsupported-command diagnostic. This is newly reachable for `hook`, not a request to change supported command semantics. Use `args_os()` and handle conversion failure with the usage refusal before `run`, without a lossy path conversion or restoring hook dispatch. Add an `OsStringExt::from_vec` subprocess case to C `tests/version.rs:31-44`. Require exit 2, empty stdout and the ordinary diagnostic. Keep `squeal-dev` on OS arguments.

### B2 [proven gate failure, cause unverified] Three daemon library failures on macOS

Spec goal 1 and 032-267 require the Rust job and affected daemon tests to pass. Job 151594692607, `cargo test --locked --features squeal-daemon/daemon-allocator`: `257 passed; 3 failed; 125 ignored`, exit 101. The three fixture files are unchanged in the range. This blocks on the candidate result, not a conclusion that D1 changed Fast behavior.

- D `tests/launch/entry.rs:133,181-272`, `slow_record_cannot_invalidate_fast_during_git`: child preflight did not return the expected eligible stamped reply. Parent `tests/launch/order.rs:33` reported “Slow overtook Fast's clear”. The parent observes a remaining mark, not proof Slow broke exclusion. This test uses a standalone RecordWait, not the new redirect.
- D `tests/service/fast/dispatch.rs:53`, `registered_fast_rotates_then_offers_only_on_the_original_epoch`: `Unavailable` unwrapping the verdict on the issued epoch, after obtaining the report.
- D `tests/service/fast/peer_fast.rs:156,228-246`, `retired_epoch_and_arriving_engine_cannot_resume_fast`: `Some(Unavailable)` instead of `Some(Conflict)`. The shared assertion cannot identify which of three rejections fired.

The three passed together on Linux. Get a green macOS job on the repaired candidate. If repeated, capture Git barrier release, preflight result and remaining budget in the first fixture. Label each rejection and record time left on the original Fast clock at admission, poll and verdict in the other two. Separate setup delay from a real authority failure. Keep the parallel matrix, refusal distinctions and deadlines. Do not retry a mutation or weaken assertions.

## Should-fix

**S1 [proven coverage loss, leak unverified].** D `src/socket/pair.rs:68-91,180-189`, `tests/invocation/slow.rs:219-249`. Deleting `tests/pair/slow_peer.rs` removed `cancellation_stops_a_blocked_receive_and_reaps_the_direct_child`. The surviving pair stall tests call `Pair::start` with no cancellation flag. The new cancellation case fires after redirect on an engine Poll. Neither drives cancellation during the long first-byte wait. Add a scripted `private-pair` child that confirms receipt then withholds the first byte. Cancel there, check bounded return, no second admission or vote, and `waitpid` reporting no unreaped child. Keep this case when merging test targets.

## Nits

- **N1 [proven]** D `src/socket/native/NOTES.md:11-13` still tells callers to keep `First::Ready` and use `Admit` with null engine. Replace with the single `ResumeSlow` after a checked redirect and clean child exit. Link to `src/socket/NOTES.md` rather than duplicating the protocol.
- **N2 [proven]** `docs/board/active/032-rust-core.md:14,21` still requires removing `squeal-worktree` and points to the former CLI hook notes. Coordinator: record the approved retention for C `src/status.rs:9` and point to D `src/bin/squeal_dev/hook/NOTES.md`. No product change requested.

## What fits

- **D1.** `rg 'observer_data|observer_proof|observer_time|dev\.observer|boot_id|ns/time|pair::slow' rust/crates/squeal-daemon`: no matches. The old issue, slot, transfer, restore, separate child and Tags 13/14 are gone. D `src/service/private/wait.rs` records once, closes ownership before sleep or Git, and redirects only after a Ready ping. D `src/invocation/native/mod.rs` checks pair token and stamp, requires EOF and successful exit, and sends the original Prepare to that incarnation once. Loss is terminal. D `src/service/hooks/drive/slow/history/ready.rs` checks generation, turn, harness, wait, policy and any accepted End nonce. It retains the group start and completed Git result, not a prepared report. The live path binds a first engine or stays unbound on that owner. A rotated Poll uses the issuing route for cancellation or verdict.
- **D15.** `src/harness/shared/stop-slow.ts:254-264` spends a name before `requestGroups`, even without a reachable endpoint. The approved difference lets Ready request a test group private could not dispatch, not repeat a sent request. `history::arrival` crossed the two-second look-back, kept the same wait row and original six-second group budget, observed dispatch and one hold. Lost output left delivery unpaid until the next prompt, then quiet. No claim that row identity alone counts attempts: the service test also checked writer submissions without an engine.
- **D2.** C manifest and lock entry drop daemon and hooks. Only the pre-existing unrelated `src/ps.rs:124` unsafe allowance remains in C. The synthetic fixture and its access check moved intact under the allocator-gated dev binary. The moved tests and both process arrival cases used that binary directly without `SQUEAL_BIN`.
- **D3.** H `src/shell/decision.rs`, `Port::{close,sent}`, context ordering and the nine public fields are gone. Private parsing still handles source, fork, batch edits and transcript filtering. H `tests/shell.rs` and `tests/shell/mod.rs` compare actual decoded Events and ordered root operations against the unchanged oracle, 114 rows and 23 harness/entry pairs. Stream bytes, exit and receipt order remain exact apart from `close` and `sent`, including commit versus abandon.

## Inputs for Slice 7q-b

Repair and re-review first. Q1: preserve allocator discovery, ignored Node cases and exact-child isolation when renaming binaries. Q2: retain the native `ResumeSlow` path, not a legacy client fallback. Q3 and S1: keep fresh versus recorded evidence distinct and pass the producer's progress bit, not parsed prose. Q4/Q5: validate settings and compare the actual generation, turn, wait, policy and handoff before binding. Release ownership before Git or sleep. Keep the one-hour outer clock, two-second admission cap, three-second handoff with two-second look-back and original group budget. S2: keep required-group selection in the daemon and preserve the pinned dispatch and single verdict. Lint production is still Wave 9 work.
