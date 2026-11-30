import { appendFileSync } from "node:fs";
import { join } from "node:path";
import { expect } from "vitest";
import { createCompositeRunner } from "../../src/core/daemon/composite-runner.js";
import { RunnerGate } from "../../src/core/scheduler/runner-gate.js";
import type { CheckGroup } from "../../src/core/types/check-groups.js";
import type { DormantListingCall } from "../../src/core/types/dormant-listing.js";
import { DEFAULT_POLICY, type Policy } from "../../src/core/types/policy.js";
import type { RunnerAdapter } from "../../src/core/types/runner.js";
import {
  type CatchUpFile,
  type CatchUpRepo,
  CatchUpRunner,
  catchUpRepo,
  catchUpSide,
} from "./catch-up-fixture.js";
import { groupPolicy } from "./group-lanes-fixture.js";

/*
 * Spec 026 D14: a scheduler side whose remote lane is dormant (a fake of
 * `remote/dormant.ts`, its wakes counted), its runner's keying calls
 * counted, and a worktree an earlier daemon keyed. Row 026-61 reads it;
 * `dormant-remote.test.ts` keeps its own copy.
 */

export const A = "test/a.test.ts";
export const B = "test/b.test.ts";
export const FILES: readonly CatchUpFile[] = [
  { path: A, ms: 10, imports: ["src/core.ts"] },
  { path: B, ms: 10, imports: ["src/other.ts"] },
];
export const UNIT: CheckGroup = { name: "unit", runner: "vitest", at: "edit" };

const KEYING = ["environment", "testFiles", "closure", "invalidate", "affected", "recheck", "run"];

/** `runner` as the daemon's `vitest` member, each call counted. */
function counted(runner: CatchUpRunner, counts: Map<string, number>): RunnerAdapter {
  return new Proxy(runner, {
    get(target, key, receiver) {
      if (key === "name") return "vitest";
      const value: unknown = Reflect.get(target, key, receiver);
      if (typeof value !== "function") return value;
      return (...args: unknown[]) => {
        if (typeof key === "string" && KEYING.includes(key)) {
          counts.set(key, (counts.get(key) ?? 0) + 1);
        }
        return value.apply(target, args) as unknown;
      };
    },
  }) as RunnerAdapter;
}

/** A remote's dormancy as `remote/dormant.ts` gives it, its wakes counted. */
function fakeDormancy() {
  let woken = false;
  let wakes = 0;
  return {
    dormancy: {
      dormant: () => !woken,
      wake: () => {
        if (woken) return;
        woken = true;
        wakes++;
      },
    },
    wakes: () => wakes,
  };
}

export interface DormantSideOptions {
  readonly checks?: readonly CheckGroup[];
  readonly dirty?: string;
  /** The repository of an earlier side; absent, a new one. */
  readonly repo?: CatchUpRepo;
  /** `false`: no remote lane, as a daemon that keyed the worktree before. Default `true`. */
  readonly dormant?: boolean;
  /** The policy over `DEFAULT_POLICY`; absent, `groupPolicy` of `checks`. */
  readonly policy?: Partial<Policy>;
  /** The worktree's root in `repo`; absent, its main checkout. */
  readonly root?: string;
  /** `SchedulerOptions.dormantListing` (spec 026 D28); absent, none. */
  readonly listing?: DormantListingCall;
  /** Further test files the runner lists beside `FILES`. */
  readonly files?: readonly CatchUpFile[];
}

export async function dormantSide(options: DormantSideOptions = {}) {
  const repo = options.repo ?? catchUpRepo(FILES, ["docs/foo.md"]);
  const root = options.root ?? repo.main;
  const files = options.files ?? FILES;
  if (options.dirty !== undefined) appendFileSync(join(root, options.dirty), "// dirty\n");
  const policy: Policy = {
    ...DEFAULT_POLICY,
    ...(options.policy ?? groupPolicy({ checks: options.checks ?? [UNIT] })),
  };
  const gate = new RunnerGate(() => policy);
  const remote = fakeDormancy();
  if (options.dormant !== false) gate.attachRemote(remote);
  const counts = new Map<string, number>();
  const runner = new CatchUpRunner(files);
  const side = catchUpSide(repo, root, {
    files,
    hostSlots: 4,
    policy,
    wrapRunner: () => createCompositeRunner([counted(runner, counts)], [], gate),
    scheduler: {
      runnerGate: gate,
      ...(options.listing === undefined ? {} : { dormantListing: options.listing }),
    },
  });
  await side.scheduler.start();
  await side.rest();
  return { side, counts, remote, policy, gate, repo, runner };
}

export const calls = (counts: Map<string, number>) => Object.fromEntries(counts);

/** A worktree an earlier daemon keyed and ran in full, all passing; that daemon closed. */
export async function keyedBefore() {
  const first = await dormantSide({ dormant: false });
  await first.side.scheduler.requestFullSuite();
  await expect
    .poll(() => first.side.current(A) && first.side.current(B), { timeout: 20_000 })
    .toBe(true);
  await first.side.rest();
  await first.side.scheduler.close();
  const { store, worktreeId } = first.side;
  const row = store.testFileKeys.list(worktreeId).find((r) => r.testFile.path === A);
  if (row?.key === null || row === undefined) throw new Error("a.test.ts has no key");
  return { repo: first.repo, store, worktreeId, row };
}
