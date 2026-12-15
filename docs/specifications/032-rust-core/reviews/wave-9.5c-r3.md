# FAIL 127ef8c7e080ecd7d26caeaf22df1f0e8627500c

Wave 9.5c R3, `cand/032w9.5c`, rows 032-297 through 032-300. **1 proven blocker, 0 should-fix, 0 nits.** Both [R2](wave-9.5c-r2.md) I/O reproductions pass. The [repair](../tasks/wave-9.5c-repair-r2.md) introduces a lifecycle regression in fresh publication: switching a `command` machine from private to shared can prevent reuse and provision another machine on every restart.

## Verification

`GIT_NO_REPLACE_OBJECTS=1`. Clean review worktree and separate Linux x64 boat.dev checkout at the same commit. Delta `b2c7d28344..HEAD`: 8 Rust files (+455/-65), plus the R2 review and repair brief. Output excerpts:

```text
git rev-parse HEAD                      127ef8c7e080ecd7d26caeaf22df1f0e8627500c
git diff --shortstat bfab4156ef..HEAD   117 files changed, 15904 insertions(+), 39 deletions(-)
git diff --check bfab4156ef..HEAD       exit 0
git diff --check b2c7d28344..HEAD       exit 0
git diff --name-only bfab4156ef..HEAD -- src plugins   (empty)
pnpm install --frozen-lockfile          exit 0, pnpm 12.15.0
pnpm run lint                           Checked 5486 files. No fixes applied. 3 warnings, 2 infos, exit 0
pnpm run typecheck                      exit 0
pnpm run build                          exit 0
git status --short                      (empty)
pnpm run check:board                    161 files, 330 open and Triage rows, ok
pnpm run check:private                  15904 added lines in 117 files over bfab4156ef12a59525eda597e0850f4b59d75440, ok
cd rust                                 rustc 1.100.1
~/.cargo/bin/cargo fmt --check          exit 0
~/.cargo/bin/cargo clippy --locked -j 2 -p squeal-remote --all-targets -- -D warnings   exit 0
~/.cargo/bin/cargo tree --locked -p squeal-remote       239 lines
  --target x86_64-unknown-linux-musl     239 lines
  --target aarch64-unknown-linux-musl    241 lines
  --target aarch64-apple-darwin          253 lines
grep -Ec 'openssl|native-tls|aws-lc-rs|tokio|reqwest|hyper|rustls-native-certs|schannel'   0 each
~/.cargo/bin/cargo test --locked -j 2 -p squeal-remote --test remote
Node 26.13.0  real TMPDIR               329 passed; 0 failed; 0 ignored; 22.19s
Node 26.13.0  symlink                   328 passed; 1 failed; 0 ignored; 21.08s
Node 26.13.0  symlink retry             329 passed; 0 failed; 0 ignored; 15.44s
Node 22.19.0  real                      329 passed; 0 failed; 0 ignored; 25.53s
Node 22.19.0  symlink                   329 passed; 0 failed; 0 ignored; 17.39s
```

Fresh scratch `HOME` and `TMPDIR` per run. All handoff, publication and provider boundary cases passed on the first run in every cell. The first Node 26 symlink run failed `tree::ownership::dead_unowned_and_live_locks_are_distinct` at `tests/remote/tree/ownership.rs:36`, the second `recv_timeout(150 ms)` assertion. The whole cell passed unchanged on retry. Neither tree lock nor test changed in the slice. Cause unverified. Target trees check dependencies, not builds.

`squeal status --wait 60000 $(git diff --name-only bfab4156ef..HEAD)` at revision 0: `test/policy/board-layout.test.ts` current, no known failures. No closure for Rust or spec documents. Worktree: 1 unknown of 2892. No local full Vitest suite. No step 6c benchmark: unshipped remote library, no change to the running daemon, stores, scheduler, harness hooks or delivery.

`gh run view <id> --json headSha,name,status,conclusion,attempt,jobs` confirmed the reviewed SHA for all three runs, attempt 1. Rust `49594669350` passed on Ubuntu x64, Ubuntu ARM and macOS 26. Private material `49594669623` passed (local denylist empty). Rust parity `49594669332` pending at inspection: parity tests passed, clone daemon step running.

## R3-B1 · proven blocker · 032-297/300: private predecessor breaks shared publication

Paths relative to `rust/crates/squeal-remote/src/`. Spec 026 D7.2 allows a hook to select or provision a machine. `sleepOnIdle` comes from its answer. D15.1, D15.3 and D16.3 require a shareable machine to be leased and reused before provisioning another. This is a D15 lifecycle and side-effect difference, not wording.

**Reproduction.** One worktree `a`, unchanged repository, provider, acquire argv and registry. Start a new `share_machine` for each cycle, reach once, then `release()` and inspect the file. The shell hook logs `alloc` and reads a JSON answer from a scratch file: `{"v":1,"id":"old","destination":"box","sleepOnIdle":false}`. Change only the ID and `sleepOnIdle` for later answers. Log wake and release separately. No permission failure, concurrent writer or expiry needed. Reproduced with the normal clock and keep settings.

```text
answers if called                  Rust reaches                  registry after final exit
old/private, box/shared, new/shared old, box, new                 old Awake leased, box Awake leased, new Detached
old/private, fixed/shared, fixed/shared   old, fixed, already registered   old and fixed Awake leased
fixed/private, fixed/shared, fixed/shared fixed, already registered twice  fixed Awake leased (private)
```

Each trace called acquire three times and wake zero times. With a shared answer from the start Rust allocated once and woke twice. The candidate's built TypeScript `shareMachine` on Node 26.13.0 with the same hook and three transition traces acquired twice, woke once and ended each trace with only the second machine detached and unleased. This comparison concerns acquisition and registry state, not release-hook counts.

**Cause.** `machine_share/acquire.rs:44-48,54-71` selects the private path from the previous record. `claim_for_use` marks matching rows awake (`registry/store.rs:253-272`) but the private path returns no shared claim. Previously that path replaced the worktree record via `db.record`, like `machine-share.ts:664-665` and `machines-store.ts:78-80`. Now `acquire.rs:156-164` sends a shared answer through `PendingFresh::record` with `stale: None`. Lines 17-30 reject even the worktree's own same-ID private predecessor. With a different ID, `lease/acquired.rs:19-27` keeps the predecessor because the new machine is shared. That stale private row forces the next start down the private path again. It marks even the detached shared row leased, skips shared selection and runs acquire again.

**Fix and proof.** Carry the specific private predecessor claimed before provider I/O into the checked publication and pending retry. Under the lock, revalidate that it is still the caller's non-deleting private row. Replace just that row atomically with the shared lease, including a same-ID upgrade. Never exempt a foreign, shared, ambiguous or deleting collision. Do not revert to unchecked `record`. Cover same-ID and different-ID transitions through a third start, including transient publication failure and a successor taking the ID. Assert no extra provisioning, no stale awake row, one detached shared record on clean exit and no release of a successor.

## What fits

Independent scratch executable (`rustc --edition 2024` against the test-build rlibs), unprivileged user, real command hooks, gated by files, separate roots under one scratch home. No live machines or user stores.

- **R2-B1 closed.** `registry/store.rs:163-229` locks before reading. Only `NotFound` starts empty. I/O errors propagate, invalid documents fail closed except legacy `record` recovery, and a refused checked edit returns before serialization or rename. `machine_share/loss.rs:110-130` discards on failed confirmation. Gated both a claimed wake and a retained wake, handed `cmd:box` to `next` in a foreign scope at `LEASE_TTL_MS + 2`, then resumed. Both readable controls reported lease lost. Both `000` reads returned `Permission denied (os error 13)`. Restored `0600`: original bytes, inode and `next` lease unchanged before and after release in all four cases. No extra hook calls.
- **R2-B2 original failures closed.** `acquire.rs:183-217` requires `Ok(true)` before holding a fresh shared ID. `owner.rs` keeps pending separate from current. `exit.rs:40-77` retries only registration (250 ms budget, sleeps up to 25 ms), then releases outside the lock. Gated `a` after allocation, optionally registered `b` with the same ID, optionally waited for `ending()`, then denied directory writes (`0500`). Transient cases restored `0700` in the write-error logger. Each case allocated once for `a`. Repeated `release()` did not duplicate cleanup.

```text
fresh cmd:box                        a reach / awake        effect of a through exit
normal                               success / true         confirmed lease, one daemon-exit, detached
normal, exit during acquire          refused / false        one daemon-exit, detached
collision, normal or transient       refused / false        b bytes and inode unchanged, no release
collision, transient during exit     refused / false        b bytes and inode unchanged, no release
transient, normal or during exit     refused / false        one daemon-exit, detached
recovered only at later release      unresolved / false     one daemon-exit, detached
persistent through exit              refused / false        no release; logged cmd:box: cleanup unresolved (263 ms)
```

## Should-fix and nits

None. R1 B2, B4, B5 and B6 stay closed. No new D15 exception.

## Inputs for the next wave

Repair only the private-to-shared transition and recheck the collision controls. Apply the step 6 repair-budget decision before a third repair on this mechanism. Keep slot before machine, 60 s heartbeat, 10 min expiry subject to liveness, 20 s exit eviction budget. Reach, refresh Git, checked serial open, hold the Git read lease during use, drain before release. No provider I/O under the registry lock.
