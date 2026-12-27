# Row 032-560: used-store benchmark review

FAIL `1038a97a0f103de48b745352f188ee3153348a09`: **3 proven blockers, 1 nonblocking note**.

Scope: `599be8e7ad..1038a97a0f`, `bench/` and `test/bench/` only. This is a benchmark review, not a product landing review. The review brief supplies the row's acceptance criteria. No candidate code was changed.

## Verification

All checks below ran at the candidate on a clean tracked tree. `GIT_NO_REPLACE_OBJECTS=1 git rev-parse HEAD` returned `1038a97a0f103de48b745352f188ee3153348a09`. `git status --porcelain` remained empty after build and probes, before this file was written.

| Command | Actual result |
| --- | --- |
| `pnpm install --frozen-lockfile` | Exit 0; pnpm 12.15.0; completed in 262 ms. |
| Explicit benchmark tests below, Node 26.13.0 | Exit 0; 15 files passed, 1 skipped; 138 tests passed, 1 skipped. |
| Same explicit benchmark tests, `PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH` | Exit 0; Node printed `v22.19.0`; 15 files passed, 1 skipped; 138 tests passed, 1 skipped. |
| `pnpm run lint` | Exit 0; `Checked 5566 files in 2s. No fixes applied.` Three warnings and two infos in unchanged tests. |
| `pnpm run typecheck` | Exit 0; `tsrs --fast --noEmit`. |
| `pnpm run build` | Exit 0; TypeScript and all five plugin builds completed. No tracked drift. |
| `gh run list --commit 1038a97a0f103de48b745352f188ee3153348a09 --json databaseId,name,status,conclusion,headSha --limit 20` | `[]`; no exact-candidate CI result available. |

The explicit test command was:

```sh
pnpm exec vitest run \
  test/bench/used-store.test.ts test/bench/used-cell.test.ts \
  test/bench/summarize.test.ts test/bench/stores.test.ts \
  test/bench/shipping.test.ts test/bench/settle.test.ts \
  test/bench/processes.test.ts test/bench/paired.test.ts \
  test/bench/paired-report.test.ts test/bench/lost-coverage.test.ts \
  test/bench/evidence.test.ts test/bench/deps.test.ts \
  test/bench/compare.test.ts test/bench/ci-import.test.ts \
  test/bench/bridge.test.ts test/bench/boat.test.ts
```

The shipping-binary smoke test was skipped because no Rust binary was selected. An initial partial selection ran 6 files / 42 tests successfully before the complete selection above. The first floor-Node launch failed before tests with `env: 'pnpm': No such file or directory` (exit 127); preserving the existing PATH after prepending Node 22.19 corrected the launch.

Affected Squeal checks are **unverified**: no affected result was supplied, and this review did not open a live Squeal store, as instructed. Direct benchmark tests supplied the local evidence. No full suite, benchmark cell or sandbox was started. Benchmark runs elsewhere and their numbers remain the parent's responsibility; no performance result is asserted here. No push was made.

## Blockers

### B1. Proven: a mismatched pair is still labelled correct in the used-store table

Location: `bench/paired-report.mjs:221`, `bench/used-report.mjs:126`, `bench/used-report.mjs:186`.

Acceptance: a differing key is a failure; a failed leg's numbers must be marked so they cannot be read as a valid comparison. The README says, "Its locks, edits and alerts are marked `failed leg` and do not compare with the other leg's."

`pairedReport()` builds `usedReport()` before `matchPairs()`. The former copies each leg's error array and renders the table immediately. A later cross-leg mismatch reaches the global gate and scores, but never reaches the used-store facts or labels.

Reproduction: adapt `pair(dir)` from `test/bench/paired-fixture.ts` to a used-store fixture in the default profile, then change only Rust's `cell.final[0].keysHash` to `other-final-keys`. Both individual proofs still satisfy their gates. `summarize(dir)` returns:

```text
correctness: failed
gateFails, both legs: ["missing leg or unmatched clone, keys, work or edits"]
used[TS].errors: []
used[Rust].errors: []
| Leg | correct | correct |
| Edit to result | p50 0.04 s, longest 0.04 s; 0 of 2 never | p50 0.04 s, longest 0.04 s; 0 of 2 never |
```

The lock rows likewise have no `failed leg` qualification. The global failure does not repair the contradictory table or machine-readable `used` errors.

Bounded fix: finalize pair-equivalence failures before creating used-store facts and lines. Preserve the distinction between an individually good leg whose peer failed and a pair whose keys/work/edits genuinely differ. Add a fixture regression for a pure cross-leg mismatch. Keep its numbers, mark their invalid comparison, and withhold scores.

Sent to the parent immediately after proof, message `d2857e5c-3881-4a48-a1fe-258a6b4d744e`.

### B2. Proven: failure of the kernel lock watcher permits a plain PASS and drops its reason

Location: `bench/used-cell.mjs:320`, `bench/used-report.mjs:159`.

Acceptance: a harness error must not become a pass, and a failed leg must retain its reason and available numbers. The kernel watcher is the independent lock measurement required when the daemon cannot answer.

`measureUsed()` catches a rejected `locks.stop()` into `{ error: String(error) }` without adding a cell error. `facts()` then converts that object to `kernel: null`, discarding the reason from the used-store report. No other gate checks the watcher.

Reproduction: in the same otherwise passing used-store fixture, set only TS's:

```js
cell.used.locks = { error: "Error: EACCES /proc/locks" };
```

`summarize(dir)` returns `correctness: "pass"`, empty gate errors for both legs, `| Leg | correct | correct |`, and TS's kernel measurement as `not measured`. `scores.json`'s `used` facts contain neither the watcher error nor a failure. The raw cell retains it, but the result does not.

This is the exact shape written by the runtime catch if the worker cannot read its lock source. Unlike an unknown memory sample, this is a failed harness component with a recorded exception.

Bounded fix: make the watcher failure a leg error, preserve its reason in used-store facts, and retain any available backend lock measurements. Add a regression that fails correctness and scores while still reporting the other leg.

Sent immediately, message `fb88d79e-9c60-431a-b6c4-4436e3e57bcf`. The notification's approximate line references are corrected above.

### B3. Proven: a truncated cell file prevents either leg from getting a report

Location: `bench/used-report.mjs:127`, called outside the per-leg catch at `bench/paired-report.mjs:221`.

Acceptance: "A leg that fails must still leave its numbers and its reason." The README promises both legs side by side even after failure. Interrupted harness output is within that requirement.

The ordinary per-leg reporting loop catches a malformed `cell.json` and records its reason. `usedReport()` then reads and parses that same file again without a catch. Its exception aborts the whole summary, losing the surviving leg's report too. `paired-cell.mjs` writes `cell.json` directly rather than atomically, so interruption can leave this input.

Reproduction: start with the passing used-store fixture and truncate only TS's cell file:

```js
writeFileSync(tsCellFile, '{"backend":"ts","used":');
```

`summarize(dir)` throws `Unexpected end of JSON input`. On a fresh results directory it writes no `scores.json` and returns no FAILED scorecard, despite complete Rust evidence and usable TS session rows. Removing the cell file entirely does produce a failed report, so this is specifically the malformed-file handling seam.

Bounded fix: catch each cell read/decode failure inside the used-store reader. Preserve that reason, still read available sessions/logs, and report the surviving leg and unknown fields. Add a truncated-cell regression. Atomic cell output would reduce interruption exposure but does not replace tolerant report reading.

Sent immediately, message `7874b01d-b00e-4c05-a31f-a693e75687e5`.

### Fixture details for B1 to B3

The probes used the repository's `pair(dir)` fixture, not a benchmark run. To make the passing fixture match the new cell's contracts, they set meta/cell profile to `default`, both plans to `used: "small"`, two worktrees and 17 cases, both proof check counts to 36, and duplicated startup, baseline/final, shutdown, session exit and edit-hash entries for wt1. Session selections used empty lint files and no lint witness, as required by the default profile. Both JSONL files retained the fixture's benign and broad edits. The unmutated fixture returned plain `pass` with no gate errors. Each blocker mutation ran separately from this passing baseline. Scratch directories were removed.

## Nonblocking note

**N1, plausible: recheck PID identity before forced cleanup.** `bench/used-cell.mjs:253` samples process identities, then `:257` signals bare PIDs from that sample. A process could exit and its PID be reused between those operations. No outside process was signalled and no PID-reuse incident was reproduced, so this is not a proven safety fault. A bounded hardening change can follow `endStores()` in `processes.mjs`: inspect again and require matching `startTicks` and ownership before signalling. Test a changed identity without sending a real signal.

## What fits

- The new cells are opt-in. Existing cells, default and `@all` selection, template keys, representative schedules and budgets retain their prior behavior. A focused parallel source review also compared ordinary, scale and Oxlint generated template bytes with the base, and entire passing/failing legacy paired summaries: equal. No existing-cell blocker was found.
- Direct mutations of the real `stores.test.ts` schema fixture reject a wrong result, a missing result, a producer run without `ended_at`, stale known states and a deleted test-file key. Each independently committed mutation throws `stale or missing result wt/m0 revision 0`; the unmutated fixture passes. Uncommitted mutations were not used as evidence because the proof opens separate readers.
- Session fixture mutations reject a silent SessionStart, wrong/missing result, missing end and truncated JSONL row. Those failures still retain the other leg. Existing tests also require actual transition pushes and exact current path/test selections.
- The coverage exception is scoped to a used-store TS leg. The database proof requires exactly the missing paths named by the log-derived set, refuses a named record that is present, and rejects an unexplained loss. Rust cannot use the exception. Label tests require `PASS, with N coverage records lost by stable`; loss removes coverage-part comparison without removing result/key/count/complexity requirements.
- Small-store generator tests establish deterministic rows for the same seed/time/input, changed rows for another seed, integrity and foreign-key checks, restored schemas/indexes/triggers, and preservation of pre-existing rows. Real wt0 selection/key inputs are left intact; generated tests create the large observed sets through genuine reads and loads. Invented names use example paths and identities; no private name was found in the diff.
- The plain shape removes the explicit odd-name requests and made odd hash entries. Startup first-message and listing records retain their observation times and attempts. Edit and alert summaries keep missed counts. Backend lock telemetry is separate from the independent kernel sample, and TS execution time is not relabelled as a Rust contention measure.
- Process attribution normally pins PID start identity and the clone/worktree paths. Sandbox creation still uses `--no-env`; the wrapper retains its cleanup/attach-id behavior. No concrete outside-store/process access or new sandbox-lifecycle fault was proved. N1 remains a race concern, not such proof.

## Inputs for the repair and re-review

One reporting/harness repair can address B1 to B3. Keep the candidate's generator, existing-cell behavior, TypeScript-only coverage exception, limits and scoring unchanged. Regressions must cover: a pair failing only equivalence; a watcher exception with usable own-lock data; and malformed cell JSON with intact peer/session evidence. Each must still produce a report and keep numbers and reasons. A watcher failure or invalid pair must not receive scores or a plain PASS.

Re-run the explicit benchmark tests, lint, typecheck and drift-free build. Do not start a benchmark on this host or reuse/open a live store. Actual large-store performance and cross-backend execution remain unverified here and belong to the already-running sandbox comparisons.

## Re-review: 475d1e7b3a

PASS `475d1e7b3ad7cc0f6ec5e02189f75e33ac39c178`: **B1, B2 and B3 resolved; 0 remaining blockers; N1 remains a nonblocking note**.

This pass is bounded by the findings above and delta `1038a97a0f..475d1e7b3a`, including repair commits `92956c3494` and `475d1e7b3a`. The checks and independent probes ran detached at the exact candidate; the tracked tree stayed clean. The reviewer then returned to `cez/ceff509c` at `ec46ee90fc2a45fa6354cec343eb777318c52743` solely to append this section. No candidate code was changed.

### Verification

| Command | Actual result at the re-review candidate |
| --- | --- |
| `GIT_NO_REPLACE_OBJECTS=1 git rev-parse HEAD` | `475d1e7b3ad7cc0f6ec5e02189f75e33ac39c178` |
| `pnpm install --frozen-lockfile` | Exit 0; lockfile current; pnpm 12.15.0; 37 ms. |
| The complete explicit `pnpm exec vitest run` command recorded above, Node 26.13.0 | Exit 0; 15 files passed, 1 skipped; 141 tests passed, 1 skipped. |
| Same command with `PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH` | Exit 0; Node printed `v22.19.0`; 15 files passed, 1 skipped; 141 tests passed, 1 skipped. |
| `pnpm run lint` | Exit 0; 5,569 files checked; no fixes; the same three warnings and two infos in unchanged tests. |
| `pnpm run typecheck` | Exit 0; `tsrs --fast --noEmit`. |
| `pnpm run build` | Exit 0; TypeScript and all five plugin builds completed; no tracked drift. |
| `gh run list --commit 475d1e7b3ad7cc0f6ec5e02189f75e33ac39c178 --json databaseId,name,status,conclusion,headSha --limit 20` | `[]`; no exact-candidate CI result available. |

The shipping-binary smoke test remains skipped because no Rust binary was selected. Affected Squeal checks remain **unverified** under the prohibition on opening live stores. No full suite, benchmark cell, sandbox, live store or push was used for this re-review. Benchmark measurements elsewhere remain outside this verdict.

### Independent verification of the repairs

The reviewer rebuilt the previous two-worktree, 17-case, default-profile fixture directly from `paired-fixture.ts`, without calling the new `usedPair()` helper or relying only on the new regression tests. The baseline included the measurements successful runtime producers supply: store/code bytes, both first-message and listing observations, positive lock samples, and the backend's own lock counters. TS's long-hold array was empty, establishing a valid zero rather than an absent measurement. Each mutation ran separately from this passing baseline; scratch directories were deleted.

| Probe | Observed result |
| --- | --- |
| Unmodified baseline | `correctness: pass`; both used-store error lists empty; TS own longest lock 0 ms. |
| B1: change only Rust's `final[0].keysHash` | `correctness: failed`; both used-store error lists contain `missing leg or unmatched clone, keys, work or edits`; both table legs say failed; edit timings carry `failed leg`; all scores null. |
| B2: set only TS's `used.locks` to `{ error: "EACCES opening /proc/locks" }`, leaving `cell.errors` empty | `correctness: failed`; TS's used-store errors contain `lock watch: EACCES opening /proc/locks`; the kernel error object and table reason survive; Rust's own error list stays empty; all scores null. |
| B3: truncate only TS's `cell.json`, leaving its sessions and a synthetic daemon lock log intact | `correctness: failed`; no throw; `scores.json` is written; TS's reason is `cell.json: Unexpected end of JSON input`; its 900 ms logged hold and both session edits survive; Rust's own error list stays empty; all scores null. |
| Remove TS's own-hold array | Fails with `own lock counts not measured`. |
| Set kernel sample count to zero | Fails with `store locks not watched`. |
| Remove the before-start code-store size | Fails with `store not measured before the start`. |
| Remove only wt1's first-message observation | Fails with `first session message not measured`. |
| Remove only wt1's listing observation | Fails with `listing of the test files not measured`. |
| Give TS one named lost coverage record per worktree, preserving results/keys/counts/complexity | Passes only as `pass, with 2 coverage records lost by stable`; both own error lists empty. |

**B1 resolved.** `paired-report.mjs:240` preserves each leg's own errors before applying the pair check, then creates the used-store report from the finalized appropriate errors. A pair that differs with neither leg independently failed now marks both legs. A good leg whose peer failed retains its own diagnostic numbers. Scores still use the full pair gate. The delta also qualifies a failed leg's broad-edit timing.

**B2 resolved.** The runtime now adds a watcher exception to `cell.errors`; the reporting gate independently recognizes the stored exception. `used-facts.mjs` retains it rather than replacing it with null, and the table prints the reason beside any available own counts. The independent probe intentionally omitted the runtime error-array entry and still failed, so correctness does not depend solely on that writer-side change.

**B3 resolved.** `used-facts.mjs` catches cell-file decoding errors per leg, labels their source, and continues collecting available logs and session rows. The independent truncated-file probe produced the failed report and retained the usable TS/Rust facts.

### Delta and measurement-gate review

No false failure of a valid leg was found. `unmeasured()` is called only for `plan.used`. Every input it requires is supplied by the successful used-cell path for both backends and all three cell names:

- `restore()` records the made store's nonempty store/code files before startup. A disabled lint database is not required by this gate.
- Successful first-message and listing steps record finite elapsed times for each root, including the small and plain shapes.
- The lock worker returns a positive sample count over a successful cell's lifetime. Zero observed long holds are valid.
- Successful TS shutdown calls `readDaemonLogs()`, which supplies `longWriteHoldsMs: []` even with no long-write lines. The empty array passes the gate. TS does not need Rust writer telemetry or owner/cleanup counters.
- Successful Rust shutdown already requires complete `preStop.writers` telemetry. That supplies its own lock counts without requiring TS daemon logs or a named long hold.
- The TS coverage exception changes none of these measurements and continues to use its qualified pass label. Optional named holds, Rust-only diagnostics and disabled lint fields were not added as required measurements.

A focused parallel delta review independently exercised default-profile fixtures for `used-store`, `used-store-small` and `used-store-plain`, including zero TS holds from the real empty-log parser and the TS coverage exception. It also compared the entire passing and independently failing legacy paired summaries against `1038a97a0f`: scorecards, gates, scores, values and diagnostics were equal. The reporting split adds no cell/template/options/budget/scoring changes. No existing-cell regression was found.

No new finding is raised. N1 is unchanged by this delta and remains plausible, not a proven safety fault. The three original blocker repair requirements are satisfied; the actual sandbox performance runs remain separate evidence.

## Second re-review: 92431bf61a

FAIL `92431bf61ac3509b1e1b38b3616cfa5e4c14944b`: **1 proven blocker, B4**. B1 to B3 remain resolved; N1 is unchanged. Scope is only the sampling delta from `475d1e7b3a` and the four checks in the second re-review brief.

### Verification

Checks and probes ran detached at the exact candidate, with a clean tracked tree before and after. The reviewer returned to `cez/ceff509c` at `854bee0194d22f57d3354acc683d94376f07e7a2` only to append this section.

| Command | Actual result |
| --- | --- |
| `pnpm install --frozen-lockfile` | Exit 0; pnpm 12.15.0; lockfile current; 63 ms. |
| The explicit benchmark test command above, adding `test/bench/sampling.test.ts`, Node 26.13.0 | Exit 0; 16 files passed, 1 skipped; 143 tests passed, 1 skipped. |
| Same command with `PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH` | Exit 0; Node printed `v22.19.0`; 143 tests passed, 1 skipped. |
| `pnpm run lint` | Exit 0; 5,571 files checked; no fixes; the same three warnings and two infos in unchanged tests. |
| `pnpm run typecheck`; `pnpm run build` | Both exit 0; all five plugin builds completed; no tracked drift. |
| `gh run list --commit 92431bf61ac3509b1e1b38b3616cfa5e4c14944b --json databaseId,name,status,conclusion,headSha --limit 20` | `[]`; no exact-candidate CI result available. |

The shipping-binary smoke test remains skipped. Squeal affected checks remain unverified under the prohibition on opening live stores. No full suite, benchmark cell, sandbox, live store or push was used.

### B4, proven blocker: unlike sampling intervals still compare and pool

`bench/trend.mjs:65-71` averages all repetitions of a cell, then labels that mean with the first recorded interval. `bench/paired-report.mjs:168-172` omits sampling from the match tuple, and `bench/compare.mjs:186-197` therefore still computes percentage deltas for unlike intervals. Adding display metadata in `used-facts.mjs:165` does not enforce the brief's rule that 100 ms and 500 ms runs cannot be presented as comparable. README's "Never compare runs with different intervals" is not implemented by these reports.

Independent mutation of the same valid two-worktree, 17-case, default-profile fixture described above, rebuilt from `paired-fixture.ts`: set only the sampling metadata to TS `sampleMs: 100` and Rust `sampleMs: 500`; set their peak PSS to 4 and 2 MiB respectively, with per-root fields adjusted. The fixture retains complete used-store measurements and matching proofs. `summarize()` returns `correctness: pass` and both gate lists empty, then prints:

```text
| Harness samples each process's memory | every 100 ms | every 500 ms |
| used-store-small | peak.pss MiB | 4 | 2 | -50% |
```

A separate mutation gives each backend two repetitions: 100 ms with score 40, and 500 ms with score 80. `trend()` prints `used-store-small (100 ms samples): 60` for each backend. This is a wrong labelled number: it pools incompatible measurements and describes the whole mean as 100 ms. Historical `scores.json` inputs lacking the new interval also receive no interval label in TREND; the 100 ms fallback exists only when regenerating their summaries from cell files. Scratch fixtures were deleted. The reviewer replayed the parallel reviewer's saved mutation script and observed these outputs directly.

Bounded fix: treat the effective interval as comparison metadata for used cells; withhold cross-interval deltas and pooled summaries, or partition them by interval. Apply the documented historical 100 ms rule consistently, and distinguish genuinely unknown intervals. Keep each leg's correctness evidence and numbers; incompatible sampling is a comparison restriction. Add regressions for a mixed pair, mixed repetitions, and historical scores. Sent immediately to the parent as message `6e67ce78-50d5-4db4-bf63-75fba6ef1c96`.

### Remaining sampling checks

No other blocker was proved. Ordinary paired cells still start their 100 ms timer and omit `cell.sampleMs`; the `samples.json` fallback writes the same `intervalMs: 100` and object fields. Legacy sampling and reporting paths are unchanged. Only the used-cell branch assigns 500 ms. The used-store maker already sampled at 500 ms before this delta.

Startup proof, post-Stop boundaries and final exit checks explicitly call `meter.sample()`; their ownership and exit decisions do not wait for a particular periodic sample count. Post-Stop deadlines use elapsed time. The TS daemon-exit grace period remains 20 seconds, longer than either interval. Session results, store proofs, child exits and Rust writer checks remain independent of process sampling. The separate kernel lock watcher still samples every 20 ms. No fixed count of process samples gates a leg. Memory peaks and memory scores use observed samples; the README correctly calls peaks lower bounds and describes potentially missed short-lived CPU. Its measurement-cost figures were not remeasured here.

An independent fake `/proc` probe ran at both 100 ms and 500 ms: mutate a pinned child's stat to unreadable, restore it, then remove both daemon and child before an explicit exit sample. Both retained the unknown process during the gap, recovered its memory, and detected both exits; each produced four samples, two unknown memory ticks and a 2,048-byte peak PSS. No live process was signalled. The interval is recorded in cell/sample artifacts, the used scorecard section and scores; TREND's aggregation is the B4 exception.

## Third re-review: 93d4b7681d

PASS `93d4b7681d99ed851ebbaa0cd052665d41ff001c`: **B4 resolved; 0 remaining blockers**. This review is bounded to B4 and delta `92431bf61a..93d4b7681d`. The brief explicitly chooses to fail mixed-interval pairs while retaining their numbers marked `failed leg`; that choice supersedes B4's earlier suggestion to preserve each leg's correctness. N1 remains unchanged and nonblocking.

Checks and independent probes ran detached at the exact candidate on a clean tracked tree. The reviewer returned to `cez/ceff509c` at `41b762895a62a9b3629f4c3140505a8ff81eaa6f` solely to append this section.

| Command | Actual result |
| --- | --- |
| `pnpm install --frozen-lockfile` | Exit 0; pnpm 12.15.0; lockfile current; 38 ms. |
| The complete explicit benchmark test command above, including `test/bench/sampling.test.ts`, Node 26.13.0 | Exit 0; 16 files passed, 1 skipped; 144 tests passed, 1 skipped. |
| Same command with `PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH` | Exit 0; Node printed `v22.19.0`; 144 tests passed, 1 skipped. |
| `pnpm run lint` | Exit 0; 5,569 files checked; no fixes; the same three warnings and two infos in unchanged tests. |
| `pnpm run typecheck`; `pnpm run build` | Both exit 0; all five plugin builds completed; no tracked drift. |
| `gh run list --commit 93d4b7681d99ed851ebbaa0cd052665d41ff001c --json databaseId,name,status,conclusion,headSha --limit 20` | `[]`; no exact-candidate CI result available. |

The shipping-binary smoke test remains skipped. Squeal affected checks remain unverified under the prohibition on opening live stores. No full suite, benchmark cell, sandbox, live store or push was used.

The reviewer rebuilt the prior two-worktree, 17-case, default-profile fixture from `paired-fixture.ts`, without `usedPair()`, then independently mutated its artifacts. The unmodified 500 ms baseline passes. Each case used separate temporary fixtures, all deleted afterward:

| Mutation | Observed result |
| --- | --- |
| TS 100 ms, Rust 500 ms | Fails; both used error lists say `sampled at different intervals: 100 ms, 500 ms`; both scores null; first-message numbers retained; measured timings marked `failed leg`; comparison replaced by `not compared`, with no memory delta. |
| Two complete repetitions per backend, one 500 ms and one 100 ms | All four legs fail with the interval reason; scores null; no pooled comparison. A separate TREND input with scores 80 and 40 prints separate `500 ms samples: 80` and `100 ms samples: 40` groups for each backend, never 60. |
| Both cell files omit `sampleMs` | Passes as a comparable 100 ms pair, with explicit interval labels. Deleting the field from the corresponding historical `scores.json` used facts also labels TREND as 100 ms. |
| Only TS omits the field, Rust explicitly 500 ms | Fails with the same 100/500 ms mismatch reason. |
| Truncate only TS `cell.json`, leaving both sessions intact | Failed report and scores are still produced; TS retains the decode reason and session edit facts, with `sampleMs: null`; Rust retains its 500 ms metadata and no own error; both scores null. No invented 100/500 ms mismatch appears. TREND prints `unknown sampling: unknown` separately from `500 ms samples: unknown`. |

The delta records effective intervals before the remaining leg checks, applies interval mismatches before copying each leg's errors for the used section, and independently suppresses mixed-interval comparison rows. TREND partitions by interval before averaging, with separate historical and unreadable cases. README matches the chosen failure behavior. Entire ordinary passing and independently failing paired summary objects, scorecards, JSON results and TREND output were compared with modules extracted from `92431bf61a`: exactly equal. No new blocker or note is raised; actual sandbox performance remains outside this verdict.

## Fourth review: e39cd120e0

FAIL `e39cd120e079582449d14c66ebfb39bb71b01107`: **2 proven blockers, B5 and B6; 1 new nonblocking note, N2**. Scope is the decided deadline policy and delta `93d4b7681d..e39cd120e0`. The policy itself is accepted. B1 to B4 remain settled; N1 is unchanged.

Checks and probes ran detached at the exact candidate; the tracked tree stayed clean. The reviewer returned to `cez/ceff509c` at `5b9c3cbce996184b268cc2cef692a34af8777722` solely to append this section.

| Command | Actual result |
| --- | --- |
| `pnpm install --frozen-lockfile` | Exit 0; pnpm 12.15.0; lockfile current; 31 ms. |
| The complete explicit benchmark test command above, including `sampling.test.ts` and `edit-limit.test.ts`, Node 26.13.0 | Exit 0; 17 files passed, 1 skipped; 150 tests passed, 1 skipped. |
| Same command with `PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH` | Exit 0; Node printed `v22.19.0`; 150 tests passed, 1 skipped. |
| `pnpm run lint`, on each Node | Both exit 0; 5,571 files checked; no fixes; the same three warnings and two infos in unchanged tests. |
| `pnpm run typecheck`; `pnpm run build`, on each Node | All exit 0; all five plugin builds completed each time; no tracked drift. |
| `gh run list --commit e39cd120e079582449d14c66ebfb39bb71b01107 --json databaseId,name,status,conclusion,headSha --limit 20` | `[]`; no exact-candidate CI result available. |

The shipping-binary smoke test remains skipped. Squeal affected checks remain unverified under the prohibition on opening live stores. No full suite, benchmark cell, sandbox, live store or push was used. The runtime probe below used only temporary stub hooks/CLI and files, following the session fixture approach; it did not start a daemon.

### B5, proven blocker: the absolute edit deadline is not enforced

`bench/session.mjs:413-433` records elapsed time and the limit but sets `correct` and `late` solely from the CLI's outcome/result. `edit-limit.mjs:29-30` grants at least another second even when the shared deadline has expired. `awaitPush()` at `session.mjs:169,189` also accepts matching text without checking the time after the hook returns. Reporting at `paired-sessions.mjs:67-69` checks that an alert time is finite and the result is settled/current, but never checks either against the recorded deadline. Thus the counter comparison can tie while both legs violate the required absolute limit. README's promise that no result within 180 s fails the leg is not implemented.

Independent reproduction: rebuild the prior valid two-worktree, 17-case default-profile fixture directly from `paired-fixture.ts`. Set each small edit in both legs to `limitMs: 180000`, `verdictMs: 180001`, leaving settled/current results and matching proofs intact. `summarize()` returns `pass`, empty gate lists and two slow edits per leg. Repeating with 240,000 ms also passes. At exactly 180,000 ms the fixture passes, which is the intended boundary; 60,000 ms is not counted as slow, and 60,001 ms is counted.

A runtime reproduction launches the real `session.mjs` against temporary stub hooks and a CLI, with a preloaded fake monotonic clock. The CLI advances that clock by 180,001 ms before returning `settled/pass`. The benign row is emitted as:

```json
{"limitMs":180000,"verdictMs":180001,"outcome":"settled","correct":true,"late":false}
```

A separate valid seven-step fixture includes actual named break/recovery deliveries. Setting both break alerts to `pushMs: 180001` and their results to `verdictMs: 180002` still yields `pass`, empty gate lists and equal slow counts. This proves that late alerts also escape the shared deadline gate, rather than merely being unnamed or absent notices.

Bounded fix: enforce the elapsed deadline for both alert and result in the used-session producer and independently in the report, including the 60 s fallback. Do not turn a settled result after the deadline into success; preserve its measured time and reason. Verify exactly-at and just-after boundaries, an alert that consumes the entire budget, and late CLI/hook returns. Preserve the existing cells' independent 60 s waits and historical artifact handling. Sent immediately as message `d1131419-ae55-4054-b880-c7d89bc979dc`.

### B6, proven blocker: the 60 s percentage now reports a false number

The longer deadline changes the meaning of `late`, but `bench/summarize.mjs:636-637` still calculates `session.verdict.within60s` from `!late`. Its definition at `:196` is "Edits with a verdict within the 60 s agents wait". `pairedValues()` retains that metric, and `pairedScore()` grades it. This seam is reopened by the new deadline even though the metric implementation is outside the diff.

Independent mutation of the same passing fixture: every small edit of both legs takes 90,000 ms, with a settled result and `late: false`, exactly as the new session producer records. Both slow counts are two and the pair passes, but both values are 100, and the scorecard prints:

```text
| used-store-small | session.verdict.within60s | 100 | 100 | +0% |
```

The actual within-60-second percentage is zero. The numeric result is wrong and its healthy grade inflates the score. B5's deadline repair alone does not close this, because 90 s remains valid under the chosen policy.

Bounded fix: keep a truthful 60 s measurement for used-store rows from actual elapsed times, or introduce a distinctly named metric with matching scoring and historical handling. Preserve all existing-cell measures. Add a valid 90 s pair and exactly-60-second regression. Sent immediately as message `ce49b045-87ac-48e1-9ae3-dc0d0a898a35`.

### Other cases and notes

- Independent seven-step fixture mutations reject a missing Rust alert, wrong result, silent SessionStart and no result. A 70 s alert followed by a 90 s result is counted as slow and may pass only with the same TS count. Missing, truncated or explicitly failed TS cell data with slow Rust edits keeps the pair failed and both scores null. Rust-only output marks its slow count `not compared`.
- Two repetitions with opposite slow counts, equal in aggregate, fail only the repetition where Rust has more slow edits. The other repetition's gate lists remain empty. Counts are not pooled across repetitions.
- Three unanswered edits shorten only that worktree's subsequent limit to 60 s and its broad wait to 300 s. An independent limit-state probe records the switch from step 3 and leaves a second worktree at 180 s. Earlier settled answers reset the streak; the source keeps the shortened limit after later answers.
- Historical session rows without `limitMs` still summarize without throwing and retain their slow counts. An injected 120 s final-proof expiry with unexplained missing coverage throws `coverage records not settled in 120 s`, leaving no lost-coverage exception. The source now selects final-proof duration from startup limits rather than later session errors. The report explicitly renders unsettled coverage as `not settled`.
- Entire ordinary passing and failing paired summaries, JSON results and TREND output match modules extracted from `93d4b7681d` exactly. An independent default-limit probe keeps 60 s for alerts plus 60 s for results after five unanswered edits. No existing-cell behavior change was proved.
- **N2, source-proven note:** `used-cell.mjs:309` selects failed-start limits before the `idle` step. If `bridge.stats()` fails at `:316`, the step records an error, but sessions at `:318` still get 180 s and the final proof still gets 15 min. The brief includes any failed step before sessions in its failed-start definition. Move or repeat that selection after idle to give this path the chosen short limits. This does not let the already-failed leg pass, so it is a note, not a blocker. No daemon failure was induced to test it.

The README otherwise describes the new policy, per-worktree fallback, lock attribution, comparison counts and coverage outcome. Its wall-time/cost observations were not remeasured. Fix B5 and B6 together with focused boundary and truthful-number regressions; the decided policy need not change. Actual sandbox measurements remain outside this verdict.

## Fifth review: bf8bbaf844

PASS `bf8bbaf84408bd548ad0cf712b20db6f0a12931c`: **B5 and B6 resolved; 0 remaining blockers**. Scope is those findings and delta `e39cd120e0..bf8bbaf844`. The brief explicitly chooses the report as the deadline gate, preserving raw session data and counting the status command's time. A producer-only repair is therefore not required. N1 and N2 remain unchanged nonblocking notes.

All checks and independent probes ran detached at the exact candidate on a clean tracked tree. The reviewer returned to `cez/ceff509c` at `efe707249f7fccdfcc598124d47cfdb160a520d0` solely to append this section.

| Command | Actual result |
| --- | --- |
| `pnpm install --frozen-lockfile` | Exit 0; pnpm 12.15.0; lockfile current; 27 ms. |
| The complete explicit benchmark test command above, including `sampling.test.ts` and `edit-limit.test.ts`, Node 26.13.0 | Exit 0; 17 files passed, 1 skipped; 153 tests passed, 1 skipped. |
| Same command with `PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH` | Exit 0; Node printed `v22.19.0`; 153 tests passed, 1 skipped. |
| `pnpm run lint`; `pnpm run typecheck`, on each Node | All exit 0; lint checked 5,571 files, with no fixes and the same three warnings and two infos in unchanged tests. |
| `pnpm run build`, once on Node 26.13.0 | Exit 0; all five plugin builds completed; no tracked drift. |
| `gh run list --commit bf8bbaf84408bd548ad0cf712b20db6f0a12931c --json databaseId,name,status,conclusion,headSha --limit 20` | `[]`; no exact-candidate CI result available. |

The shipping-binary smoke test remains skipped. Squeal affected checks remain unverified under the prohibition on opening live stores. No full suite, benchmark cell, sandbox, live store or push was used.

The reviewer reused the independently built two-worktree, 17-case default-profile fixture and seven-step alert fixture from the fourth review, without calling the candidate's new test helpers. Each mutation ran separately, and temporary fixture directories were deleted:

| Mutation | Observed result |
| --- | --- |
| Both legs' small edits have `limitMs: 180000` and elapsed 180,000 ms | Passes; no deadline reasons; both within-60-second values are 0. |
| Elapsed 180,001 ms or 240,000 ms, in TS alone, Rust alone, or both equally | Fails in all six cases. Each affected leg receives two explicit result-deadline reasons, one per worktree. Both scores are null; equal slow counts do not bypass the gate; the used section retains times and marks `past its limit`. |
| Only Rust takes 180,000 ms while TS takes 42 ms | No absolute-deadline reason, but the pair correctly fails the separate worse-than-stable slow-count gate. |
| Both named break alerts and results arrive at 180,000 / 180,001 / 240,000 ms | Exactly 180,000 passes; both later cases fail with alert and result deadline reasons. A separate inconsistent row with a fast result but a late alert independently fails with alert reasons, so the alert check does not rely on the result exceeding the limit. |
| Both legs' edits take 60,000 / 60,001 / 90,000 ms | Within-60-second values are 100 / 0 / 0. Both 90 s legs pass when counts tie, but each score is 85 versus 90 for the 60 s fixture. |
| A recorded shortened limit of 60,000 ms, with 90 s results | Fails; the gate uses each edit's recorded limit. |
| Historical artifacts without a recorded edit limit, with 90 s results | Still summarize and pass when slow counts tie; no new limit is invented. Their within-60-second values are truthfully 0. The cell metadata has no new deadline field; removing the session rows' `limitMs` exercises this historical case. |

**B5 resolved.** `overLimit()` checks recorded elapsed result and alert times with a strict `>` comparison; `paired-report.mjs` adds its reasons independently of the raw session's `correct` or `late` flags. Those errors reach the used section and score gates before pair comparison. Runtime-produced rows from the ongoing pair can therefore be rendered again under the repaired gate. Elapsed `verdictMs` includes the status command, as chosen. The exactly-at boundary and 60 s fallback are preserved.

**B6 resolved.** Only used-cell metrics select the actual settled result time at or below 60 s and exclude wrong rows. The historical default predicate remains unchanged for other cells. Complete ordinary passing, failing and 90 s fixture summary objects, JSON results, scorecards and TREND output were compared with modules extracted from `e39cd120e0`: exactly equal. README describes the report gate and distinguishes the used-cell 60 s percentage. No new blocker or note is raised; actual sandbox measurements remain outside this verdict.
