import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it, vi } from "vitest";
import { lastScannedBy } from "../../src/core/daemon/bootstrapped.js";
import { createDelivery } from "../../src/core/delivery/delivery.js";
import { changedAfter, registration, seesEveryChange } from "../../src/core/delivery/registered.js";
import type { AbsolutePath, EpochMs, WorktreeId } from "../../src/core/types/common.js";
import { type Consumer, MAIN_AGENT } from "../../src/core/types/delivery.js";
import type { CandidateBatch } from "../../src/core/types/watcher.js";
import { fixedStatus } from "../delivery/fakes.js";
import type { DormantWorld, Started } from "./dormant-daemon-fixture.js";
import { type FixtureRepo, ping, SLOW, waitFor, withStore } from "./helpers.js";

/*
 * Row 025-52 (spec 025 D16, `research/start-writes.md` Q3): a real daemon of
 * a dormant worktree whose listing's apply turn holds the scheduler's lock,
 * held here on a gate, as it holds it for seconds on a large repository. Its
 * feed's start pass is handed to the scheduler only once that turn holds the
 * lock, the order every traced restart showed. The daemon serves before the
 * pass goes through; its scan mark waits for the pass, so a session that
 * registers in that window is not recorded as scanned, and one after it is.
 */

const ctl = vi.hoisted(() => ({
  armed: false,
  /** Set once the gated apply turn holds the lock. */
  applying: false,
  /** Lets the apply turn go on. */
  release: (): void => {},
  /** The start pass's batch, failed in the scheduler instead of handled, when set. */
  failPass: null as Error | null,
}));

vi.mock("../../src/core/scheduler/bootstrap.js", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../../src/core/scheduler/bootstrap.js")>();
  return {
    ...actual,
    dormantLookup: async (...args: Parameters<typeof actual.dormantLookup>) => {
      if (ctl.armed) {
        const gate = new Promise<void>((resolve) => {
          ctl.release = resolve;
        });
        ctl.applying = true;
        await gate;
      }
      return actual.dormantLookup(...args);
    },
  };
});

vi.mock("../../src/core/scheduler/scheduler.js", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../../src/core/scheduler/scheduler.js")>();
  return {
    ...actual,
    createScheduler: (options: Parameters<typeof actual.createScheduler>[0]) => {
      const scheduler = actual.createScheduler(options);
      let first = true;
      return new Proxy(scheduler, {
        get(target, prop) {
          const value: unknown = Reflect.get(target, prop, target);
          if (prop !== "handleBatch") {
            return typeof value === "function" ? value.bind(target) : value;
          }
          return async (batch: CandidateBatch) => {
            if (ctl.armed && first) {
              first = false;
              await waitFor(() => (ctl.applying ? true : null), 60_000, "the apply turn");
              if (ctl.failPass !== null) throw ctl.failPass;
            }
            return target.handleBatch(batch);
          };
        },
      });
    },
  };
});

const { dormantWorld } = await import("./dormant-daemon-fixture.js");
const { requestDaemon } = await import("../../src/core/daemon/client.js");

const LATE = "src/late.ts";

/** A second worktree of a seeded world, its remote lane dormant, so its start lists and applies. */
async function dormantSecond(): Promise<{ world: DormantWorld; second: FixtureRepo }> {
  const world = await dormantWorld();
  world.lane({ environmentMode: "match-local" });
  return { world, second: world.worktree("second") };
}

/** Starts `repo`'s daemon with the apply turn gated, and waits until the turn holds the lock. */
async function startHeld(world: DormantWorld, repo: FixtureRepo): Promise<Started> {
  ctl.armed = true;
  ctl.applying = false;
  const d = await world.start(repo);
  await waitFor(() => (ctl.applying ? true : null), 60_000, "the apply turn").catch(
    (error: Error) => {
      throw new Error(`${error.message}\n${d.logs.join("\n")}`);
    },
  );
  return d;
}

/** A session's registration at its start, through the delivery's one registration transaction. */
function register(repo: FixtureRepo, sessionId: string): Consumer {
  const consumer: Consumer = {
    worktreeId: repo.worktreeId as WorktreeId,
    sessionId,
    agentId: MAIN_AGENT,
  };
  withStore(repo, (store) =>
    createDelivery(store, { status: fixedStatus() }).register(consumer, { atStart: true }),
  );
  return consumer;
}

/** Whether `consumer` may be told "none of the files changed here", and what changed since it registered. */
function told(repo: FixtureRepo, consumer: Consumer) {
  return withStore(repo, (store) => {
    const r = registration(store, consumer);
    if (r === null) throw new Error("not registered");
    const latest = store.revisions.latest(consumer.worktreeId)?.number ?? 0;
    return {
      seesEveryChange: seesEveryChange(store, consumer.worktreeId, r),
      changed: [...changedAfter(store, consumer.worktreeId, r, latest).changed],
    };
  });
}

function marked(repo: FixtureRepo): EpochMs | null {
  return withStore(repo, (store) => lastScannedBy(store, repo.worktreeId as WorktreeId));
}

function startedAt(repo: FixtureRepo): EpochMs | null {
  return withStore(
    repo,
    (store) => store.worktrees.get(repo.worktreeId as WorktreeId)?.daemon?.startedAt ?? null,
  );
}

function latest(repo: FixtureRepo): number {
  return withStore(
    repo,
    (store) => store.revisions.latest(repo.worktreeId as WorktreeId)?.number ?? 0,
  );
}

async function settled(promise: Promise<unknown>): Promise<boolean> {
  let done = false;
  void promise.then(
    () => (done = true),
    () => (done = true),
  );
  await new Promise((resolve) => setTimeout(resolve, 200));
  return done;
}

/** A named wait's sync (`status --wait`), sent now; its request id. */
async function syncSent(repo: FixtureRepo): Promise<string> {
  const sent = await requestDaemon(repo.socketPath as AbsolutePath, { type: "sync" }, 10_000);
  if (!sent.ok || sent.type !== "sync") throw new Error(`sync: ${JSON.stringify(sent)}`);
  return sent.requestId;
}

/** The revision a sent sync settled at; `null` while it is pending. */
async function syncRevision(repo: FixtureRepo, requestId: string): Promise<number | null> {
  const status = await requestDaemon(
    repo.socketPath as AbsolutePath,
    { type: "sync-status", requestId },
    10_000,
  );
  if (!status.ok || status.type !== "sync")
    throw new Error(`sync-status: ${JSON.stringify(status)}`);
  if (status.error !== null) throw new Error(status.error);
  return status.revision;
}

/** Waits for a sent sync's revision. */
function synced(repo: FixtureRepo, requestId: string): Promise<number> {
  return waitFor(async () => syncRevision(repo, requestId), 60_000, "the sync");
}

describe("a dormant start serves before its listing's lookup ends (row 025-52)", SLOW, () => {
  it("answers in the window; the scan mark follows the start pass", async () => {
    const { world, second } = await dormantSecond();
    const d = await startHeld(world, second);
    try {
      // Serving while the apply turn holds the lock: today the start waited for it.
      expect(await ping(second.socketPath, 2_000)).toMatchObject({ phase: "ready" });
      await waitFor(
        () => (d.logs.some((l) => l.startsWith("serving ")) ? true : null),
        10_000,
        "serving",
      );
      expect(await settled(d.daemon.ready), "ready waits for the start pass").toBe(false);

      // An edit made during the start, then sessions registering before the start pass is in.
      writeFileSync(join(second.root, LATE), "export const late = 1;\n");
      const named = await syncSent(second);
      const [one, two] = [register(second, "one"), register(second, "two")];
      expect(marked(second), "no scan mark before the start pass").toBeNull();
      expect(await syncRevision(second, named), "a named wait waits for the start pass").toBeNull();

      ctl.armed = false;
      ctl.release();
      await d.daemon.ready;
      expect(marked(second), "the scan mark, once the start pass went through").toBe(
        startedAt(second),
      );

      // The named wait answers as today: at the revision a wait sent after the pass gets.
      const answered = await synced(second, named);
      expect(answered).toBe(await synced(second, await syncSent(second)));
      expect(
        withStore(second, (store) => store.fileHashes.get(second.worktreeId as WorktreeId, LATE)),
      ).not.toBeNull();

      // Registered in the window: never told "none of the files changed here"; the edit is theirs to read.
      for (const consumer of [one, two]) {
        expect(told(second, consumer)).toEqual({ seesEveryChange: false, changed: [LATE] });
      }
      // Registered after the pass: every change from here on is in a revision.
      const three = register(second, "three");
      expect(told(second, three)).toEqual({ seesEveryChange: true, changed: [] });
      expect(latest(second)).toBeGreaterThan(0);
    } finally {
      ctl.armed = false;
      ctl.release();
      await d.stop();
    }
  });

  it("leaves no scan mark when the daemon stops in the window", async () => {
    const { world, second } = await dormantSecond();
    const d = await startHeld(world, second);
    expect(await ping(second.socketPath, 2_000)).toMatchObject({ phase: "ready" });
    const stopping = d.stop();
    ctl.armed = false;
    ctl.release();
    await stopping;
    expect(marked(second)).toBeNull();
  });

  it("leaves no scan mark when the start pass fails", async () => {
    const { world, second } = await dormantSecond();
    ctl.failPass = new Error("the start pass broke");
    try {
      const d = await startHeld(world, second);
      ctl.armed = false;
      ctl.release();
      await d.daemon.ready;
      expect(d.logs.filter((line) => line.includes("no scan mark"))).toHaveLength(1);
      expect(marked(second)).toBeNull();
      // A session registering now is not recorded as scanned.
      expect(told(second, register(second, "one")).seesEveryChange).toBe(false);
      await d.stop();
    } finally {
      ctl.failPass = null;
    }
  });
});
