import { describe, expect, it, vi } from "vitest";
import { type CliIo, main } from "../../src/cli/main.js";
import type { DaemonSync, SyncState } from "../../src/cli/status-sync.js";
import { namedText } from "../../src/cli/status-wait-lines.js";
import { waitForNamed } from "../../src/cli/status-wait-paths.js";
import { CLOSURE_METHOD } from "../../src/core/keys/closure.js";
import { daemonLiveness } from "../../src/core/presence/heartbeat.js";
import { RETRIES_META_KEY } from "../../src/core/retry/records.js";
import { commandHoldMetaKey, mergeHoldMetaKey } from "../../src/core/scheduler/hold-rows.js";
import {
  poolWaitMetaKey,
  publishPoolWaits,
  runWaitKey,
} from "../../src/core/scheduler/pool-wait.js";
import { promotionsMetaKey } from "../../src/core/scheduler/promotions-row.js";
import { quietMetaKey } from "../../src/core/scheduler/quiet.js";
import { unknownFilesMetaKey } from "../../src/core/scheduler/unknown-files.js";
import { NO_YIELD_ROW } from "../../src/core/scheduler/yield-row.js";
import { writeYieldRow, yieldsMetaKey } from "../../src/core/scheduler/yields.js";
import { optimizerOffMetaKey } from "../../src/core/state/optimizer-note.js";
import { formatStatus } from "../../src/core/status/format-status.js";
import { readStatus } from "../../src/core/status/snapshot.js";
import { readNamedFiles } from "../../src/core/status/standing.js";
import { timeText } from "../../src/core/text.js";
import type { EpochMs, RevisionNumber, WorktreeId } from "../../src/core/types/common.js";
import type { PoolWait } from "../../src/core/types/standing.js";
import { type Store, worktreeMetaKey } from "../../src/core/types/store.js";
import { check, state } from "../status/helpers.js";
import { named } from "./next-step-seed.js";
import { A, B, key, NOW, ref, repoWith } from "./status-wait-fixture.js";

/*
 * Row 026-94 (`research/returning-run-wait.md`): a running tier or single-file
 * run back from the remote that waits for CPU carries its wait clause in
 * `Outstanding:`, a named wait's pending and deadline lines, and `--json`;
 * waits under another key or stale rows leave text and JSON byte-equal; two
 * runs where one waits read on two lines; and status adds no store read.
 */

const STARTED = (NOW - 30_000) as EpochMs;
const RUN_SINCE = timeText(STARTED);
const SINCE = (NOW - 20_000) as EpochMs;
const WAIT: PoolWait = { since: SINCE, busyCores: 21.4, cpus: 24, hostSlots: 12, grants: 7 };
const WAIT_SLOTS: PoolWait = { since: SINCE, busyCores: null, cpus: 24, hostSlots: 4, grants: 4 };
const WAIT_CLAUSE = `back from the remote, waiting for CPU since ${timeText(SINCE)}: the host is busy (21 of 24 cores in use; Squeal's daemons hold 7 of 12 test slots); the daemon asks again every 2 s`;
const WAIT_SLOTS_CLAUSE = `back from the remote, waiting for CPU since ${timeText(SINCE)}: the host is busy (Squeal's daemons hold 4 of 4 test slots); the daemon asks again every 2 s`;
const SOURCE = "src/a.ts";

const synced = (): SyncState => ({
  state: "synced",
  revision: 4 as RevisionNumber,
  incarnation: null,
});
const sync = () => (): DaemonSync => ({ current: synced, stop: () => {} });

function openRun(store: Store, worktreeId: string, id: string, paths: readonly string[]) {
  store.runs.start({
    id,
    worktreeId,
    revision: 4 as RevisionNumber,
    testFiles: paths.map(ref),
    checkpointId: null,
    logDir: `/tmp/${id}`,
    startedAt: STARTED,
  });
}

function markRunning(store: Store, worktreeId: string, path: string) {
  key(store, worktreeId, path, "running");
  store.knownStates.upsertMany([
    state(worktreeId, check(path, "holds"), { validity: "pending", pendingPhase: "running" }),
  ]);
}

function linkSource(store: Store, worktreeId: WorktreeId, testFile: string, source: string) {
  store.testFiles.put({
    testFile: ref(testFile),
    closure: {
      testFile: ref(testFile),
      paths: [testFile, source] as never,
      complete: false,
      method: CLOSURE_METHOD,
    },
    updatedAt: NOW,
    updatedBy: worktreeId,
  });
}

/** Seeds a running 8-file tier or 1-file run with `A` selected by `SOURCE`. */
function runningRepo(runId: string, count: number) {
  const { repo, store } = repoWith([]);
  const files = [A, ...Array.from({ length: count - 1 }, (_, i) => `src/other-${i + 1}.test.ts`)];
  for (const path of files) markRunning(store, repo.mainId, path);
  openRun(store, repo.mainId, runId, files);
  linkSource(store, repo.mainId, A, SOURCE);
  // A tier of the lane ended in this daemon, so no restart note (row 011-209, rule C).
  writeYieldRow(store, repo.mainId, NOW, {
    ...NO_YIELD_ROW,
    lanes: new Map([["vitest", ref(A)]]),
  });
  return { repo, store };
}

function writeWait(
  store: Store,
  worktreeId: WorktreeId,
  entries: ReadonlyMap<string, PoolWait>,
  at = NOW - 1_000,
) {
  publishPoolWaits(store, worktreeId, entries, at as EpochMs);
}

const ASKED_MS = 60;

async function timedOut(root: string, paths: readonly string[] = [SOURCE]) {
  const wait = await waitForNamed(root, paths, {
    timeoutMs: ASKED_MS,
    pollMs: 20,
    settleMs: 0,
    now: () => NOW,
    sync: sync(),
    ask: async () => [],
  });
  if (wait.outcome === "unavailable") throw new Error("unavailable");
  const text = namedText(wait, NOW);
  const after = `after ${(wait.waitedMs / 1_000).toFixed(1)} s`;
  return text.replaceAll(after, "after N s");
}

async function statusJson(root: string, paths: readonly string[] = [SOURCE]) {
  let stdout = "";
  const io: CliIo = {
    stdout: (t) => {
      stdout += t;
    },
    stderr: () => {},
    cwd: root,
    now: () => NOW,
    env: {},
  };
  const code = await main(["status", "--json", "--wait", "200", ...paths], io);
  return { code, raw: stdout, json: JSON.parse(stdout) };
}

describe("a returning run waiting for CPU in status and named waits (row 026-94)", () => {
  it("several-file run: pending line, deadline line and Outstanding carry the clause", async () => {
    const { repo, store } = runningRepo("run-tier", 8);
    writeWait(store, repo.mainId, new Map([[runWaitKey("run-tier"), WAIT]]));

    const text = await timedOut(repo.main);
    const tierLine = `in the vitest tier of 8 test files running since ${RUN_SINCE}; ${WAIT_CLAUSE}`;

    expect(text).toContain(
      `Pending (1):\n  1 ${tierLine}: ${A}; no command runs it sooner (a running tier is not interrupted)\n`,
    );
    const last = text.trimEnd().split("\n").at(-1) ?? "";
    expect(last).toContain(`1 test file still pending at revision 4: 1 ${tierLine}. Worktree:`);

    const snapshot = readStatus(repo.main, { now: () => NOW });
    if (!snapshot.available) throw new Error(snapshot.message);
    expect(formatStatus(snapshot, NOW, "squeal")).toContain(`8 test files ${tierLine}:`);
  });

  it("single-file run: pending line and deadline line carry the clause", async () => {
    const { repo, store } = runningRepo("run-alone", 1);
    writeWait(store, repo.mainId, new Map([[runWaitKey("run-alone"), WAIT_SLOTS]]));

    const text = await timedOut(repo.main);
    const line = `running since ${RUN_SINCE} in the vitest lane; ${WAIT_SLOTS_CLAUSE}`;

    expect(text).toContain(`Pending (1):\n  1 ${line}: ${A}\n`);
    const last = text.trimEnd().split("\n").at(-1) ?? "";
    expect(last).toContain(`1 test file still pending at revision 4: 1 ${line}. Worktree:`);
  });

  it("in `--json`: `pool` appears on the entry and on the `running` standing", async () => {
    const { repo, store } = runningRepo("run-tier", 8);
    writeWait(store, repo.mainId, new Map([[runWaitKey("run-tier"), WAIT]]));

    const { code, json } = await statusJson(repo.main);

    expect(code).toBe(3);
    const expectedReason = `in the vitest tier of 8 test files running since ${RUN_SINCE}; ${WAIT_CLAUSE}`;
    expect(json.wait.testFiles).toEqual([
      expect.objectContaining({ path: A, state: "pending", reason: expectedReason, pool: WAIT }),
    ]);
    const group = json.outstanding.find(
      (g: { standing: { kind: string } }) => g.standing.kind === "running",
    );
    expect(group.standing).toEqual({
      kind: "running",
      lane: "vitest",
      since: STARTED,
      files: 8,
      pool: WAIT,
    });
  });

  it("a lane-only wait, another run's wait, a predecessor's row and a row older than 30 s leave text and JSON byte-equal", async () => {
    const { repo, store } = runningRepo("run-tier", 8);
    const todayText = await timedOut(repo.main);
    const todayJson = await statusJson(repo.main);
    const normalizeJson = (raw: string) => {
      const parsed = JSON.parse(raw);
      return JSON.stringify({
        ...parsed,
        wait: { ...parsed.wait, waitedMs: 0 },
        selection: { ...parsed.selection, waitedMs: 0 },
      });
    };
    const baseline = normalizeJson(todayJson.raw);
    expect(todayText).not.toContain("waiting for CPU");
    expect(todayJson.json.wait.testFiles[0]).not.toHaveProperty("pool");

    // 1. Wait under the lane's key only.
    writeWait(store, repo.mainId, new Map([["vitest", WAIT]]));
    expect(await timedOut(repo.main)).toBe(todayText);
    expect(normalizeJson((await statusJson(repo.main)).raw)).toBe(baseline);

    // 2. Wait under another run's key.
    writeWait(store, repo.mainId, new Map([[runWaitKey("run-other"), WAIT]]));
    expect(await timedOut(repo.main)).toBe(todayText);
    expect(normalizeJson((await statusJson(repo.main)).raw)).toBe(baseline);

    // 3. A predecessor's row (before live daemon started at NOW - 60_000).
    writeWait(store, repo.mainId, new Map([[runWaitKey("run-tier"), WAIT]]), NOW - 120_000);
    expect(await timedOut(repo.main)).toBe(todayText);
    expect(normalizeJson((await statusJson(repo.main)).raw)).toBe(baseline);

    // 4. A row older than 30 s.
    writeWait(store, repo.mainId, new Map([[runWaitKey("run-tier"), WAIT]]), NOW - 31_000);
    expect(await timedOut(repo.main)).toBe(todayText);
    expect(normalizeJson((await statusJson(repo.main)).raw)).toBe(baseline);

    // Clean row removal leaves no meta entry.
    store.meta.delete(poolWaitMetaKey(repo.mainId));
  });

  it("two files of two runs, one with a wait, read on two lines", () => {
    const { repo, store } = repoWith([]);
    markRunning(store, repo.mainId, A);
    markRunning(store, repo.mainId, B);
    openRun(store, repo.mainId, "run-a", [A]);
    openRun(store, repo.mainId, "run-b", [B]);
    writeWait(store, repo.mainId, new Map([[runWaitKey("run-a"), WAIT_SLOTS]]));

    const { lines } = named(store, repo.mainId, repo.main, [A, B]);

    expect(lines).toEqual([
      "Pending (2):",
      `  1 running since ${RUN_SINCE} in the vitest lane; ${WAIT_SLOTS_CLAUSE}: ${A}`,
      `  1 running since ${RUN_SINCE} in the vitest lane: ${B}`,
    ]);
  });

  it("moment 6: status adds no `store.meta.get` read with the run's wait present", () => {
    const { repo, store } = runningRepo("run-tier", 8);
    const liveness = daemonLiveness(store.worktrees.get(repo.mainId)?.daemon ?? null, NOW);
    const spy = vi.spyOn(store.meta, "get");

    const without = readNamedFiles(store, repo.mainId, repo.main as never, [ref(A)], liveness, NOW);
    const keysWithout = spy.mock.calls.map(([k]) => k);
    const getsWithout = keysWithout.length;
    expect(without[0]?.standing?.kind).toBe("running");
    if (without[0]?.standing?.kind === "running") {
      expect(without[0].standing.pool).toBeUndefined();
    }

    writeWait(store, repo.mainId, new Map([[runWaitKey("run-tier"), WAIT]]));
    spy.mockClear();
    const withWait = readNamedFiles(
      store,
      repo.mainId,
      repo.main as never,
      [ref(A)],
      liveness,
      NOW,
    );
    const keysWith = spy.mock.calls.map(([k]) => k);
    const getsWith = keysWith.length;
    expect(withWait[0]?.standing?.kind).toBe("running");
    if (withWait[0]?.standing?.kind === "running") {
      expect(withWait[0].standing.pool).toEqual(WAIT);
    }

    const expectedKeys = [
      promotionsMetaKey(repo.mainId),
      yieldsMetaKey(repo.mainId),
      quietMetaKey(repo.mainId),
      poolWaitMetaKey(repo.mainId),
      worktreeMetaKey("headMove", repo.mainId),
      worktreeMetaKey("refined", repo.mainId),
      worktreeMetaKey("awaitingInstall", repo.mainId),
      optimizerOffMetaKey(repo.mainId),
      worktreeMetaKey("remoteSummary", repo.mainId),
      unknownFilesMetaKey(repo.mainId),
      RETRIES_META_KEY,
      mergeHoldMetaKey(repo.mainId),
      commandHoldMetaKey(repo.mainId),
    ];
    expect(getsWith).toBe(getsWithout);
    expect(keysWith).toEqual(keysWithout);
    expect(keysWith).toEqual(expectedKeys);
    expect(keysWith.filter((k) => k === poolWaitMetaKey(repo.mainId))).toHaveLength(1);
    spy.mockRestore();
  });
});
