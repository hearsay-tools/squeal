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
