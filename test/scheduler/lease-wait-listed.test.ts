import { mkdirSync, mkdtempSync, realpathSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterAll, describe, expect, it } from "vitest";
import { createCompositeRunner } from "../../src/core/daemon/composite-runner.js";
import { readDaemonNotes } from "../../src/core/notes.js";
import { createPoolRouter } from "../../src/core/runner-host/remote/pool-router.js";
import type { RemoteStack, WhenFull } from "../../src/core/runner-host/remote/pools.js";
import { claimSlot } from "../../src/core/runner-host/remote/slot-lease.js";
import { REMOTE_SUMMARY_TOPIC } from "../../src/core/runner-host/remote/summary.js";
import { RunnerGate } from "../../src/core/scheduler/runner-gate.js";
import { readHeader } from "../../src/core/state/header.js";
import { writeRemoteSummary } from "../../src/core/status/remote-status.js";
import type { AbsolutePath, EpochMs, WorktreeId } from "../../src/core/types/common.js";
import type { CheckKey } from "../../src/core/types/keys.js";
import { DEFAULT_POLICY, type Policy } from "../../src/core/types/policy.js";
import type { RunnerAdapter } from "../../src/core/types/runner.js";
import { POLICY } from "../runner-host/fake-channel.js";
import { check, fileCheck, state } from "../status/helpers.js";
import { type CatchUpFile, CatchUpRunner, catchUpRepo, catchUpSide } from "./catch-up-fixture.js";
import { groupPolicy } from "./group-lanes-fixture.js";

/*
 * Spec 026 D29.2 (row 026-70): listing a stack's worktree while dormant
 * (D28) binds no pool, and D21.4 holds over the listed ledger as over an
 * unlisted one. A clean worktree with its files listed and keyed, one of
 * them adopted from the store, whose stack of one `local` pool another
 * worktree holds: under `whenFull` `"wait"` and `"not-run"`, `run --all`
 * (also `--fast` and forced), a group run and `retry` are refused at once
 * with the stack line, no checkpoint completes, no runner lists, and the
 * worktree keeps its counts and its dormant state.
 *
 * The listing is seeded in the store as `dormantLookup` (row 026-67)
 * leaves it: the scheduler's own listing is not wired yet (row 026-68).
 */

const scratch = realpathSync(mkdtempSync(join(tmpdir(), "squeal-lease-wait-listed-")));
afterAll(() => rmSync(scratch, { recursive: true, force: true }));

const A = "test/a.test.ts";
const B = "test/b.test.ts";
const FILES: readonly CatchUpFile[] = [
  { path: A, ms: 10, imports: ["src/core.ts"] },
  { path: B, ms: 10, imports: ["src/other.ts"] },
];

/** The registry of a test's own state home, with another worktree's lease of `local`. */
async function heldRegistry() {
  const dir = mkdtempSync(join(scratch, "xdg-"));
  mkdirSync(join(dir, "config"), { recursive: true });
  const env = { XDG_STATE_HOME: join(dir, "state"), XDG_CONFIG_HOME: join(dir, "config") };
  const claim = await claimSlot(
    {
      pool: "local",
      repositoryKey: "/repo",
      worktreeId: "other-worktree" as WorktreeId,
      worktreeRoot: "/repo-other" as AbsolutePath,
    },
    { env, at: Date.now() as EpochMs, daemonLive: () => "alive", maxLeases: () => 1 },
  );
  if (claim.kind !== "held") throw new Error(`not held: ${claim.kind}`);
  return env;
}

/** `runner` as the daemon's `vitest` member, each call counted. */
function counted(runner: CatchUpRunner, counts: Map<string, number>): RunnerAdapter {
  return new Proxy(runner, {
    get(target, key, receiver) {
      if (key === "name") return "vitest";
      const value: unknown = Reflect.get(target, key, receiver);
      if (typeof value !== "function") return value;
      return (...args: unknown[]) => {
        if (typeof key === "string") counts.set(key, (counts.get(key) ?? 0) + 1);
        return value.apply(target, args) as unknown;
      };
    },
  }) as RunnerAdapter;
}

/** A clean dormant worktree of a stack under `whenFull`, its files listed as a dormant listing leaves them. */
async function listedSide(whenFull: WhenFull) {
  const env = await heldRegistry();
  const repo = catchUpRepo(FILES, ["docs/foo.md"]);
  const policy: Policy = {
    ...DEFAULT_POLICY,
    ...groupPolicy({ checks: [{ name: "unit", runner: "vitest", at: "edit" }] }),
  };
  const stack: RemoteStack = {
    pools: [{ name: "local", provider: "local", maxLeases: 1 }],
    start: "on-demand",
    whenFull,
  };
  const gate = new RunnerGate(() => policy);
  const summaries: string[] = [];
  const router = createPoolRouter({
    options: {
      root: repo.main as AbsolutePath,
      commonDir: join(repo.main, ".git") as AbsolutePath,
      version: "0.0.0-test",
      launch: undefined,
      policy: () => policy,
      note: () => {},
      lastNote: () => undefined,
      log: () => {},
      env,
      daemonLive: () => "alive",
      leaseRetryMs: 20,
      onBound: () => gate.remoteBound(),
    },
    say: (text, topic) => {
      if (topic === REMOTE_SUMMARY_TOPIC) summaries.push(text);
    },
    key: "/repo",
    stack,
    label: "stack local",
    poolRemote: () => {
      throw new Error("a local pool has no remote");
    },
  });
  gate.attachRemote(router);
  const counts = new Map<string, number>();
  const side = catchUpSide(repo, repo.main, {
    files: FILES,
    hostSlots: 4,
    policy,
    wrapRunner: () =>
      createCompositeRunner(
        [
          router.wrap({
            runner: "vitest",
            local: counted(new CatchUpRunner(FILES), counts),
            start: { options: { childEnv: {} }, policy: () => POLICY },
          }),
        ],
        [],
        gate,
      ),
    scheduler: { runnerGate: gate },
  });
  await side.scheduler.start();
  await side.rest();
  const { store, worktreeId: id } = side;
  const latest = store.revisions.latest(id)?.number ?? 0;
  store.testFileKeys.upsertMany(
    [A, B].map((path) => ({
      worktreeId: id,
      testFile: { project: "", path: path as never },
      key: `k-${path}` as CheckKey,
      revision: latest,
      pending: null,
    })),
  );
  store.knownStates.upsertMany([state(id, check(A, "a")), state(id, fileCheck(A))]);
  // The daemon writes the summary row from the router's line (`REMOTE_SUMMARY_TOPIC`).
  const summarize = () => writeRemoteSummary(store, id, summaries.at(-1) ?? "");
  summarize();
  const exit = async () => {
    router.beginExit();
    await router.release();
  };
  return { side, counts, summaries, summarize, exit };
}

const LINES = {
  wait: "stack dormant: waiting for lease: local 1/1",
  "not-run":
    'stack dormant: no pool free (local full 1/1); not run until the next code edit or squeal run (whenFull "not-run")',
} as const;

/** Every request D21.4 refuses, each expected to name `line`, then the scheduler at rest. */
async function refuseAll(
  side: Awaited<ReturnType<typeof listedSide>>["side"],
  line: string,
  after: string,
) {
  for (const request of [{}, { force: true }, { lane: "fast" as const }]) {
    await expect(side.scheduler.requestFullSuite(request)).rejects.toThrow(
      `remote ${line}${after}`,
    );
  }
  await expect(side.scheduler.requestGroup("unit")).rejects.toThrow(`remote ${line}`);
  await expect(side.scheduler.requestRetries()).rejects.toThrow(`remote ${line}`);
  await side.rest();
}

describe("requests of a listed worktree whose stack is bound to no pool (spec 026 D29.2)", {
  timeout: 60_000,
}, () => {
  for (const [whenFull, after] of [
    ["wait", "; the request runs once a lease is claimed"],
    ["not-run", ""],
  ] as const) {
    it(`whenFull "${whenFull}": run --all, a group run and retry are refused with the stack line`, async () => {
      const { side, counts, summaries, summarize, exit } = await listedSide(whenFull);
      try {
        const before = readHeader(side.store, side.worktreeId);
        expect([before.testFilesListed, before.remoteState]).toEqual([true, "dormant"]);
        await refuseAll(side, LINES[whenFull], after);
        expect(summaries.at(-1)).toBe(LINES[whenFull]);
        expect(counts.get("testFiles") ?? 0, "no runner listing").toBe(0);
        expect(counts.get("run") ?? 0, "no run").toBe(0);

        summarize();
        expect(readHeader(side.store, side.worktreeId).remoteState).toBe("dormant");
      } finally {
        await exit();
      }
    });
  }

  it('whenFull "wait": no checkpoint completes, no runner call fails, and the listing stands', async () => {
    const { side, exit } = await listedSide("wait");
    try {
      await refuseAll(side, LINES.wait, "; the request runs once a lease is claimed");
      expectNothingCompleted(side);
    } finally {
      await exit();
    }
  });

  /*
   * Known defect, reported to the coordinator (row 026-70): under
   * `"not-run"` the wake a request starts walks, binds nothing, and its
   * catch-up baseline still runs; `environment()` is refused ("runner
   * environment failed: remote stack dormant: no pool free ...") and an
   * empty baseline completes at revision 0, which `lastCompletedFull`
   * counts as a full suite, and the listed keys are gone from the counts.
   * The same baseline completes with nothing listed. The fix
   * is in the scheduler, outside this row; this test passes once it lands.
   */
  it.fails('whenFull "not-run": no checkpoint completes, no runner call fails, and the listing stands', async () => {
    const { side, exit } = await listedSide("not-run");
    try {
      await refuseAll(side, LINES["not-run"], "");
      expectNothingCompleted(side);
    } finally {
      await exit();
    }
  });
});

/** D21.4: no checkpoint, no runner failure, and the listed counts as the listing left them. */
function expectNothingCompleted(side: Awaited<ReturnType<typeof listedSide>>["side"]): void {
  expect(side.store.checkpoints.lastCompleted(side.worktreeId), "no checkpoint").toBeNull();
  const failures = readDaemonNotes(side.store, side.worktreeId)
    .map((note) => note.text)
    .filter((text) => text.startsWith("runner "));
  expect(failures, "no runner failure").toEqual([]);
  const header = readHeader(side.store, side.worktreeId);
  expect(header.testFileCounts).toEqual({ current: 1, pending: 0, stale: 0, unknown: 1 });
}
