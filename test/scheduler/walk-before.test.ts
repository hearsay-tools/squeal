import { mkdirSync, rmdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { expect, it } from "vitest";
import { assembleClosure } from "../../src/core/keys/closure.js";
import { unchangedView, walkBefore, walkViews } from "../../src/core/scheduler/walk-view.js";
import type { AbsolutePath, RelativePath } from "../../src/core/types/common.js";
import type { TestFileRef } from "../../src/core/types/keys.js";
import { createRepo, openRepoStore } from "./repo.js";

/*
 * Row 025-58, second repair (review 025-w18 B1): the one before/after rule
 * (`unchangedView`) over a walk's before (`walkBefore`). A first walk has no
 * stored list: its before reads what the stat cache held and nothing from
 * disk, so a list it returns naming a listing, or a path the cache did not
 * hold, has no before view. A stat cache, an index and an install stand in
 * for the keys; `data/` is any directory.
 */

const REF = { project: "p", path: "test/t.test.ts" } as TestFileRef;
const PLAIN = ["src/a.ts", "test/t.test.ts"] as RelativePath[];
const LISTED = ["data/", ...PLAIN] as RelativePath[];

function setUp(stored?: readonly RelativePath[]) {
  const repo = createRepo();
  mkdirSync(join(repo.main, "data"), { recursive: true });
  writeFileSync(join(repo.main, "data", "one.txt"), "x\n");
  const store = openRepoStore(repo.commonDir);
  if (stored !== undefined) {
    store.testFiles.put({
      testFile: REF,
      closure: assembleClosure({ testFile: REF, paths: stored }, []),
      updatedAt: 1 as never,
      updatedBy: "A" as never,
    });
  }
  const hashes = new Map<string, string>([
    ["src/a.ts", "h-a"],
    ["test/t.test.ts", "h-t"],
  ]);
  const state = { environment: "env-1", installed: "fp-1" };
  const keys = {
    installedOf: () => state.installed,
    cache: { hashOf: (path: RelativePath) => hashes.get(path), paths: () => hashes.keys() },
    index: { environment: () => state.environment },
  };
  const context = { store, root: repo.main as AbsolutePath, keys } as never;
  const certified = (list: readonly RelativePath[], change: () => void = () => {}) => {
    const before = walkBefore(context, [REF]);
    change();
    return unchangedView(before, walkViews(context), REF, list);
  };
  return { root: repo.main, hashes, state, certified, now: () => walkViews(context)(REF, LISTED) };
}

it("a first walk's plain list is certified at the view it was walked at", () => {
  const { certified } = setUp();
  expect(certified(PLAIN)).toBeDefined();
});

it("a first walk's list naming a listing, or a path the cache did not hold, has no before view", () => {
  const { certified, now } = setUp();
  expect(now(), "the view after the walk exists").toBeDefined();
  expect(certified(LISTED)).toBeUndefined();
  expect(certified(["src/new.ts", ...PLAIN] as RelativePath[])).toBeUndefined();
});

it("a stored list's listing read before the walk certifies it while unchanged", () => {
  const { certified, root } = setUp(LISTED);
  expect(certified(LISTED)).toBeDefined();
  expect(
    certified(LISTED, () => writeFileSync(join(root, "data", "two.txt"), "x\n")),
  ).toBeUndefined();
  expect(certified(LISTED), "the new entry is read before the next walk").toBeDefined();
});

it("an entry's kind changed during the walk certifies nothing (review 025-w18 B1)", () => {
  const { certified, root } = setUp(LISTED);
  mkdirSync(join(root, "data", "item"));
  const change = () => {
    rmdirSync(join(root, "data", "item"));
    writeFileSync(join(root, "data", "item"), "x\n");
  };
  expect(certified(LISTED, change)).toBeUndefined();
});

it("a hash, an environment or an install that moved during the walk certifies nothing", () => {
  const { certified, hashes, state } = setUp();
  expect(certified(PLAIN, () => hashes.set("src/a.ts", "h-a2"))).toBeUndefined();
  expect(certified(PLAIN, () => (state.environment = "env-2"))).toBeUndefined();
  expect(certified(PLAIN, () => (state.installed = "fp-2"))).toBeUndefined();
  expect(certified(PLAIN), "settled again, certified").toBeDefined();
});

it("a list the walk returned that differs from the stored one is read from the before as a first walk's", () => {
  const { certified } = setUp(PLAIN);
  expect(certified(LISTED), "its listing was never read before").toBeUndefined();
});
