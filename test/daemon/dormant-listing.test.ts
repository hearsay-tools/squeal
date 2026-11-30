import { join } from "node:path";
import { describe, expect, it } from "vitest";
import {
  DORMANT_LISTING_BOUNDS,
  type DormantListingClock,
} from "../../src/core/daemon/dormant-listing.js";
import { currentUid, preparePrivateDir } from "../../src/core/daemon/paths.js";
import { takePermit } from "../../src/core/slow/slot.js";
import { DORMANT_LISTING_LOCK_FILE } from "../../src/core/slow/slot-files.js";
import type { WorktreeId } from "../../src/core/types/common.js";
import type { PytestProject } from "../../src/core/types/policy.js";
import type { JestProject } from "../../src/core/types/policy-jest.js";
import {
  DEFERRED_CHECKS,
  type FakeAdapter,
  fakeAdapter,
  listing,
  nodeTestProject,
  permitDir,
  policyOf,
} from "./dormant-listing-fixture.js";

/*
 * Spec 026 D27 (row 026-66): the daemon's dormant listing call over fake
 * adapters. The clock runs a hundred times faster than the wall, so the
 * 60 s permit wait is 600 ms, the 10 s deadline 100 ms and the 2 s close
 * bound 20 ms of real time.
 */

const SPEED = 100;
const t0 = Date.now();
const fast: DormantListingClock = {
  now: () => (Date.now() - t0) * SPEED,
  sleep: (ms, signal) =>
    new Promise((resolve) => {
      const timer = setTimeout(done, ms / SPEED);
      function done() {
        signal.removeEventListener("abort", done);
        clearTimeout(timer);
        resolve();
      }
      signal.addEventListener("abort", done, { once: true });
    }),
};

const never = () => new Promise<void>(() => {});
const LISTING = ["environment", "testFiles", "omittedTestFiles", "close"];

/** The permit of `dir` held by another worktree until the test ends. */
function holdPermit(dir: string): { release(): void } {
  preparePrivateDir(dir, currentUid(), "slow slot directory");
  const db = takePermit(join(dir, DORMANT_LISTING_LOCK_FILE), {
    pid: process.pid,
    worktreeId: "other" as WorktreeId,
  });
  if (db === null) throw new Error("the permit is held already");
  return { release: () => db.close() };
}

describe("the dormant listing call (spec 026 D27)", () => {
  it("answers one merged listing from Vitest and two node:test projects, with the listing calls only", async () => {
    const vitest = fakeAdapter("vitest", ["unit", "e2e"], { omitted: 2 });
    const nodes = new Map<string, FakeAdapter>();
    const { call, log } = listing({
      permitDir: permitDir(),
      clock: fast,
      policy: () =>
        policyOf({
          nodeTest: [
            nodeTestProject("a"),
            nodeTestProject("b"),
            // Spec 020 D15.6: the daemon opens no entry with a prepare; nor does the listing.
            nodeTestProject("prepared", { prepare: "make" } as never),
          ],
        }),
      vitest: async () => vitest,
      nodeTest: async (project) => {
        const adapter = fakeAdapter("node-test", [project.name], { omitted: 1 });
        nodes.set(project.name, adapter);
        return adapter;
      },
    });
    const answer = await call(new AbortController().signal);
    expect(answer?.environments.map((e) => e.project)).toEqual(["unit", "e2e", "a", "b"]);
    expect(answer?.testFiles).toEqual([
      { project: "unit", path: "test/unit.test.ts" },
      { project: "e2e", path: "test/e2e.test.ts" },
      { project: "a", path: "test/a.test.ts" },
      { project: "b", path: "test/b.test.ts" },
    ]);
    expect(answer?.omitted).toBe(4);
    expect([...nodes.keys()]).toEqual(["a", "b"]);
    for (const adapter of [vitest, ...nodes.values()]) {
      expect(adapter.calls, adapter.name).toEqual(LISTING);
    }
    expect(log).toHaveLength(1);
  });

  it("starts no host when the policy is not eligible (D27.2)", async () => {
    const reasons = { jest: "Jest", pytest: "pytest", container: "container", deferred: "defers" };
    const policies = {
      jest: policyOf({ jest: [{ name: "j" } as JestProject] }),
      pytest: policyOf({ pytest: [{ name: "p" } as PytestProject] }),
      container: policyOf({ nodeTest: [nodeTestProject("c", { container: "box" })] }),
      deferred: policyOf({ checks: DEFERRED_CHECKS }),
    };
    for (const [kind, policy] of Object.entries(policies)) {
      let started = 0;
      const { call, log } = listing({
        permitDir: permitDir(),
        clock: fast,
        policy: () => policy,
        vitest: async () => {
          started++;
          return fakeAdapter("vitest", ["unit"]);
        },
        nodeTest: async (project) => {
          started++;
          return fakeAdapter("node-test", [project.name]);
        },
      });
      expect(await call(new AbortController().signal), kind).toBeNull();
      expect(started, kind).toBe(0);
      expect(log, kind).toHaveLength(1);
      expect(log[0], kind).toContain(reasons[kind as keyof typeof reasons]);
    }
  });

  it("lists one worktree at a time on one permit", async () => {
    const dir = permitDir();
    let open!: () => void;
    const gate = new Promise<void>((resolve) => (open = resolve));
    const first = fakeAdapter("vitest", ["unit"], { environment: () => gate });
    const second = fakeAdapter("vitest", ["unit"]);
    const one = listing({ permitDir: dir, clock: fast, vitest: async () => first });
    const two = listing({ permitDir: dir, clock: fast, vitest: async () => second });
    const signal = new AbortController().signal;
    const answers = [one.call(signal), two.call(signal)];
    await new Promise((resolve) => setTimeout(resolve, 30));
    expect(first.calls).toEqual(["environment"]);
    expect(second.calls, "the second waits for the permit").toEqual([]);
    open();
    const [a, b] = await Promise.all(answers);
    expect(a?.testFiles).toHaveLength(1);
    expect(b?.testFiles).toHaveLength(1);
    expect(second.calls).toEqual(LISTING);
  });

  it("answers null once the permit wait reaches its bound, and no host started", async () => {
    const dir = permitDir();
    const held = holdPermit(dir);
    let started = 0;
    const { call, log } = listing({
      permitDir: dir,
      clock: fast,
      vitest: async () => {
        started++;
        return fakeAdapter("vitest", ["unit"]);
      },
    });
    const before = fast.now();
    expect(await call(new AbortController().signal)).toBeNull();
    const waited = fast.now() - before;
    expect(waited).toBeGreaterThanOrEqual(DORMANT_LISTING_BOUNDS.waitMs);
    expect(waited).toBeLessThan(DORMANT_LISTING_BOUNDS.waitMs + 20 * SPEED * 10);
    expect(started).toBe(0);
    expect(log).toHaveLength(1);
    held.release();
  });

  it("answers null at the deadline and closes the hosts, one that starts late too", async () => {
    let late!: (adapter: FakeAdapter) => void;
    const slow = fakeAdapter("node-test", ["slow"]);
    const hung = fakeAdapter("vitest", ["unit"], { environment: never });
    const { call, log } = listing({
      permitDir: permitDir(),
      clock: fast,
      policy: () => policyOf({ nodeTest: [nodeTestProject("slow")] }),
      vitest: async () => hung,
      nodeTest: () => new Promise((resolve) => (late = resolve)),
    });
    expect(await call(new AbortController().signal)).toBeNull();
    expect(hung.closed()).toBe(true);
    expect(log).toHaveLength(1);
    expect(log[0]).toContain("deadline");
    late(slow);
    await new Promise((resolve) => setTimeout(resolve, 10));
    expect(slow.calls, "a host that started after the deadline is closed").toEqual(["close"]);
  });

  it("answers null at once on an abort during the wait and during a call, leaving no host", async () => {
    const dir = permitDir();
    const held = holdPermit(dir);
    const waiting = new AbortController();
    const { call } = listing({ permitDir: dir, clock: fast });
    setTimeout(() => waiting.abort(), 20);
    const before = Date.now();
    expect(await call(waiting.signal)).toBeNull();
    expect(Date.now() - before).toBeLessThan(DORMANT_LISTING_BOUNDS.waitMs / SPEED / 2);
    held.release();

    const calling = new AbortController();
    const hung = fakeAdapter("vitest", ["unit"], { testFiles: never });
    const during = listing({ permitDir: dir, vitest: async () => hung });
    setTimeout(() => calling.abort(), 20);
    const start = Date.now();
    expect(await during.call(calling.signal)).toBeNull();
    expect(Date.now() - start, "the real deadline is 10 s").toBeLessThan(1_000);
    expect(hung.closed()).toBe(true);
    expect(hung.calls).toEqual(["environment", "testFiles", "close"]);
  });

  it("releases the permit within its bound when a close hangs", async () => {
    const dir = permitDir();
    const stuck = fakeAdapter("vitest", ["unit"], { close: never });
    const { call } = listing({ permitDir: dir, clock: fast, vitest: async () => stuck });
    const answer = await call(new AbortController().signal);
    expect(answer?.testFiles).toHaveLength(1);
    expect(stuck.calls).toEqual(LISTING);
    holdPermit(dir).release();
  });

  it("answers null with one log line when a call fails", async () => {
    const broken = fakeAdapter("vitest", ["unit"], {
      testFiles: () => Promise.reject(new Error("config did not load")),
    });
    const { call, log } = listing({
      permitDir: permitDir(),
      clock: fast,
      vitest: async () => broken,
    });
    expect(await call(new AbortController().signal)).toBeNull();
    expect(log).toHaveLength(1);
    expect(log[0]).toContain("config did not load");
    expect(broken.closed()).toBe(true);
  });
});
