import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { describe, expect, it } from "vitest";
import { askRetry } from "../../src/core/retry/records.js";
import { keyingDeferred } from "../../src/core/scheduler/deferred-keying.js";
import { storePaths } from "../../src/core/store/paths.js";
import type { CheckGroup } from "../../src/core/types/check-groups.js";
import type { Scheduler } from "../../src/core/types/scheduler.js";
import { RUN_MISSING } from "../helpers/baseline.js";
import type { CatchUpRepo } from "./catch-up-fixture.js";
import { A, B, calls, dormantSide, keyedBefore } from "./dormant-fixture.js";

/*
 * Spec 026 D14.5 as amended 2026-11-30 (row 026-61): a CI import is not a
 * wake. Its results are adopted at the next pass that keys the worktree, and
 * only a retry request queued in the store that may run now wakes a dormant
 * remote; `squeal retry` still does. Before the repair the import's retry
 * request woke the remote about 200 ms after each import. The same holds
 * under D1 (a policy with no test group at `edit` or `pause`, no remote).
 */

/** Removes the results at `key`, as a worktree that never ran the file there holds it. */
function forget(repo: CatchUpRepo, key: string): void {
  const db = new DatabaseSync(storePaths(join(repo.main, ".git")).database);
  try {
    db.prepare("DELETE FROM results WHERE key = ?").run(key);
  } finally {
    db.close();
  }
}

/** A keyed worktree whose results at A's key are gone, then CI's import of them. */
async function keyedWithoutA() {
  const before = await keyedBefore();
  const imported = before.store.results.byKey(before.row.key, 0);
  expect(imported.length).toBeGreaterThan(0);
  forget(before.repo, before.row.key as string);
  const ci = () =>
    before.store.results.putMany(
      imported.map((r) => ({ ...r, provenance: { ...r.provenance, worktreeId: "ci" } })),
    );
  return { ...before, ci };
}

/** What the daemon does after a CI import (`daemon.ts` `#imported`). */
async function imported(side: { readonly scheduler: Scheduler }): Promise<void> {
  await side.scheduler.requestImports([], ["import-1"]);
  await side.scheduler.requestImportRetries();
}

describe("a CI import beside a dormant remote (spec 026 D14.5, row 026-61)", {
  timeout: 60_000,
}, () => {
  it("wakes nothing; the next wake adopts the imported results with no run", async () => {
    const { repo, ci } = await keyedWithoutA();
    const { side, counts, remote } = await dormantSide({ repo });
    expect(remote.wakes(), "nothing owed at start").toBe(0);

    ci();
    await imported(side);
    await side.rest();
    expect(remote.wakes(), "the import wakes nothing").toBe(0);
    expect(calls(counts), "no runner call").toEqual({});

    // The first wake's catch-up keys A at the key CI's results are at: adopted, not run.
    await side.scheduler.readers?.(["src/core.ts"]);
    await expect.poll(() => side.current(A) && side.current(B), { timeout: 20_000 }).toBe(true);
    expect(remote.wakes()).toBe(1);
    expect(counts.get("run") ?? 0, "A's imported results stand").toBe(0);
  });

  it("a retry request queued in the store beside the import still wakes", async () => {
    const { repo, store, worktreeId, row, ci } = await keyedWithoutA();
    const { side, remote } = await dormantSide({ repo });
    ci();
    askRetry(store, {
      testFile: row.testFile,
      key: row.key as never,
      session: "s",
      reason: "environment",
      at: Date.now(),
      worktreeId,
    });
    await imported(side);
    await side.rest();
    expect(remote.wakes()).toBe(1);
  });

  it("squeal retry still wakes", async () => {
    const { repo } = await keyedWithoutA();
    const { side, remote } = await dormantSide({ repo });
    await side.scheduler.requestRetries();
    await side.rest();
    expect(remote.wakes()).toBe(1);
  });
});

describe("a CI import under a policy that defers the keying (spec 026 D1.2)", {
  timeout: 60_000,
}, () => {
  const MANUAL: CheckGroup = { name: "unit", runner: "vitest", at: "manual" };

  it("opens no runner", async () => {
    const { repo, ci } = await keyedWithoutA();
    const { side, counts, policy } = await dormantSide({
      repo,
      policy: { ...RUN_MISSING, checks: [MANUAL] },
      dormant: false,
    });
    expect(keyingDeferred(policy), "no test group at edit or pause").toBe(true);
    expect(calls(counts), "a deferred start").toEqual({});
    ci();
    await imported(side);
    await side.rest();
    expect(calls(counts), "the import opens no runner").toEqual({});
  });
});
