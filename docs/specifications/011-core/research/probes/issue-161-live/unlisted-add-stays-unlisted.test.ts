// Throwaway probe for row 011-493 (research/issue-161-live.md). Not product code.
// Moves to test/scheduler/ once a fix lands: drop the `../../../../../../` prefix.
import { describe, expect, it } from "vitest";
import { SLOW } from "../../../../../../test/scheduler/cleanup.js";
import { createRepo, openRepoStore } from "../../../../../../test/scheduler/repo.js";
import { type Harness, openHarness } from "../../../../../../test/scheduler/vitest-harness.js";

/*
 * The live 0.1.759 case (cezar worktree 4b7450710ac28641, 2026-12-05): the
 * listing the runner answered after the revision that added
 * `use-swipe-to-close.test.tsx` lacked it (planning on the remote, cause
 * ranked in the findings). This probe takes that one stale answer as given
 * and shows what keeps the file out afterwards: the scheduler lists again
 * only after an add, a delete, a recreate or a failed listing
 * (`fetchRunnerPart`, `lists`). An edit of the missed file itself, and an
 * edit of any other file, never ask the runner again, though the runner now
 * lists it. Live: edited at 19:57:53Z, the remote reconnected fresh at
 * 19:58Z, and no run through revision 15 named it.
 *
 * Fixture `barrel`: `test/barrel.test.ts` imports `src/index.ts`.
 */

const ADDED = "test/added.test.ts";
const BODY = 'import { it } from "vitest";\n\nit("is added", () => {});\n';

function listed(h: Harness, path: string): boolean {
  return h.store.testFileKeys.list(h.worktreeId).some((row) => row.testFile.path === path);
}

describe("probe 011-493: an included test file one listing missed", SLOW, () => {
  it("is listed again once the runner lists it, at the next edit of that file", async () => {
    const repo = createRepo("barrel");
    const store = openRepoStore(repo.commonDir);
    const h = await openHarness(repo.main, store, repo.commonDir, { tierSize: 1 });
    await h.scheduler.start();
    await h.quiet();

    // The stand-in for the remote host's answer that lacked the added file.
    let missing = true;
    let lists = 0;
    const testFiles = h.runner.testFiles;
    h.runner.testFiles = async () => {
      lists++;
      const files = await testFiles();
      return missing ? files.filter((f) => f.path !== ADDED) : files;
    };

    h.write(ADDED, BODY);
    await h.batch(ADDED);
    await h.quiet();
    expect(listed(h, ADDED)).toBe(false); // precondition: the miss, as at revision 3
    const afterAdd = lists;

    // The runner would list it now (a fresh remote host, or a dropped cache).
    missing = false;

    h.write("src/strings.ts", "export const upper = (s: string) => s.toUpperCase() + '';\n");
    await h.batch("src/strings.ts");
    await h.quiet();
    h.write(ADDED, `${BODY}\nit("is edited", () => {});\n`);
    await h.batch(ADDED);
    await h.quiet();

    // On 0.1.760 neither edit lists again (`lists` stays at `afterAdd`), so the file stays out.
    expect({ listsAfterAdd: lists - afterAdd, listed: listed(h, ADDED) }).toEqual({
      listsAfterAdd: expect.any(Number),
      listed: true,
    });
    expect(lists).toBeGreaterThan(afterAdd);
  });
});
