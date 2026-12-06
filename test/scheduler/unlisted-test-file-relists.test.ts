import { describe, expect, it } from "vitest";
import type { InvalidatedPath } from "../../src/core/types/runner.js";
import { SLOW } from "./cleanup.js";
import { createRepo, openRepoStore } from "./repo.js";
import { type Harness, openHarness } from "./vitest-harness.js";

/*
 * Row 011-493 (gh-161, `research/issue-161-live.md`): on 0.1.759 the listing
 * the runner answered after the revision that added
 * `use-swipe-to-close.test.tsx` lacked it, and the scheduler listed again
 * only after an add, a delete, a recreate or a failed listing. An edit of the
 * missed file never asked the runner again, so it stayed out for 12
 * revisions. 011 C4 (amended 2026-12-06), case 1: a change the listing lacks
 * lists again.
 *
 * The miss is made as the findings' first hypothesis has it: the add's
 * invalidation never reaches the Vitest instance, so its cached listing
 * answers without the file.
 *
 * Fixture `barrel`: `test/barrel.test.ts` imports `src/index.ts`.
 */

const ADDED = "test/added.test.ts";
const BODY = 'import { it } from "vitest";\n\nit("is added", () => {});\n';

function listed(h: Harness, path: string): boolean {
  return h.store.testFileKeys.list(h.worktreeId).some((row) => row.testFile.path === path);
}

describe("011-493: an included test file one listing missed", SLOW, () => {
  it("is listed at the next change to it, and not at a change to another file", async () => {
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

    // A change to a file no test glob matches lists nothing.
    const before = lists;
    h.write("src/strings.ts", "export const upper = (s: string) => s.toUpperCase() + '';\n");
    await h.batch("src/strings.ts");
    await h.quiet();
    expect({ lists: lists - before, listed: listed(h, ADDED) }).toEqual({
      lists: 0,
      listed: false,
    });

    h.write(ADDED, `${BODY}\nit("is edited", () => {});\n`);
    await h.batch(ADDED);
    await h.quiet();
    expect({ lists: lists - before, listed: listed(h, ADDED) }).toEqual({
      lists: 1,
      listed: true,
    });
    expect(h.runsOf(ADDED).length).toBeGreaterThan(0);
  });
});
