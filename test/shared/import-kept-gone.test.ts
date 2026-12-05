import { createHash } from "node:crypto";
import { realpathSync, utimesSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { setImmediate as tick } from "node:timers/promises";
import { describe, expect, it } from "vitest";
import { KEY_FORMAT_VERSION } from "../../src/core/keys/key-format.js";
import { listImports } from "../../src/core/store/imports.js";
import { storePathsOf } from "../../src/core/store/store.js";
import { exportResults } from "../../src/core/store/transfer.js";
import { encodeBundle } from "../../src/core/store/transfer-bundle.js";
import {
  isKept,
  KEPT_EXPORTS,
  keepExport,
  keptExport,
} from "../../src/core/store/transfer-kept.js";
import { importRekeys } from "../../src/core/store/transfer-rekeys.js";
import type { TestFileRef } from "../../src/core/types/keys.js";
import type { Store } from "../../src/core/types/store.js";
import { claimRepo, fileName, side } from "../scheduler/claims-fixture.js";
import { COUNT, daemonOf, environmentWith, importedPasses } from "./daemon-kit.js";
import { publish, scratch } from "./reader-kit.js";
import { cloneOf, git } from "./remote.js";

/*
 * Review 0.1.754 B2 (row 018-79, spec 018 D11 and D14 as amended
 * 2026-12-05): a worktree re-keys its held import from the export kept
 * beside it. The kept exports are the newest `KEPT_EXPORTS`, so a ninth
 * one prunes the oldest, and a kept file can be damaged. A worktree whose
 * own import has no whole kept export took that import as served, held no
 * import to re-key, and never re-keyed a file whose list later became
 * complete. Now it fetches that export again, keeps it, and re-keys.
 */

const SLOW = { timeout: 60_000 } as const;
/** CI's resolved config, and the developer's: `watch` differs within D10, so the import re-keys. */
const CI = environmentWith('{"pool":"threads","watch":false}');
const DEV = environmentWith('{"pool":"threads","watch":true}');
/** Each test file declares `fixtures/**`; a short list lacks `READ`. */
const READ = "fixtures/read.md";
const INPUTS = { inputs: ["fixtures/**"] };
const FILES: TestFileRef[] = Array.from({ length: COUNT }, (_, i) => ({
  project: "",
  path: fileName(i),
}));

/** CI's run at C, whose files each declare `READ`, its export published: C. */
async function publishedRun(remote: string): Promise<string> {
  const { main: root } = claimRepo(COUNT, {
    [READ]: "read\n",
    "squeal.config.json": JSON.stringify(INPUTS),
  });
  const ci = side(root, { count: COUNT, policy: INPUTS });
  ci.runner.environment = CI;
  await ci.scheduler.start();
  await ci.scheduler.requestFullSuite();
  await ci.quiet();
  const commit = git(root, ["rev-parse", "HEAD"]);
  const { bundle } = exportResults(ci.store, ci.worktreeId, {
    squealVersion: "0.0.0-test",
    keyFormat: KEY_FORMAT_VERSION,
    commit,
    dirty: false,
    createdAt: 1_762_000_000_000,
    source: { kind: "local" },
  });
  expect(bundle.testFiles.map((f) => f.closure?.paths)).toEqual(FILES.map((f) => [READ, f.path]));
  git(root, ["remote", "add", "origin", remote]);
  git(root, ["push", "-q", "origin", "main"]);
  await publish(root, commit, encodeBundle(bundle));
  return commit;
}

/**
 * CI's export of C published, and a clone at C whose daemon imported it
 * while its lists lacked `READ`, which every exported run read: each file
 * refused for this worktree's list. `complete()` gives the daemon's lists
 * their whole content from then on. The daemon still runs.
 */
async function refusedForAShortList() {
  const s = scratch();
  const commit = await publishedRun(s.remote);
  const a = realpathSync(cloneOf(s, "main"));
  const x = await daemonOf(a, DEV, INPUTS);
  let short = true;
  const own = (ref: TestFileRef) => x.d.scheduler.keyIndex()?.closure(ref)?.paths;
  const first = x.reader({
    closure: (ref) => (short ? own(ref)?.filter((path) => path !== READ) : own(ref)),
  });
  await first.run();
  await x.settled(first);
  expect(first.commits()).toEqual([commit]);
  expect(importedPasses(x.d)).toBe(0);
  expect(importRekeys(x.d.store, x.d.worktreeId).map((r) => r.refused)).toEqual(
    FILES.map(() => "list"),
  );
  const [record] = listImports(x.d.store);
  const fileHash = record?.fileHash as string;
  expect(isKept(x.d.store, fileHash)).toBe(true);
  const complete = () => {
    short = false;
  };
  /** Points the clone's remote nowhere: a reader that lists or fetches notes it. */
  const offline = () => git(a, ["remote", "set-url", "origin", join(s.dir, "absent.git")]);
  return { a, x, first, fileHash, complete, offline };
}

/** Eight newer exports kept, as other imports keep them: the ninth prunes `fileHash`'s. */
function evicted(store: Store, fileHash: string): void {
  const folder = join(storePathsOf(store)?.dir as string, "exports");
  const past = new Date(Date.now() - 60_000);
  utimesSync(join(folder, fileHash), past, past);
  for (let i = 0; i < KEPT_EXPORTS; i++) {
    const bytes = Buffer.from(`another export ${i}`);
    expect(keepExport(store, createHash("sha256").update(bytes).digest("hex"), bytes)).toBeNull();
  }
  expect(isKept(store, fileHash)).toBe(false);
}

/** The kept file of `fileHash` with other bytes. */
function damaged(store: Store, fileHash: string): void {
  writeFileSync(join(storePathsOf(store)?.dir as string, "exports", fileHash), "cut short");
  expect(keptExport(store, fileHash)).toBeNull();
}

/** Stops the daemon, then starts it again over the same worktree: a restart. */
async function restarted(a: string, x: Awaited<ReturnType<typeof daemonOf>>) {
  x.d.stopBeat();
  await x.d.scheduler.close();
  return daemonOf(a, DEV, INPUTS);
}

describe(
  "an own import whose kept export is gone is fetched again (review 0.1.754 B2)",
  SLOW,
  () => {
    for (const [what, lose] of [
      ["pruned by a ninth export", evicted],
      ["damaged", damaged],
    ] as const) {
      it(`re-keys from C after a restart with a complete list, its kept export ${what}`, async () => {
        const { a, x, first, fileHash } = await refusedForAShortList();
        first.reader.close();
        lose(x.d.store, fileHash);
        const y = await restarted(a, x);
        const later = y.reader();
        await later.run();
        await y.settled(later);
        expect(later.notes).toEqual([]);
        expect(importedPasses(y.d)).toBe(COUNT);
        expect(y.d.runner.runs).toEqual([]);
        expect(keptExport(y.d.store, fileHash)).not.toBeNull();
        expect(importRekeys(y.d.store, y.d.worktreeId).map((r) => r.refused)).toEqual(
          FILES.map(() => null),
        );
      });
    }

    it("fetches again when a list changes after the kept export went, while the daemon runs", async () => {
      const { x, first, fileHash, complete } = await refusedForAShortList();
      evicted(x.d.store, fileHash);
      complete();
      first.reader.listsChanged(FILES);
      await tick();
      await x.settled(first);
      expect(first.notes).toEqual([]);
      expect(importedPasses(x.d)).toBe(COUNT);
      expect(x.d.runner.runs).toEqual([]);
      expect(keptExport(x.d.store, fileHash)).not.toBeNull();
    });

    it("offline, notes the missed fetch once and lists no more on later list changes", async () => {
      const { a, x, first, fileHash, offline } = await refusedForAShortList();
      first.reader.close();
      evicted(x.d.store, fileHash);
      offline();
      const y = await restarted(a, x);
      const later = y.reader();
      await later.run();
      await y.settled(later);
      expect(later.notes).toHaveLength(1);
      expect(later.notes[0]).toContain("could not list refs/squeal");
      later.reader.listsChanged(FILES);
      await tick();
      await later.run();
      await y.settled(later);
      expect(later.notes).toHaveLength(1);
      expect(importedPasses(y.d)).toBe(0);
    });
  },
);
