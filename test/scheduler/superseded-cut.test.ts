import { describe, expect, it } from "vitest";
import { testFileId } from "../../src/core/keys/reverse-index.js";
import { demote } from "../../src/core/scheduler/edit-cut.js";
import type { Ledger } from "../../src/core/scheduler/ledger.js";
import { Priority, RunQueue } from "../../src/core/scheduler/queue.js";
import type { RevisionNumber } from "../../src/core/types/common.js";
import type { TestFileRef } from "../../src/core/types/keys.js";
import type { CatchUpFile, CatchUpSide } from "./catch-up-fixture.js";
import { holdRunnerPart } from "./catch-up-quiet-fixture.js";
import { pathsOf, split, started, transitive } from "./edit-cut-fixture.js";
import { idleAfterQuiet } from "./quiet-clock.js";

/*
 * Row 011-496 (spec 011 C4 step 4, row 011-396): a runner part that stands
 * for several revisions (`supersede`) makes catch-up of what each of them
 * queued as an edit's work and does not keep, not only of what its newest
 * did. A revision that arrived while it ran keeps its own edit's work.
 *
 * Revision 0 edits `src/c.ts`; its runner part waits while revision 1 edits
 * `src/a.ts`, which 200 files reach through `src/hub.ts`, and revision 2
 * edits `src/b.ts`, which 100 of them reach too. Revision 2's runner part
 * supersedes revision 1's queued one.
 */

const A = "src/a.ts";
const B = "src/b.ts";
const C = "src/c.ts";
const D = "src/d.ts";
const OWN_A: CatchUpFile = { path: "src/a.test.ts", ms: 900, imports: [A] };
const OWN_B: CatchUpFile = { path: "src/b.test.ts", ms: 900, imports: [B] };
const OWN_C: CatchUpFile = { path: "src/c.test.ts", ms: 900, imports: [C] };
/** Reach `src/a.ts` alone: revision 1's only. */
const FAR_A = transitive("ta", A, 100);
/** Reach both `src/a.ts` and `src/b.ts`: revisions 1 and 2's. */
const FAR_AB = transitive("tb", A, 100).map((f, i) => ({
  ...f,
  through: [A, B],
  // One of them imports `src/d.ts` too, its only importer.
  ...(i === 5 ? { imports: [...f.imports, D] } : {}),
}));
const FAR = [...FAR_A, ...FAR_AB];
const files = (): CatchUpFile[] => [OWN_A, OWN_B, OWN_C, ...FAR];

/** `count` test files `test/<name>NN.test.ts` importing nothing, not yet in the repository. */
const added = (name: string, count: number): CatchUpFile[] =>
  Array.from({ length: count }, (_, i) => ({
    path: `test/${name}${String(i).padStart(2, "0")}.test.ts`,
    ms: 100,
    imports: [],
  }));

/** Revision 0's runner part held; revisions 1 and 2 land meanwhile, then it goes on. */
async function superseded(
  side: CatchUpSide,
  r1: readonly string[],
  r2: readonly string[],
): Promise<ReturnType<typeof holdRunnerPart>> {
  const held = holdRunnerPart(side);
  await side.edit("watch", C);
  await held.entered;
  await side.edit("watch", ...r1);
  await side.edit("watch", ...r2);
  return held;
}

const farIn = (paths: readonly string[]) => {
  const far = new Set(pathsOf(FAR));
  return paths.filter((path) => far.has(path));
};

describe("a superseding runner part demotes every revision it covers (row 011-496)", {
  timeout: 120_000,
}, () => {
  it("runs the far importers of both revisions as catch-up, not in an edit's tiers", async () => {
    const { side } = await started(files());
    const before = side.runner.runs.length;
    const held = await superseded(side, [A], [B]);
    held.release();
    await idleAfterQuiet(side);
    const result = split(side.runner.runs, before);
    // Red before row 011-496: revision 1's mark kept all 200 recent, run in 50 tiers of 4.
    expect(farIn(result.editPaths).length).toBeLessThanOrEqual(8);
    expect(result.edits.every((run) => run.files.length <= 4)).toBe(true);
    expect(farIn(result.catchUpPaths).length).toBeGreaterThanOrEqual(FAR.length - 8);
    expect(result.catchUp.some((run) => run.files.length > 4)).toBe(true);
    expect(result.editPaths).toEqual(expect.arrayContaining(pathsOf([OWN_A, OWN_B])));
    for (const f of [OWN_A, OWN_B, OWN_C, ...FAR]) expect(side.current(f.path)).toBe(true);
  });

  it("keeps a revision that arrived while the superseding part ran an edit's work", async () => {
    const { side } = await started(files());
    const before = side.runner.runs.length;
    const first = await superseded(side, [A], [B]);
    // The superseding part held in turn, once revision 0's lets go.
    const second = holdRunnerPart(side);
    first.release();
    await second.entered;
    // Revision 3 edits `src/d.ts`, which one far file of revision 1 and 2's reach imports.
    const edited = FAR_AB[5] as CatchUpFile;
    await side.edit("watch", D);
    second.release();
    await idleAfterQuiet(side);
    const result = split(side.runner.runs, before);
    expect(result.editPaths).toContain(edited.path);
    expect(result.catchUpPaths).not.toContain(edited.path);
    expect(farIn(result.catchUpPaths).length).toBeGreaterThanOrEqual(FAR.length - 9);
    for (const f of [OWN_A, OWN_B, OWN_C, ...FAR]) expect(side.current(f.path)).toBe(true);
  });

  it("demotes every covered revision when the listing finds each catch-up", async () => {
    const all = files();
    const { side } = await started(all);
    const before = side.runner.runs.length;
    const more1 = added("added", 10);
    const more2 = added("extra", 10);
    // The runner lists them from the next listing on.
    all.push(...more1, ...more2);
    const held = await superseded(
      side,
      [A, ...more1.map((f) => f.path)],
      [B, ...more2.map((f) => f.path)],
    );
    held.release();
    await idleAfterQuiet(side);
    const result = split(side.runner.runs, before);
    // Red before row 011-496: revision 1's content part left its reach recent.
    expect(farIn(result.editPaths)).toEqual([]);
    expect(farIn(result.catchUpPaths)).toHaveLength(FAR.length);
    for (const f of [...more1, ...more2]) expect(side.current(f.path)).toBe(true);
  });

  it("demote leaves a file recent while a revision it was not given still marks it", () => {
    const queue = new RunQueue({ now: () => 1_000, isRunning: () => false });
    const ref = (name: string): TestFileRef => ({ project: "", path: `test/${name}.test.ts` });
    const r = (n: number) => n as RevisionNumber;
    const [older, both, newer, kept] = [ref("older"), ref("both"), ref("newer"), ref("kept")];
    queue.add(older, Priority.neverRun, false, true, false, r(1));
    for (const by of [1, 2]) queue.add(both, Priority.neverRun, false, true, false, r(by));
    // Revision 3's content part marked it while revisions 1 and 2's runner part ran.
    for (const by of [1, 3]) queue.add(newer, Priority.neverRun, false, true, false, r(by));
    queue.add(kept, Priority.neverRun, false, true, false, r(2));
    const refs = [older, both, newer, kept];
    const ledger = {
      files: new Map(refs.map((f) => [testFileId(f), { ref: f }])),
      queue,
    } as unknown as Ledger;
    demote(ledger, refs.map(testFileId), new Set([testFileId(kept)]), [r(1), r(2)]);
    // Red before row 011-496: only revision 2 was demoted, so `older` and `both` stayed recent.
    expect(refs.map((f) => queue.isRecent(f))).toEqual([false, false, true, true]);
  });
});
