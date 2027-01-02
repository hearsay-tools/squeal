# 032-1395: waits that share a comparison

PASS `55c0a145b1..c539dc3470`. No blockers. Three notes and a wording fix.

## Checks on the head

GitHub 53252626466: `pnpm install --frozen-lockfile`, `pnpm run build` (clean tree),
`cargo build --locked -p squeal-cli` and `cargo test --locked --no-fail-fast -p squeal-cli` with
`status_wait:: --include-ignored --test-threads=1` passed (103 unit, 304 integration, including the slow
comparison, on both Node 22.19.0 and 26.13.0). Both jobs hit 42 minutes during registration.

Run 53256926877: `cargo test --locked -p squeal-daemon --features dev-harness` with
`--include-ignored --test-threads=1` passed 418 per Node, including all three new tests.
That covers registration, bell, remote, hosted and root lock (excluding the child helper).
`pnpm run lint` passed with 23 warnings and 2 infos; `pnpm run typecheck` passed.

Squeal listed no checks; `status --wait 60000` on the five Rust sources gave no verdict
(daemon stopped, revision 0). Private material check passed. Full CI and benchmark unverified.

Started `random-hunt` first (53252364466, `beside=true`): seeds 1 to 4 clean, 112 steps,
8,192 results. That checks the engine, not the command.

Run 53253186799 alternated base and head on one host, seeds 8733, 4213 and 20270102.
Each time 20 commands waited together for 18 s at most. Before forwarding each first named
question, the relay waited 0 to 120 ms at random, then broke the test or its import, changed
and restored the import, or wrote another file. It also simulated other results landing.
In 9 base and 10 head waits it could not move every checkpoint. All 120 edits ran. I checked
both JSON answers, current state, verdict and exit against the resulting files.

| Version | Waits | Pass | Fail | Wrong | Stale current | Missing |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Base | 60 | 30 | 30 | 0 | 0 | 0 |
| Head | 60 | 30 | 30 | 0 | 0 | 0 |

## What holds

The owner keeps the first poll's start across turns. A change, error or timeout proves
nothing. Later requests need another comparison. Each reply uses its own names and deadline;
the service rechecks the root and registration. HEAD reporting waits behind the queue. As on base,
an unrecorded import edit after its scan can escape that look. The guarantee does not
extend through printing.

Run 53253514180: dropped the first caller and two of 16 queued callers, including the next
leader. The extra call was refused; all 14 remaining got current results in two comparisons.
Stopping the owner gave all seven callers `BrokenPipe`.

## Proven, not blocking

- `drive/shared_look.rs:15`: after a refusal, new mail can go before queued waits
  (`drive.rs:320`). In a driver probe with 16 left, `until` gave an unrelated `Fresh`
  comparison 2.4 s instead of 100 ms (53253514180). Its caller still times out. Use only
  its own deadline unless the command is `Last`.
- `status_wait/own_proof.rs:84-113`: the first round allows 1 s including a predecessor,
  then 1.5 s of ordinary looks. A single failed question that used the whole round can
  double the next one. Half the remaining time and the wait deadline still bound it.
  The two-round test fairly checks retries. Keep a short control too. With artificial delays of
  1,250 ms for the question and 1,350 ms for the next proof, `--wait=2200` passed on base
  and gave `unsynced` (3) on head (53253186799). Less margin, not a loss shown in normal use.
- `drive/shared_look.rs:78`: accepting late calls broke the partition test, not the two
  integration tests (53253058481; the script also stopped before its second mutation).
  Bypassing the change check at line 56 left all three green. My extra test grew the imports
  from a second worktree between projection and the final check. It got `WouldBlock` on head
  but `current` with the mutation, failing as intended (53254871631). Keep this case.

Wording: update `tasks/032-1395.md:54,146` (500 ms total, no retry) and
`named_proof/edits.rs:81` (600 ms no longer forces a timeout).
