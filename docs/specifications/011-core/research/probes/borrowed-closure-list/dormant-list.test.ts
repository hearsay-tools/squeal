import { appendFileSync, mkdirSync, writeFileSync } from "node:fs";
import { cpus, loadavg } from "node:os";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import type { Policy } from "../../../../../../src/core/types/policy.js";
import { git } from "../../../../../../test/hash/git-repo.js";
import {
  type CatchUpFile,
  type CatchUpSide,
  catchUpRepo,
} from "../../../../../../test/scheduler/catch-up-fixture.js";
import {
  calls,
  dormantSide,
  fakeListing,
  keyOf,
  listingOf,
  UNIT,
} from "../../../../../../test/scheduler/dormant-fixture.js";
import { groupPolicy } from "../../../../../../test/scheduler/group-lanes-fixture.js";

/*
 * Row 011-487, wave 149 R1 (throwaway research probe). The dormant start
 * (spec 026 D28.3, `dormantLookup`) of the main worktree A after a branch
 * worktree B walked `T` last. The real scheduler, store and keying; the
 * runner is the scheduler tests' fake (`CatchUpRunner`), whose closures are
 * the imports each side declares, so A and B can walk `T` differently. The
 * remote lane is `dormant-fixture.ts`'s fake, its wakes counted. `runnerCalls`
 * counts the scheduler's calls of the runner (`environment`, `closure`, `affected`, `run`, ...).
 *
 * 1. delete: B's `T` (its bytes changed) no longer imports `src/x.ts`.
 * 2. absent: A ran `T` while `src/x.ts` and `src/x.js` had no file (key K0
 *    over `T` alone); B has `src/x.js`, main later `src/x.ts`.
 */

const T = "test/t.test.ts";
const X = "src/x.ts";
const LOOKUP_ONLY: Partial<Policy> = {
  ...groupPolicy({ checks: [UNIT] }),
  baseline: { onStart: "lookup-only" },
};
const EVIDENCE = join(import.meta.dirname, "evidence-dormant.jsonl");
const record = (value: Record<string, unknown>) =>
  appendFileSync(EVIDENCE, `${JSON.stringify({ at: new Date().toISOString(), ...value })}\n`);

const file = (imports: readonly string[]): CatchUpFile[] => [{ path: T, ms: 10, imports }];

function loadGate(name: string): void {
  const load = loadavg()[0] ?? 0;
  record({ case: name, phase: "load", load, cpus: cpus().length });
  if (load > cpus().length) throw new Error(`load ${load} above ${cpus().length} CPUs`);
}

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
  record(v);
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
  const a = await dormantSide({ repo, root: repo.main, listing: listing.call, policy: LOOKUP_ONLY, files });
  await a.side.scheduler.dormantListingSettled();
  await a.side.rest();
  return a;
}

describe("a dormant worktree keyed by another branch's closure list (row 011-487)", {
  timeout: 120_000,
}, () => {
  it("1. delete: A's dormant key over B's list misses, T stays unknown; the edit to src/x.ts wakes A and T runs", async () => {
    loadGate("dormant-delete");
    const repo = catchUpRepo(file([X]));
    const own = await ranBefore(repo, repo.main, [X]);
    // B changes T's bytes and drops the import.
    appendFileSync(join(repo.other, T), "// B: no import of src/x.ts\n");
    git(repo.other, ["commit", "-qam", "B"]);
    const b = await ranBefore(repo, repo.other, []);
    record({ case: "dormant-delete", own, b });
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
    view("dormant-delete: A once T is current again", a.side, {
      counts: a.counts,
      wakes: a.remote.wakes(),
    });
  });

  it("2. absent: A's dormant key over B's list is K0, T current; the edit to src/x.ts wakes A but nothing walks or runs T", async () => {
    loadGate("dormant-absent");
    const repo = catchUpRepo(file([]));
    // A ran T while neither src/x.ts nor src/x.js had a file: its list holds both, K0 covers T.
    const a0 = await ranBefore(repo, repo.main, [X, "src/x.js"]);
    // B adds src/x.js; its walk names it and not src/x.ts.
    mkdirSync(join(repo.other, "src"), { recursive: true });
    writeFileSync(join(repo.other, "src/x.js"), "export const x = 1;\n");
    git(repo.other, ["add", "-A"]);
    git(repo.other, ["commit", "-qm", "B: src/x.js"]);
    const b = await ranBefore(repo, repo.other, ["src/x.js"]);
    // main gains src/x.ts while no daemon runs in A.
    mkdirSync(join(repo.main, "src"), { recursive: true });
    writeFileSync(join(repo.main, X), "export const x = 1;\n");
    git(repo.main, ["add", "-A"]);
    git(repo.main, ["commit", "-qm", "main: src/x.ts"]);
    record({ case: "dormant-absent", a0, b });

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
    expect(start.key).toBe(a0.key);
    expect(start.current).toBe(true);
    expect(edited.wakes).toBe(1);
    expect(edited.key, "still K0").toBe(a0.key);
    expect(edited.current).toBe(true);
    expect(edited.runnerCalls.run ?? 0, "no run").toBe(0);
    expect(edited.runnerCalls.closure ?? 0, "no walk of T").toBe(0);
  });
});
