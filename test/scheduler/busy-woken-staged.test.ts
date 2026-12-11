import { appendFileSync, mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { readDaemonNotes } from "../../src/core/notes.js";
import type { Policy } from "../../src/core/types/policy.js";
import { refusals, refuseTransactions, through } from "./busy-keying-fixture.js";
import { type CatchUpFile, type CatchUpRepo, catchUpRepo } from "./catch-up-fixture.js";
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
  UNIT,
} from "./dormant-fixture.js";
import { groupPolicy } from "./group-lanes-fixture.js";

/*
 * Row 011-498, review wave-158 C1: the retry boundaries a woken baseline's
 * ignored paths cross. A walk naming a gitignored file hashes it in
 * `trackUntracked`; a gitignored runtime file the last daemon here hashed
 * is staged at start and reconciled in `reconcileRuntime`, which keeps it
 * staged until its write lands. Each refused 3 times: the baseline ends
 * keyed with the runner called as without the refusals. And a dormant
 * commit refused after its own reconciliation moved the revision lands
 * with no drop.
 */

const GEN = "gen/data.json";
const NEW = "test/new.test.ts";
const OUT = "gen/out.ts";

const LOOKUP_ONLY: Partial<Policy> = {
  ...groupPolicy({ checks: [UNIT] }),
  baseline: { onStart: "lookup-only" },
};
/** B reads `GEN`, a gitignored runtime file. */
const STAGED: Partial<Policy> = {
  ...LOOKUP_ONLY,
  runtimeFiles: [{ project: "", tests: [B], paths: [GEN] }],
};
/** B's closure names `GEN`; the repository holds neither. */
const WITH_GEN: readonly CatchUpFile[] = FILES.map((file) =>
  file.path === B ? { ...file, imports: [...file.imports, GEN] } : file,
);

/** `gen/` ignored in every worktree of `repo`. */
function ignoreGen(repo: CatchUpRepo): void {
  mkdirSync(join(repo.main, ".git", "info"), { recursive: true });
  appendFileSync(join(repo.main, ".git", "info", "exclude"), "gen/\n");
}

function writeAt(root: string, path: string, text: string): void {
  mkdirSync(join(root, "gen"), { recursive: true });
  writeFileSync(join(root, path), text);
}

/**
 * A dormant worktree beside a keyed one, whose runner lists `NEW` too, no
 * other worktree's list of it stored, its closure naming the ignored `OUT`.
 */
async function walksIgnored() {
  const repo = catchUpRepo(
    [...FILES, { path: NEW, ms: 10, imports: ["src/core.ts"] }],
    ["docs/foo.md"],
  );
  ignoreGen(repo);
  const before = await keyedBefore({ repo });
  writeAt(repo.other, OUT, "export const out = 1;\n");
  return dormantSide({
    repo: before.repo,
    root: repo.other,
    files: [...FILES, { path: NEW, ms: 10, imports: ["src/core.ts", OUT] }],
    policy: LOOKUP_ONLY,
    busy: true,
  });
}

/**
 * A worktree whose last daemon hashed the ignored runtime file `GEN` (B's
 * closure names it), with `GEN`'s bytes changed since, then a dormant start
 * there, which stages it.
 */
async function stagedRuntime(listing?: ReturnType<typeof fakeListing>) {
  const repo = catchUpRepo(FILES, ["docs/foo.md"]);
  ignoreGen(repo);
  writeAt(repo.main, GEN, '{"v":1}\n');
  const seed = await dormantSide({
    dormant: false,
    repo,
    root: repo.main,
    files: WITH_GEN,
    policy: STAGED,
  });
  await seed.side.scheduler.requestFullSuite();
  await expect
    .poll(() => seed.side.current(A) && seed.side.current(B), { timeout: 20_000 })
    .toBe(true);
  await seed.side.rest();
  await seed.side.scheduler.close();
  writeAt(repo.main, GEN, '{"v":2}\n');
  const log: string[] = [];
  const made = await dormantSide({
    repo,
    root: repo.main,
    files: WITH_GEN,
    policy: STAGED,
    busy: true,
    log: (line) => log.push(line),
    ...(listing === undefined ? {} : { listing: listing.call }),
  });
  return { ...made, log };
}

/** `made`'s worktree woken by a code edit, with the writes `when` names refused `times` times. */
async function woken(
  made: Awaited<ReturnType<typeof dormantSide>>,
  when: (stack: string | undefined) => boolean,
  times: number,
) {
  const plan = refusals(times);
  const restore = refuseTransactions(made.side.store, plan, when);
  try {
    await made.side.edit("watch", "src/core.ts");
    await expect.poll(() => made.remote.wakes(), { timeout: 20_000 }).toBe(1);
    await made.side.rest();
  } finally {
    restore();
  }
  return plan;
}

describe("a woken baseline's ignored paths on a busy store (row 011-498, review C1)", {
  timeout: 90_000,
}, () => {
  it("a walk's ignored path, `trackUntracked` refused: keyed, no extra runner call", async () => {
    const when = through("trackUntracked", "scheduler/keying.ts");
    const control = await walksIgnored();
    await woken(control, when, 0);
    const refused = await walksIgnored();
    const plan = await woken(refused, when, 3);
    expect(plan.refused(), "the write was refused").toBe(3);
    expect(keyOf(refused.side, NEW), "NEW walked and keyed").not.toBeNull();
    expect(keyOf(refused.side, A)).not.toBeNull();
    expect(keyOf(refused.side, B)).not.toBeNull();
    expect(calls(refused.counts)).toEqual(calls(control.counts));
  });

  it("a staged runtime file, `reconcileRuntime` refused: keyed, no extra runner call", async () => {
    const when = through("reconcileRuntime", "scheduler/keying.ts");
    const control = await stagedRuntime();
    await woken(control, when, 0);
    const refused = await stagedRuntime();
    const plan = await woken(refused, when, 3);
    expect(plan.refused(), "the write was refused").toBe(3);
    expect(keyOf(refused.side, A)).not.toBeNull();
    expect(keyOf(refused.side, B), "B keyed at GEN's new bytes").not.toBeNull();
    expect(keyOf(refused.side, B)).toBe(keyOf(control.side, B));
    expect(calls(refused.counts)).toEqual(calls(control.counts));
  });

  it("a dormant commit refused after its own reconciliation moved the revision: applied, no drop", async () => {
    const listing = fakeListing(() => listingOf(WITH_GEN), true);
    const { side, log, counts } = await stagedRuntime(listing);
    const latest = side.store.revisions.latest(side.worktreeId)?.number ?? 0;
    const plan = refusals(3);
    const restore = refuseTransactions(
      side.store,
      plan,
      (stack) =>
        through("commitInSlices", "scheduler/ledger.ts")(stack) &&
        through("dormantLookup", "scheduler/bootstrap.ts")(stack),
    );
    try {
      listing.release();
      await side.scheduler.dormantListingSettled();
      await side.rest();
    } finally {
      restore();
    }
    expect(plan.refused(), "the commit was refused").toBe(3);
    expect(
      side.store.revisions.latest(side.worktreeId)?.number,
      "the reconciliation stored GEN's bytes as a revision",
    ).toBeGreaterThan(latest);
    expect(log.filter((line) => line.startsWith("dormant listing dropped"))).toEqual([]);
    const notes = readDaemonNotes(side.store, side.worktreeId).map((note) => note.text);
    expect(notes.filter((text) => text.includes("could not apply"))).toEqual([]);
    expect(keyOf(side, A), "A keyed").not.toBeNull();
    expect(side.current(A), "A's stored pass adopted").toBe(true);
    expect(calls(counts), "no runner call").toEqual({});
  });
});
