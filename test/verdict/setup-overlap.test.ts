import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import type { DaemonSync, SyncState } from "../../src/cli/status-sync.js";
import { namedText } from "../../src/cli/status-wait-lines.js";
import { namedSnapshot } from "../../src/cli/wait/snapshot.js";
import type { RevisionNumber } from "../../src/core/types/common.js";
import { DEFAULT_POLICY } from "../../src/core/types/policy.js";
import type { Store } from "../../src/core/types/store.js";
import { B, C, NOW } from "../cli/status-wait-fixture.js";
import { RUN_MISSING } from "../helpers/baseline.js";
import { createRepo, openRepoStore } from "../scheduler/repo.js";
import { openHarness } from "../scheduler/vitest-harness.js";
import { CASES } from "./cases.js";

/*
 * Review lane-v-visible B1 (row 011-479): a failed global setup whose path
 * is itself a selected test file's was printed among that file's failures
 * before the row, and still is, once: when the setup counts for the set, the
 * counted setups' block leaves it out; when it does not (the file is left
 * for a pause and no other file of its project is counted), nothing else
 * would print it. The first candidate dropped the block in the second case.
 */

const stores: Store[] = [];
afterEach(() => {
  for (const store of stores.splice(0)) store.close();
});

const occurrences = (text: string, part: string) => text.split(part).length - 1;

describe("a failed global setup at a selected test file's path prints once (review lane-v-visible B1)", () => {
  it("counted for the set (case 11): its block is the file's own, as before the row, and is not repeated", async () => {
    const seeded = CASES.find((c) => c.id === "11");
    if (seeded === undefined) throw new Error("missing case 11");
    const { repo, store } = seeded.seed();
    stores.push(store);
    const synced = (): SyncState => ({
      state: "synced",
      revision: 4 as RevisionNumber,
      incarnation: null,
    });
    const sync = (): DaemonSync => ({ current: synced, stop: () => {} });

    const got = await namedSnapshot(repo.main, [B, C], { now: () => NOW, settleMs: 0, sync });

    if (got.outcome === "unavailable") throw new Error("unavailable");
    expect(got.setups).toHaveLength(1);
    const text = namedText({ ...got, waitedMs: 0 }, NOW);
    expect(occurrences(text, `  FAIL  ${B} (global setup)\n`)).toBe(1);
  });

  it("not counted, on the real scheduler: a slow selected file that is the setup, left for a pause, keeps its block", async () => {
    const repo = createRepo();
    const setup = "test/slow.test.ts";
    writeFileSync(
      join(repo.main, setup),
      'export default function setup() { throw new Error("db down"); }',
    );
    writeFileSync(
      join(repo.main, "vitest.config.ts"),
      'import {defineConfig} from "vitest/config"; export default defineConfig({test:{include:["test/**/*.test.ts"],globalSetup:["./test/slow.test.ts"]}});',
    );
    const slow = { ...DEFAULT_POLICY.slow, include: [setup], trigger: "idle" as const };
    writeFileSync(join(repo.main, "squeal.config.json"), JSON.stringify({ slow }));
    const store = openRepoStore(repo.commonDir);
    const h = await openHarness(repo.main, store, repo.commonDir, {
      policy: { ...RUN_MISSING, slow },
    });
    await h.consumer();
    await h.scheduler.start();
    await h.quiet();
    // The next fast run is held before it resolves the setup's earlier failure.
    let release!: () => void;
    const held = new Promise<void>((resolve) => {
      release = resolve;
    });
    let entered!: () => void;
    const entering = new Promise<void>((resolve) => {
      entered = resolve;
    });
    h.gate.before = async () => {
      entered();
      await held;
    };
    h.write(
      "test/math.test.ts",
      'import {test,expect} from "vitest"; test("ok",()=>expect(1).toBe(1));',
    );
    await h.batch("test/math.test.ts");
    await entering;
    try {
      // The status reads' scaffolding: a live daemon's row; the rest is the real scheduler's.
      const row = store.worktrees.get(h.worktreeId);
      const revision = h.scheduler.status().revision;
      const now = Date.now();
      store.worktrees.upsert({
        id: h.worktreeId,
        root: repo.main as never,
        commonDir: repo.commonDir as never,
        isMain: true,
        registeredAt: 1,
        ...row,
        daemon: {
          socketPath: "/tmp/probe.sock",
          startedAt: now - 60_000,
          heartbeatAt: now,
          heartbeatIntervalMs: 5_000,
          squealVersion: "0.0.0-test",
          token: "live",
        },
      });

      const got = await namedSnapshot(repo.main, [setup], {
        now: () => now as never,
        settleMs: 0,
        sync: () => ({
          current: () => ({ state: "synced", revision, incarnation: null }),
          stop: () => {},
        }),
      });

      if (got.outcome === "unavailable") throw new Error("unavailable");
      expect(got.leftForPause).toEqual([{ project: "", path: setup }]);
      expect(got.setups).toBeUndefined();
      expect(namedText({ ...got, waitedMs: 0 }, now as never)).toContain(
        "  FAIL  test/slow.test.ts (global setup)\n" +
          "        setup failed: db down\n" +
          "        at test/slow.test.ts:1:41, observed at revision 0, pending\n",
      );
    } finally {
      release();
    }
  }, 120_000);
});
