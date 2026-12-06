import { writeFileSync } from "node:fs";
import { join } from "node:path";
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

/** A harness whose listing missed `ADDED`, and the count of listings from there on. */
async function missed(): Promise<{ h: Harness; lists: () => number }> {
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

/** The distinct outcomes of the checks of `path`: its file and its tests. */
function outcomes(h: Harness, path: string): string[] {
  const states = h.store.knownStates.list(h.worktreeId).filter((s) => s.check.testPath === path);
  return [...new Set(states.map((s) => s.outcome))];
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

describe("011-493: a named request for an included test file one listing missed", SLOW, () => {
  it("a named wait lists it once per revision, and the file then has its own result", async () => {
    const { h, lists } = await missed();
    const readers = h.scheduler.readers;
    if (readers === undefined) throw new Error("the scheduler answers no named wait");

    await readers.call(h.scheduler, [ADDED, "src/strings.ts"], "wait");
    expect({ lists: lists(), listed: listed(h, ADDED) }).toEqual({ lists: 1, listed: true });
    await h.quiet();
    expect(outcomes(h, ADDED)).toEqual(["pass"]);

    // Listed now, and a source some test reads is no test file: neither asks again.
    await readers.call(h.scheduler, [ADDED, "src/strings.ts"], "wait");
    expect(lists()).toBe(1);
  });

  it("a snapshot read sends nothing; a wait sends the path once per revision", async () => {
    const { h, lists } = await missed();
    const readers = h.scheduler.readers;
    if (readers === undefined) throw new Error("the scheduler answers no named wait");
    // A runner that cannot tell: its listing keeps missing the file, and it never asks again.
    let touches = 0;
    h.runner.invalidate = async (paths: readonly InvalidatedPath[]) => {
      touches += paths.filter((p) => p.path === ADDED && p.kind === "touch").length;
      return { recreatedProjects: [] };
    };

    await readers.call(h.scheduler, [ADDED], "snapshot");
    expect(touches).toBe(0);
    await readers.call(h.scheduler, [ADDED], "wait");
    await readers.call(h.scheduler, [ADDED], "wait");
    expect({ touches, lists: lists(), listed: listed(h, ADDED) }).toEqual({
      touches: 1,
      lists: 0,
      listed: false,
    });

    // A new revision may send it once more.
    h.write("src/strings.ts", "export const upper = (s: string) => s.toUpperCase() + '';\n");
    await h.batch("src/strings.ts");
    await h.quiet();
    await readers.call(h.scheduler, [ADDED], "wait");
    expect(touches).toBe(2);
  });

  it("squeal run tests <path> lists it before it selects, and selects it", async () => {
    const { h, lists } = await missed();

    const request = await h.scheduler.requestGroupPaths?.("tests", [ADDED]);
    expect({
      lists: lists(),
      selected: request?.narrow.selected.map((f) => f.path),
      unmatched: request?.narrow.unmatched,
    }).toEqual({ lists: 1, selected: [ADDED], unmatched: [] });
    await h.quiet();
    expect(outcomes(h, ADDED)).toEqual(["pass"]);
  });

  it("a file the globs exclude lists nothing on a named wait or a narrow run", async () => {
    const repo = createRepo("barrel");
    writeFileSync(
      join(repo.main, "vitest.config.ts"),
      'import { defineConfig } from "vitest/config";\n\nexport default defineConfig({\n  test: { include: ["test/**/*.test.ts"], exclude: ["test/skipped/**"], testTimeout: 60_000 },\n});\n',
    );
    const store = openRepoStore(repo.commonDir);
    const h = await openHarness(repo.main, store, repo.commonDir, { tierSize: 1 });
    await h.scheduler.start();
    await h.quiet();
    const EXCLUDED = "test/skipped/excluded.test.ts";
    h.write(EXCLUDED, BODY);
    await h.batch(EXCLUDED);
    await h.quiet();
    let lists = 0;
    const testFiles = h.runner.testFiles.bind(h.runner);
    h.runner.testFiles = () => {
      lists++;
      return testFiles();
    };
    const readers = h.scheduler.readers;
    if (readers === undefined) throw new Error("the scheduler answers no named wait");

    await readers.call(h.scheduler, [EXCLUDED], "wait");
    const request = await h.scheduler.requestGroupPaths?.("tests", [EXCLUDED]);

    expect({
      lists,
      listed: listed(h, EXCLUDED),
      selected: request?.narrow.selected.length,
      unmatched: request?.narrow.unmatched,
    }).toEqual({ lists: 0, listed: false, selected: 0, unmatched: [EXCLUDED] });
  });
});
