# Wave 11: oxlint timeouts under load (row 017-41, gh-140)

Coordinator 0faa0e61 (2026-12-05). One row, in two steps: W1 diagnosis, then a timeout and recovery policy the human picks, then W2 builds it (brief added after the decision). Workers never edit `docs/board*`, never run `pnpm run build` or a full suite.

## W1: research, why a 1-file oxlint part passes the 5 s guard under load

Use /researcher. Shape: research, bounded to about 90 minutes.

Outcome: one findings file, `research/issue-140-diagnosis.md`, that names which oxlint child times out under load, why, and two or three timeout and recovery policies with their measured cost. Probes under `research/probes/issue-140-diagnosis/`.

Read: row 017-41 in `docs/board/active/017-lint-checks.md`; `research/issue-140.md` (the 0.1.392 probe, reuse it); spec D3, D7, D9, D11; #140's comments since 2026-11-12 (`gh issue view 140 --comments`): 1 to 16 files time out at load 21 to 46 on 16 cores while direct oxlint takes 304 ms.

Seams: `src/core/lint/provider/oxlint/{provider,run,spawn,cache,configs}.ts` (every child: part, `--debug files`, `--print-config` takes `guardMs` 5,000 wall-clock), the failure window in `provider.ts` `failed`.

Questions, each tagged as `research/README.md` requires:
1. Which children start per part and per keying, at what nice level, and what each costs in CPU and wall time with a real JS plugin (`jsPlugins`, the `--import` preload on).
2. Hypotheses to confirm or rule out: the child runs niced and starves behind normal-priority load; the daemon's event loop is blocked, so the timer fires before the exit is read; several guarded children run back to back for one part; the preload's observation is slow.
3. Real evidence: daemon logs and stores of this host's worktrees (read only) that show a timed-out child, its argv, path count, elapsed time, version and load. Say what the log does not record.
4. A cold pass and a config re-key that reproduce the timeout. Starve the child with a CPU limit (`systemd-run --user --scope -p CPUQuota=`, `taskset`) or block the parent's loop on purpose; never make CPU load on this host. A run that needs real contention goes to a boat.dev sandbox (`~/projects/notes/topics/boat-dev.md`).
5. Policies, each with a fixture result: guard on the child's CPU time with a long wall ceiling; a load- or size-scaled wall guard; timeouts that leave files pending and do not count toward 3-in-10-minutes. For each: a genuine stall (a plugin that loops, one that blocks without CPU) still ends, within what bound; unknown never counts as a pass.

Owns: the findings file and its probes only. No product code, spec or board edit. Check `cat /proc/loadavg` before each measurement and state it.

Done when: the findings file answers 1 to 5 with commands and output, and ends with the decision the human must take.

## W1 result

`research/issue-140-diagnosis.md` (researcher 2499aacf). The 5 s guard is a wall-clock timer on the daemon's main thread. When that thread stalls past the deadline, the due timer runs before the child's exit (or the ESLint worker's answer) is read, so a part that finished in 0.36 s with a full report reads `timed out after 5 s`, and three of those turn the tool off. Reproduced on 0.1.759.

The human, 2026-12-06 (card in coordinator 0faa0e61, via ca3037de): "Finished-first", "Retry once, never turn off", "Both tools".

## W2: the guard reads the answer first; a timeout retries once and never turns lint off

Use /worker. Shape: slice. Claude Opus, high effort.

Outcome: a part, `--debug files` or `--print-config` child, or ESLint worker call that finished before its guard was read keeps its result; a genuine timeout leaves its files `pending` for one retry, a second timeout at the same key makes them `unknown` naming it, and no timeout counts toward D9's 3 failures in 10 minutes, for oxlint and ESLint.

Read: `research/issue-140-diagnosis.md` (Q2, Q4, Q5; its probes `block-loop.mjs`, `policies.mjs` hold a working "exited-first"); spec D3, D7, D9, D11.

Seams and a first edit as a lead:
- `src/core/lint/provider/oxlint/spawn.ts` `runInGroup`: when the timer fires, let pending I/O run first (for example `setImmediate`, or the child's exit state) and only then mark `timedOut` and kill; a child that already exited settles on `close` with its output.
- `src/core/lint/provider/thread.ts` `guard`: the same for the ESLint worker's answer before `fail` and `terminate`.
- `src/core/lint/provider/oxlint/provider.ts` and `eslint-provider.ts` `failed`: a guard timeout (oxlint `run.ts` `failureOf`'s `timed out`, ESLint's guard and start-budget timeouts) is not counted; throws, signals not sent by the guard, bad exits and a worker that exits still count.
- `src/core/lint/pass/lint-part.ts` (and the pass's records, `pass/records.ts`): a timed-out part's files keep their prior state as `pending` with no transition and are re-queued so they lint again without an edit or restart (beware 017-37: a pending file no record names can be forgotten until the next keying). A per-file count at the same key: the second timeout writes `unknown` with the reason. A keying whose `--debug files` timed out is retried once before `failKeying`.

Owns: those files, their tests under `test/lint/**`, new tests. Leave `docs/**`, `plugins/**`, `package.json` alone; no `pnpm run build`, no full suite.

Done when, as tests (guards shortened, the main thread blocked with `Atomics.wait` past the guard; no CPU load):
1. A finished oxlint child and a finished ESLint answer read across a blocked main thread keep their results (pass and a seeded finding), through the provider, not only `runInGroup`.
2. A child that really hangs (a sleeping plugin) still ends at the guard and its group is killed.
3. A timed-out part's files are `pending`, no transition, and reach `pass`/`fail` on the next part without an edit, restart or config refresh; a second timeout at the same key reads `unknown: timed out after 5 s`; an edit (new key) retries again.
4. Any number of timeouts never turns oxlint or ESLint off; three crashes in 10 minutes still do.
5. `unknown` never counts as a pass or a keyed success; `squeal status --wait 60000 <changed paths>` current; lint and typecheck clean. Final message: commits, decisions the spec did not settle, any type change.

## W2.5: repair review 0.1.762 B1 and B2

Use /worker. Shape: repair. Claude Opus, high effort. Review `reviews/0.1.762.md` FAIL on `16685ec231` (first round: one coordinator repair, then a narrow re-review).

Read the review's B1, B2 and "Inputs for the repair review"; their reproductions are the tests to write first.

- **B1** (`pass/session.ts` `ready`, `pass/run.ts` early return): the first provider-load timeout marks that tool's affected known checks `pending` (last judged result kept, no transition) before its retry wake, so status, Stop and `keyingLinted` never read the old result as current; recovery without a manual nudge. Fix `test/lint/pass/timeouts.test.ts`'s expectation of old `pass`/`fail`. The second timeout keeps option B: unknown, failed keying, retry on config, package or restart.
- **B2** (`pass/lint-part.ts`, `pass/records.ts`, `pass/rekey.ts`): drop a `lint-timeouts` entry in the same lifecycle that removes, excludes or resolves (rekey hit) its check; keep entries for live pending retries across interruptions. Tests: timeout during deletion, repeated paths return the record to empty, rekey hit, re-adding a removed path starts fresh.

Owns: `src/core/lint/pass/**`, `test/lint/**`. No guard or crash-accounting change, no provider execution inside the keying transaction. Leave `docs/**`, `plugins/**`, `package.json`; no build, no full suite.

Done when: both reproductions are tests that fail before and pass after; `test/lint` passes; typecheck and lint clean.
