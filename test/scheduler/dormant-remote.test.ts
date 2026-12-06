import { appendFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { createCompositeRunner } from "../../src/core/daemon/composite-runner.js";
import { daemonExits } from "../../src/core/daemon/policy.js";
import { keyingDeferred } from "../../src/core/scheduler/deferred-keying.js";
import { addHeldFile } from "../../src/core/scheduler/held.js";
import { RunnerGate } from "../../src/core/scheduler/runner-gate.js";
import type { CheckGroup } from "../../src/core/types/check-groups.js";
import { DEFAULT_POLICY, type Policy } from "../../src/core/types/policy.js";
import type { RunnerAdapter } from "../../src/core/types/runner.js";
import type { Store as CatchUpSideStore } from "../../src/core/types/store.js";
import { git } from "../hash/git-repo.js";
import {
  type CatchUpFile,
  type CatchUpRepo,
  CatchUpRunner,
  catchUpRepo,
  catchUpSide,
} from "./catch-up-fixture.js";
import { groupPolicy } from "./group-lanes-fixture.js";

/*
 * Spec 026 D14 (row 026-44): a remote lane that starts `on-demand` is
 * dormant at the daemon's start: the scheduler makes no runner call, whatever
 * the policy, until test work is owed. A docs edit, a snapshot read of a
 * path and Stop with nothing owed keep it dormant; a code edit, `squeal run`
 * or a waiting read of a test-relevant path wakes it once, and a dirty test
 * file at start wakes it at start. The D2 exit still reads the policy alone.
 */

const A = "test/a.test.ts";
const B = "test/b.test.ts";
const FILES: readonly CatchUpFile[] = [
  { path: A, ms: 10, imports: ["src/core.ts"] },
  { path: B, ms: 10, imports: ["src/other.ts"] },
];
const UNIT: CheckGroup = { name: "unit", runner: "vitest", at: "edit" };
const STOP: CheckGroup = { name: "s", runner: "vitest", at: "stop", tests: ["test/b.test.ts"] };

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
 * `unbound`: a stack whose wake finds no pool free stays dormant (D21.3).
 */
function fakeDormancy(unbound = false) {
  let woken = false;
  let wakes = 0;
  return {
    dormancy: {
      dormant: () => !woken,
      wake: () => {
        if (woken) return;
        wakes++;
        if (!unbound) woken = true;
      },
      why: () => (unbound && !woken ? "no pool free" : null),
    },
    wakes: () => wakes,
  };
}

interface SideOptions {
  readonly checks?: readonly CheckGroup[];
  readonly dirty?: string;
  /** The repository of an earlier side; absent, a new one. */
  readonly repo?: CatchUpRepo;
  /** `false`: no remote lane, as a daemon that keyed the worktree before. Default `true`. */
  readonly dormant?: boolean;
  /** A wake binds no pool, so the remote stays dormant and the start unwoken. */
  readonly unbound?: boolean;
  /** The default `baseline.onStart`, `lookup-only`, over `groupPolicy`'s run-missing. */
  readonly lookupOnly?: boolean;
}

async function dormantSide(options: SideOptions = {}) {
  const repo = options.repo ?? catchUpRepo(FILES, ["docs/foo.md"]);
  if (options.dirty !== undefined) appendFileSync(join(repo.main, options.dirty), "// dirty\n");
  const policy: Policy = {
    ...DEFAULT_POLICY,
    ...groupPolicy({ checks: options.checks ?? [UNIT] }),
    ...(options.lookupOnly === true ? { baseline: DEFAULT_POLICY.baseline } : {}),
  };
  const gate = new RunnerGate(() => policy);
  const remote = fakeDormancy(options.unbound);
  if (options.dormant !== false) gate.attachRemote(remote);
  const counts = new Map<string, number>();
  const runner = new CatchUpRunner(FILES);
  const side = catchUpSide(repo, repo.main, {
    files: FILES,
    hostSlots: 4,
    policy,
    wrapRunner: () => createCompositeRunner([counted(runner, counts)], [], gate),
    scheduler: { runnerGate: gate },
  });
  await side.scheduler.start();
  await side.rest();
  return { side, counts, remote, policy, gate, repo, runner };
}

const calls = (counts: Map<string, number>) => Object.fromEntries(counts);

describe("dormant remote start (spec 026 D14)", { timeout: 60_000 }, () => {
  it("starts with no runner call and stays dormant through docs edits, snapshots and Stop", async () => {
    const { side, counts, remote, policy, gate } = await dormantSide();
    expect(gate.remoteDormant()).toBe(true);
    expect(keyingDeferred(policy), "a policy with tests at edit").toBe(false);
    // D14.2: the D2 exit reads the policy alone: a dormant remote keeps the 30-minute bound.
    expect(daemonExits(policy).unusedExitMinutes).toBe(30);
    expect(calls(counts), "no runner call at start").toEqual({});

    await side.edit("watch", "docs/foo.md");
    await side.rest();
    expect(calls(counts), "a docs edit wakes nothing").toEqual({});

    const snapshot = await side.scheduler.readers?.(["src/core.ts"], "snapshot");
    await side.rest();
    expect(snapshot?.revision).toBeGreaterThan(0);
    expect(calls(counts), "a snapshot read wakes nothing").toEqual({});

    side.scheduler.nudge();
    await side.rest();
    expect(calls(counts), "Stop with nothing owed wakes nothing").toEqual({});
    expect(remote.wakes()).toBe(0);
  });

  it("a code edit wakes the remote once and keys the worktree", async () => {
    const { side, counts, remote } = await dormantSide();
    await side.edit("watch", "src/core.ts");
    await side.rest();
    expect(remote.wakes(), "the code edit wakes it").toBe(1);
    expect(counts.get("testFiles"), "the catch-up lists the files").toBeGreaterThan(0);
    await expect.poll(() => side.current(A) && side.current(B), { timeout: 20_000 }).toBe(true);

    await side.edit("watch", "src/other.ts");
    await side.rest();
    expect(remote.wakes(), "awake for the daemon's life").toBe(1);
  });

  it("squeal run wakes it", async () => {
    const { side, counts, remote } = await dormantSide();
    await side.scheduler.requestFullSuite();
    await side.rest();
    expect(remote.wakes()).toBe(1);
    expect(counts.get("testFiles")).toBeGreaterThan(0);
    await expect.poll(() => side.current(A) && side.current(B), { timeout: 20_000 }).toBe(true);
  });

  it("a waiting read wakes it on a test-relevant path only", async () => {
    const { side, counts, remote } = await dormantSide();
    await side.scheduler.readers?.(["docs/foo.md"], "wait");
    await side.rest();
    expect(remote.wakes(), "a docs path does not wake").toBe(0);
    expect(calls(counts)).toEqual({});

    const answer = await side.scheduler.readers?.(["src/core.ts"]);
    expect(remote.wakes(), "an absent read is a wait").toBe(1);
    expect(answer?.readers?.["src/core.ts"]?.map((ref) => ref.path)).toEqual([A]);
  });

  it("a test file dirty at start wakes it at start", async () => {
    const { side, counts, remote } = await dormantSide({ dirty: A });
    await side.rest();
    expect(remote.wakes()).toBe(1);
    expect(counts.get("testFiles")).toBeGreaterThan(0);
  });

  it("a dirty docs file at start leaves it dormant", async () => {
    const { counts, remote } = await dormantSide({ dirty: "docs/foo.md" });
    expect(remote.wakes()).toBe(0);
    expect(calls(counts)).toEqual({});
  });

  it("Stop's required group stays dormant while nothing is owed", async () => {
    const { side, counts, remote } = await dormantSide({ checks: [STOP, UNIT] });
    side.scheduler.nudge();
    await side.rest();
    expect(remote.wakes()).toBe(0);
    expect(calls(counts)).toEqual({});
  });
});

/*
 * D14.3 (coordinator request 5be45f42): failures held from before the start
 * are work owed at start. A worktree keyed by an earlier daemon, whose row
 * key now holds another worktree's fail it never confirmed (spec 001 D6,
 * `heldFailure`), or a file a heal left held, wakes the remote at start;
 * with neither, the same worktree stays dormant.
 */
describe("held failures at a dormant start (spec 026 D14.3)", { timeout: 60_000 }, () => {
  /** A worktree an earlier daemon keyed and ran in full, all passing; that daemon closed. */
  async function keyedBefore() {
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

  it("stays dormant with no held failure", async () => {
    const { repo } = await keyedBefore();
    const { counts, remote } = await dormantSide({ repo });
    expect(remote.wakes()).toBe(0);
    expect(calls(counts)).toEqual({});
  });

  it("another worktree's unconfirmed fail at a row's key wakes it at start", async () => {
    const { repo, store, row } = await keyedBefore();
    const ours = store.results.byKey(row.key, 0);
    expect(ours.length).toBeGreaterThan(0);
    store.results.putMany(
      ours.map((result) => ({
        ...result,
        outcome: "fail" as const,
        provenance: { ...result.provenance, worktreeId: "other-worktree" },
      })),
    );
    const { side, counts, remote } = await dormantSide({ repo });
    await side.rest();
    expect(remote.wakes()).toBe(1);
    expect(counts.get("testFiles")).toBeGreaterThan(0);
  });

  it("a file a heal left held wakes it at start", async () => {
    const { repo, store, worktreeId, row } = await keyedBefore();
    addHeldFile(store, worktreeId, { testFile: row.testFile, key: row.key as never });
    const { side, remote } = await dormantSide({ repo });
    await side.rest();
    expect(remote.wakes()).toBe(1);
  });
});

/*
 * Row 011-491 (gh-353 S7, `research/issue-353-recurrence.md`): 011 C4 hands
 * a predecessor's queued work over "whatever the policy". A daemon killed
 * with files queued, then a dormant start that stops unwoken, then one that
 * wakes: the files run. Before the row, the dormant start rewrote every row
 * with no key and so no pending phase, the second start found nothing owed
 * and stayed dormant, and its wake would have handed over nothing.
 */
describe("a killed daemon's queued files through dormant starts (row 011-491)", {
  timeout: 60_000,
}, () => {
  /**
   * A worktree an earlier daemon ran in full; a commit then moved every
   * key, and that daemon's rows are as a kill leaves them: `pending`.
   */
  async function keyedThen(pending: (path: string) => "queued" | "running" | null) {
    const first = await dormantSide({ dormant: false });
    await first.side.scheduler.requestFullSuite();
    await expect
      .poll(() => first.side.current(A) && first.side.current(B), { timeout: 20_000 })
      .toBe(true);
    await first.side.rest();
    await first.side.scheduler.close();
    first.side.touch("src/core.ts", "src/other.ts");
    git(first.repo.main, ["commit", "-qam", "both sources"]);
    const { store, worktreeId } = first.side;
    const rows = store.testFileKeys.list(worktreeId);
    expect(rows.map((row) => row.key === null)).toEqual([false, false]);
    store.testFileKeys.upsertMany(
      rows.map((row) => ({ ...row, pending: pending(row.testFile.path) })),
    );
    return { repo: first.repo, store, worktreeId };
  }

  const pendingOf = (store: CatchUpSideStore, worktreeId: string) =>
    Object.fromEntries(
      store.testFileKeys.list(worktreeId).map((row) => [row.testFile.path, row.pending]),
    );

  it("keeps them owed through an unwoken dormant start, and the wake runs them", async () => {
    // A is owed; B is not, though its source moved too (review wave-152 S1).
    const { repo, store, worktreeId } = await keyedThen((path) => (path === A ? "running" : null));
    const unwoken = await dormantSide({ repo, unbound: true, lookupOnly: true });
    expect(unwoken.remote.wakes(), "the owed work asks a wake").toBe(1);
    expect(unwoken.gate.remoteDormant(), "no pool bound: still dormant").toBe(true);
    expect(calls(unwoken.counts), "no runner call").toEqual({});
    await unwoken.side.scheduler.close();
    // A `running` row is a claim on its key (001-205): kept only as owed, never as running.
    expect(pendingOf(store, worktreeId)).toEqual({ [A]: "queued", [B]: null });

    const { side, remote, runner, policy } = await dormantSide({ repo, lookupOnly: true });
    expect(policy.baseline.onStart).toBe("lookup-only");
    await side.rest();
    expect(remote.wakes(), "the handed-over file wakes it at start").toBe(1);
    await expect.poll(() => side.current(A), { timeout: 20_000 }).toBe(true);
    await side.rest();
    const ran = runner.runs.flatMap((run) => run.files.map((file) => file.path));
    expect(ran, "only the predecessor's owed file ran, at its moved key").toEqual([A]);
    expect(side.current(B), "the unowed miss stays not current under lookup-only").toBe(false);
  });

  it("a clean stop with nothing queued still starts dormant after a dormant start", async () => {
    const { repo } = await keyedThen(() => null);
    const unwoken = await dormantSide({ repo, unbound: true });
    expect(unwoken.remote.wakes()).toBe(0);
    await unwoken.side.scheduler.close();
    const { counts, remote } = await dormantSide({ repo });
    expect(remote.wakes()).toBe(0);
    expect(calls(counts)).toEqual({});
  });
});
