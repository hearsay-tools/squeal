import { appendFileSync, mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import type { Policy } from "../../src/core/types/policy.js";
import { git } from "../hash/git-repo.js";
import { type CatchUpFile, type CatchUpSide, catchUpRepo } from "./catch-up-fixture.js";
import { calls, dormantSide, fakeListing, keyOf, listingOf, UNIT } from "./dormant-fixture.js";
import { groupPolicy } from "./group-lanes-fixture.js";

/*
 * Row 011-487 (spec 011 C3, amended 2026-12-05; moved from the R1 probe). The dormant start
 * (spec 026 D28.3, `dormantLookup`) of the main worktree A after a branch
 * worktree B walked `T` last. The real scheduler, store and keying; the
 * runner is the scheduler tests' fake (`CatchUpRunner`), whose closures are
 * the imports each side declares, so A and B can walk `T` differently. The
 * remote lane is `dormant-fixture.ts`'s fake, its wakes counted. `runnerCalls`
 * counts the scheduler's calls of the runner (`environment`, `closure`, `affected`, `run`, ...).
 *
 * 1. delete: B's `T` (its bytes changed) no longer imports `src/x.ts`.
 * 2. absent: A ran `T` while `src/x.ts` and `src/x.js` had no file (key K0
 *    over `T` alone); B has `src/x.js`, main later `src/x.ts`. B's list names
 *    a path absent in A, and the fake runner stores no walk, so the list is
 *    not proven: `T` stays unknown at the dormant start, and the wake's
 *    baseline walks it and runs it at A's own key.
 */

const T = "test/t.test.ts";
const X = "src/x.ts";
const LOOKUP_ONLY: Partial<Policy> = {
  ...groupPolicy({ checks: [UNIT] }),
  baseline: { onStart: "lookup-only" },
};

const file = (imports: readonly string[]): CatchUpFile[] => [{ path: T, ms: 10, imports }];

function view(
  label: string,
  side: CatchUpSide,
  extra: { counts: Map<string, number>; wakes: number },
) {
  const row = side.store.testFiles.get({ project: "", path: T });
  const v = {
    label,
    key: keyOf(side, T),
    list: row?.closure.paths ?? null,
    listWriter: row?.updatedBy === side.worktreeId ? "this worktree" : "other worktree",
    current: side.current(T),
    runnerCalls: calls(extra.counts),
    wakes: extra.wakes,
  };
  return v;
}

/** An earlier daemon of `root` with no remote lane, its imports `imports`, run in full. */
async function ranBefore(
  repo: ReturnType<typeof catchUpRepo>,
  root: string,
  imports: readonly string[],
) {
  const first = await dormantSide({ repo, root, dormant: false, files: file(imports) });
  await first.side.scheduler.requestFullSuite();
  await expect.poll(() => first.side.current(T), { timeout: 20_000 }).toBe(true);
  await first.side.rest();
  const key = keyOf(first.side, T);
  const list = first.side.store.testFiles.get({ project: "", path: T })?.closure.paths ?? [];
  await first.side.scheduler.close();
  return { key, list: [...list] };
}

/** A, dormant at main with a listing of its own files, imports `imports`. */
async function dormantA(repo: ReturnType<typeof catchUpRepo>, imports: readonly string[]) {
  const files = file(imports);
  const listing = fakeListing(() => listingOf(files));
  const a = await dormantSide({
    repo,
    root: repo.main,
    listing: listing.call,
    policy: LOOKUP_ONLY,
    files,
  });
  await a.side.scheduler.dormantListingSettled();
  await a.side.rest();
  return a;
}

describe("a dormant worktree keyed by another branch's closure list (row 011-487)", {
  timeout: 120_000,
}, () => {
  it("1. delete: A's dormant key over B's list misses, T stays unknown; the edit to src/x.ts wakes A and T runs", async () => {
    const repo = catchUpRepo(file([X]));
    await ranBefore(repo, repo.main, [X]);
    // B changes T's bytes and drops the import.
    appendFileSync(join(repo.other, T), "// B: no import of src/x.ts\n");
    git(repo.other, ["commit", "-qam", "B"]);
    const b = await ranBefore(repo, repo.other, []);
    expect(b.list).not.toContain(X);

    const a = await dormantA(repo, [X]);
    const start = view("dormant-delete: A after dormant start", a.side, {
      counts: a.counts,
      wakes: a.remote.wakes(),
    });
    await a.side.edit("watch", X);
    await a.side.rest();
    const edited = view("dormant-delete: A after editing src/x.ts", a.side, {
      counts: a.counts,
      wakes: a.remote.wakes(),
    });
    expect(start.current, "a miss at the borrowed key: unknown").toBe(false);
    expect(start.list).not.toContain(X);
    expect(edited.wakes).toBe(1);
    expect(edited.list).toContain(X);
    await expect.poll(() => a.side.current(T), { timeout: 20_000 }).toBe(true);
  });

  it("2. absent: B's list is not proven here, T stays unknown; the edit to src/x.ts wakes A and the baseline walks and runs T", async () => {
    const repo = catchUpRepo(file([]));
    // A ran T while neither src/x.ts nor src/x.js had a file: its list holds both, K0 covers T.
    const a0 = await ranBefore(repo, repo.main, [X, "src/x.js"]);
    // B adds src/x.js; its walk names it and not src/x.ts.
    mkdirSync(join(repo.other, "src"), { recursive: true });
    writeFileSync(join(repo.other, "src/x.js"), "export const x = 1;\n");
    git(repo.other, ["add", "-A"]);
    git(repo.other, ["commit", "-qm", "B: src/x.js"]);
    await ranBefore(repo, repo.other, ["src/x.js"]);
    // main gains src/x.ts while no daemon runs in A.
    mkdirSync(join(repo.main, "src"), { recursive: true });
    writeFileSync(join(repo.main, X), "export const x = 1;\n");
    git(repo.main, ["add", "-A"]);
    git(repo.main, ["commit", "-qm", "main: src/x.ts"]);

    const a = await dormantA(repo, [X]);
    const start = view("dormant-absent: A after dormant start", a.side, {
      counts: a.counts,
      wakes: a.remote.wakes(),
    });
    await a.side.edit("watch", X);
    await a.side.rest();
    const edited = view("dormant-absent: A after editing src/x.ts", a.side, {
      counts: a.counts,
      wakes: a.remote.wakes(),
    });
    expect(start.key, "the borrowed list is not trusted: unkeyed").toBeNull();
    expect(start.current, "unknown until the wake").toBe(false);
    expect(start.runnerCalls.closure ?? 0, "a dormant start calls no runner").toBe(0);
    expect(edited.wakes).toBe(1);
    expect(edited.runnerCalls.closure ?? 0, "the wake's baseline walks T").toBeGreaterThan(0);
    expect(edited.list).toContain(X);
    await expect.poll(() => a.side.current(T), { timeout: 20_000 }).toBe(true);
    expect(keyOf(a.side, T), "A's own key, not K0").not.toBe(a0.key);
  });

  it("2b. as 2 with an empty src/x.js directory in A: a directory is no file, so B's list is not proven (review 011-487-0.1.756 B1)", async () => {
    const repo = catchUpRepo(file([]));
    // A ran T while neither src/x.ts nor src/x.js had a file: its list holds both, K0 covers T.
    const a0 = await ranBefore(repo, repo.main, [X, "src/x.js"]);
    // B adds src/x.js; its walk names it and not src/x.ts.
    mkdirSync(join(repo.other, "src"), { recursive: true });
    writeFileSync(join(repo.other, "src/x.js"), "export const x = 1;\n");
    git(repo.other, ["add", "-A"]);
    git(repo.other, ["commit", "-qm", "B: src/x.js"]);
    await ranBefore(repo, repo.other, ["src/x.js"]);
    // main gains src/x.ts while no daemon runs in A.
    mkdirSync(join(repo.main, "src"), { recursive: true });
    writeFileSync(join(repo.main, X), "export const x = 1;\n");
    git(repo.main, ["add", "-A"]);
    git(repo.main, ["commit", "-qm", "main: src/x.ts"]);
    mkdirSync(join(repo.main, "src/x.js"), { recursive: true });

    const a = await dormantA(repo, [X]);
    const start = view("dormant-absent-dir: A after dormant start", a.side, {
      counts: a.counts,
      wakes: a.remote.wakes(),
    });
    await a.side.edit("watch", X);
    await a.side.rest();
    const edited = view("dormant-absent-dir: A after editing src/x.ts", a.side, {
      counts: a.counts,
      wakes: a.remote.wakes(),
    });
    expect(start.key, "the borrowed list is not trusted: unkeyed").toBeNull();
    expect(start.current, "unknown until the wake").toBe(false);
    expect(start.runnerCalls.closure ?? 0, "a dormant start calls no runner").toBe(0);
    expect(edited.wakes).toBe(1);
    expect(edited.runnerCalls.closure ?? 0, "the wake's baseline walks T").toBeGreaterThan(0);
    expect(edited.list).toContain(X);
    await expect.poll(() => a.side.current(T), { timeout: 20_000 }).toBe(true);
    expect(keyOf(a.side, T), "A's own key, not K0").not.toBe(a0.key);
  });
});
