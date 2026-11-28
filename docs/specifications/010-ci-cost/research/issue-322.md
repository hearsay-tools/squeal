# Issue #322: fast local tests and an e2e CI split

Recommend a human decision on a bounded test-command and CI-layout change under 010 D4/D5/D7; the missing command is reproduced, but the proposed latency target is unmeasured.

## Scope and environment

Research on 2026-11-28 for [#322](https://github.com/hearsay-tools/squeal/issues/322), documentation only. Repository and session Squeal version: `0.1.668`. Initial commit: `1f6cefa92b655d448897921a711769026d576f90`. The parent rebased during research to `e95f5a358e99b798a76b96318d84ee68fed14bc3`; a path-limited diff confirmed no changes to the examined configuration, shard code, timing data or guards. Host one-minute load was **2.57**, with **16 logical CPUs**, before the cheap missing-script probe. No test suite, benchmark, install or CI dispatch was run. Heavy or timing work would require boat.dev.

| Question | Answer and evidence tag |
| --- | --- |
| Does the default command combine unit and e2e tests? | Yes, for ordinary `*.test.ts` files. **read in source code**, 0.1.668. |
| Is `test:fast` missing? | Yes. The command exits 1 with `ERR_PNPM_NO_SCRIPT`. **verified by experiment**, 0.1.668. |
| Does CI already separate e2e jobs? | No. It balances files by recorded duration across six Node 22 shards; e2e shares those shards. **read in source code**, 0.1.668. |
| Are coverage guards present? | Yes, including discovery equality, no missing/duplicate shard files and history pins. Their current execution was not requested. **read in source code**, 0.1.668. |
| Does a broad fast suite finish in under 60 seconds? | **Not determined:** no timing run. The reported 11–14 minute CI latency and local saturation were not reproduced. |

## Findings

1. **read in source code**, 0.1.668: `package.json` defines `test` as `vitest run` and no `test:fast`. `vitest.config.ts` defines `unit`, `unit-isolated` and `isolated`, all selected by that command. `isolated` includes `test/**/*.test.ts` outside the unit patterns and fixtures, so it includes `test/e2e/**`. The projects encode module-isolation constraints, not a measured speed guarantee. `unit-isolated` holds mocked files and files importing helpers with top-level hooks. `vitest.real-cli.config.ts` separately selects `test/real-cli/**/*.real.ts`; these expensive real-harness tests are already outside the default suite. Thus “everything together” applies to the ordinary suite, not every repository test.

2. **verified by experiment**, 0.1.668: `pnpm run test:fast` returned:

   ```text
   Error: ERR_PNPM_NO_SCRIPT
     × Missing script: test:fast
     help: Command "test:fast" not found.
   ```

   Exit status: **1**. This verifies the missing entry point without running tests. No implementation was attempted.

3. **read in source code**, 0.1.668: `.github/workflows/ci.yml` runs six full-suite shards on Node **22.19** for nonscheduled runs. Node 24 and 26 run the version-sensitive subset; nightly runs use three full-suite shards each on Node 24 and 26. The shared `SHARD_ARGS` pins history readers to shard 1, the only shard with full history. `test/harness/opencode-dispose.test.ts` is excluded from shard selection and run separately after shard 6 (or nightly shard 3), including when the shard test step failed. There is no dedicated e2e job. The workflow already caches and fills e2e installs, so changing job boundaries must account for that setup cost.

4. **read in source code**, 0.1.668: `scripts/ci-shard.mjs` discovers ordinary test files under `test/` and `src/`, excluding fixtures, nested `node_modules` and dot directories. It assigns recorded files longest-first to the lightest shard; unrecorded files get a 500 ms default weight and a stable path-hash shard. Before execution it asks Vitest for selected files and rejects a mismatch, then seeds duration order in Vitest's cache. `test/ci-shard.test.ts` checks discovery against Vitest, substring-filter ambiguity, exact coverage without duplicates for both six and three shards, excludes, history-reader pins and balancing. These are existing protections to preserve and extend if CI membership changes, not evidence that a proposed split has been tested. `test/version-sensitive.test.ts` guards that subset, and `test/unit-isolation.test.ts` guards shared-module helper safety.

5. **read in source code**, 0.1.668: `ci/test-timings.json` identifies its source as Node 22 CI run `45484754351`, holding 606 files measured at 2,000 ms or above. It contains 24 e2e entries; the three largest are `spec-026-remote` 107,293 ms, `opencode` 99,626 ms and `policy` 94,221 ms. These are recorded file durations, not a current benchmark. They cannot establish current local wall time or the proposed under-60-second result. Calling their sum “CPU-minutes” overstates the evidence: the file says milliseconds per test file, not measured CPU time.

6. **verified by experiment**, session 0.1.668: `squeal checks` reported the default `tests` check, 2,357 files, running after each edit, with 2,243 pass and 114 not current at that moment. It explicitly excludes `test/e2e/**` and does not cover typecheck or build. This snapshot is not a full-suite verdict. The proposed fallback serves a different scope from the daemon's affected-file selection; its speed and coverage must be stated separately.

## Reproduction verdict and decision

**Configuration confirmed; missing script reproduced; latency not reproduced.** Existing unit projects make a named local command plausible, but their names do not prove a speed bound. Separating e2e could expose fast regressions sooner; it could also add fixture setup and runner overhead. **inferred**, from the configuration at 0.1.668. The human should decide whether to approve that tradeoff, what clean-checkout machine/cache conditions define “under 60 seconds”, and which guard tests belong in the broad fallback. The current D4/D5/D7 full coverage, Node-version coverage, history pins and standalone dispose race remain constraints. This triage authorizes no implementation and proposes no spec amendment.

## Commands and sources

Relevant commands actually run, from the repository root:

```sh
git rev-parse HEAD
node -e 'const os=require("node:os");const p=require("./package.json");console.log(JSON.stringify({version:p.version,load1:os.loadavg()[0],cpus:os.cpus().length,scripts:p.scripts},null,2))'
cat vitest.config.ts vitest.real-cli.config.ts scripts/ci-shard.mjs test/ci-shard.test.ts
cat .github/workflows/ci.yml
head -n 22 ci/test-timings.json
sed -n '220,380p' test/ci-shard.test.ts
rg -n 'it\(|test\(|describe\(' test/version-sensitive.test.ts test/unit-isolation.test.ts
~/.codex/plugins/data/squeal-hearsay/bin/squeal checks
pnpm run test:fast
gh issue view 322 --repo hearsay-tools/squeal --json title,body
~/.codex/plugins/data/squeal-hearsay/bin/squeal --version
git diff --name-only 1f6cefa92b655d448897921a711769026d576f90 HEAD -- package.json vitest.config.ts vitest.real-cli.config.ts scripts/ci-shard.mjs ci/test-timings.json .github/workflows/ci.yml test/ci-shard.test.ts test/version-sensitive.test.ts test/unit-isolation.test.ts
```

The Squeal launcher commands above abbreviate the actual home directory with `~`. Source paths are at the commits recorded above. Process inputs: `docs/process.md` (issue triage and affected verification), `docs/vision.md`, `docs/styleguide.md`, `docs/board.md`, spec 010 `spec.md` D4/D5/D7 and `status.md` (Wave 4, 2026-11-24). No throwaway probes were needed.
