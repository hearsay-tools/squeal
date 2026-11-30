import { execFileSync } from "node:child_process";
import { appendFileSync, mkdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { describe, expect, it } from "vitest";
import { RunnerGate } from "../../src/core/scheduler/runner-gate.js";
import type { CheckGroup } from "../../src/core/types/check-groups.js";
import { DEFAULT_POLICY, type Policy } from "../../src/core/types/policy.js";
import {
  type CatchUpFile,
  type CatchUpRepo,
  catchUpRepo,
  catchUpSide,
} from "./catch-up-fixture.js";
import { groupPolicy } from "./group-lanes-fixture.js";

/*
 * Spec 026 D14.4 as amended 2026-11-30 (row 026-62): a dormant worktree
 * that already lists its tests is still woken by a new code or test file,
 * a new path a node:test `include` glob names, and an edited setup or
 * environment file; a docs file and an edit to an existing code file
 * outside every closure leave it dormant. The same holds for paths dirty
 * at start.
 */

const A = "test/a.test.ts";
const FILES: readonly CatchUpFile[] = [{ path: A, ms: 10, imports: ["src/core.ts"] }];
const UNIT: CheckGroup = { name: "unit", runner: "vitest", at: "edit" };
/** The catch-up runner's environment file: a setup file the keys read. */
const SETUP = "config.json";
const UNREAD = "src/unread.ts";

interface SideOptions {
  readonly repo?: CatchUpRepo;
  readonly dormant?: boolean;
  readonly dirty?: string;
  /** Review 0.1.679 N2: `git add` the dirty path, so `git status` reads it `A`, not `??`. */
  readonly staged?: boolean;
  readonly policy?: Partial<Policy>;
}

async function side(options: SideOptions = {}) {
  const repo = options.repo ?? catchUpRepo(FILES, ["docs/foo.md", UNREAD]);
  if (options.dirty !== undefined) {
    mkdirSync(dirname(join(repo.main, options.dirty)), { recursive: true });
    appendFileSync(join(repo.main, options.dirty), "// dirty\n");
    if (options.staged === true) execFileSync("git", ["-C", repo.main, "add", options.dirty]);
  }
  const policy: Policy = {
    ...DEFAULT_POLICY,
    ...groupPolicy({ checks: [UNIT] }),
    ...options.policy,
  };
  const gate = new RunnerGate(() => policy);
  let wakes = 0;
  let woken = false;
  const dormancy = {
    dormant: () => !woken,
    wake: () => {
      if (woken) return;
      woken = true;
      wakes++;
    },
  };
  if (options.dormant !== false) gate.attachRemote({ dormancy });
  const s = catchUpSide(repo, repo.main, {
    files: FILES,
    hostSlots: 4,
    policy,
    scheduler: { runnerGate: gate },
  });
  await s.scheduler.start();
  await s.rest();
  return { side: s, repo, wakes: () => wakes };
}

/** A worktree an earlier daemon listed and ran in full; that daemon closed. */
async function listedBefore(): Promise<CatchUpRepo> {
  const first = await side({ dormant: false });
  await first.side.scheduler.requestFullSuite();
  await expect.poll(() => first.side.current(A), { timeout: 20_000 }).toBe(true);
  await first.side.rest();
  await first.side.scheduler.close();
  return first.repo;
}

const INCLUDE: Partial<Policy> = {
  nodeTest: [{ name: "n", argv: [], env: {}, cwd: "pkg", include: ["checks/*.txt"] }],
};

describe("a dormant worktree with a stored listing (spec 026 D14.4, row 026-62)", {
  timeout: 60_000,
}, () => {
  it.each([
    ["a new source file", "src/x.ts", undefined],
    ["a new test file", "test/x.test.ts", undefined],
    ["a new path an include glob names", "pkg/checks/new.txt", INCLUDE],
    ["an edited setup file", SETUP, undefined],
  ])("%s wakes it", async (_, path, policy) => {
    const repo = await listedBefore();
    const dormant = await side({ repo, ...(policy ? { policy } : {}) });
    expect(dormant.wakes(), "dormant at start").toBe(0);
    mkdirSync(dirname(join(repo.main, path)), { recursive: true });
    await dormant.side.edit("watch", path);
    await dormant.side.rest();
    expect(dormant.wakes()).toBe(1);
  });

  it.each([
    ["a new docs file", "docs/new.md"],
    ["an edited docs file", "docs/foo.md"],
    ["an edited code file outside every closure", UNREAD],
  ])("%s leaves it dormant", async (_, path) => {
    const repo = await listedBefore();
    const dormant = await side({ repo });
    await dormant.side.edit("watch", path);
    await dormant.side.rest();
    expect(dormant.wakes()).toBe(0);
  });

  it.each<[string, string, number, Partial<Policy> | undefined, boolean]>([
    ["a new source file", "src/x.ts", 1, undefined, false],
    ["a new test file", "test/x.test.ts", 1, undefined, false],
    ["an edited setup file", SETUP, 1, undefined, false],
    ["a new docs file", "docs/new.md", 0, undefined, false],
    ["an edited code file outside every closure", UNREAD, 0, undefined, false],
    // Review 0.1.679 N2: the include-glob test at start, untracked and staged.
    ["a new path an include glob names", "pkg/checks/new.txt", 1, INCLUDE, false],
    ["a staged new path an include glob names", "pkg/checks/new.txt", 1, INCLUDE, true],
    ["a staged new source file", "src/x.ts", 1, undefined, true],
    ["a staged new docs file", "docs/new.md", 0, undefined, true],
  ])("dirty at start, %s (%s) wakes it %i times", async (_, path, wakes, policy, staged) => {
    const repo = await listedBefore();
    const dormant = await side({ repo, dirty: path, staged, ...(policy ? { policy } : {}) });
    await dormant.side.rest();
    expect(dormant.wakes()).toBe(wakes);
  });
});
