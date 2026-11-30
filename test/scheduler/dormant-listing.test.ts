import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { describe, expect, it } from "vitest";
import { askRetry } from "../../src/core/retry/records.js";
import { readRefined } from "../../src/core/scheduler/refined.js";
import { storePaths } from "../../src/core/store/paths.js";
import type { TestFileRef } from "../../src/core/types/keys.js";
import type { Policy } from "../../src/core/types/policy.js";
import { RUN_MISSING } from "../helpers/baseline.js";
import {
  type CatchUpFile,
  type CatchUpRepo,
  type CatchUpSide,
  catchUpRepo,
} from "./catch-up-fixture.js";
import {
  A,
  B,
  calls,
  dormantSide,
  FILES,
  fakeListing,
  keyedBefore,
  keyOf,
  listingOf,
  pendingOf,
  UNIT,
} from "./dormant-fixture.js";
import { groupPolicy } from "./group-lanes-fixture.js";

/*
 * Spec 026 D28 (row 026-67): after a clean dormant start the scheduler
 * calls the daemon's listing with no lock held, then applies it in one lock
 * turn: the listed files keyed from stored closures, and every stored result
 * current for this content adopted, with no runner call of its own and no
 * wake. The baseline stays owed, nothing runs while the remote is dormant,
 * and the wake hint wakes it on what re-keys a listed file.
 */

/** The SQL rows of `table` in the repository's store that match `where`. */
function count(repo: CatchUpRepo, sql: string, ...args: string[]): number {
  const db = new DatabaseSync(storePaths(join(repo.main, ".git")).database);
  try {
    const row = db.prepare(sql).get(...args) as { n: number };
    return row.n;
  } finally {
    db.close();
  }
}

/** Removes the results at `key`, as a key no worktree ran. */
function forget(repo: CatchUpRepo, key: string): void {
  const db = new DatabaseSync(storePaths(join(repo.main, ".git")).database);
  try {
    db.prepare("DELETE FROM results WHERE key = ?").run(key);
  } finally {
    db.close();
  }
}

/** The fixture's policy (`groupPolicy`, run-missing) at the default `baseline.onStart`. */
const LOOKUP_ONLY: Partial<Policy> = {
  ...groupPolicy({ checks: [UNIT] }),
  baseline: { onStart: "lookup-only" },
};

/** A retry asked in the store for `testFile` at its key in the side's worktree. */
function askRetryAt(side: CatchUpSide, testFile: TestFileRef): void {
  const key = keyOf(side, testFile.path);
  expect(key, "listed and keyed").not.toBeNull();
  askRetry(side.store, {
    testFile,
    key: key as never,
    session: "s",
    reason: "environment",
    at: Date.now(),
    worktreeId: side.worktreeId,
  });
}

/**
 * A worktree beside one an earlier daemon keyed, started dormant with a
 * listing, under `LOOKUP_ONLY` unless `policy` is given.
 */
async function listedBeside(
  options: {
    readonly failing?: readonly string[];
    readonly forget?: boolean;
    readonly policy?: Partial<Policy>;
    readonly files?: readonly CatchUpFile[];
    readonly repo?: CatchUpRepo;
    readonly unbound?: boolean;
  } = {},
) {
  const before = await keyedBefore({
    ...(options.repo === undefined ? {} : { repo: options.repo }),
    ...(options.failing === undefined ? {} : { failing: options.failing }),
  });
  if (options.forget === true) forget(before.repo, before.row.key as string);
  const listing = fakeListing(() => listingOf(options.files ?? FILES));
  const dormant = await dormantSide({
    repo: before.repo,
    root: before.repo.other,
    listing: listing.call,
    policy: options.policy ?? LOOKUP_ONLY,
    ...(options.unbound === undefined ? {} : { unbound: options.unbound }),
    ...(options.files === undefined ? {} : { files: options.files }),
  });
  await dormant.side.scheduler.dormantListingSettled();
  await dormant.side.rest();
  return { ...dormant, listing, before };
}

describe("the dormant listing applied (spec 026 D28.3)", { timeout: 60_000 }, () => {
  it("adopts stored results with no runner call and no wake; nothing queued, no checkpoint", async () => {
    const { side, counts, remote, listing, repo } = await listedBeside();
    expect(listing.calls(), "listed once").toBe(1);
    expect(calls(counts), "no runner call of the scheduler's own").toEqual({});
    expect(remote.wakes(), "no wake").toBe(0);
    expect(side.current(A) && side.current(B), "stored results adopted").toBe(true);
    expect(pendingOf(side), "nothing queued").toEqual([]);
    const checkpoints = "SELECT count(*) AS n FROM checkpoints WHERE worktree_id = ?";
    expect(count(repo, checkpoints, side.worktreeId), "no checkpoint").toBe(0);
    const latest = side.store.revisions.latest(side.worktreeId)?.number ?? 0;
    expect(readRefined(side.store, side.worktreeId), "refined at the ledger's revision").toBe(
      latest,
    );
  });

  it("leaves a runtime-selected file and a file with no stored closure unknown", async () => {
    const C = "test/c.test.ts";
    const files: CatchUpFile[] = [...FILES, { path: C, ms: 10, imports: ["src/core.ts"] }];
    const repo = catchUpRepo(files, ["docs/foo.md", "data.json"]);
    const policy: Partial<Policy> = {
      ...LOOKUP_ONLY,
      runtimeFiles: [{ project: "", tests: [B], paths: ["data.json"] }],
    };
    // The earlier daemon listed A and B only, so C has no stored closure.
    const { side, counts } = await listedBeside({ repo, files, policy });
    expect(calls(counts)).toEqual({});
    expect(side.current(A), "A adopted").toBe(true);
    expect(keyOf(side, B), "runtime-selected: no key").toBeNull();
    expect(keyOf(side, C), "no stored closure: no key").toBeNull();
    expect(side.current(B) || side.current(C)).toBe(false);
  });

  it("a held inherited failure wakes the remote at once (D28.4)", async () => {
    const { remote, runner } = await listedBeside({ failing: [A] });
    expect(remote.wakes(), "an unconfirmed failure is owed work").toBe(1);
    await expect.poll(() => runner.runsOf(A).length, { timeout: 20_000 }).toBe(1);
  });

  it("a miss wakes under lookup-then-run-missing and not under lookup-only (D28.4)", async () => {
    const quiet = await listedBeside({ forget: true });
    expect(quiet.remote.wakes(), "lookup-only: a miss is no owed work").toBe(0);
    expect(quiet.side.current(A), "A missed").toBe(false);
    expect(quiet.side.current(B), "B adopted").toBe(true);

    const missing = await listedBeside({
      forget: true,
      policy: { ...groupPolicy({ checks: [UNIT] }), ...RUN_MISSING },
    });
    expect(missing.remote.wakes(), "run-missing: the miss is owed").toBe(1);
  });

  it("a retry an interval pass takes wakes the remote (D14.3)", async () => {
    const { side, remote, before } = await listedBeside({ forget: true });
    askRetryAt(side, before.row.testFile);
    await side.edit("interval");
    await side.rest();
    expect(remote.wakes(), "a retry is owed work").toBe(1);
  });

  it("runs no tier while listed and dormant, a stack bound to no pool with a retry queued (D28.5)", async () => {
    const { side, counts, remote, before, runner } = await listedBeside({
      forget: true,
      unbound: true,
    });
    const mark = side.calls.mark();
    askRetryAt(side, before.row.testFile);
    await side.edit("interval");
    await side.rest();
    expect(remote.wakes(), "the wake found no pool free").toBe(1);
    expect(pendingOf(side), "the retry is queued").toEqual([A]);
    expect(side.calls.mark(), "no call into the scheduler's runner, a tier's run included").toBe(
      mark,
    );
    expect(runner.runs.length, "no tier ran").toBe(0);
    expect(calls(counts), "no runner call").toEqual({});
  });
});

describe("what wakes a listed dormant worktree (spec 026 D28.5, D14.4)", {
  timeout: 60_000,
}, () => {
  it.each([
    ["a listed test file", A, 1],
    ["a closure path", "src/core.ts", 1],
    ["a setup file", "config.json", 1],
    ["a new code file", "src/new.ts", 1],
    ["a docs file", "docs/foo.md", 0],
  ])("an edit to %s (%s) wakes it %i times", async (_, path, wakes) => {
    const { side, remote } = await listedBeside();
    expect(side.current(A), "listed and adopted").toBe(true);
    await side.edit("watch", path);
    await side.rest();
    expect(remote.wakes()).toBe(wakes);
  });

  it("the wake's baseline runs in full and confirms the adopted results with no run", async () => {
    const { side, counts, remote, runner } = await listedBeside();
    await side.scheduler.readers?.(["src/core.ts"]);
    await side.rest();
    expect(remote.wakes()).toBe(1);
    expect(counts.get("environment"), "the real environments read").toBeGreaterThan(0);
    expect(counts.get("testFiles"), "listed by the runner").toBeGreaterThan(0);
    await expect.poll(() => side.current(A) && side.current(B), { timeout: 20_000 }).toBe(true);
    expect(runner.runs.length, "the adopted results stand").toBe(0);
  });
});
