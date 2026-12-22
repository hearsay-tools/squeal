import { setImmediate as nextTurn } from "node:timers/promises";
import { describe, expect, it } from "vitest";
import { PART_FILES } from "../../../src/core/code/pass/stage.js";
import type { Counter } from "../../../src/core/code/pass/types.js";
import { stagedId } from "../../../src/core/code/store/staged.js";
import type { CodeStore } from "../../../src/core/code/store/types.js";
import { commonDir, open } from "../helpers.js";
import { type FakeWorktree, fakeCounter, pass, worktree } from "./helpers.js";

/*
 * Row 015-48: a recount judges and stages its states in parts a turn
 * apart, then one transaction makes them the worktree's. A hook that reads
 * on every turn of the recount sees the old states or the new ones, never
 * a mix, and the old ones while the parts are staged.
 */

const FILES = 4 * PART_FILES;
const paths = Array.from({ length: FILES }, (_, f) => `src/m${f}.ts`);

/** Version 2 of the fake counter: `f` is CC 27, over 20, and `g` is renamed `h` at CC 5. */
function version2(): Counter {
  const inner = fakeCounter();
  return {
    version: 2,
    async count(text, language) {
      const counted = await inner.count(text, language);
      return {
        ...counted,
        functions: counted.functions.map((fn) =>
          fn.qualifiedName === "g"
            ? { ...fn, qualifiedName: "h", complexity: 5 }
            : { ...fn, complexity: 27 },
        ),
      };
    },
  };
}

const OLD = paths.flatMap((path) => [`${path} f pass 3`, `${path} g fail 25`]).sort();
const NEW = paths.flatMap((path) => [`${path} f fail 27`, `${path} h pass 5`]).sort();

const states = (store: CodeStore) =>
  store.states
    .list("w1", { measure: "complexity" })
    .map((s) => `${s.check.path} ${s.check.qualifiedName} ${s.outcome} ${s.value}`)
    .sort();

/** Every file counted at version 1: `f` at CC 3 and `g` at CC 25. */
async function counted(blobs = FILES) {
  const dir = commonDir();
  const tree = worktree("w1", dir);
  for (const [f, path] of paths.entries())
    tree.write(path, `f 3 b${f % blobs}\ng 25 c${f % blobs}\n`);
  tree.revise();
  const store = open(dir);
  await pass(tree, store, fakeCounter());
  expect(states(store)).toEqual(OLD);
  return { tree, store, hook: open(dir) };
}

/** A clock each read moves 10 ms, so each part spends its budget in a few files. */
const ticking = () => {
  let clock = 1_000;
  return () => (clock += 10);
};

/**
 * The recount at version 2, with `hook` reading on each turn until it
 * ends: what it read, and whether every count of version 2 was stored.
 */
async function watched(
  tree: FakeWorktree,
  store: CodeStore,
  hook: CodeStore,
  onTurn: () => void = () => {},
) {
  let over = false;
  const recount = pass(tree, store, version2(), { now: ticking() }).finally(() => {
    over = true;
  });
  const seen: { states: string[]; counted: boolean }[] = [];
  while (!over) {
    seen.push(
      hook.read(() => ({
        states: states(hook),
        counted: paths.every(
          (path) => hook.counts.get(tree.source.file(path)?.hash ?? "", "typescript", 2) !== null,
        ),
      })),
    );
    onTurn();
    await nextTurn();
  }
  await recount;
  return seen;
}

describe("a recount stages its states in parts (row 015-48)", () => {
  it("shows a hook the old states or the new ones, never a mix, and the old ones while it stages", async () => {
    const { tree, store, hook } = await counted();
    const seen = await watched(tree, store, hook);

    for (const read of seen) expect([OLD, NEW]).toContainEqual(read.states);
    // Every count was stored, and the states were still the old ones: the parts took turns.
    expect(seen.some((read) => read.counted && read.states.join() === OLD.join())).toBe(true);
    expect(states(store)).toEqual(NEW);
    expect(store.states.list(stagedId("w1"))).toEqual([]);
  });

  it("never adopts the staged rows an earlier pass left", async () => {
    const { tree, store } = await counted();
    const left = store.states.list("w1", { measure: "complexity", paths: ["src/m0.ts"] });
    store.states.upsertMany(
      left.map((s) => ({
        ...s,
        worktreeId: stagedId("w1"),
        check: { ...s.check, qualifiedName: `${s.check.qualifiedName}-crashed` },
      })),
    );

    await pass(tree, store, version2());
    expect(states(store)).toEqual(NEW);
    expect(store.states.list(stagedId("w1"))).toEqual([]);
  });

  it("writes the whole set when staged rows went between two parts", async () => {
    const { tree, store, hook } = await counted();
    let pruned: string[] | null = null;
    const seen = await watched(tree, store, hook, () => {
      if (pruned !== null || hook.states.list(stagedId("w1")).length === 0) return;
      // A prune before row 021-36 took a live worktree's staged rows; another writer still may.
      pruned = states(hook);
      hook.states.removeMeasure(stagedId("w1"), "complexity");
      expect(hook.states.list(stagedId("w1"))).toEqual([]);
    });

    expect(pruned).toEqual(OLD);
    for (const read of seen) expect([OLD, NEW]).toContainEqual(read.states);
    expect(states(store)).toEqual(NEW);
  });

  it("keeps a live worktree's staged rows through a prune (row 021-36)", async () => {
    const { tree, store, hook } = await counted();
    let kept: number | null = null;
    await watched(tree, store, hook, () => {
      const staged = hook.states.list(stagedId("w1")).length;
      if (kept !== null || staged === 0) return;
      hook.prune({ now: Date.now(), retentionDays: 30, worktrees: ["w1"], consumers: [] });
      kept = hook.states.list(stagedId("w1")).length;
      expect(kept).toBe(staged);
    });

    expect(kept).not.toBeNull();
    expect(states(store)).toEqual(NEW);
  });

  // Row 021-38: they go in a turn of their own, so the switch deletes the complexity states only.
  it("removes a renamed function's crap and uncovered states before the switch, never after it", async () => {
    // Staging visits all 128 paths. Share blobs so the two readers spend fewer turns waiting for counts.
    const { tree, store, hook } = await counted(4);
    store.states.upsertMany(
      store.states.list("w1", { measure: "complexity" }).flatMap((s) =>
        (["crap", "uncovered"] as const).map((measure) => ({
          ...s,
          measure,
          outcome: "pending" as const,
          value: null,
          threshold: null,
        })),
      ),
    );
    const coverage = (s: CodeStore) =>
      s.states
        .list("w1")
        .filter((state) => state.measure !== "complexity")
        .map((state) => `${state.check.qualifiedName} ${state.measure}`);
    const reads: { states: string[]; coverage: string[] }[] = [];
    const seen = await watched(tree, store, hook, () => {
      reads.push(hook.read(() => ({ states: states(hook), coverage: coverage(hook) })));
    });

    for (const read of seen) expect([OLD, NEW]).toContainEqual(read.states);
    const renamed = (read: { coverage: string[] }) => read.coverage.some((c) => c.startsWith("g "));
    expect(reads.filter((read) => read.states.join() === NEW.join()).some(renamed)).toBe(false);
    expect(reads.some((read) => read.states.join() === OLD.join() && !renamed(read))).toBe(true);
    expect(coverage(store).sort()).toEqual(paths.flatMap(() => ["f crap", "f uncovered"]).sort());
  });
});
