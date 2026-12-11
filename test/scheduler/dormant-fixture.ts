import { appendFileSync } from "node:fs";
import { join } from "node:path";
import { expect } from "vitest";
import { createCompositeRunner } from "../../src/core/daemon/composite-runner.js";
import { RunnerGate } from "../../src/core/scheduler/runner-gate.js";
import type { CheckGroup } from "../../src/core/types/check-groups.js";
import type { DormantListing, DormantListingCall } from "../../src/core/types/dormant-listing.js";
import { DEFAULT_POLICY, type Policy } from "../../src/core/types/policy.js";
import type { RunnerAdapter } from "../../src/core/types/runner.js";
import { busyWaits } from "./busy-fixture.js";
import {
  type CatchUpFile,
  type CatchUpRepo,
  CatchUpRunner,
  type CatchUpSide,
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

/**
 * A remote's dormancy as `remote/dormant.ts` gives it, its wakes counted.
 * `unbound`: a stack whose wake finds no pool free, so it stays dormant and
 * waits for a lease (spec 026 D21.3).
 */
function fakeDormancy(unbound = false) {
  let woken = false;
  let wakes = 0;
  return {
    dormancy: {
      dormant: () => !woken,
      wake: () => {
        if (woken) return;
        woken = !unbound;
        wakes++;
      },
      ...(unbound ? { waitsForLease: () => true, why: () => "stack: no pool free" } : {}),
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
  /** The test files the runner lists; absent, `FILES`. */
  readonly files?: readonly CatchUpFile[];
  /** A stack whose wake binds no pool: it stays dormant (spec 026 D21.3). */
  readonly unbound?: boolean;
  /** `SchedulerOptions.log`. */
  readonly log?: (line: string) => void;
  /** Row 011-498: the daemon's busy retry (`busyWaits`, a short slice); absent, none. */
  readonly busy?: boolean;
  /** Changes the fake runner before the scheduler starts (row 025-59: its closures' packages). */
  readonly runner?: (runner: CatchUpRunner) => void;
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
  const remote = fakeDormancy(options.unbound === true);
  if (options.dormant !== false) gate.attachRemote(remote);
  const counts = new Map<string, number>();
  const runner = new CatchUpRunner(files);
  options.runner?.(runner);
  const side = catchUpSide(repo, root, {
    files,
    hostSlots: 4,
    policy,
    wrapRunner: () => createCompositeRunner([counted(runner, counts)], [], gate),
    scheduler: {
      runnerGate: gate,
      ...(options.listing === undefined ? {} : { dormantListing: options.listing }),
      ...(options.log === undefined ? {} : { log: options.log }),
      ...(options.busy === true ? { busyWaits: busyWaits(), busySliceMs: 10 } : {}),
    },
  });
  await side.scheduler.start();
  await side.rest();
  return { side, counts, remote, policy, gate, repo, runner };
}

export const calls = (counts: Map<string, number>) => Object.fromEntries(counts);

export interface KeyedBeforeOptions {
  /** The repository; absent, a new one of `FILES`. */
  readonly repo?: CatchUpRepo;
  /** Test files whose run fails. */
  readonly failing?: readonly string[];
}

/**
 * A worktree an earlier daemon keyed and ran in full, all passing but
 * `failing`; that daemon closed.
 */
export async function keyedBefore(options: KeyedBeforeOptions = {}) {
  const first = await dormantSide({
    dormant: false,
    ...(options.repo === undefined ? {} : { repo: options.repo }),
  });
  for (const path of options.failing ?? []) first.runner.failing.add(path);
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

/** What the daemon's listing answers for `files`: the local adapters' environments and files. */
export async function listingOf(files: readonly CatchUpFile[] = FILES): Promise<DormantListing> {
  const runner = new CatchUpRunner(files);
  return {
    environments: await runner.environment(),
    testFiles: await runner.testFiles(),
    omitted: 0,
  };
}

/**
 * A fake `dormantListing` (spec 026 D27) answering `answer`, its signals
 * kept. With `held`, it answers only once `release` is called, and never
 * heeds its signal, as a call that hangs.
 */
export function fakeListing(
  answer: () => Promise<DormantListing | null> = () => listingOf(),
  held = false,
) {
  const signals: AbortSignal[] = [];
  let release = () => {};
  const gate = held
    ? new Promise<void>((resolve) => {
        release = resolve;
      })
    : Promise.resolve();
  const call: DormantListingCall = async (signal) => {
    signals.push(signal);
    await gate;
    return answer();
  };
  return { call, signals, calls: () => signals.length, release: () => release() };
}

/** The key the store holds for `path` in the side's worktree; `null` when unkeyed or not listed. */
export function keyOf(side: CatchUpSide, path: string): string | null {
  const row = side.store.testFileKeys.list(side.worktreeId).find((r) => r.testFile.path === path);
  return row?.key ?? null;
}

/** The side's rows the store holds `queued` or `running`. */
export function pendingOf(side: CatchUpSide): string[] {
  return side.store.testFileKeys
    .list(side.worktreeId)
    .filter((row) => row.pending !== null)
    .map((row) => row.testFile.path);
}
