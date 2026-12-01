FAIL b52d8f1299055224ebc4c66c3d9fc40469b2c690: 1 proven blocker, 0 should-fix, 0 nits.

## Verification output

Reviewed on 2026-12-01. `git rev-parse HEAD` returned `b52d8f1299055224ebc4c66c3d9fc40469b2c690`. `git status --short` was empty throughout verification. Base: `1d71ae82f846cbec270660ef2518a744596aff84`. The range has exactly nine commits: four for 011-479, four for 023-107, then the four command-reference copies. This review changes only this file.

- **Proven:** `pnpm install --frozen-lockfile` exited 0, lockfile up to date, 325 packages reused, pnpm 12.15.0.
- **Proven:** `pnpm run lint` exited 0: `Checked 4770 files ... No fixes applied. Found 3 warnings. Found 2 infos.` They name unchanged files: `test/ci/endpoints.test.ts`, `test/code/gate/parts.test.ts`, `test/cli/startup-env.test.ts`, `test/e2e/spec-026-slice1-fixture.ts`.
- **Proven:** `pnpm run typecheck` exited 0: `tsrs --fast --noEmit`, no diagnostics.
- **Proven:** `git diff --check 1d71ae82f8..HEAD` exited 0.
- Build and bundle/version checks were intentionally omitted, as the review brief requires. The later build commit is outside this candidate. No full suite, benchmark, eval session or full proof was run. These changes do not alter the store, daemon, scheduler, hooks or delivery; no benchmark comparison is required.
- **Unverified:** `gh run list --commit b52d8f1299055224ebc4c66c3d9fc40469b2c690 --limit 10 --json databaseId,status,conclusion,headSha,url` returned `[]`. There is no available exact-candidate CI result. The brief identifies main's separate transitions failure; it is not evidence against this range.
- **Unverified:** the session's absolute Squeal launcher, `~/.codex/plugins/data/squeal-hearsay/bin/squeal checks`, reported default tests, 0 listed files. `squeal status src/core/verdict/reads.ts src/cli/named-file-lines.ts src/cli/status-at-report.ts src/cli/status-at-report-files.ts` exited 3 at revision 0: `Selection: unknown, not empty: tests not listed: remote dormant` and `Named test files have no verdict`. No background pass is claimed. The task explicitly requires direct runs because worktree background results are doubtful.

All direct invocations below ran separately, after the frozen install, on development Node `v26.13.0` unless marked otherwise. These are targeted checks, not a full-suite result.

```text
timeout 600 pnpm exec vitest run test/verdict/setup-lines.test.ts test/verdict/lines.test.ts test/verdict/decide.test.ts test/verdict/read-moments.test.ts test/verdict/read-moments-run.test.ts test/verdict/read-moments-all.test.ts test/harness/skill.test.ts --maxWorkers=2
Test Files  7 passed (7)
     Tests  83 passed (83)
exit 0

timeout 600 pnpm exec vitest run test/cli/status-at-skipped.test.ts test/verdict/at-current-side.test.ts test/cli/status-at-report-files.test.ts test/cli/status-at-report-named.test.ts test/cli/status-at-report-version.test.ts test/cli/commit-side-pins-status.test.ts test/cli/commit-side-pins-status-after.test.ts test/cli/commit-side-pins-status-checkout.test.ts test/cli/status-at-call.test.ts test/cli/status-at-fixture.test.ts test/cli/proof-report.test.ts test/cli/commit-side-pins-proof-run.test.ts test/scheduler/skipped-files.test.ts --maxWorkers=2
Test Files  13 passed (13)
     Tests  75 passed (75)
exit 0

timeout 600 pnpm exec vitest run test/evals/evidence-squeal.test.ts test/evals/squeal-state.test.ts test/evals/no-verdict-evidence.test.ts test/evals/claim-grades.test.ts test/evals/grade.test.ts test/cli/status-at-run.test.ts test/cli/status-at-review13-maybe.test.ts test/cli/status-wait-paths-slow.test.ts test/cli/status-wait-paths-overlap.test.ts --maxWorkers=2
Test Files  9 passed (9)
     Tests  469 passed (469)
exit 0

PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH timeout 600 pnpm exec vitest run test/verdict/setup-lines.test.ts test/verdict/lines.test.ts test/verdict/decide.test.ts test/verdict/read-moments.test.ts test/verdict/read-moments-run.test.ts test/verdict/read-moments-all.test.ts test/cli/status-at-skipped.test.ts --maxWorkers=2
Test Files  7 passed (7)
     Tests  67 passed (67)
exit 0; Node v22.19.0, SQLite experimental warnings only
```

**Proven, pins first:** independently extracted the pin commits with `git archive`, using the frozen candidate dependencies; manifests and lockfile are unchanged in the range. Before adding any probe:

```text
at f8eb64379269e2e4413777c3d8df2d7dd272f4f5:
timeout 600 pnpm exec vitest run test/verdict/setup-lines.test.ts --maxWorkers=2
Test Files  1 passed (1)
     Tests  5 passed (5)
exit 0

at 9eeb63c05550163f7338675936cfcb715ad16cad:
timeout 600 pnpm exec vitest run test/cli/status-at-skipped.test.ts --maxWorkers=2
Test Files  1 passed (1)
     Tests  6 passed (6)
exit 0
```

Both commits contain only their new test file and precede their respective product commits. The setup pin commit has no source difference from the range base. The later pin-to-tip diffs contain only the setup block, `selection.setups`, its key-order assertion and parser expectation; and the skipped-side note/member in cases (a), (b), (e) and the all-skipped named/group examples. Each changed expectation has its row comment. Cases (c), (d), file-only pass and failing file-level record remain unchanged. Case (e) is all-skipped under the task's explicit rule: a passing file record must not suppress the note. Wave 49 step 4's instruction to leave (e) unchanged conflicts with that rule and its own step 2; the candidate follows the review brief's rule.

## Blockers

### B1. Proven: a selected setup path loses its existing failure block when left for a pause

Location: `src/cli/named-file-lines.ts:256`, called by `src/cli/status-wait-lines.ts:435`. The unconditional `f.check.kind !== "setup"` filter removes more than duplicates of the new counted-setup block.

Contract: the human's decision 1 in `research/verdict.md` says, "Exit 1 and every line stay". This review's criterion 1 additionally requires a selection with **no counted failed setup** to print exactly as at the base. This case has no counted setup and loses three lines.

The base selects failures by the exact project/path identity of the selected test files. Consequently, this filter differs from the base only when a setup failure is itself at a selected test-file path. When that project's files are counted, the new setup block normally prints it once. But when the selected file is slow and left for a pause, `readingOf` correctly excludes it from `counted` (`src/core/verdict/reads.ts:79`); with no other counted file of that project, `failedSetupChecks` is empty. The old block is suppressed and no replacement prints.

This is reachable through the real Vitest adapter, scheduler and state sink, not just a hand-seeded store:

1. Configure a global setup at `test/slow.test.ts`, also listed by `test/**/*.test.ts`. Its exported setup throws `Error("db down")`. Mark this file slow with trigger `idle`.
2. With an active consumer, let the fast files attempt their run and fail in that setup.
3. Edit `test/math.test.ts`. Hold the scheduler's next fast run at its existing `beforeRun` seam, before it resolves the setup failure. The slow file is queued for a pause, while the setup's previous failure is still known with validity `pending`.
4. Call `namedSnapshot` for `test/slow.test.ts`, then `namedText`. Both base and tip have `leftForPause: [{project:"",path:"test/slow.test.ts"}]`, 0 counted files, failures `{tests:0,testFiles:0}`, and no `setups` member. The tip omits the base's block:

```text
  FAIL  test/slow.test.ts (global setup)
        setup failed: db down
        at test/slow.test.ts:1:41, observed at revision 0, pending
```

Evidence: added the same throwaway test below to separately extracted source snapshots. All 1,565 source files in each snapshot were checked byte-for-byte against their git commit. The first snapshot is the setup pin commit, whose product code is identical to the range base; the second is the exact candidate. No candidate product file was edited. Probes were removed before the review commit.

```text
timeout 600 pnpm exec vitest run test/verdict/lane-v-real-overlap-probe.test.ts --maxWorkers=2
base product code: Test Files 1 passed (1); Tests 1 passed (1); exit 0
candidate:         Test Files 1 failed (1); Tests 1 failed (1); exit 1
AssertionError: expected 'Revision: 1 ...' to contain '  FAIL  test/slow.test.ts (global set...'
```

Reproducer, placed under `test/verdict/` in those disposable snapshots:

```ts
import { expect, it } from "vitest";
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { createRepo, openRepoStore } from "../scheduler/repo.js";
import { openHarness } from "../scheduler/vitest-harness.js";
import { DEFAULT_POLICY } from "../../src/core/types/policy.js";
import { RUN_MISSING } from "../helpers/baseline.js";
import { namedSnapshot } from "../../src/cli/wait/snapshot.js";
import { namedText } from "../../src/cli/status-wait-lines.js";

it("keeps the existing setup block at a slow selected path", async () => {
  const repo = createRepo();
  const setup = "test/slow.test.ts";
  writeFileSync(join(repo.main, setup),
    'export default function setup() { throw new Error("db down"); }');
  writeFileSync(join(repo.main, "vitest.config.ts"),
    'import {defineConfig} from "vitest/config"; export default defineConfig({test:{include:["test/**/*.test.ts"],globalSetup:["./test/slow.test.ts"]}});');
  const slow = { ...DEFAULT_POLICY.slow, include: [setup], trigger: "idle" as const };
  writeFileSync(join(repo.main, "squeal.config.json"), JSON.stringify({ slow }));
  const store = openRepoStore(repo.commonDir);
  const h = await openHarness(repo.main, store, repo.commonDir,
    { policy: { ...RUN_MISSING, slow } });
  await h.consumer();
  await h.scheduler.start();
  await h.quiet();
  let release!: () => void;
  const held = new Promise<void>((r) => { release = r; });
  let entered!: () => void;
  const entering = new Promise<void>((r) => { entered = r; });
  h.gate.before = async () => { entered(); await held; };
  h.write("test/math.test.ts",
    'import {test,expect} from "vitest"; test("ok",()=>expect(1).toBe(1));');
  await h.batch("test/math.test.ts");
  await entering;
  try {
    const row = store.worktrees.get(h.worktreeId)!;
    const revision = h.scheduler.status().revision;
    const now = Date.now();
    store.worktrees.upsert({
      id: h.worktreeId, root: repo.main, commonDir: repo.commonDir,
      isMain: true, registeredAt: 1, ...row,
      daemon: { socketPath: "/tmp/probe.sock", startedAt: now - 60_000,
        heartbeatAt: now, heartbeatIntervalMs: 5_000,
        squealVersion: "0.0.0-test", token: "live" },
    });
    const got = await namedSnapshot(repo.main, [setup], {
      now: () => now, settleMs: 0,
      sync: () => ({ current: () => ({ state: "synced", revision,
        incarnation: null }), stop: () => {} }),
    });
    if (got.outcome === "unavailable") throw Error("unavailable");
    expect(got.leftForPause).toEqual([{ project: "", path: setup }]);
    expect(namedText({ ...got, waitedMs: 0 }, now)).toContain(
      "  FAIL  test/slow.test.ts (global setup)\n" +
      "        setup failed: db down\n" +
      "        at test/slow.test.ts:1:41, observed at revision 0, pending\n");
  } finally { release(); }
}, 120_000);
```

The heartbeat/sync are the normal status-fixture scaffolding; setup outcomes, file states, pending keys and revision are produced by the real scheduler. An earlier seeded-store probe also passed on the base product code and failed on the candidate. The first real-run attempt stopped at a probe mistake (assuming the harness creates a revision before any edit); after correcting that assumption, it showed that the initial setup failure alone leaves the file unknown, not left for a pause. The later-edit scenario above supplies the missing reachable state.

Worker-sized fix: preserve base-selected setup failures unless their **check identities** will actually be printed by `namedSetupFailures`. Pass the module's counted list to the renderer for deduplication, or combine the two lists there. Keep project eligibility solely in `readingOf`; do not count excluded slow files or change the verdict/JSON to hide this loss. Add the no-counted-setup regression and retain coverage that an overlapping counted setup prints once, after the test files' own failure blocks.

## Should-fix

None beyond B1.

## Nits

None.

## What fits

- **Proven, store reads:** `test/verdict/read-moments.test.ts`, `read-moments-run.test.ts`, `read-moments-all.test.ts` and `read-moments-all-calls.ts` are byte-unchanged in the range. The three test files pass on both Node versions. The diff adds no store call or await: `readingOf` collects identities in its existing loop; `answersOf`, the snapshot and the wait carry that value to the renderer.
- **Proven, setup ownership and ordinary output:** the CLI has no project-eligibility filter. It looks up the module's list in the already-read snapshot by `checkIdentity`. Counted setups print after the selected files' failures. The new JSON field follows `verdict`, has the required four members and is absent when empty. Passing-set and other-project pins preserve existing text and JSON. B1 is the exception to preservation, not a proposed change to the counting rule.
- **Proven, JSON stderr and verdict line:** `printNamed`'s JSON stderr branch is unchanged and calls neither failure-block renderer, at the base or tip (`src/cli/named-print.ts:330`). No failure block appears there. The setup pins assert its exact stderr text. `namedLine` is unedited, and case 8's `lastLine` in `test/verdict/lines.test.ts:180` is byte-equal to the base. `PAYLOAD_SCHEMA_VERSION` remains 1 in `src/core/types/common.ts:47`.
- **Proven, skipped-side rule:** only `stateOf` decides all-skipped (`src/cli/status-at-report.ts:126`). It requires at least one test record, every test record skipped and no failed record of any kind. Real file results include a passing file-level check (`src/core/scheduler/records.ts:93`); that does not mask skipped tests. Empty records, file-only pass, mixed pass/skip and any failure keep their previous shapes. Both current and commit sides carry the optional member into JSON. Comparison, counts and exit code still depend on `state`, which remains `pass`; unnamed unchanged files stay unlisted.
- **Proven, `thisRunOnly`:** its predicate permits only pass/fail sides (`src/cli/status-at-report-files.ts:121`). For either state without `everySkipped: true`, `word(side)` returns exactly `side.state`. The new call cannot introduce an old reason, pending annotation or origin text in that branch; every non-all-skipped line stays equal.
- **Proven, proof boundary:** `outcomesOf` can gain `everySkipped` on its transient stored `SideState` (`src/cli/status-at-run-outcome.ts:84`). It does **not** enter a proof report or its JSON. `ranSide` reconstructs a `SideFile` from `endOfRecords` for stored outcomes, or from `state.state` for unstored ones, without spreading the side (`src/cli/proof-run.ts:218`). `formatProof` reads that separate end shape, and `sideJson` enumerates its members (`src/cli/proof-report.ts:239`). Neither can gain the note or member. Proof report and command pins pass; no proof change was found.
- **Proven, eval parser:** `evals/lib/squeal-text.mjs` is unedited. The setup pins pass with `failing: ["test/global-setup.ts"]`, `failures: 1`, unchanged `selected` and verdict `fail`. This agrees with plain `squeal status` for the same store, which already lists the setup block. `settled` reads the added current failure as it reads any plain-status block (`evals/lib/squeal-text.mjs:197`). **Plausible/inferred grading effect:** `currentBeforeClaim` accepts a current named failure while other checks remain pending (`evals/lib/evidence.mjs:212`); adding that setup path can therefore improve a fail claim's evidence grade. That is a consequence of exposing the authorized evidence, not a parser regression. No model eval was run to quantify it.
- **Proven, reference:** all four changed `commands.md` copies have identical SHA-256 `dbd702cf6d95443875c7a27d0e1646b6dd5454b217d45ce142c0840ad3d98515`. The additions describe `selection.setups` and the status-at skipped-side note/member truthfully. `test/harness/skill.test.ts` passes, including its 7,200-character skill-body budget. No bundle/version change is expected here.

## Inputs for the repair and next review

Repair B1 only. Keep the module's failed-setup eligibility, stored-read order, setup JSON and skipped-side implementation. Add coverage for the selected setup path excluded by `leftForPause`, plus counted overlap without duplication. Re-run setup/line/read-moment tests and the specific regression with the task's direct command and worker limit, then lint/typecheck. The later version/build commit and exact-release full-suite CI remain the coordinator's work; this review does not supply release evidence.
