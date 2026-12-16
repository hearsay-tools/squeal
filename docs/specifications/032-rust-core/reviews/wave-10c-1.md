# Wave 10c-1 review: 032-315 through 032-318

**FAIL 2deb11f611b30174e3ed6ffa365fe767d23bc01a**. Four proven blockers, no should-fix items or nits. Reviewed against 032 D2/D12/D14/D15, the slice brief and bench design section 1. No synthetic D15 exceptions needed.

## Verification

- `export GIT_NO_REPLACE_OBJECTS=1; git rev-parse HEAD origin/main` returned the candidate above and `c69fe7936e51bd07619fedbb8661fc74e3ff1015`. `git diff --check origin/main HEAD` and `git status --short` clean. 115 files, +6574/-1230. No `src/` or `plugins/` edits or new top-level integration binaries.
- `pnpm install --frozen-lockfile` (pnpm 12.15.0). On Node 26.13.0 and 22.19.0, `pnpm run` scripts: `lint` 5500 files, 3 warnings, 2 infos, no errors; `check:board` 161 files, 331 open/Triage, OK; `check:private` 6574 lines, OK (local denylist empty); `typecheck` and `build` exit 0, tree clean.
- `squeal checks` and `squeal status --wait 60000 $(git diff --name-only origin/main HEAD)` at revision 19: only `test/policy/board-layout.test.ts` selected and current. No collective verdict for unmatched paths. Zero known failures, one unknown of 2893. No full local Vitest run.
- `gh run list -c <candidate>` and `gh run view 49824129908 --log-failed`: Rust 49824130331 passed (Ubuntu x64/ARM, macOS 26); Private material 49824129946 passed. Rust parity 49824129908 failed in `hooks_and_settlement` (13 passed, 2 failed, B3). No full TS suite result listed.

Clean pinned Linux x64 boat.dev checkout, `rust/`, Cargo 1.100.1. Results below **per Node**, each first on PATH and set as `SQUEAL_NODE`, other as `SQUEAL_PEER_NODE`, `SQUEAL_REAL_HOSTS=1`, `SQUEAL_BIN=$PWD/target/debug/squeal`.

```sh
C=~/.cargo/bin/cargo
$C fmt --check                                                       # 0
$C tree --locked -p squeal-cli                                       # 0
$C clippy --locked -j 2 --features squeal-daemon/daemon-allocator --all-targets -- -D warnings  # 0
$C build --locked -j 2 -p squeal-cli --bin squeal                     # 0
T="$C test --locked -j 2"; S=--test-threads=1
A="$T -p squeal-engine --test assembly"; D="$T -p squeal-daemon --features daemon-allocator"
B="--lib --test store_and_engine --test daemon_service --test hook_process"
$T -p squeal-code-pass -p squeal-lint -- $S                           # 42 + (2 + 50) passed
$A -- $S                                                             # 50 passed
$A -- --ignored groups:: coverage $S                                  # 7 passed
$D $B -- $S                                                          # 270 + 72 + 150 + 0 passed
$D $B -- --ignored analysis:: warm:: coverage:: remote_dormant:: $S    # 0 + 11 + 2 + 5 passed
$D --test store_and_engine -- --ignored remote::dormant:: $S          # 8 passed
```

## Blockers

Paths start at `rust/crates/`; `D` is `squeal-daemon/src`. B1, B2 and B4 used external scratch-only probes with `squeal-daemon/tests/common/engine` fixtures. All four reproduced on both Nodes.

### B1. Proven: lint reads through a source symlink (032-316)

`D/registration/analysis/mod.rs:230-251` accepts present blobs, including link text (`squeal-engine/src/revision/disk.rs:152-160`). `D/registration/analysis/lint.rs:186-204` passes them to `squeal-lint/src/pass/parts.rs:124-135`, which calls `fs::read` before comparing the blob. A hash mismatch is too late to prevent the read.

1. Use `Repo::live(journal::PASS, false)`, link installed ESLint into `node_modules`, write `{}` to `package.json` and `export default [{rules:{'no-debugger':'error'}}];` to `eslint.config.mjs`. Add `"lint":{"enabled":true,"tools":["eslint"],"include":["subject.js"]},"checks":[{"name":"style","lint":true,"at":"edit"}]` to the config.
2. Write `debugger;` in `../shared.js`, link `subject.js` to `../shared.js`, start via `single_slot` and `refresh(false,end())`. Trace with `strace -f -yy -e trace=openat,read`.
3. After no-follow opens returned `ELOOP`, lint opened `repo/subject.js` with `O_RDONLY|O_CLOEXEC`, got a descriptor for `shared.js` and read 9 bytes. Revision 0: `pending=true`, `problem=false`, `fail=0`, `unknown=0`, `wakeAt=null`.

Use a root-relative non-following reader for all lint source reads, including held/key paths. Require regular files, define the unavailable state and test recovery on replacement by a regular file.

### B2. Proven: a warm sibling misses a committed CRAP failure (032-317/318)

`D/journal/coverage.rs:42,71` sets only the producer's flag (`D/journal/mod.rs:121-126`). Only that registration consumes it (`D/registration/drive.rs:93-97`). A sibling with unchanged test inputs has no reason to rejudge (`D/registration/analysis/mod.rs:184-229`).

1. Commit the `score(0)` source, test and config from `squeal-daemon/tests/registration/coverage.rs:242-256` before `repo.linked()`. Link the same Vitest into both roots. Use `single_slot`, the same `gated` bundle for both and normal table wire (omit `rewrite`).
2. Start A. Hold the mapper at `../started` after Main. Start B and wait for its inherited file to be current. Confirm `runs=1`, `coverage=0` and both `coverage:<wt>` summaries `pending/record` for `subject.js`.
3. Create `../release`. Wait for A's failure, allow 2 s, call B's `refresh(true,end())` and allow 1 s. Now `runs=1`, `coverage=1`, A `judged`, `fail=1`; B still `pending/record`, `fail=0`, no wake. Both at revision 0, B's test current.

Publish a bounded clone-wide post-Code notification or generation for matching consumers. Retain it across in-flight reads and dormancy. Assert both roots rejudge at revision 0 with one Main run, no replay.

### B3. Proven: recorded Stop fixtures collide with the live Code owner (032-316)

```sh
RUST_BACKTRACE=1 $D --test hooks_and_settlement -- --ignored recorded_stop::delta::changed_group recorded_stop::delta::marks::slow_pending $S
```

Both `changed_group_and_side_only_news_share_the_same_recorded_cut` and `marks::slow_pending_then_matched_is_paid_only_for_the_accepted_cut` failed at `squeal-daemon/tests/delivery/rig.rs:87:28` (`fixture job failed`, `mixed -> Rig::sql -> Rig::job`). The live owner started by `tests/recorded_stop/mod.rs:24-85` already wrote `recount:<wt>` (`squeal-code-pass/src/pass/meta.rs:232-240`; Code WAL trace: revision 0, reason `first`, threshold 20). `tests/recorded_stop/delta.rs:11-12` unconditionally inserts that key again. Replace the fixture's recount after retirement, keep the delivery assertions and rerun Rust parity.

### B4. Proven: first-pass lint bypasses shared admission (032-316)

`D/registration/analysis/lint.rs:204` always sets `refused: None`. `squeal-lint/src/pass/parts.rs:234-241` treats that as a grant. No worker slot is charged. This breaks design section 1 admission and spec 017 D7 (`src/core/lint/pass/parts.ts:265-277` in the TS reference).

1. Use `Repo::live(BLOCK, true)`, `repo.linked()` and `single_slot`. Configure B as in B1 but with a regular `subject.js` containing `debugger;` and baseline `lookup-only`.
2. Start A, wait for `a.temp()/starts` and `usage().local == 1`. Withhold `go`. Start B, refresh, make no edits and wait for B's revision 0 lint observation.
3. B finished (`pending=false`, `fail=1`) while A was still running. Usage stayed `local=1, reserved=0, unleased=0`. Only then release A.

Take a scoped backlog permit per first/idle part, persist refusal and wake for retry, account for edit parts as running and release on all exits. Test that B waits until A releases the slot.

## What fits and next inputs

- `rust/Cargo.lock` adds only daemon path edges to `squeal-code-pass` and `squeal-lint`. The CLI tree excludes both passes, daemon and engine. No OpenSSL, native-tls, aws-lc-rs, tokio, reqwest or hyper. `unsafe_code = "deny"`. Scratch opens revalidate existing databases with no-follow. No live user store writes observed from the candidate.
- 315: borrowed snapshots and owned SQL batches keep parser, provider, filesystem and git work outside transactions. No nested transaction or savepoint on daemon paths. Standalone stores, rollback, replay and cache tests passed.
- 316: acknowledged snapshots feed bounded coalescing workers, no second watcher. Registration, policy, revision and input changes fence publication; stale ESLint work retained the newer delta. Retirement joins producers and fences Main, Code and Lint. Lint groups bypass test lanes; unsupported triggers fail explicitly.
- `hook_process` live oxlint, ESLint (`dist/cli/lint-worker.mjs`), complexity and CRAP all showed failure, recovery and quiet repeats through edits, scratch `lint.sqlite`/`code.sqlite`, daemon observations (including `code.measures`) and native hooks. This is not a public CLI scratch reader.
- 317: exact `dist/coverage/provider.mjs`, flight/producer binding, non-following temp reads and bounded pinned-Node `dist/cli/coverage-map.mjs` Worker. Cancellation, link rejection, late edit, legacy sources, stuck mapper cleanup and failed sidecar without Main replay passed. Same-revision rejudgment works for the producer.
- 318: 2/2 unchanged files inherited, zero peer runs including restart; one changed key ran locally before or after join. Commit recheck and ack retention protect newer own evidence. Restart partitions own/inherited witnesses without allowing foreign seeds. Incomplete and withdrawn keys do not qualify.
- Repair B1-B4 before paired work. Benchmark not run. For 319-321 verify 500/500 inherited with zero peer runs, then compare unchanged TS 0.1.812 with repaired pinned Rust on boat.dev (`ref,wt-3,wt-6` and `size-l`). Include provider and mapper cost. The two-file proof is not scale evidence.
