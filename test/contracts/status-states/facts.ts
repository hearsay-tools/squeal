import { readPolicy } from "../../../src/core/daemon/policy.js";
import { runsVitest } from "../../../src/core/daemon/runner.js";
import { testFileId } from "../../../src/core/keys/reverse-index.js";
import { groupView } from "../../../src/core/scheduler/slow.js";
import { stopWaitBoundMs } from "../../../src/core/slow/stop-wait.js";
import { slowPolicyView } from "../../../src/core/state/slow.js";
import type { TestFileRef } from "../../../src/core/types/keys.js";
import { kindOfProject, listedKinds, RUNNER_KINDS } from "../../../src/core/types/runner-kinds.js";

/*
 * Row 032-13: what the states sections read of a worktree's policy, as plain
 * data. Row 032-11 reads `squeal.config.json` in Rust; the glob matching and
 * group resolution that turn it into these facts are not ported yet, so the
 * golden records them per test file, made by the real functions:
 *
 * - `checks`: the policy has a `checks` key (`groupTextsShown`);
 * - `slow`: `slowPolicyView` without `isSlow`, `null` without slow files;
 * - `groups`: `groupView(policy).groups`, each without `limits` and `description`;
 * - `stopWaitBoundMs`, `slowMaxParallel` (`slow.maxParallel`);
 * - `listingRunners`: the runners `listingRunnersField` names (`runsVitest`
 *   reads the root's manifests);
 * - `files`: for each test file a section can name, its group's name
 *   (`groupView(policy).of`) and whether `slowPolicyView(policy).isSlow` holds;
 * - `onStart` (`baseline.onStart`), `timeoutMs` (`runner.timeoutMs`) and
 *   `slowTrigger` (`slow.trigger`), as the policy holds them, for `outstanding`;
 * - `runnerKinds`: each project's runner kind (`kindOfProject`), by project,
 *   from which `outstanding` names a file's lane (`laneFor`).
 */

export function policyFacts(root: string, refs: readonly TestFileRef[]): object {
  const policy = readPolicy(root);
  const view = slowPolicyView(policy);
  const groups = groupView(policy);
  const seen = new Map<string, TestFileRef>();
  for (const ref of refs) seen.set(testFileId(ref), ref);
  const files = [...seen.values()]
    .sort((a, b) => (testFileId(a) < testFileId(b) ? -1 : testFileId(a) > testFileId(b) ? 1 : 0))
    .map((ref) => ({
      project: ref.project,
      path: ref.path,
      group: groups.of(ref).name,
      slow: view?.isSlow(ref) ?? false,
    }));
  return {
    checks: policy.checks.length > 0,
    slow:
      view === null
        ? null
        : {
            slowGlobs: view.slowGlobs,
            stopWaitMs: view.stopWaitMs,
            maxHolds: view.maxHolds,
            pausesOnly: view.pausesOnly,
          },
    groups: groups.groups.map((group) => ({
      name: group.name,
      index: group.index,
      at: group.at,
      after: group.after,
      quietMs: group.quietMs,
      select: group.select.kind,
      stopRequires: group.stopRequires,
    })),
    stopWaitBoundMs: stopWaitBoundMs(policy),
    slowMaxParallel: policy.slow.maxParallel,
    listingRunners: [
      ...(runsVitest(root, policy) ? [RUNNER_KINDS.vitest.name] : []),
      ...listedKinds(policy)
        .filter((kind) => kind !== "jest")
        .map((kind) => RUNNER_KINDS[kind].name),
    ],
    files,
    onStart: policy.baseline.onStart,
    timeoutMs: policy.runner.timeoutMs,
    slowTrigger: policy.slow.trigger,
    runnerKinds: Object.fromEntries(
      [...new Set(files.map((f) => f.project))].map((project) => [
        project,
        kindOfProject(policy, project),
      ]),
    ),
  };
}
