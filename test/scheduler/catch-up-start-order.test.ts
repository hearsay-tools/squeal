import { describe, expect, it } from "vitest";
import { DEFAULT_POLICY } from "../../src/core/types/policy.js";
import { git } from "../hash/git-repo.js";
import { RUN_MISSING } from "../helpers/baseline.js";
import { type CatchUpFile, catchUpRepo, catchUpSide, sources } from "./catch-up-fixture.js";
import { calls, dormantSide } from "./dormant-fixture.js";
import { groupPolicy } from "./group-lanes-fixture.js";

/*
 * Review wave-152 B2 (row 011-492, 011 C4 step 4 as amended): catch-up runs
 * its edited and direct readers before the transitive ones at a start too.
 * A successor's baseline knew the catch-up files only as a group: the
 * handover gave no direct class, and a large revision at the baseline asked
 * the runner nothing, so six 100 ms transitive readers ran before six 5 s
 * direct ones. The class is asked for owed work only: a lookup-only start
 * queues no other miss for it.
 */

const TWELVE = sources(12);
const DIRECT: CatchUpFile[] = TWELVE.slice(0, 6).map((source, i) => ({
  path: `test/d${i}.test.ts`,
  ms: 5_000,
  imports: [source],
}));
const TRANSITIVE: CatchUpFile[] = TWELVE.slice(6).map((source, i) => ({
  path: `test/t${i}.test.ts`,
  ms: 100,
  imports: [],
  through: [source],
}));
/** A file no catch-up revision reaches: its key moves while no daemon runs, and no one owes it. */
const UNOWED: CatchUpFile = { path: "test/u.test.ts", ms: 10, imports: ["src/u.ts"] };
const FILES = [...DIRECT, ...TRANSITIVE];
const LETTERS = ["d", "d", "d", "d", "d", "d", "t", "t", "t", "t", "t", "t"];

const letter = (path: string) => path.slice("test/".length, "test/".length + 1);

describe("catch-up's direct readers first at a start (review wave-152 B2)", {
  timeout: 120_000,
}, () => {
  it("a handed-over catch-up runs its direct readers before shorter transitive ones", async () => {
    const files = [...FILES, UNOWED];
    const repo = catchUpRepo(files);
    const options = { files, hostSlots: 4, backlogTierSize: 4, clock: "virtual" } as const;
    const first = catchUpSide(repo, repo.main, { ...options, policy: RUN_MISSING });
    await first.scheduler.start();
    await first.quiet();
    expect(files.every((f) => first.current(f.path))).toBe(true);
    first.runner.hold();
    await first.edit("watch", ...TWELVE);
    await first.scheduler.close({ cancel: true });
    // The unowed file's source moves too, while no daemon runs.
    first.touch("src/u.ts");
    git(repo.main, ["commit", "-qam", "catch-up sources"]);

    const next = catchUpSide(repo, repo.main, options);
    await next.scheduler.start();
    await next.quiet();
    const order = next.runner.runs.flatMap((run) => run.files.map((f) => letter(f.path)));
    expect(order, "direct first, then transitive; the unowed miss stays").toEqual(LETTERS);
    expect(FILES.every((f) => next.current(f.path))).toBe(true);
    expect(next.current(UNOWED.path), "lookup-only queues no unowed miss").toBe(false);
  });

  it("a large live revision a dormant remote saw runs its direct readers first at the wake", async () => {
    const repo = catchUpRepo(FILES);
    const keyed = await dormantSide({ dormant: false, repo, files: FILES });
    await keyed.side.scheduler.requestFullSuite();
    await expect
      .poll(() => FILES.every((f) => keyed.side.current(f.path)), { timeout: 20_000 })
      .toBe(true);
    await keyed.side.rest();
    await keyed.side.scheduler.close();

    const policy = { ...groupPolicy({}), baseline: DEFAULT_POLICY.baseline };
    const { side, runner, counts, remote } = await dormantSide({
      repo,
      files: FILES,
      policy,
    });
    expect(calls(counts), "dormant at start").toEqual({});
    await side.edit("watch", ...TWELVE);
    await side.rest();
    expect(remote.wakes(), "the edit wakes it").toBe(1);
    await side.quiet();
    await expect
      .poll(() => FILES.every((f) => side.current(f.path)), { timeout: 30_000 })
      .toBe(true);
    const order = runner.runs.flatMap((run) => run.files.map((f) => letter(f.path)));
    expect(order).toEqual(LETTERS);
  });
});
