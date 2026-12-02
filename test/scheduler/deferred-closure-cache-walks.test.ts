import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { inflateRawSync } from "node:zlib";
import { describe, expect, it, onTestFinished } from "vitest";
import { selectNamedFiles } from "../../src/cli/named-selection.js";
import { StoredWalks } from "../../src/cli/stored-walks.js";
import { directImportersOf } from "../../src/cli/wait/promotion.js";
import { createCompositeRunner } from "../../src/core/daemon/composite-runner.js";
import { testFileId } from "../../src/core/keys/reverse-index.js";
import { healsOnRecovery, NotRunError } from "../../src/core/not-run.js";
import { readSnapshot } from "../../src/core/reach/read.js";
import { buildReport } from "../../src/core/reach/report.js";
import { RunnerGate } from "../../src/core/scheduler/runner-gate.js";
import {
  type AffectedAsk,
  type GraphSource,
  graphAffected,
  type WalkEntry,
} from "../../src/core/scheduler/stored-affected.js";
import { hasClosurePathsTable } from "../../src/core/store/import-edges.js";
import { connectionOf } from "../../src/core/store/store.js";
import type { CheckGroup } from "../../src/core/types/check-groups.js";
import type { RelativePath } from "../../src/core/types/common.js";
import type { CheckKey, TestFileRef } from "../../src/core/types/keys.js";
import type { NotRunReason } from "../../src/core/types/not-run.js";
import { DEFAULT_POLICY, type Policy } from "../../src/core/types/policy.js";
import type { FileChange } from "../../src/core/types/revision.js";
import type { FileImports, RunnerAdapter } from "../../src/core/types/runner.js";
import type { Store } from "../../src/core/types/store.js";
import { RUN_MISSING } from "../helpers/baseline.js";
import { type CatchUpFile, CatchUpRunner, catchUpRepo, catchUpSide } from "./catch-up-fixture.js";
import { groupPolicy, nodeTestGroup } from "./group-lanes-fixture.js";

/*
 * Row 025-42 (Q39 Cache): a deferred Vitest runner shut between requests
 * beside an eager node:test runner (`test/scheduler/deferred-keying-mixed.test.ts`).
 * `CompositeGate` caches closures without `imports`, so a shut Vitest never
 * stamps a pre-edit walk onto a new key `K2`; `K1`'s walk stays, `reach`
 * reports `A`'s walk stale, and a later Vitest-only start walks `A` afresh.
 */

const CORE = "src/core.ts";
const NEW = "src/new.ts";
const OTHER = "src/other.ts";
const A = "test/a.test.ts";
const B = "test/b.test.ts";
const D = "nt/test/d.test.mjs";
const REF_A: TestFileRef = { project: "", path: A };

const UNIT: CheckGroup = { name: "unit", runner: "vitest", at: "commit" };
const NODE_GROUP = nodeTestGroup("n", "edit", "nt");
const VITEST_FILES: readonly CatchUpFile[] = [
  { path: A, ms: 10, imports: [CORE] },
  { path: B, ms: 10, imports: [OTHER] },
];
/** Vitest's real graph after step 2 edits `src/core.ts` to import `src/new.ts`. */
const VITEST_FILES_AFTER: readonly CatchUpFile[] = [
  { path: A, ms: 10, imports: [CORE], through: [NEW] },
  { path: B, ms: 10, imports: [OTHER] },
];
const OTHER_FILE: CatchUpFile = { project: "nt", path: D, ms: 10, imports: [CORE] };

const KEYING = ["environment", "testFiles", "closure", "invalidate", "affected", "recheck"];

const OUTAGE_REASON: NotRunReason = {
  kind: "not-planned",
  remote: "box",
  state: "unreachable",
  why: "the host ended",
  since: "2026-12-02T12:00:00.000Z",
};

/** Direct imports matching `file`, as `VitestAdapter.closure` emits them. */
function importsOf(file: CatchUpFile): readonly FileImports[] {
  const through = file.through ?? [];
  return [
    { path: file.path, sha1: "test-sha1", static: [...file.imports], dynamic: [] },
    ...file.imports.map((dep, i) => ({
      path: dep,
      sha1: "dep-sha1",
      static: i === 0 ? [...through] : [],
      dynamic: [],
    })),
    ...through.map((dep) => ({ path: dep, sha1: "through-sha1", static: [], dynamic: [] })),
  ];
}

function member(
  runner: CatchUpRunner,
  name: "vitest" | "node-test",
  counts: Map<string, number>,
  options: {
    readonly files?: readonly CatchUpFile[];
    readonly failClosure?: () => NotRunReason | null;
  } = {},
): RunnerAdapter {
  const byPath = new Map((options.files ?? []).map((f) => [f.path, f]));
  return new Proxy(runner, {
    get(target, key, receiver) {
      if (key === "name") return name;
      if (key === "environment") {
        return async () => {
          counts.set("environment", (counts.get("environment") ?? 0) + 1);
          const envs = await target.environment();
          return envs.map((e) => ({ ...e, runnerName: name }));
        };
      }
      if (key === "closure" && options.files !== undefined) {
        return async (testFile: TestFileRef) => {
          counts.set("closure", (counts.get("closure") ?? 0) + 1);
          const fail = options.failClosure?.() ?? null;
          if (fail !== null) throw new NotRunError(fail);
          const base = await target.closure(testFile);
          const file = byPath.get(testFile.path);
          return file === undefined ? base : { ...base, imports: importsOf(file) };
        };
      }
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

const total = (counts: Map<string, number>) => [...counts.values()].reduce((a, b) => a + b, 0);

function walkBytes(store: Store, ref: TestFileRef, key: CheckKey): Uint8Array | null {
  const row = connectionOf(store).get(
    "SELECT imports FROM test_file_imports WHERE project = ? AND path = ? AND key = ?",
    ref.project,
    ref.path,
    key,
  );
  return row === null ? null : new Uint8Array(row.imports as Uint8Array);
}

function closurePathsRow(
  store: Store,
  worktreeId: string,
  ref: TestFileRef,
  key: CheckKey,
): RelativePath[] | null {
  const conn = connectionOf(store);
  if (!hasClosurePathsTable(conn)) return null;
  const row = conn.get(
    "SELECT paths FROM test_file_closure_paths WHERE worktree_id = ? AND project = ? AND path = ? AND key = ?",
    worktreeId,
    ref.project,
    ref.path,
    key,
  );
  return row === null
    ? null
    : (JSON.parse(inflateRawSync(row.paths as Uint8Array).toString("utf8")) as RelativePath[]);
}

function keyOf(store: Store, worktreeId: string, path: string): CheckKey {
  const row = store.testFileKeys.list(worktreeId).find((r) => r.testFile.path === path);
  if (row?.key == null) throw new Error(`no key for ${path}`);
  return row.key;
}

/** Builds a `GraphSource` from the live store, matching `storedAffected` (`stored-affected.ts`). */
function graphSourceFrom(
  store: Store,
  worktreeId: string,
  filter: (project: string) => boolean = () => true,
): GraphSource {
  const rows = store.testFileKeys.list(worktreeId).filter((r) => filter(r.testFile.project));
  const closures = new Map<string, readonly RelativePath[]>();
  for (const row of rows) {
    const saved = store.testFiles.get(row.testFile);
    if (saved !== null) closures.set(testFileId(row.testFile), saved.closure.paths);
  }
  const byId = new Map(rows.map((r) => [testFileId(r.testFile), r.key]));
  return {
    testFiles: rows.map((r) => r.testFile),
    referencing: (paths) =>
      rows
        .filter((r) => {
          const list = closures.get(testFileId(r.testFile));
          return list !== undefined && paths.some((p) => list.includes(p));
        })
        .map((r) => r.testFile),
    hasClosure: (ref) => closures.has(testFileId(ref)),
    runnerOf: (project) => (project === "" ? "vitest" : "node-test"),
    isEnvironmentInput: () => false,
    key: (ref) => byId.get(testFileId(ref)) ?? null,
    walk: (ref, key) => {
      const bytes = walkBytes(store, ref, key);
      if (bytes === null) return undefined;
      return JSON.parse(inflateRawSync(bytes).toString("utf8")) as WalkEntry[];
    },
  };
}

const contentChange = (path: RelativePath): FileChange =>
  ({ path, oldHash: "old", newHash: "new" }) as unknown as FileChange;

async function openMixed() {
  const files = [...VITEST_FILES, OTHER_FILE];
  const repo = catchUpRepo(files, ["README.md", NEW]);
  const slice = groupPolicy({ checks: [UNIT, NODE_GROUP] });
  const policy: Policy = { ...DEFAULT_POLICY, ...slice };
  // `reach/read.ts` and `selectNamedFiles` read policy from `squeal.config.json`.
  writeFileSync(join(repo.main, "squeal.config.json"), `${JSON.stringify(slice, null, 2)}\n`);
  const gate = new RunnerGate(() => policy);
  const vitestCounts = new Map<string, number>();
  const otherCounts = new Map<string, number>();
  let failReason: NotRunReason | null = null;
  const vitestRunner = new CatchUpRunner(VITEST_FILES);
  const otherRunner = new CatchUpRunner([OTHER_FILE]);
  const slotDir = mkdtempSync(join(tmpdir(), "squeal-025-42-slot-"));
  onTestFinished(() => rmSync(slotDir, { recursive: true, force: true }));
  const side = catchUpSide(repo, repo.main, {
    files,
    hostSlots: 4,
    policy,
    wrapRunner: () =>
      createCompositeRunner(
        [
          member(vitestRunner, "vitest", vitestCounts, {
            files: VITEST_FILES,
            failClosure: () => failReason,
          }),
          member(otherRunner, "node-test", otherCounts),
        ],
        [],
        gate,
      ),
    scheduler: {
      slow: { slotDir, recheckMs: 50, cpus: () => 1, load: () => [0] },
      runnerGate: gate,
    },
  });
  await side.scheduler.start();
  await side.rest();
  // Explicit Vitest request opens it, caches closures in CompositeGate, stores walks at K1, then shuts.
  await side.scheduler.requestGroup("unit");
  await expect.poll(() => side.current(A) && side.current(B), { timeout: 20_000 }).toBe(true);
  await side.rest();
  const k1 = keyOf(side.store, side.worktreeId, A);
  const k1Bytes = walkBytes(side.store, REF_A, k1);
  expect(k1Bytes, "K1 walk stored when Vitest fetched open").not.toBeNull();
  return {
    repo,
    side,
    gate,
    vitestCounts,
    k1,
    k1Bytes: k1Bytes as Uint8Array,
    setFailClosure: (reason: NotRunReason | null) => {
      failReason = reason;
    },
  };
}

async function afterShutEdit() {
  const env = await openMixed();
  const before = total(env.vitestCounts);
  await env.side.edit("watch", CORE);
  await env.side.rest();
  expect(total(env.vitestCounts), "Vitest stayed shut during the edit").toBe(before);
  const k2 = keyOf(env.side.store, env.side.worktreeId, A);
  expect(k2).not.toBe(env.k1);
  return { ...env, k2 };
}

async function afterOutageRecovery() {
  const env = await openMixed();
  const { side, gate, vitestCounts, k1, k1Bytes, setFailClosure } = env;

  // Hold Vitest open during the edit and fail live closure with a remote planning outage:
  // A moves to K2 and blocks with OUTAGE_REASON while K1's cached closure and K1's stored walk stay.
  const hold = gate.hold(["vitest"]);
  setFailClosure(OUTAGE_REASON);
  await side.edit("watch", CORE);
  await side.rest();
  hold.release();
  setFailClosure(null);

  const k2 = keyOf(side.store, side.worktreeId, A);
  expect(k2).not.toBe(k1);
  expect(walkBytes(side.store, REF_A, k1)).toEqual(k1Bytes);
  expect(walkBytes(side.store, REF_A, k2)).toBeNull();

  // Outage recovery skips waking deferred runners, so fetchRunnerRetry hits CompositeGate's cache.
  const before = total(vitestCounts);
  await side.scheduler.requeueUnknown?.(healsOnRecovery);
  await side.rest();
  expect(total(vitestCounts), "outage recovery left Vitest shut").toBe(before);
  return { ...env, k2 };
}

/**
 * Starts a Vitest-only eager daemon on `repo`'s shared store after `side` closes,
 * with Vitest's live graph reflecting that `src/core.ts` now imports `src/new.ts`,
 * then edits `src/new.ts` (breaking `A`) through the real scheduler revision path.
 */
async function restartVitestOnlyAndEditNew(
  repo: ReturnType<typeof catchUpRepo>,
  side: ReturnType<typeof catchUpSide>,
) {
  await side.scheduler.close();
  const counts = new Map<string, number>();
  const vitestRunner = new CatchUpRunner(VITEST_FILES_AFTER);
  const policy: Policy = { ...DEFAULT_POLICY, ...RUN_MISSING };
  const side2 = catchUpSide(repo, repo.main, {
    files: VITEST_FILES_AFTER,
    hostSlots: 4,
    policy,
    wrapRunner: () =>
      createCompositeRunner([
        member(vitestRunner, "vitest", counts, { files: VITEST_FILES_AFTER }),
      ]),
  });
  await side2.scheduler.start();
  await side2.quiet();
  const walkedAtStart = counts.get("closure") ?? 0;
  const runsAfterStart = vitestRunner.runsOf(A).length;
  const keyAfterStart = keyOf(side2.store, side2.worktreeId, A);
  const affectedBeforeEdit = counts.get("affected") ?? 0;

  // Editing `src/new.ts` breaks A; if A is selected and runs, A fails.
  vitestRunner.failing.add(A);
  await side2.edit("watch", NEW);
  await side2.quiet();

  const stateA = side2.store.knownStates
    .list(side2.worktreeId)
    .find((s) => s.check.testPath === A && s.check.kind === "test");
  return {
    side2,
    walkedAtStart,
    runsAfterStart,
    runsAfterEdit: vitestRunner.runsOf(A).length,
    affectedCallsOnEdit: (counts.get("affected") ?? 0) - affectedBeforeEdit,
    keyAfterStart,
    keyAfterEdit: keyOf(side2.store, side2.worktreeId, A),
    validityA: stateA?.validity,
    outcomeA: stateA?.outcome,
  };
}

describe("deferred Vitest closure cache walks while shut (row 025-42)", { timeout: 60_000 }, () => {
  it("an edit refinement while Vitest is shut writes no walk at the new key and keeps K1's walk", async () => {
    const { side, k1, k1Bytes, k2 } = await afterShutEdit();

    expect(walkBytes(side.store, REF_A, k2)).toBeNull();
    expect(walkBytes(side.store, REF_A, k1)).toEqual(k1Bytes);
    expect(closurePathsRow(side.store, side.worktreeId, REF_A, k2)?.sort()).toEqual(
      [CORE, A].sort(),
    );
  });

  it("an outage-recovery retry while Vitest is shut writes no walk at the new key and keeps K1's walk", async () => {
    const { side, k1, k1Bytes, k2 } = await afterOutageRecovery();

    expect(walkBytes(side.store, REF_A, k2)).toBeNull();
    expect(walkBytes(side.store, REF_A, k1)).toEqual(k1Bytes);
    expect(closurePathsRow(side.store, side.worktreeId, REF_A, k2)?.sort()).toEqual(
      [CORE, A].sort(),
    );
  });

  it("an open Vitest writes no paths row", async () => {
    const { side } = await openMixed();
    expect(hasClosurePathsTable(connectionOf(side.store))).toBe(false);
  });

  it("no paths row for a node:test file", async () => {
    const { side, k2 } = await afterShutEdit();
    const rows = connectionOf(side.store).all(
      "SELECT worktree_id, project, path, key FROM test_file_closure_paths ORDER BY project, path",
    );
    expect(rows).toEqual([{ worktree_id: side.worktreeId, project: "", path: A, key: k2 }]);
  });

  it("a peer worktree's closure write while Vitest is shut leaves A selected", async () => {
    const { repo, side, k1, k2 } = await afterShutEdit();
    const selected = () =>
      selectNamedFiles(side.store, side.worktreeId, repo.main, repo.main, [CORE])
        .files.map((r) => r.path)
        .sort();
    expect(selected()).toEqual([D, A].sort());
    const conn = connectionOf(side.store);
    const first = conn.get(
      "SELECT environment FROM test_file_imports WHERE project = ? AND path = ? AND key = ?",
      "",
      A,
      k1,
    );
    expect(first).not.toBeNull();

    const peerRunner = new CatchUpRunner(VITEST_FILES);
    const peer = catchUpSide(repo, repo.other, {
      files: VITEST_FILES,
      hostSlots: 4,
      policy: { ...DEFAULT_POLICY, ...RUN_MISSING },
      wrapRunner: () =>
        createCompositeRunner([member(peerRunner, "vitest", new Map(), { files: VITEST_FILES })]),
    });
    peer.touch(CORE);
    peer.touch(CORE);
    await peer.scheduler.start();
    await peer.quiet();

    expect(keyOf(peer.store, peer.worktreeId, A)).not.toBe(k2);
    expect(side.store.testFiles.get(REF_A)?.updatedBy).toBe(peer.worktreeId);
    expect(walkBytes(side.store, REF_A, k2)).toBeNull();
    expect(closurePathsRow(side.store, side.worktreeId, REF_A, k2)?.sort()).toEqual(
      [CORE, A].sort(),
    );
    // B1: main's named selection still selects A despite the peer's closure write at Kp.
    expect(selected()).toEqual([D, A].sort());
    // Approved promotion deferral stays intact while Vitest is shut.
    expect(directImportersOf(side.store, side.worktreeId, new StoredWalks())(CORE)).toEqual([]);

    // Opening Vitest walks A live, replaces the paths row, and keeps [D, A] selected.
    await side.scheduler.requestGroup("unit");
    await side.quiet();
    expect(selected()).toEqual([D, A].sort());
    expect(walkBytes(side.store, REF_A, keyOf(side.store, side.worktreeId, A))).not.toBeNull();
    expect(closurePathsRow(side.store, side.worktreeId, REF_A, k2)).toBeNull();
  });

  it("reports reach stale count, direct importers and named selection after the shut edit", async () => {
    const { repo, side } = await afterShutEdit();

    const { snapshot, listed } = readSnapshot({ store: side.store, root: repo.main, code: null });
    const report = buildReport(snapshot, { paths: null, limit: null, command: "squeal", listed });
    const stale =
      report.stale === null ? null : { closures: report.stale.closures, walks: report.stale.walks };
    expect(stale).toEqual({ closures: 0, walks: 1 });

    const direct = directImportersOf(
      side.store,
      side.worktreeId,
      new StoredWalks(),
    )(CORE).map((r) => r.path);
    expect(direct).toEqual([]);

    const named = selectNamedFiles(side.store, side.worktreeId, repo.main, repo.main, [CORE]);
    expect(named.files.map((r) => r.path).sort()).toEqual([D, A].sort());
  });

  it("selection does not depend on the walk at K2", async () => {
    const { repo, side, k1, k2 } = await afterShutEdit();
    const ask1: AffectedAsk = {
      changes: [contentChange(CORE)],
      previous: new Map([[testFileId(REF_A), k1]]),
      runnerMoved: false,
    };
    const ask2: AffectedAsk = {
      changes: [contentChange(CORE)],
      previous: new Map([[testFileId(REF_A), k2]]),
      runnerMoved: false,
    };
    const pick = () =>
      selectNamedFiles(side.store, side.worktreeId, repo.main, repo.main, [CORE])
        .files.map((r) => r.path)
        .sort();
    const affectedMixed = (ask: AffectedAsk) =>
      graphAffected(graphSourceFrom(side.store, side.worktreeId), ask, [CORE]);
    const affectedVitestOnly = (ask: AffectedAsk) =>
      graphAffected(
        graphSourceFrom(side.store, side.worktreeId, (p) => p === ""),
        ask,
        [CORE],
      );

    // Before delete (K2 already has no walk under lean):
    const namedWithK2 = pick();
    const mixedEdit1WithK2 = affectedMixed(ask1);
    const mixedEdit2WithK2 = affectedMixed(ask2);
    const vitestEdit2WithK2 = affectedVitestOnly(ask2);

    // Delete K2 row and compare on the same state:
    connectionOf(side.store).run(
      "DELETE FROM test_file_imports WHERE project = ? AND path = ? AND key = ?",
      REF_A.project,
      REF_A.path,
      k2,
    );
    expect(walkBytes(side.store, REF_A, k2)).toBeNull();

    const namedWithoutK2 = pick();
    const mixedEdit1WithoutK2 = affectedMixed(ask1);
    const mixedEdit2WithoutK2 = affectedMixed(ask2);
    const vitestEdit2WithoutK2 = affectedVitestOnly(ask2);

    expect(namedWithoutK2).toEqual(namedWithK2);
    expect(namedWithoutK2).toEqual([D, A].sort());
    // Mixed-runner storedAffected always returns null (node:test is listed).
    expect(mixedEdit1WithK2).toBeNull();
    expect(mixedEdit1WithoutK2).toBeNull();
    expect(mixedEdit2WithK2).toBeNull();
    expect(mixedEdit2WithoutK2).toBeNull();
    // On Vitest files alone, K2 has no walk so storedAffected falls back to null.
    expect(vitestEdit2WithK2).toBeNull();
    expect(vitestEdit2WithoutK2).toBeNull();

    // A live second edit while Vitest is shut keeps the same named selection.
    await side.edit("watch", CORE);
    await side.rest();
    const k3 = keyOf(side.store, side.worktreeId, A);
    expect(k3).not.toBe(k2);
    expect(pick()).toEqual(namedWithK2);
    expect(side.current(A)).toBe(false);
  });

  it("a Vitest-only start walks A at the start and re-runs it, failing, after an edit to a newly imported file", async () => {
    const { repo, side, k2 } = await afterShutEdit();
    // Paths row stands at K2, yet provenWalks/storedAffected never treat it as a proven walk.
    expect(closurePathsRow(side.store, side.worktreeId, REF_A, k2)?.sort()).toEqual(
      [CORE, A].sort(),
    );
    const got = await restartVitestOnlyAndEditNew(repo, side);

    expect(got.walkedAtStart).toBe(1);
    expect(got.keyAfterStart).not.toBe(k2);
    expect(got.affectedCallsOnEdit).toBe(0);
    expect(got.keyAfterEdit).not.toBe(got.keyAfterStart);
    expect(got.runsAfterEdit).toBeGreaterThan(got.runsAfterStart);
    expect(got.validityA).toBe("current");
    expect(got.outcomeA).toBe("fail");
  });

  it("a Vitest-only start after outage recovery walks A at the start and re-runs it, failing, after an edit to a newly imported file", async () => {
    const { repo, side, k2 } = await afterOutageRecovery();
    expect(closurePathsRow(side.store, side.worktreeId, REF_A, k2)?.sort()).toEqual(
      [CORE, A].sort(),
    );
    const got = await restartVitestOnlyAndEditNew(repo, side);

    expect(got.walkedAtStart).toBe(1);
    expect(got.keyAfterStart).not.toBe(k2);
    expect(got.affectedCallsOnEdit).toBe(0);
    expect(got.keyAfterEdit).not.toBe(got.keyAfterStart);
    expect(got.runsAfterEdit).toBeGreaterThan(got.runsAfterStart);
    expect(got.validityA).toBe("current");
    expect(got.outcomeA).toBe("fail");
  });
});
