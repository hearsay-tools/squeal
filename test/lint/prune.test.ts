import { existsSync, readdirSync } from "node:fs";
import { DatabaseSync } from "node:sqlite";
import { describe, expect, it } from "vitest";
import { lintStorePath } from "../../src/core/lint/store/open.js";
import { noLintRemoved } from "../../src/core/lint/store/prune.js";
import { pruneLintStoreAfter } from "../../src/core/lint/store/prune-main.js";
import type {
  LintPruneOptions,
  LintPruneWorktree,
  LintStore,
} from "../../src/core/lint/store/types.js";
import type { Consumer } from "../../src/core/types/delivery.js";
import type { LintKnownState, LintResult, LintTransition } from "../../src/core/types/lint.js";
import { DEFAULT_POLICY } from "../../src/core/types/policy.js";
import { check, commonDir, finding, LINT_ON, open } from "./helpers.js";

/* Row 017-42: 011 C7 for `lint.sqlite`, after the code store's prune (spec 017 D6, D8; 021 D3). */

const DAY_MS = 24 * 60 * 60 * 1000;
const NOW = 100 * DAY_MS;
const OLD = NOW - 8 * DAY_MS;
const RECENT = NOW - DAY_MS;

const tree = (id: string): LintPruneWorktree => ({ id, root: `/work/${id}` });

function options(live: readonly string[], more: Partial<LintPruneOptions> = {}): LintPruneOptions {
  return { now: NOW, retentionDays: 7, worktrees: live.map(tree), consumers: [], ...more };
}

function state(worktreeId: string, path = "src/a.ts", judgedKey = "k1"): LintKnownState {
  return {
    worktreeId,
    check: check(path),
    outcome: "fail",
    judged: { key: judgedKey, outcome: "fail", fingerprint: "f1", blob: "b1", revision: 1 },
    stale: false,
    reason: null,
    changedAt: 1,
  };
}

function firstFail(worktreeId: string, path = "src/a.ts"): LintTransition {
  return {
    worktreeId,
    check: check(path),
    kind: "first-seen-fail",
    added: [finding("no-undef", "x is not defined")],
    removed: [],
    revision: 1,
    at: 1,
  };
}

function result(path: string, key: string, size = 1): LintResult {
  return {
    check: check(path),
    key,
    outcome: "fail",
    findings: [finding("no-undef", "x".repeat(size))],
    fingerprint: "f1",
    toolVersion: "9.0.0",
    lintedAt: 1,
  };
}

const entry = {
  check: check(),
  outcome: "fail",
  fingerprint: "f1",
  told: "full",
  toldAt: 1,
} as const;

/** Runs `sql` on the file with its own read-only connection. */
function query(store: LintStore, sql: string): Record<string, unknown>[] {
  const db = new DatabaseSync(store.path, { readOnly: true });
  try {
    return db.prepare(sql).all() as Record<string, unknown>[];
  } finally {
    db.close();
  }
}

const checkPaths = (store: LintStore) =>
  query(store, "SELECT path FROM checks ORDER BY path").map((row) => row.path);
const metaKeys = (store: LintStore) =>
  query(store, "SELECT key FROM meta ORDER BY key").map((row) => row.key);

describe("lint store prune (017 D6, D8; row 017-42)", () => {
  it("drops a dead worktree's states, transitions, views and meta, and keeps a live one's", () => {
    const store = open(commonDir());
    store.states.upsertMany([state("gone"), state("w1", "src/b.ts")]);
    store.transitions.append([firstFail("gone"), firstFail("w1", "src/b.ts")]);
    const gone: Consumer = { worktreeId: "gone", sessionId: "s", agentId: "main" };
    store.views.writeMany(gone, [entry]);
    for (const key of [
      "lint-cursor:gone",
      "lint-cpu-wait:gone:oxlint",
      "lint-told:gone:s:main",
      "lint-cursor:w1",
      "lint-cpu-wait:w1:oxlint",
      "oxlint.cache:/work/gone",
      "oxlint.cache:/work/w1",
      "unscoped",
    ]) {
      store.meta.set(key, "{}");
    }

    const report = store.prune(options(["w1"]));

    expect(report).toMatchObject({ worktreesRemoved: 1, viewsRemoved: 0 });
    expect(store.states.list("gone")).toEqual([]);
    expect(store.transitions.lastId("gone")).toBe(0);
    expect(store.views.list(gone)).toEqual([]);
    expect(store.states.list("w1")).toEqual([state("w1", "src/b.ts")]);
    expect(store.transitions.history("w1", check("src/b.ts"))).toHaveLength(1);
    expect(metaKeys(store)).toEqual([
      "lint-cpu-wait:w1:oxlint",
      "lint-cursor:w1",
      "oxlint.cache:/work/w1",
      "unscoped",
    ]);
  });

  it("drops the view entries of a consumer no longer registered", () => {
    const store = open(commonDir());
    const kept: Consumer = { worktreeId: "w1", sessionId: "s1", agentId: "main" };
    const left: Consumer = { worktreeId: "w1", sessionId: "s2", agentId: "main" };
    store.views.writeMany(kept, [entry]);
    store.views.writeMany(left, [entry]);

    const report = store.prune(options(["w1"], { consumers: [kept] }));

    expect(report.viewsRemoved).toBe(1);
    expect(store.views.list(kept)).toEqual([entry]);
    expect(store.views.list(left)).toEqual([]);
  });

  it("drops a result past the retention unless a kept state was judged on it", () => {
    const store = open(commonDir());
    store.results.put(result("src/a.ts", "judged"), OLD);
    store.results.put(result("src/a.ts", "expired"), OLD);
    store.results.put(result("src/a.ts", "recent"), RECENT);
    // A dead worktree's state protects nothing: it goes first.
    store.results.put(result("src/b.ts", "dead-judged"), OLD);
    store.states.upsertMany([
      state("w1", "src/a.ts", "judged"),
      state("gone", "src/b.ts", "dead-judged"),
    ]);

    const report = store.prune(options(["w1"]));

    expect(report.resultsRemoved).toBe(2);
    expect(store.results.get(check("src/a.ts"), "judged")).not.toBeNull();
    expect(store.results.get(check("src/a.ts"), "recent")).not.toBeNull();
    expect(store.results.get(check("src/a.ts"), "expired")).toBeNull();
    expect(store.results.get(check("src/b.ts"), "dead-judged")).toBeNull();
  });

  it("drops a check nothing references and keeps one any table names", () => {
    const store = open(commonDir());
    store.results.put(result("src/result.ts", "k"), RECENT);
    store.states.upsertMany([state("w1", "src/state.ts")]);
    store.transitions.append([firstFail("w1", "src/transition.ts")]);
    store.views.writeMany({ worktreeId: "w1", sessionId: "s", agentId: "main" }, [
      { ...entry, check: check("src/view.ts") },
    ]);
    // An orphan: its result expired and nothing else names it.
    store.results.put(result("src/orphan.ts", "k"), OLD);

    const report = store.prune(
      options(["w1"], { consumers: [{ worktreeId: "w1", sessionId: "s", agentId: "main" }] }),
    );

    expect(report).toMatchObject({ resultsRemoved: 1, checksRemoved: 1 });
    expect(checkPaths(store)).toEqual([
      "src/result.ts",
      "src/state.ts",
      "src/transition.ts",
      "src/view.ts",
    ]);
  });

  it("makes views_by_check at open, with user_version still 1", () => {
    const store = open(commonDir());
    expect(store.schemaVersion).toBe(1);
    expect(
      query(store, "SELECT name FROM sqlite_master WHERE name = 'views_by_check'"),
    ).toHaveLength(1);
    expect(query(store, "PRAGMA user_version")).toEqual([{ user_version: 1 }]);
  });

  it("on an older lint.sqlite without views_by_check, keeps orphan checks until an opener makes it", () => {
    const dir = commonDir();
    open(dir).close();
    const db = new DatabaseSync(lintStorePath(dir));
    db.exec("DROP INDEX views_by_check");
    db.close();
    // A reader does not make the index.
    const reader = open(dir, { create: false });
    reader.results.put(result("src/orphan.ts", "k"), OLD);

    expect(reader.prune(options([]))).toMatchObject({ resultsRemoved: 1, checksRemoved: 0 });
    expect(checkPaths(reader)).toEqual(["src/orphan.ts"]);

    const daemon = open(dir);
    expect(daemon.prune(options([])).checksRemoved).toBe(1);
    expect(checkPaths(daemon)).toEqual([]);
  });

  it("gives the deleted rows' pages back by incremental_vacuum", () => {
    const store = open(commonDir());
    store.transaction(() => {
      for (let i = 0; i < 600; i++) store.results.put(result(`src/f${i}.ts`, "k", 2_000), OLD);
    });
    const pages = () => Number(query(store, "PRAGMA page_count")[0]?.page_count);
    const before = pages();

    const report = store.prune(options([]));

    expect(report).toMatchObject({ resultsRemoved: 600, checksRemoved: 600 });
    expect(query(store, "PRAGMA freelist_count")).toEqual([{ freelist_count: 0 }]);
    expect(pages()).toBeLessThan(before / 4);
  });

  it("keeps a worktree's rows when it is registered and writes between the prune's read and its delete", () => {
    const store = open(commonDir());
    store.states.upsertMany([state("w2")]);
    store.meta.set("lint-cursor:w2", "{}");
    const registered = [tree("w1")];
    const counts = noLintRemoved();
    const slices = store
      .pruneSlices(options(["w1"], { relist: () => registered }), counts)
      [Symbol.iterator]();

    // The prune read w2 as dead, then read its state's keys.
    const read = slices.next();
    expect(read.done).toBe(false);
    if (read.done !== true) read.value();
    // Meanwhile w2 is registered and its daemon lints a file.
    registered.push(tree("w2"));
    store.states.upsertMany([state("w2", "src/new.ts")]);
    for (let next = slices.next(); next.done !== true; next = slices.next()) next.value();

    expect(store.states.list("w2")).toEqual([state("w2"), state("w2", "src/new.ts")]);
    expect(store.meta.get("lint-cursor:w2")).toBe("{}");
    expect(counts.worktreesRemoved).toBe(0);
  });

  it("after the main store, opens and creates nothing while no lint.sqlite exists or lint is off", () => {
    const dir = commonDir();
    const main = {
      worktrees: { list: () => [] },
      consumers: { list: () => [] },
    } as unknown as Parameters<typeof pruneLintStoreAfter>[0];
    const policy = { ...LINT_ON, store: DEFAULT_POLICY.store };

    expect(pruneLintStoreAfter(main, dir, policy, NOW)).toBeNull();
    expect(readdirSync(dir)).toEqual([]);

    const store = open(dir);
    store.states.upsertMany([state("gone")]);
    expect(pruneLintStoreAfter(main, dir, DEFAULT_POLICY, NOW)).toBeNull();
    expect(pruneLintStoreAfter(main, dir, policy, NOW)).toMatchObject({ worktreesRemoved: 1 });
    expect(existsSync(lintStorePath(dir))).toBe(true);
  });
});
