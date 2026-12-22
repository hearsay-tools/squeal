# 032-435: candidate 7 TS size-l timed out and did not prove completion

**Failed, exit 1.** The first `size-l` leg timed out on the broad edit.
Both later store checks failed. This was **one** TypeScript worktree,
2,000 files, no imposed CPU load. Neither the six-worktree TS decision
45436 nor the Rust late-completion decision 58756 applies. Keep this
control failure for a later Rust check under D13. No TypeScript change.

Worker @1825.179 for @1825, Squawk job `scheduler435`. One fresh default
four-vCPU Boat, default profile. Separate machine and build from `hooks435`.
[Metadata](meta.json) identifies the two 0.2.0-beta.7 inputs. The checkout
was clean at that commit. Before launch `git diff --exit-code` against it
was empty for `bench/*.sh`, `bench/*.mjs` and `rust/shims/client/socket.mjs`.
[SHA-256 manifest](harness.sha256) covers all 29 disk files, including
the shim staged as `clone-socket.mjs`. Same files as candidate 6.

```sh
export GIT_NO_REPLACE_OBJECTS=1
bench/boat-run.sh --ref a9ea7ce8727c3d97bdfe4fe10ee7d2def1151515 --rust a9ea7ce8727c3d97bdfe4fe10ee7d2def1151515 --steps 24 --repeat 3 --cells size-l,wt-3,load-50
```

## What ran

[Cell](cells/size-l@ts-a9ea7ce8727c-r1/cell.json): start and the cold
checkpoint exited 0. Inventory first visible at 33.35–33.55 s and first
result at 72.65–72.86 s from spawn. All 2,000 files current at revision 0
by 351.44 s. No Rust startup, so no `statsBusy` observation (not zero).

[Session](cells/size-l@ts-a9ea7ce8727c-r1/session-wt0.jsonl) exited 0.
Rechecking `checkSession` returned only `wrong or late broad 23`.
All 54 hooks exited 0 (maximum 1,053 ms). All eight expected break and
repair pushes and all earlier verdicts matched. Step 23, `src/core.ts`,
SHA-256 `f860ee688b9dc47a9c492bf34f224fae17eba48c418bdfd2e2bdde4022dfe440`,
revision 19: `timeout`, exit 3, `none`, reason `pending`, waited 300,437 ms.
The selection covered exactly `test/m0.test.ts` through `test/m1999.test.ts`.
1,404 current passes and 596 pending: 396 queued, including `m10`, and 200
in a tier with 41 ended but not confirmed. No stale, unknown or failed
files at this cut. `complete: true` describes selection, not execution.

## Progress and shutdown

[Samples](cells/size-l@ts-a9ea7ce8727c-r1/samples.json) relative to
`lastStop` (the session hook, not CLI shutdown): 147 Node children of
PID 37745 first seen afterwards, the last still visible at +43.72 s.
These are sampled processes, not counts of newly current files.
The [daemon log](cells/size-l@ts-a9ea7ce8727c-r1/logs/daemon-3be4fb8a00e23081.log)
records no registered session for three seconds as its stop reason.
PID 37695 last sampled at +51.21 s. The harness observed the stores for
up to another 120 s after sessions without requesting another run. Its
[proof failed](cell-size-l@ts-a9ea7ce8727c-r1.log) on `m10` at revision 19.
The stop client first appeared at +121.87 s. Exit 0 in 335 ms meant
`No daemon running`, not that shutdown completed pending work.

The last sample was empty. `closed: true`, store and code integrity OK,
zero foreign key violations, lint disabled. No logged lock failures or
lost writes. The offline proof again reported a stale or missing result
for `m10`. No `final` proof or impact measurement. We cannot count how
many were still missing, infer permanent loss or claim late completion.

## Controls and limits

The [candidate 5 TS legs](../2026-12-22-ts-af03e530a813-vs-rust-af03e530a813-default-AMD-EPYC-2/scorecard.md)
had identical TS bundle and launcher digests, Node 26.13.0, Vitest 5.0.3,
Vite 8.4.0, coverage-v8 5.0.3, baseline keys hash and all edit hashes.
They settled the broad edit in 167.74–174.18 s. There is no final keys
hash here to compare. Cell-wide CPU steal was **22.54%** here versus
0.06–0.25% there. Even plain Vitest took 325.66 s versus 131.42–138.05 s.
The cold checkpoint took 342.24 s versus 173.24–190.44 s. There were 17
long writes here, maximum 1,779 ms. Different machines. The measurements
show a confound, not why a particular wait expired or proof failed.

[Driver](run.log) stopped at the first failed leg. The [scorecard](scorecard.md)
retains the failure and 17 missing legs, not 17 more measured failures.
No Rust `size-l`, no TS repetitions 2–3, no `wt-3` or `load-50` at all.
No paired score or evidence about a new or worse Rust outcome. In particular
there are **no** R7 Rust `wt-3` stop exits, daemon exit or closure to compare
with [candidate 3](../2026-12-21-ts-529546820ab9-vs-rust-529546820ab9-default-AMD-EPYC/INCOMPLETE.md)
(0/1 Busy/0, 359/74/265 ms, no closed-store proof). No rerun.
