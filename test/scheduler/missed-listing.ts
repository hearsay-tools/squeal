import { expect } from "vitest";
import type { InvalidatedPath } from "../../src/core/types/runner.js";
import { createRepo, openRepoStore } from "./repo.js";
import { type Harness, openHarness } from "./vitest-harness.js";

/*
 * Row 011-493: a harness whose listing missed an added test file, as on
 * 0.1.759 live (`research/issue-161-live.md`): the add's invalidation never
 * reaches the Vitest instance, so its cached listing answers without it.
 * Fixture `barrel`: `test/barrel.test.ts` imports `src/index.ts`.
 */

export const ADDED = "test/added.test.ts";
export const BODY = 'import { it } from "vitest";\n\nit("is added", () => {});\n';

export function listed(h: Harness, path: string): boolean {
  return h.store.testFileKeys.list(h.worktreeId).some((row) => row.testFile.path === path);
}

/** A harness whose listing missed `ADDED`, and the count of listings from there on. */
export async function missed(): Promise<{ h: Harness; lists: () => number }> {
  const repo = createRepo("barrel");
  const store = openRepoStore(repo.commonDir);
  const h = await openHarness(repo.main, store, repo.commonDir, { tierSize: 1 });
  await h.scheduler.start();
  await h.quiet();
  let dropAdd = true;
  let lists = 0;
  const invalidate = h.runner.invalidate.bind(h.runner);
  h.runner.invalidate = (paths: readonly InvalidatedPath[]) =>
    invalidate(dropAdd ? paths.filter((p) => p.path !== ADDED) : paths);
  const testFiles = h.runner.testFiles.bind(h.runner);
  h.runner.testFiles = () => {
    lists++;
    return testFiles();
  };
  h.write(ADDED, BODY);
  await h.batch(ADDED);
  await h.quiet();
  expect(listed(h, ADDED)).toBe(false); // the miss, as at revision 3 live
  dropAdd = false;
  const from = lists;
  return { h, lists: () => lists - from };
}
