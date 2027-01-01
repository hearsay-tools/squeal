# 032-1333: a named status beside an edit's run

PASS. Zero blockers, one wording note and two baseline test failures.

`GIT_NO_REPLACE_OBJECTS=1 git rev-parse HEAD HEAD^1`:

```text
b6c4d9d93071ff3bb51d84acc70a9eb2e9a39fbe
17d4158580045a5afe82cab2ef912fbf665a9ff1
```

`git status --short` was empty. `git diff --stat HEAD^1 HEAD`: 7 files, +61/-5.
Only the private-material check was available on the head (53131149403, green).
`squeal checks` lists no Cargo tests. `squeal status --wait
60000` on the four changed Rust sources gave no verdict: the local daemon
was stopped at revision 0.

## Invariants from the code

- `squeal-daemon/src/registration/drive.rs:593` still rejects the wrong revision,
  an offset past the end, quiet or conflict. A flight can now admit a page
  without `ready`. `squeal-engine/src/assembly/status.rs:529` cannot mark any
  of its rows current when the control is not ready.
- There are two production issuers of `Explicit::Page`. `status_wait/live.rs:315`
  requires ready pages except for `beside_a_run`. The ordinary named and edit
  waits do not use that exception. `phases::collect` checks revision, count,
  withdrawals and edit sequence across pages. `Phases::of` matches project,
  path, key and revision. `selection.rs:131` cannot make a pass. It can show a
  current told failure running again, or make a noncurrent file pending without
  a verdict. The fallback changes neither sync nor demand.
- `status_wait/mod.rs:364` and `by_name.rs`: the early answer requires all
  selected files named, current, not told, with matching keys and failure
  states. It rechecks the disk/store and daemon. Success keeps `refreshed`
  true, excluding the fallback at line 583. Rejection of the early answer
  does not confer sync. The JSON aliases share the same decision.
- `run/live.rs:311` retries an unready page at the same offset, not a mutation.
  It retains the page fence. The socket deadline and 35 ms sleeps use the
  same end. `run/selection.rs:46` also checks readiness. This covers group,
  narrow, base and checkpoint inventory reads, `status_at/queue.rs:58` and
  `retry/evidence.rs:161`. Retry reads lanes for advice before the durable
  write, not to decide the write. Hooks issue no pages. The socket rejects
  other versions at ping and does not permit a cross-version page
  (`squeal-daemon/src/socket/client.rs:118,177`).

## Display regression

Linux run 53131430844, ten rounds per checkout. `cargo test --locked -p
squeal-cli --test cli --no-run` built both clean. For the repetitions only,
the harness in `tests/run/repo.rs` created its temporary directory under
`TMPDIR`. No production edits. The workflow recorded failures as data.

```text
cargo test --locked -p squeal-cli --test cli -- --ignored --test-threads=3 run::told::a_file_asked_for run::told::a_wait_holds_while run::told::a_told_failure_says run::told::a_manual_run_is_shown
base: 38 passed, 12 failed. Head: 50 passed, 0 failed.
```

- Base `tests/run/told.rs:553` failed 10/10 beside the edit. Before `retry
  d.test.mjs --reason environment`, the named line said `Stale (1): 1 pass:
  d.test.mjs; changed since then: out/x, src.mjs` as the footer reported a
  running file and an unconfirmed list. No verdict, not a false exit 0.
- Base line 459 also failed in rounds 4 and 8: `Unknown (1)` for a told
  failure, `1 of 1 test file (1 running)` in the footer.
- The head uses its own assertions. Queued now counts alongside running in
  the edit case. The told failure test permits one missed view between runs. Its green
  count alone does not establish that every status sample names the phase.

## Independent probes

Linux run 53133132676, workflow commit `1ee5bec900`. Both checkouts built
`cargo build --locked -p squeal-cli`, `git diff --exit-code` clean. The
following wall times are from debug builds on separate machines, not a
benchmark or a speed claim. In a two-file Vitest run, `d` re-created its
ignored input and ended while the second test was still going. All 40
`status d.test.mjs` calls exited 3 before that second test ended.

| Plain status, ms | samples | median | p95 | named running or queued |
| --- | ---: | ---: | ---: | ---: |
| base | 20 | 765.2 | 766.0 | 0 |
| head | 20 | 763.7 | 764.2 | 20 |

Head sample: `Pending (1): 1 running: d.test.mjs` and `Named test files have
no verdict: the daemon has not confirmed its list of test files yet`.

`run tests` deadlines, base / head ms, all exit 3:

- `d.test.mjs --wait 230`: 234.8 / 233.6. Request kept for listing.
- Missing listing executable `--wait 750`: 755.6 / 754.6. Request kept.
- Replacing `x.test.mjs` every 13 ms, `x.test.mjs --wait 420`: 425.3 / 424.0.
  Named pending, then `status --wait` exited 1 for the final broken file.
- In a separate group reload probe the configuration dropped six manual
  groups during a run. Plain status of the former manual file gave no
  verdict on either build. The wait asked its run and returned 0 with two
  current files. No panic observed. The head plain call took 1015.3 ms
  against 770.6 ms on base in this one slow reload.

### Overlapping requests on the head

`python3 -u "$TMPDIR/probe.py" seed 0` and `seed 40`:

```text
SEED TOTAL 0 40 errors 0
SEED TOTAL 40 40 errors 0
```

Fresh node:test repositories, seeds 1333000 to 1333079. Flip the outcomes
of `a`, `b` and `x`, including 40 breaks and 40 repairs of `x`. After `x`
started and before it ended, race six calls in shuffled order:

- `status x.test.mjs`, plain and JSON, and `status --wait 90` with JSON.
  All exited 3, no verdict. Both JSON forms had one pending file, no file
  verdict, and identical aliases. Seven short waits gave reason `unsynced`,
  the others `pending`.
- `run suite --wait 18000` selected two files and `run tests x.test.mjs
  --wait 18000` one. Exit codes matched the edited files. Checked their
  execution markers, no run of the separate failing sentinel, and each
  final file verdict. This checks selection, not one process per request:
  the daemon can share work or look again.
- `retry q.test.mjs --reason environment` returned 0 for admission, not a
  test verdict. Each retry record ended `failed` with a run id. The final
  four-file wait found four current results and exited 1. Named `x` alone
  returned 0 after repairs and 1 after breaks.

### Fault control

In the head's `run/live/cap.rs` test harness only, answer a ready compact
read with a `ready:false` page containing `tentative`, then `ready:true`
with `fresh`. Never confirm pages for the second inventory. `cargo test
--locked -p squeal-cli --bin squeal review_tentative -- --nocapture` took
`fresh`, then `deadline: Kind(TimedOut) after 612.495864ms` on the same
650 ms budget. Disabling just the `run/live.rs:314` guard failed the same
assertion: `accepted unconfirmed page`, `files` contained `tentative`.
This isolates the race even when a real listing finishes before page one.

## Wider checks

Linux run 53134137431 (red), paired development and floor Node executables.
`pnpm install --frozen-lockfile` completed on each runner. Head `pnpm run
lint`, `pnpm run typecheck`, `pnpm run build`: `STATIC OK lint`, `STATIC
OK typecheck`, `STATIC OK build`, `git status --short` empty. The tests
below redirect fixture locations to `TMPDIR` in the harness, not in
production. No rerun to turn failures green.

```text
cargo test --locked -p squeal-daemon --features dev-harness,daemon-allocator --no-fail-fast --lib --test '*' -- --include-ignored --test-threads=4 registration::
base by round (passed/failed): 347/2, 348/1, 348/1
head by round (passed/failed): 348/1, 348/1, 348/1
cargo test --locked -p squeal-cli --no-fail-fast --bin squeal --test cli -- --include-ignored --test-threads=3 status_wait:: run::
head: 94 passed; 0 failed (binary). 471 passed; 0 failed (integration).
```

Two proven baseline failures, neither evidence against this diff:

- `squeal-daemon/tests/registration/moves/left.rs:231`: longest status
  during slow Git must be below 3 s. Base 3.014, 3.009, 3.013 s, head
  3.008, 3.007, 3.013 s. The test uses `owner.status`, not a page. Trace
  the number of synchronous Git calls before changing the bound. The
  fixture adds 0.6 s per call and expects four.
- `squeal-daemon/tests/registration/coverage/paced.rs:103`: two scoring
  passes expected to be one after nine files ran. Base round 1 only. Log
  the start and release of the scoring gate beside pass counts to separate
  late observation from a second start.

Author run 53130979759 was cancelled. It used the broader `registration`
filter on `4397344a2d` plus the probe workflow, not the merge under review.
The same `paced.rs:103` assertion (2 vs 1) failed in 10 of 15 integration
rounds. Library round 3 of 3 failed at `tests/registration/lane_taken.rs:127`
with `WouldBlock` in `lint.run`, not a page call. `settling` and `explicit`
both exited 0. No completed before round in that log. The slow Git test
above did not yet exist on that branch.

## Nonblocking note and next steps

Proven wording mismatch: `tasks/032-1333.md` says the extra read is "only
while a run goes on". `status_wait/mod.rs:583` and `live.rs:358` can spend
up to 250 ms looking for a queue even if the run has stopped. A ready idle
list is legal. Only **unconfirmed** pages require a run at the daemon
(`registration/drive.rs:602`). Clarify that distinction on the task page.
Keep the phase-only overlay after the ordinary look and the shared deadline
on every inventory retry. Retain the tentative-then-fresh case as a small
regression test if this protocol changes again.

## Not tested

No full suites, package install of the beta, mixed-version live socket pair,
remote execution or step 6c benchmark. No live multi-page re-key forced at
a chosen offset. The mutation used a one-page socket fixture. The group
reload did not force every ordering of settlement and configuration change.
The checks with redirected test directories are not clean-tree CI proof.

PASS b6c4d9d93071ff3bb51d84acc70a9eb2e9a39fbe
