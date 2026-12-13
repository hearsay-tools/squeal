# Why ff-ci exported nothing (2026-12-13)

**Let the benchmark checkout settle before `ci record`. Keep the certification rule.** A passing test run is not proof that its inputs can be shared. The fixture records a new worktree so quickly that even tests executed near the end have already had an uncertifiable read.

## Questions answered

Both versions here mean 0.1.810 (`c7ea17bd2f`) and 0.1.811 (`97829ceaff`), the 011 Wave 160 pair.

| Question | Answer for both versions | Evidence |
|---|---|---|
| Where did setup fail? | Export rejected 500/500 files. Import had no file to read. | read in source code (archived runs) |
| Why? | In both reproductions all 500 test paths had a signed read within 2 s of checkout. This explains the archived symptom, but the original parts are gone. | verified by experiment; inferred for the six originals |
| Is reuse possible without relaxing the guard? | Yes. A 2.2 s wait **before recording** restored 500 current files and 3,500 current results per version. A changed input still blocked export. | verified by experiment |
| Is real CI broken? | Not generally. Both candidate jobs produced thousands of files. The cause of their smaller omissions is unknown. | inferred from the reported jobs below |

## 1. What the six runs prove

**read in source code, both versions.** The [scorecard](../../../../bench/results/2026-12-13-0.1.810-vs-0.1.811-default-AMD-EPYC-7/scorecard.md) records two setup failures per run. In its sibling `cells/ff-ci@*/cell.json`, `phases.upstream.ci` shows exits `0/1/1` for record/export/import in all six. Each record wrote one part with 500 test files. Each export reported 500 input refusals and wrote nothing. Import reported `ENOENT`. The first three examples name `src/core.ts` and test paths on all three .810 runs and .811-r3. On .811-r1 they name only the individual tests. On .811-r2 they also name modules. The CLI combines missing and different evidence in one message. These are not measurements of successful CI reuse.

**read in source code, both versions.** `bench/run-cell.mjs` (`makeUpstream`, `ciImport`) adds a worktree, appends comments to 125 modules (`i % 4 === 3`), commits, copies `node_modules` and immediately calls `bench/lib.mjs:ciImportCommands`. It runs Vitest with `CI=true` under `ci record`, then exports there and tries import in the main worktree even on export failure. `bench/gen-project.mjs` makes all 500 tests depend on `src/core.ts`. Each also needs its own test file. `git diff --stat c7ea17bd2f 97829ceaff -- bench src` shows only `src/cli/start.ts`. All 19 archived `ff-ci` cells before this pair (through .758) had exits `0/0/0`. They predate 018-107 in .803 (`20a66a0511`).

## 2. Why waiting after record cannot help

**read in source code, both versions.** [018 D8, D9, D30–33](../spec.md) and [018-107](../status.md):

1. `src/runners/ci-runtime/evidence.cjs` saves a regular file's signature and read time without opening it again. `src/core/ci/{end-step,certify}.ts` requires a matching end signature and `readTime - max(mtimeMs, ctimeMs) > 2000` ms. Equality fails. The margin protects against writes sharing a coarse timestamp.
2. `src/core/ci/inputs.ts:readRecorded` cancels a path on **any** uncertified read. Later reads cannot restore it. It goes into `touched` and out of `evidence`. The test exit code is unchanged.
3. `src/core/ci/{reuse,reuse-endpoints}.ts` forbids the endpoint fallback for touched inputs, even with identical bytes at both ends. One such input excludes a file. With none left, `src/cli/ci-export.ts` exits 1 without writing an export.

## 3. Same tree, different read ages

**verified by experiment, both versions.** [Throwaway probe and commands](probes/bench-ff-ci-export/README.md), one fresh default boat.dev sandbox, Node 24.22.1, pnpm 10.34.5, Vitest and coverage-v8 5.0.3, Vite 8.4.0. Four fresh worktrees, identical upstream git tree `ac01571ec6183e301c5a0f630301cd4ead50e532`. Same generator, shipped launchers and CI commands. No benchmark session or prior local full run. Each record passed 3,000 cases in 500 files. We compared 501 hook evidence files per run with its `squeal-ci-part/6` part. Ages below are the range of first signed read ages across tests, rounded to ms.

| Version | Added wait | Test ages (ms) | Touched: tests / modules / core / other | Exported files | Current from import after fast-forward |
|---|---:|---:|---|---:|---|
| .810 | 0 | 1,271–1,280 | 500 / 8 / 1 / 2 | 0 | no export |
| .810 | 2,200 ms | 3,229–3,239 | 0 / 0 / 0 / 0 | 500 | 500 files, 3,500 results |
| .811 | 0 | 1,067–1,072 | 500 / 13 / 1 / 2 | 0 | no export |
| .811 | 2,200 ms | 3,196–3,204 | 0 / 0 / 0 / 0 | 500 | 500 files, 3,500 results |

**verified by experiment, both versions.** The early paths exactly matched `touched` (511 and 516 immediate, zero settled). None retained read evidence. The two other paths were `package.json` and `vitest.config.ts`. The first `core.ts` ages were 1,810 and 1,537 ms. No part had `unstable` paths. Only the root listing `./` differed from the commit at both endpoints. No hook reported a source or test write, and all their signatures matched the files after recording. Each settled import re-keyed 500/500 files. After `git merge --ff-only upstream`, `squeal status --full --json` attributed `currentFiles: 500, currentResults: 3500` to that import. Re-exporting each settled part after appending a comment to the exporter's `src/core.ts` refused all 500, exit 1, no output file.

## 4. Impact and recommendation

**inferred, both versions.** A rapid checkout or regeneration can lose all reuse if one shared input or every test is read too soon. The project tests still run. Squeal's `.github/workflows/ci.yml` installs dependencies and prepares fixtures before recording and makes export non-blocking. The coordinator reported [job 151045823827](https://github.com/hearsay-tools/squeal/actions/runs/49098192731/job/151045823827) exported 2,631 files / 24,332 results and [job 151056334565](https://github.com/hearsay-tools/squeal/actions/runs/49104696274/job/151056334565) 2,632 / 24,345. Each omitted 65 for input mismatch (about 2.4% of exported plus input-refused files). These counts do not establish early reads in either job.

**Recommendation.** Allow more than 2 s after the fixture's last writes before recording. Fail setup at a missing export, preserve diagnostic parts on failure, and verify a paired `ff-ci` run through `bench/boat-run.sh` before comparing scores. Do not bypass the guard or delay only export. **Open:** the original six runs did not retain parts or signatures, so their exact cancelled paths remain inferred. The real CI omissions need their own evidence. This investigation ran no scored cells.
