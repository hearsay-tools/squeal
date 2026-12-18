# Wave 10d-A R2: 032-325 startup completion

**Verdict: FAIL** `7690deb3b0d706df742cfbcdbe5532933f76556d` (`cand/032w10d-a-r2`).
One proven blocker, no should-fix items, no nits. Both original watchdog
cuts now fail the fixture as required. The remaining part of B1 is the
[repair brief](../tasks/wave-10d-a-repair.md)'s explicit deadline for
**the completion datagram**. The timestamp proves timely return from `stdio`,
not timely emission of that datagram.

## Verification

Clean Linux checkout before writing this review:

```sh
export GIT_NO_REPLACE_OBJECTS=1 PATH="$HOME/.cargo/bin:$PATH"
git rev-parse HEAD  # 7690deb3b0d706df742cfbcdbe5532933f76556d
git status --short  # empty before and after the probes
git diff --check b373bc6f41..HEAD  # empty
git diff --stat b373bc6f41..HEAD   # 10 files changed, 429 insertions(+), 57 deletions(-)
git diff --exit-code b373bc6f41..HEAD -- rust/crates/squeal-daemon/{src/{writer,journal,registration,socket,service},tests/{registration,common/engine/journal.rs,writer}} rust/crates/squeal-cli rust/Cargo.lock
# exit 0, no output
pnpm install --frozen-lockfile  # Done in 224ms using pnpm v12.15.0
pnpm run lint  # exit 0, Checked 5519 files in 1947ms. No fixes applied. 3 warnings, 2 infos
pnpm run typecheck  # tsrs --fast --noEmit, exit 0
~/.codex/plugins/data/squeal-hearsay/bin/squeal checks  # default tests only, not Cargo
~/.codex/plugins/data/squeal-hearsay/bin/squeal status --wait 60000 $(git diff --name-only b373bc6f41..HEAD -- rust)
# Twice: Revision: 0. No verdict: Tests not listed: remote dormant
```

No affected pass claimed. No `pnpm run build` per Wave 10d-A shared rules.
No local full suite. Focused checks and [R1's original trace loop](wave-10d-a.md):

```sh
cd rust
rustc -V  # rustc 1.100.1 (20ddd0171 2026-11-25)
cargo fmt --check  # exit 0
export CARGO_PROFILE_TEST_DEBUG=0
hold() { ~/.codex/plugins/data/squeal-hearsay/bin/squeal hold -- "$@"; }
d() { hold cargo test --locked --offline -j 2 -p squeal-daemon --features daemon-allocator "$@"; }
d --test hook_process --no-run  # Finished test profile in 1m 10s
for pair in 26.13.0:22.19.0 22.19.0:26.13.0; do
  export SQUEAL_NODE="$HOME/.nvm/versions/node/v${pair%:*}/bin/node"
  export SQUEAL_PEER_NODE="$HOME/.nvm/versions/node/v${pair#*:}/bin/node"
  d --test hook_process -- --include-ignored fixture::start:: hook_owner_reports_commit_before_visibility_and_final_drain failure_across_launch_does_not_wait_for_a_quiet_sibling empty_start_then_disconnected_startup_and_resume broken_stderr_across_launch_keeps_the_wake
  sed -n '/^for N in 1 2; do$/,/^done$/p' ../docs/specifications/032-rust-core/reviews/wave-10d-a.md | bash
done
```

Read the Rust result, not the tracer's exit code. The unmodified controls
were `ok. 8 passed; 0 failed` in 12.91 s and 12.79 s. Every injected run
reported `FAILED. 0 passed; 1 failed` at `fixture.rs:176:33`, with `Ready`,
active matching registration and `without matching native success`. Each
`write` below returned its full length with `(DELAYED)` in the trace. The
watchdog thread called `exit_group(0)` before the hook could send `complete`.

| Node first | N | Delayed message | Hook / watchdog TID | Test duration |
|---|---:|---|---|---:|
| 26 | 1 | joined 83.19232ms | 1479585 / 1479587 | 2.47 s |
| 26 | 2 | silent 80.825629ms | 1479776 / 1479778 | 2.46 s |
| 22 | 1 | joined 83.715692ms | 1482325 / 1482327 | 2.47 s |
| 22 | 2 | silent 83.31651ms | 1482498 / 1482500 | 2.47 s |

Additional controls from `rust/`, same exports. First command with Node 26
first, second in both orders. These alter only the injection and trace list.

```sh
sed -n '/^for N in 1 2; do$/,/^done$/p' ../docs/specifications/032-rust-core/reviews/wave-10d-a.md | sed 's/in 1 2;/in 1;/;s/write:delay_exit/exit:delay_enter/;s/trace=write,exit_group/trace=write,exit_group,exit,futex/' | bash | tail -65
sed -n '/^for N in 1 2; do$/,/^done$/p' ../docs/specifications/032-rust-core/reviews/wave-10d-a.md | sed 's/in 1 2;/in 3;/;s/delay_exit/delay_enter/;s/trace=write,exit_group/trace=write,exit_group,futex/' | bash | tail -65
```

- Hold watchdog thread 1491311 at `exit(0)` for 2.3 s. Hook 1491309 waits in
  join, then exits without sending `complete`. Correct rejection with `joined`,
  `silent`, Ready and active. `FAILED. 0 passed; 1 failed` in 2.47 s.
- Hold entry to the third `write` for 2.3 s. Both runs passed. Details below.

CI: `gh run list --commit 7690deb3b0d706df742cfbcdbe5532933f76556d --json databaseId,name,status,conclusion,attempt`
and `gh run view <id> --json jobs`. Attempt 1: Private material 50257163660
passed. Rust 50257163646 Ubuntu x64 and ARM passed, macOS 26 pending.
Rust parity 50257163842: kit, CLI/engine, floor-first clone and native hooks passed, dev-first
native hooks failed. Dev-first clone pending. No TypeScript
CI listed. `gh api repos/{owner}/{repo}/actions/jobs/155006554366/logs --allow-escape-sequences`
shows `92 passed; 1 failed`: `endings::claude::private_waiter_trims_a_rekey_then_reselects_for_timeout_seen`,
unchanged `tests/hook_process/endings.rs:143:6`, `DatabaseBusy, extended_code: 5`.
Not 261. No established link to B1. Reported to coordinator, not counted as a
review blocker.

Coordinator relayed repair worker evidence: 300/300 startup and launch checks
(25 rounds per order), 4/4 disconnected and broken-output controls, 34 hook
protocol tests, workspace allocator Clippy passed. Not independent repeats.
Step 6c: coordinator reports no paired boat.dev run for 10d-A (error-path
recovery and once-per-start socket publication, no hot-path change). No
benchmark result claimed.

## Blockers

### B1, remaining deadline case (proven): a late send carries an early timestamp

`rust/crates/squeal-daemon/src/bin/squeal_dev/hook/mod.rs:121-127` samples
elapsed time and checks `entry.deadline` **before** `send`. The watchdog is
already gone. If this thread stalls between the check and the kernel sending
the datagram, nothing invalidates the old timestamp. `tests/hook_process.rs:98-102`
waits for the child first. `tests/hook_process/history/start.rs:29-50,108-112,130-147`
then reads the queue and tests only the embedded nanoseconds. The boundary
unit test passes because it injects a late *value*, not a late *write*.

The `N=3` command above uses `delay_enter`, not `delay_exit`: delay before
writing, not after queueing. With Node 26 first, TID 1484090 exited, hook
1484088 returned from join, then `write(3, "complete ... Silent 80127697", 90`
resumed `= 90 (DELAYED)` 2.300113 s later. With Node 22 first, hook 1485486
sent `Silent 85072550` after a 2.300124 s delay. Both printed
`test result: ok. 1 passed; 0 failed` in 2.57 s. In both cases the **native
decision was timely** and no watchdog exit was masked. The fixture nevertheless
accepted a completion datagram emitted past 2 s, contrary to repair requirement
3. This is a private fixture proof gap, not a daemon registration failure.

**Repair:** require positive evidence that the completion write itself finished
before the original deadline. For example, only after a full successful send,
sample the same origin again and send a separate probe-only receipt for that
attempt if still in budget. Require that receipt in `completed`; fail closed
on missing proof. The receipt attests the previous write, not its own delivery.
Do not use the time of the later Stats query or change shell exit, output,
watchdog, registration or vote handling. Cover a stall at the send and repeat
all three cuts plus the disconnected controls in both orders.

## Should-fix

None.

## Nits

None.

## What fits

- `src/invocation/mod.rs:116-135` returns `Outcome`. Arm failure is `Miss`
  with exit 0. Early returns drop the timer; returning `port.outcome` drops
  the remaining `Driver` fields. `Watchdog::drop` disconnects and joins before
  the sole `stdio` caller can send its final `Decision`. No change to `run`.
- The probe preserves `joined` and `silent`/`prepared`. The same socket and
  binding report the actual decision, not a guess from exit code, output or
  vote. `silent` requires `Silent`; `prepared` accepts `Silent` or `Output`,
  including deliberate pipe loss. `Miss`, wrong IDs, wrong order, extra or
  missing messages and elapsed values at or above 2 s fail. The new forced
  post-prepare expiry exercises the real timer with an active registration.
- Stats still pins the launched PID, original incarnation, sole active expected
  worktree and registration. Observation has its own 10 s bound. No replay.
- `git diff --name-only b373bc6f41..HEAD` shows only the prior review, repair
  brief, hook notes and implementation, `invocation/{mod.rs,NOTES.md}`
  (coordinator-authorized), `fixture.rs` and `history/start.rs`. No changes
  to 032-324, 032-326 or 032-327. R1's other conclusions stand.

## Inputs for Wave 10d-B

Resolve the final send deadline and re-review the new SHA before proceeding.
Track the separate dev-first SQLite 5 failure without generalizing the 261
retry. Check exact-candidate CI including macOS 26. Carry forward R1's
032-328 through 032-333 inputs: isolate actual handoff, rejection, expiry and
500 ms boundaries, preserve contention and golden ordering, and keep process
and HUP cases separate from the POOL transport.
