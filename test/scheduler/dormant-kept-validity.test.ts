import { appendFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { readHeader } from "../../src/core/state/header.js";
import { buildSnapshot } from "../../src/core/status/snapshot.js";
import type { AbsolutePath } from "../../src/core/types/common.js";
import type { Store } from "../../src/core/types/store.js";
import { git } from "../hash/git-repo.js";
import type { CatchUpRepo } from "./catch-up-fixture.js";
import { A, B, calls, dormantSide, keyedBefore } from "./dormant-fixture.js";

/*
 * Review wave-152 B1 (row 011-491, vision principle 2, 011 C4): a dormant
 * start keeps the files a predecessor left pending, but never the key it
 * computed them at. This start read no environment, so no stored result is
 * current for it: a kept file reads pending, never current, through any
 * number of unwoken starts and an edit while dormant. Before the repair the
 * kept row carried the old key, and an old failure read as a current one.
 */

function readsOf(store: Store, repo: CatchUpRepo, worktreeId: string) {
  const snapshot = buildSnapshot(store, repo.main as AbsolutePath, Date.now());
  const header = readHeader(store, worktreeId);
  const rows = Object.fromEntries(
    store.testFileKeys.list(worktreeId).map((row) => [row.testFile.path, row]),
  );
  return { snapshot, header, rows };
}

/** No file reads current, both are owed, and no row holds a key this start did not compute. */
function expectOwedNotCurrent(store: Store, repo: CatchUpRepo, worktreeId: string, at: string) {
  const { snapshot, header, rows } = readsOf(store, repo, worktreeId);
  expect(snapshot.knownFailureCounts?.current, `${at}: no current known failure`).toBe(0);
  expect(snapshot.knownFailureCounts?.pending, `${at}: A's old failure is owed`).toBe(1);
  expect(header.counts.current, `${at}: no check current`).toBe(0);
  expect(header.testFileCounts?.current, `${at}: no file current`).toBe(0);
  expect(header.testFileCounts?.pending, `${at}: both files owed`).toBe(2);
  for (const path of [A, B]) {
    expect(rows[path]?.key ?? null, `${at}: ${path} keeps no old key`).toBeNull();
    expect(rows[path]?.pending, `${at}: ${path} stays owed`).toBe("queued");
  }
}

describe("a kept predecessor row through dormant starts (review wave-152 B1)", {
  timeout: 60_000,
}, () => {
  it("never reads an old pass or an old failure as current, and the wake runs both", async () => {
    // A fails and B passes at the predecessor's keys; both rows are left queued, as a kill leaves
    // an interrupted rerun at the same key.
    const { repo, store, worktreeId } = await keyedBefore({ failing: [A] });
    const rows = store.testFileKeys.list(worktreeId);
    store.testFileKeys.upsertMany(rows.map((row) => ({ ...row, pending: "queued" as const })));
    // A source edit while no daemon runs: the result at A's old key no longer describes A.
    appendFileSync(join(repo.main, "src/core.ts"), "// edited while no daemon ran\n");
    git(repo.main, ["commit", "-qam", "core while no daemon ran"]);

    const unwoken = await dormantSide({ repo, unbound: true });
    expect(unwoken.gate.remoteDormant(), "no pool bound: still dormant").toBe(true);
    expect(calls(unwoken.counts), "no runner call").toEqual({});
    expectOwedNotCurrent(store, repo, worktreeId, "first unwoken start");

    // An edit the dormant daemon sees: still no key, still owed.
    unwoken.side.touch("src/other.ts");
    await unwoken.side.edit("watch", "src/other.ts");
    await unwoken.side.rest();
    expect(calls(unwoken.counts), "the edit's wake binds no pool").toEqual({});
    expectOwedNotCurrent(store, repo, worktreeId, "edit while dormant");
    await unwoken.side.scheduler.close();

    const again = await dormantSide({ repo, unbound: true });
    expect(calls(again.counts), "no runner call").toEqual({});
    expectOwedNotCurrent(store, repo, worktreeId, "second unwoken start");
    await again.side.scheduler.close();

    const { side, remote, runner } = await dormantSide({ repo });
    expect(remote.wakes(), "the kept files wake it at start").toBe(1);
    await expect.poll(() => side.current(A) && side.current(B), { timeout: 20_000 }).toBe(true);
    await side.rest();
    const ran = runner.runs.flatMap((run) => run.files.map((file) => file.path));
    expect(new Set(ran), "both owed files ran at this start's keys").toEqual(new Set([A, B]));
    const { snapshot } = readsOf(store, repo, worktreeId);
    expect(snapshot.knownFailureCounts).toEqual({ current: 0, pending: 0, stale: 0 });
  });
});
