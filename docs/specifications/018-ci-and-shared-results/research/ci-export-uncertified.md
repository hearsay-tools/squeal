# Why `ci export` leaves out almost every file of Squeal's own CI run

Spec 018, follow-up to row 018-103 (coordinator ee5e5c6c). Researcher task 4c919d42, 2026-12-12. Evidence only: no product change.

Subject: squeal#370's CI run 48922438488 at the PR merge commit `c7065e61c4`, recorded by Squeal 0.1.803 (`./ci` action) on Node 22.19; exported locally by candidate 0.1.804 (`509b0b8f43`) from source under tsx, Node 22.19, on a detached checkout of `c7065e61c4` with `pnpm install --frozen-lockfile`.

**Verdict.** The parts certify nothing, by design. Every one of the six shard commands runs at least one test that starts a child whose environment names another recording (`SQUEAL_CI_RECORD`): Squeal's own tests of `ci record`, `ci export` and the gate. The hook then withholds every path (spec 018 D8, row 018-23). `readRecorded` turns that into `touched: "all"` and drops all read-time evidence, and D33's endpoint rule certifies no touched path. So every input of every file is `unrecorded`. The local reproduction is sound, and the export compares correctly. The defects are in what the commands say. `ci record` writes "wrote 1 part with 485 test files" and gives no sign that none of them can be exported. `ci export` names the cause as "inputs here are not what their shard read".

## Answers

| # | Question | Answer | Tag |
|---|---|---|---|
| 1 | Breakdown of the 2,694 | 0 holder missing, 0 refused. 2,694 of 2,694 files are `unrecorded` on every input: 1,325,595 inputs, none `unknown`, none `differs`, none `ends`. Every one of the six shard parts holds `evidence: {}` and `touched: "all"`. With `touched` cleared, 2,694 are still left out, on absent paths that only read-time evidence certifies. | verified by experiment |
| 2 | `src/core/checkout/location.ts` | Shard 1's part holds no evidence of it, because its evidence is empty. It is not in `stable` or `unstable`, so its endpoint hashes say it held the commit's content at both ends. `touched: "all"` keeps D33 from using that. Here it hashes to `f1232b83…`. That equals the commit's blob, `git hash-object`, and the hash a local `ci record` of that test alone records. Nothing differs: no line endings, no install rewrite, no hash function issue. | verified by experiment |
| 3 | Which side is wrong | The recording: the withhold rule of D8 / row 018-23, working as specified. Not the local reproduction, not the export's comparison, not D30's limit or the settled rule. All six parts ended `completed`, with end-hashing 4.5 to 9.4 s. No step rewrote files: `git status` is clean after install. | verified by experiment, read in source code |
| 4 | Fix | Not a defect in certification. Two changes. First, a workflow change: run the tests that start a nested recording outside the recorded shard command. Second, a product row: `ci record` says when its part was withheld whole, and `ci export` names that cause. The design question (scope the withhold, or chain the inner recording's evidence to the outer) is open. Smallest reproduction: `research/probes/ci-export-uncertified/`. | inferred (fix) |

## 1. Breakdown by cause

Method: `certifier-instrument.patch` (probes) appends one line per keyed file from `certifier` in `src/core/ci/export-inputs.ts`. Each line holds the holder or its refusal reason, the holder part's `touched` and evidence size, and every uncertified input with its reason. The reason comes from `inputsHere` (`reuse-endpoints.ts`), the function `FileReuse.certify` calls. The instrumented `ci export` of the seven parts printed the same totals as worker 5d62f981's run: "Exported 1 test file, 4 results"; left out 47 unkeyable, 2,694 uncertified, 140 inspector. Wall time was 309 s and peak RSS 2.09 GB, at host load 1.2 to 5. Tally (`tally-actual.txt`):

| Part (shard) | Test files | `touched` | Read-time evidence paths | Files reaching `certifier` | Certified |
|---|---|---|---|---|---|
| 553474c8 (1/6) | 485 | `"all"` | 0 | 451 | 0 |
| 14d94462 (2/6) | 474 | `"all"` | 0 | 445 | 0 |
| 12b7b034 (3/6) | 489 | `"all"` | 0 | 460 | 0 |
| 596a88bf (4/6) | 447 | `"all"` | 0 | 428 | 0 |
| a72de848 (5/6) | 491 | `"all"` | 0 | 455 | 0 |
| d27b54be (6/6) | 495 | `"all"` | 0 | 455 | 0 |
| e3c09cba (6/6, `opencode-dispose` alone) | 1 | `[]` | 1,860 | 1 | 1 (18 inputs by D33) |

- The six shard parts hold 2,881 files. 2,881 − 47 unkeyable − 140 inspector = 2,694: every file that reached certification.
- Holder: found for all 2,695. None `duplicate` or `unusable` (`ci export` passes no `records`, so `unusable` cannot arise).
- Reasons: `unrecorded` 1,325,595 inputs, 100%. Most common inputs are simply the most common closure members: `src/core/fs/json.ts` (2,258 files), `src/core/fs/compare.ts` (2,255), `src/core/fs/errors.ts` (2,172), `src/core/types/store.ts` (2,158), `src/core/types/state.ts` (2,140), `src/core/store/*` (≈2,135 each). The path does not matter: with `touched: "all"`, no path of these parts can be certified.
- The one exported file is `test/harness/opencode-dispose.test.ts`. The workflow runs it in its own `squeal ci record` command (`ci.yml` line 214), and that command starts no foreign recording.

Counterfactual (`tally-counterfactual.txt`): the same parts with only `touched: "all"` replaced by `[]`, exported the same way. It still exports 1 file and leaves out 2,694, but uncertified inputs fall from 1,325,595 to 23,957: D33's endpoint hashes now certify the present files. The median is 1 uncertified input per file. All 5,079 distinct uncertified paths are absent at `c7065e61c4`, except 6 listing paths. Four of those listings are the `unstable` fixture directories. The absent paths are snapshot files that do not exist (2,697), module-resolution probes such as `…/index.ts` (442), and config probes such as `test/deno.json`. D33.3 never certifies an absent path. Only read-time evidence can, by recording `null` for an absence. Of the 2,694 files, 2,687 are left out only by such absent paths and 7 by an unstable fixture listing. So the endpoint rule alone cannot rescue a withheld part: the read-time evidence has to survive. (verified by experiment)

## 2. `src/core/checkout/location.ts`

- Holder of `test/checkout/location.test.ts`: shard 1's part `553474c8`. Its `evidence` is `{}`, so it holds no read of `location.ts`: no hash, no cancel mark. Its `stable` holds only `./` and `test/fixtures/lint/toolchain/`. Its `unstable` holds four fixture directories. `location.ts` is in neither, so the endpoint hashes say it had the commit's content before and after the command. Only `touched: "all"` keeps D33.1 from certifying it.
- Here: `f1232b8385b5d74edd047fed9b0ee580638e01d4`, from the export's job stat cache (`here`). `git rev-parse c7065e61c4:src/core/checkout/location.ts` and `git hash-object` give the same value.
- Control: `CI=true squeal ci record -- vitest run test/checkout/location.test.ts` on the same checkout gives `touched: []`, 272 evidence paths, and `location.ts` = `f1232b83…`. The same command on `test/ci/export-evidence.test.ts` (a test that runs a nested recording) gives `touched: "all"` and 0 evidence paths. So the content, checkout and hash agree. The test's shard-mates erased the evidence.

## 3. Which side is wrong

The chain, read in source at `c7065e61c4` (unchanged in `509b0b8f43`; `git diff` touches only `endpoints-child.ts` and `inputs.ts` lines unrelated to this):

1. `src/runners/ci-runtime/children.cjs`, `wrapChildren`: `foreign(env)` is true when a spawn's or Worker's env holds a `SQUEAL_CI_RECORD` other than this recording's settings or its `nested` form. `carried` then calls `withhold()` = `evidence.withhold(null)`. The same happens for a `SHARE_ENV` Worker under a foreign env, and when a `--require` in `NODE_OPTIONS` would run before the hooks (line 315, review 0.1.803-r3 S1).
2. `src/runners/ci-runtime/evidence.cjs`, `withhold(null)`: `out.written([], [""])`. The root is written as a tree.
3. `src/core/ci/inputs.ts`, `readRecorded`: `trees.has("")` gives `touched = "all"`, and `writtenBelow` drops every kept value, so `evidence = {}`.
4. `reuse-endpoints.ts`, `touchedTest("all")` is always true, so `endpointHash` is `null` for every path. `whyUncertified` then gives `unrecorded`.

This is D8's stated design: "a child or Worker whose environment names another recording withholds every path, so the command's part is left out of the export (row 018-23 …)". D31 says the same: "When a child or Worker withheld its paths (row 018-23), every path is touched." Squeal's suite runs dozens of tests that start a recording of their own: `test/ci/fixture.ts`, `test/cli/ci-record*.test.ts`, `test/runners/*/ci-record*.test.ts`, `test/ci/export-*.test.ts`, `test/code/gate/parts-*.test.ts`. A grep for nested `ci record` callers finds 8 to 16 per shard. One is enough to blank a part.

Ruled out:
- **Local reproduction.** Same totals from source under tsx. `pnpm install --frozen-lockfile` leaves `git status` clean. The local `location.ts` hash equals the commit's blob.
- **D30 time limit or end child.** All six headers say `end: "completed"`, `endpointsMs` 4,508 to 9,356, `afterMs` 2,707 to 4,792. No log line reports a cut or a withheld end child. Since `evidence` is emptied after certification, the end step hashed for nothing: about 3 to 5 s per shard of `afterMs`.
- **The settled rule.** Not measurable from these parts, because the evidence is gone. The local control certified `location.ts` on a checkout older than 2 s. Whether CI's fresh checkout plus the build step leaves files unsettled stays open until a part keeps its evidence.
- **The export's comparison.** It reads `evidence` and `touched` as D9 and D33 say.

Read in the logs (`gh run view --job <id> --log`, all six Node 22 jobs): `ci record`'s own lines are "wrote 1 part with N test files", "coverage records for …", "Squeal's recording took …", and "Vitest process … ended without the end of a run; no part". The last comes from a nested Vitest. None says the part's evidence was withheld. Shard 2 also logs `ENOSPC: no space left on device` from the node:test reporter in nested runs. That is unrelated here but worth a look.

## 4. Smallest reproduction and the fix

`research/probes/ci-export-uncertified/run.sh` with `fixture/`: one Vitest project and `CI=true squeal ci record --out parts -- vitest run`, then `squeal ci export`.

| Case | Part | Export |
|---|---|---|
| `a.test.ts` alone | `touched: []`, evidence holds `a.ts`, `a.test.ts`, … | "Exported 1 test file, 2 results" |
| plus `b.test.ts`, which runs `node -e` with `env: { ...process.env, SQUEAL_CI_RECORD: "{…}" }` | `touched: "all"`, evidence empty | "left out a.test.ts: its shard recorded other content, or none, for __snapshots__/a.test.ts.snap, a.test.ts, a.ts"; "no test file to export" |

`ci record` prints the same three lines in both cases.

Spec 018 sections: D8 (the withhold), D9 (export reason), D31 (`touched: "all"`), D33.1 (touched paths get no endpoint certification), D34 (the risk it guards).

Recommendation:

1. **Workflow (#370), now.** Take the tests that start a recording of their own out of the recorded shard command. Run them in a separate command per shard, unrecorded like row 018-103's three files, or under their own `ci record` whose part is expected to be left out. Then exclude them from the main command with `scripts/ci-shard.mjs --exclude`. The exact list should be measured, not grepped: a row can log the test file at each `withhold(null)` (Vitest's `__vitest_worker__.filepath`) during one recorded shard on boat.dev. Expected effect: the other files keep their read-time evidence, which certifies their absent paths. The counterfactual shows D33 alone does not. Up to 7 files may still be left out by an unstable fixture listing. This also depends on the open questions below.
2. **Product row: say it.** `ci record` writes a note when its part is withheld whole: "a child or Worker named another recording (or ran without the hooks): every path is withheld, so no test file of this part can be exported". It names the test file when known. `ci export` reports such files under their own reason, not under "inputs here are not what their shard read". Without this, the next project that tests a CI tool hits the same silent zero.
3. **Design question for the coordinator, not decided here.** Should a foreign recording blank the whole command? Two options:
   - (a) Scope the withhold to the spawning test file (`withhold(file)` exists). That weakens D8: the foreign child's writes go unseen and can hit any input (review `018-23-0.1.424.md` B2).
   - (b) Have the inner recording's hooks also write the outer recording's evidence. That keeps D8's guarantee at the cost of a chained-settings design.

## Open questions

- After the workflow change, how many files does the settled rule (D30, 2 s) or `unstable` still cancel in CI? Unknown until a shard part keeps its evidence. `unstable` here lists only the four fixture directories.
- The exact set of test files that trigger `withhold(null)` per shard. Grep is an estimate. Measure it as in recommendation 1.
- Shard 2's `ENOSPC` lines in nested node:test reporters: the runner's disk or a tmpfs? Not examined.

## Sources

- Run 48922438488 artifacts `squeal-parts-1` … `-6` (`gh run download`, read-only) and job logs `gh run view --job 150464681067 … --log`.
- Source at `c7065e61c4` and `509b0b8f43`: `src/runners/ci-runtime/children.cjs` (`wrapChildren`, `foreign`, `withhold`), `src/runners/ci-runtime/evidence.cjs` (`withhold`), `src/core/ci/inputs.ts` (`readRecorded`, `whyUncertified`), `src/core/ci/reuse-endpoints.ts` (`endpointHash`, `inputsHere`, `touchedTest`), `src/core/ci/reuse.ts` (`FileReuse`), `src/core/ci/export-inputs.ts` (`certifier`), `src/cli/ci.ts` (`finishAll`), `.github/workflows/ci.yml` lines 206 and 214.
- Spec 018 `spec.md` D8, D31 (lines 185, 387 at `51628c6720`).
- Worker 5d62f981 notes, `tasks/018-108-notes.md` on `cez/5d62f981`, "Local `ci export` on run 48922438488's parts".
- Probes: `research/probes/ci-export-uncertified/` (`run.sh`, `fixture/`, `certifier-instrument.patch`, `tally.mjs`, `tally-*.txt`).
