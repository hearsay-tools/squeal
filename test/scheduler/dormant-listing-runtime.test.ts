import { mkdirSync, mkdtempSync, readFileSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { describe, expect, it, onTestFinished } from "vitest";
import { createFsHasher } from "../../src/core/hash/hasher.js";
import {
  type AppliedRuntimeFiles,
  runtimeFilesMetaKey,
} from "../../src/core/keys/runtime-applied.js";
import { statCandidates } from "../../src/core/revision/reconcile.js";
import { runtimeFilesLines, runtimeFilesStatus } from "../../src/core/status/runtime-files.js";
import { storePaths } from "../../src/core/store/paths.js";
import type { Policy, RuntimeFileRule } from "../../src/core/types/policy.js";
import type { ResultRecord } from "../../src/core/types/store-records.js";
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
  keyOf,
  listingOf,
  UNIT,
} from "./dormant-fixture.js";
import { groupPolicy } from "./group-lanes-fixture.js";

/*
 * Spec 026 D28.3 as amended 2026-12-03 (row 026-101): a dormant lookup keys
 * a runtime-selected file with a stored closure tentatively and keeps the
 * key only where it finds a stored result. B reads the runtime file
 * `data.json`; A is selected by no rule.
 */

const DATA = "data.json";
const rule = (paths: readonly string[] = [DATA]): RuntimeFileRule => ({
  project: "",
  tests: [B],
  paths: [...paths],
});
const policyOf = (rules: readonly RuntimeFileRule[] = [rule()]): Partial<Policy> => ({
  ...groupPolicy({ checks: [UNIT] }),
  baseline: { onStart: "lookup-only" },
  runtimeFiles: rules,
});

interface Options {
  /** The policy of the daemon that keyed the worktree first; absent, `policyOf()`. */
  readonly before?: Partial<Policy>;
  /** The dormant daemon's; absent, `policyOf()`. */
  readonly after?: Partial<Policy>;
  readonly files?: readonly CatchUpFile[];
  readonly failing?: readonly string[];
  /** Removes the stored results at B's key, as a key no worktree ran. */
  readonly forget?: boolean;
  /** Deletes the runtime file in the dormant worktree before its daemon starts. */
  readonly missing?: boolean;
  /** Review 0.1.755 B1: a stack whose wake binds no pool, so a wake leaves the worktree dormant. */
  readonly unbound?: boolean;
  /** Review 0.1.755 B1: the store holds `DATA` as B's observed entry before the dormant start. */
  readonly observedAtStart?: boolean;
  /** Row 018-80: calls `meanwhile` while the listing is held, then lets it answer. */
  readonly meanwhile?: (side: CatchUpSide, results: readonly ResultRecord[]) => Promise<void>;
}

/** The B key and the keys an earlier daemon under `before` stored, then a dormant listed worktree beside. */
async function listed(options: Options = {}) {
  const files = options.files ?? FILES;
  const repo = catchUpRepo(files, [DATA]);
  const first = await dormantSide({
    dormant: false,
    repo,
    files,
    policy: options.before ?? policyOf(),
  });
  for (const path of options.failing ?? []) first.runner.failing.add(path);
  await first.side.scheduler.requestFullSuite();
  await expect
    .poll(() => first.side.current(A) && first.side.current(B), { timeout: 20_000 })
    .toBe(true);
  await first.side.rest();
  const stored = keyOf(first.side, B);
  expect(stored, "the earlier daemon keyed B").not.toBeNull();
  const results = first.side.store.results.byKey(stored as never, 0);
  await first.side.scheduler.close();
  if (options.forget === true) forget(repo, stored as string);
  if (options.missing === true) rmSync(join(repo.other, DATA));
  if (options.observedAtStart === true) observeData(first.side.store);
  const listing = fakeListing(() => listingOf(files), options.meanwhile !== undefined);
  const dormant = await dormantSide({
    repo,
    root: repo.other,
    files,
    listing: listing.call,
    policy: options.after ?? policyOf(),
    ...(options.unbound === true ? { unbound: true } : {}),
  });
  if (options.meanwhile !== undefined) {
    await options.meanwhile(dormant.side, results);
    listing.release();
  }
  await dormant.side.scheduler.dormantListingSettled();
  await dormant.side.rest();
  return { ...dormant, stored, repo, results };
}

/** CI's observed entry for B: `DATA`, an applied runtime file, whose bytes key nothing. */
function observeData(store: CatchUpSide["store"]): void {
  store.meta.set("observed.", JSON.stringify({ [B]: [DATA] }));
}

function forget(repo: CatchUpRepo, key: string): void {
  const db = new DatabaseSync(storePaths(join(repo.main, ".git")).database);
  try {
    db.prepare("DELETE FROM results WHERE key = ?").run(key);
  } finally {
    db.close();
  }
}

/** The runtime applications the side's last commit wrote. */
function applied(side: CatchUpSide): AppliedRuntimeFiles {
  const raw = side.store.meta.get(runtimeFilesMetaKey(side.worktreeId));
  if (raw === null) throw new Error("no runtime applications written");
  return JSON.parse(raw) as AppliedRuntimeFiles;
}

const readerOf = (side: CatchUpSide) =>
  applied(side).readers.find((reader) => reader.testFile.path === B);

/** A watch batch reporting `path`, then the side at rest. */
async function edited(side: CatchUpSide, path: string): Promise<void> {
  await side.scheduler.handleBatch({
    trigger: "watch",
    paths: await statCandidates([path], createFsHasher(side.root, "sha1")),
  });
  await side.rest();
}

describe("a dormant lookup over runtime-selected files (spec 026 D28.3, row 026-101)", {
  timeout: 60_000,
}, () => {
  it("adopts a stored result at the tentative key: current, no run, the key published", async () => {
    const { side, counts, remote, stored, runner } = await listed();
    expect(calls(counts), "no runner call of the scheduler's own").toEqual({});
    expect(remote.wakes(), "no wake").toBe(0);
    expect(runner.runs, "nothing ran").toEqual([]);
    expect(side.current(B), "B adopted").toBe(true);
    expect(keyOf(side, B), "the key the verified walk stored under").toBe(stored);
    expect(readerOf(side)).toEqual({
      testFile: { project: "", path: B },
      key: stored,
      paths: [DATA],
      conflicts: [],
      verified: false,
    });
  });

  it("leaves a miss unknown, with no key published and none in the runtime applications", async () => {
    const { side, remote } = await listed({ forget: true });
    expect(side.current(B)).toBe(false);
    expect(keyOf(side, B)).toBeNull();
    expect(readerOf(side)?.key).toBeNull();
    expect(remote.wakes(), "a miss is no owed work under lookup-only").toBe(0);
    expect(side.current(A), "A adopted as before").toBe(true);
  });

  it("misses when the rule's paths changed since the stored result", async () => {
    const { side } = await listed({ after: policyOf([rule([DATA, "more.json"])]) });
    expect(side.current(B)).toBe(false);
    expect(keyOf(side, B)).toBeNull();
    expect(readerOf(side)?.key).toBeNull();
  });

  it("leaves a file whose stored closure holds the runtime file unkeyed, a conflict", async () => {
    // The earlier daemon had no rule: B's stored closure names data.json as an import.
    const files = [FILES[0] as CatchUpFile, { path: B, ms: 10, imports: ["src/other.ts", DATA] }];
    const { side } = await listed({ files, before: policyOf([]) });
    expect(side.current(B)).toBe(false);
    expect(keyOf(side, B)).toBeNull();
    expect(readerOf(side)).toMatchObject({
      key: null,
      paths: [],
      conflicts: [{ path: DATA, reason: "runner import, snapshot or unresolved candidate" }],
    });
  });

  it("wakes the remote on a held inherited failure at the tentative key (D28.4)", async () => {
    const { remote, runner, side } = await listed({ failing: [B] });
    expect(remote.wakes(), "an unconfirmed failure is owed work").toBe(1);
    await expect.poll(() => runner.runsOf(B).length, { timeout: 20_000 }).toBe(1);
    await side.rest();
  });

  it("the woken baseline walks the adopted file and its application reads verified", async () => {
    const { side, counts, remote, stored } = await listed();
    expect(side.current(B), "B adopted while dormant").toBe(true);
    expect(keyOf(side, B)).toBe(stored);
    expect(readerOf(side)?.verified).toBe(false);
    await side.scheduler.requestFullSuite();
    await expect.poll(() => remote.wakes(), { timeout: 20_000 }).toBe(1);
    await expect.poll(() => readerOf(side)?.verified, { timeout: 20_000 }).toBe(true);
    await side.rest();
    expect(counts.get("closure") ?? 0, "B's closure walked").toBeGreaterThan(0);
    expect(readerOf(side)).toMatchObject({ key: stored, paths: [DATA], conflicts: [] });
  });

  it("status --full while dormant says the adopted file's classification is unverified", async () => {
    const { side, stored } = await listed();
    expect(side.current(B), "B adopted while dormant").toBe(true);
    expect(readerOf(side)?.key).toBe(stored);
    const config = mkdtempSync(join(tmpdir(), "sq-dormant-runtime-config-"));
    onTestFinished(() => rmSync(config, { recursive: true, force: true }));
    writeFileSync(join(config, "squeal.config.json"), JSON.stringify({ runtimeFiles: [rule()] }));
    const status = runtimeFilesStatus(side.store, side.worktreeId, config);
    expect(status?.pending).toBe(true);
    const lines = runtimeFilesLines(status);
    expect(lines).toContain("Runtime files: pending policy; classification is unverified");
    expect(lines.some((line) => line.startsWith(`Runtime file: ${DATA}`))).toBe(false);
  });

  it("unkeys an adopted file when its runtime file becomes a directory (review 0.1.742 B1)", async () => {
    const { side, remote, stored, counts } = await listed();
    expect(side.current(B), "B adopted while dormant").toBe(true);
    expect(keyOf(side, B)).toBe(stored);
    rmSync(join(side.root, DATA));
    mkdirSync(join(side.root, DATA));
    await edited(side, DATA);
    expect(side.current(B), "no exclusion holds for a directory").toBe(false);
    expect(keyOf(side, B)).toBeNull();
    expect(readerOf(side)).toEqual({
      testFile: { project: "", path: B },
      key: null,
      paths: [],
      conflicts: [{ path: DATA, reason: "directory" }],
      verified: false,
    });
    expect(remote.wakes(), "no wake for it").toBe(0);
    expect(calls(counts), "no walk").toEqual({});
    expect(side.current(A), "A untouched").toBe(true);
  });

  it("unkeys an adopted file when its runtime file is deleted, and keeps it unkeyed when a directory follows in the next batch (review 0.1.742-r2 B1)", async () => {
    const { side, remote, stored, counts } = await listed();
    expect(side.current(B), "B adopted while dormant").toBe(true);
    expect(keyOf(side, B)).toBe(stored);
    rmSync(join(side.root, DATA));
    await edited(side, DATA);
    expect(side.current(B), "a tentative key needs its runtime file present").toBe(false);
    expect(keyOf(side, B)).toBeNull();
    expect(readerOf(side)).toEqual({
      testFile: { project: "", path: B },
      key: null,
      paths: [],
      conflicts: [{ path: DATA, reason: "missing" }],
      verified: false,
    });
    const config = mkdtempSync(join(tmpdir(), "sq-dormant-runtime-config-"));
    onTestFinished(() => rmSync(config, { recursive: true, force: true }));
    writeFileSync(join(config, "squeal.config.json"), JSON.stringify({ runtimeFiles: [rule()] }));
    const lines = runtimeFilesLines(runtimeFilesStatus(side.store, side.worktreeId, config));
    expect(lines).toContain("Runtime files: pending policy; classification is unverified");
    expect(lines).toContain(`Runtime file conflict: ${DATA} (missing) [:${B}]`);
    mkdirSync(join(side.root, DATA));
    await edited(side, DATA);
    expect(side.current(B), "a directory after the deletion batch").toBe(false);
    expect(keyOf(side, B)).toBeNull();
    expect(readerOf(side)).toMatchObject({ key: null, paths: [], verified: false });
    expect(readerOf(side)?.conflicts.map((c) => c.path)).toEqual([DATA]);
    expect(remote.wakes(), "no wake for it").toBe(0);
    expect(calls(counts), "no walk").toEqual({});
    expect(side.current(A), "A untouched").toBe(true);
  });

  for (const variant of ["deleted", "made a directory"] as const) {
    it(`unkeys an adopted file when its runtime file becomes a symlink, before its target is ${variant} (review 0.1.742-r3 B1)`, async () => {
      const { side, remote, stored, counts } = await listed();
      expect(side.current(B), "B adopted while dormant").toBe(true);
      expect(keyOf(side, B)).toBe(stored);
      const target = "runtime-target.json";
      const batch = async () => {
        await side.scheduler.handleBatch({
          trigger: "watch",
          paths: await statCandidates([DATA, target], createFsHasher(side.root, "sha1")),
        });
        await side.rest();
      };
      writeFileSync(join(side.root, target), "{}\n");
      rmSync(join(side.root, DATA));
      symlinkSync(target, join(side.root, DATA));
      await batch();
      expect(side.current(B), "a symlink is no regular file").toBe(false);
      expect(keyOf(side, B)).toBeNull();
      expect(readerOf(side)).toMatchObject({
        key: null,
        paths: [],
        conflicts: [{ path: DATA, reason: "not a regular file" }],
        verified: false,
      });
      rmSync(join(side.root, target));
      if (variant === "made a directory") mkdirSync(join(side.root, target));
      await batch();
      expect(side.current(B), `the link's target ${variant}`).toBe(false);
      expect(keyOf(side, B)).toBeNull();
      expect(remote.wakes(), "no wake for it").toBe(0);
      expect(calls(counts), "no walk").toEqual({});
      expect(side.current(A), "A untouched").toBe(true);
    });
  }

  it("adopts the stored result again at its key when the deleted runtime file is restored as a file", async () => {
    const { side, remote, stored, counts } = await listed();
    expect(side.current(B), "B adopted while dormant").toBe(true);
    rmSync(join(side.root, DATA));
    await edited(side, DATA);
    expect(keyOf(side, B)).toBeNull();
    writeFileSync(join(side.root, DATA), '{"restored":true}\n');
    await edited(side, DATA);
    expect(side.current(B)).toBe(true);
    expect(keyOf(side, B), "the pinned key").toBe(stored);
    expect(readerOf(side)).toMatchObject({ key: stored, paths: [DATA], conflicts: [] });
    expect(remote.wakes()).toBe(0);
    expect(calls(counts)).toEqual({});
  });

  it("adopts nothing for a runtime file missing at the listing: unknown, no key published", async () => {
    const { side, remote } = await listed({ missing: true });
    expect(side.current(B)).toBe(false);
    expect(keyOf(side, B)).toBeNull();
    expect(readerOf(side)).toEqual({
      testFile: { project: "", path: B },
      key: null,
      paths: [],
      conflicts: [{ path: DATA, reason: "runner closure is unverified" }],
      verified: false,
    });
    expect(remote.wakes(), "a miss is no owed work under lookup-only").toBe(0);
    expect(side.current(A), "A adopted as before").toBe(true);
  });

  it("keeps an adopted file current at its key across a bytes-only edit of its runtime file", async () => {
    const { side, remote, stored, counts } = await listed();
    expect(side.current(B), "B adopted while dormant").toBe(true);
    writeFileSync(join(side.root, DATA), '{"edited":true}\n');
    await edited(side, DATA);
    expect(side.current(B)).toBe(true);
    expect(keyOf(side, B)).toBe(stored);
    expect(readerOf(side)).toMatchObject({ key: stored, paths: [DATA], conflicts: [] });
    expect(remote.wakes()).toBe(0);
    expect(calls(counts)).toEqual({});
  });
});

describe("an import beside a dormant lookup's runtime-selected miss (row 018-80)", {
  timeout: 60_000,
}, () => {
  it("keys the missed file tentatively again and adopts the result the import brought, with no run", async () => {
    const { side, counts, remote, runner, stored, results } = await listed({ forget: true });
    expect(keyOf(side, B), "the start's miss left B unkeyed").toBeNull();
    // CI's import stores B's results at the key B has here, then the daemon takes it.
    side.store.results.putMany(
      results.map((r) => ({ ...r, provenance: { ...r.provenance, worktreeId: "ci" } })),
    );
    await side.scheduler.requestImports([""], ["import-1"]);
    await side.rest();
    expect(side.current(B), "B adopted at the import").toBe(true);
    expect(keyOf(side, B)).toBe(stored);
    expect(readerOf(side)?.key).toBe(stored);
    expect(calls(counts), "no runner call").toEqual({});
    expect(runner.runs, "nothing ran").toEqual([]);
    expect(remote.wakes(), "the import wakes nothing").toBe(0);
  });

  it("keys nothing before the listing; the listing then adopts the result the import brought", async () => {
    const { side, counts, remote, stored } = await listed({
      forget: true,
      meanwhile: async (side, results) => {
        side.store.results.putMany(
          results.map((r) => ({ ...r, provenance: { ...r.provenance, worktreeId: "ci" } })),
        );
        await side.scheduler.requestImports([""], ["import-1"]);
        expect(keyOf(side, B), "no environment read yet: no key").toBeNull();
      },
    });
    expect(side.current(B)).toBe(true);
    expect(keyOf(side, B)).toBe(stored);
    expect(calls(counts)).toEqual({});
    expect(remote.wakes()).toBe(0);
  });

  /** CI's import that adds only `DATA` to B's observed entries: an applied runtime file keys no byte. */
  const importRuntimeOnly = async (side: CatchUpSide, id: string) => {
    observeData(side.store);
    await side.scheduler.requestImports([""], [id]);
    await side.rest();
  };

  /** Deletes `DATA` in a watch batch; the function returned puts it back in another. */
  const deleted = async (side: CatchUpSide) => {
    const text = readFileSync(join(side.root, DATA), "utf8");
    rmSync(join(side.root, DATA));
    await edited(side, DATA);
    return async () => {
      writeFileSync(join(side.root, DATA), text);
      await edited(side, DATA);
    };
  };

  /*
   * Review 0.1.755 B1: the import re-keyed B tentatively and moved no key, so
   * it returned before the pin was set again; the deletion's rejudge skipped
   * the unfinished pin and B stayed current. The stack binds no pool on a
   * wake: once its runtime file conflicts, B's observed `DATA` is a closure
   * path again, so the deletion asks a wake, as it does at 0.1.754 for a
   * store that held the entry at the start (`observedAtStart`); a woken
   * baseline's verified walk would key B again (spec 026 D28.3).
   */
  it("keeps an adopted file's pin through an import that moves no key: the runtime file's deletion unkeys it (review 0.1.755 B1)", async () => {
    const { side, stored, counts, runner, remote } = await listed({ unbound: true });
    expect(side.current(B), "B adopted while dormant").toBe(true);
    await importRuntimeOnly(side, "import-1");
    expect(keyOf(side, B), "the excluded runtime observation moves no key").toBe(stored);
    expect(side.current(B)).toBe(true);
    expect(remote.wakes(), "the import wakes nothing").toBe(0);
    const back = await deleted(side);
    expect(keyOf(side, B), "a tentative key needs its runtime file present").toBeNull();
    expect(side.current(B)).toBe(false);
    expect(readerOf(side)?.key).toBeNull();
    // The file back in place takes the pinned key again; a second import keeps the pin.
    await back();
    expect(keyOf(side, B)).toBe(stored);
    expect(side.current(B)).toBe(true);
    side.store.meta.set("observed.", JSON.stringify({ [B]: [DATA], [A]: ["src/core.ts"] }));
    await side.scheduler.requestImports([""], ["import-2"]);
    await side.rest();
    expect(keyOf(side, B)).toBe(stored);
    await deleted(side);
    expect(keyOf(side, B), "still pinned after the second import").toBeNull();
    expect(side.current(B)).toBe(false);
    expect(calls(counts), "no runner call").toEqual({});
    expect(runner.runs, "nothing ran").toEqual([]);
  });

  it("ends as a store that held the observation at the start: the deletion unkeys B and asks the same wake", async () => {
    const imported = await listed({ unbound: true });
    await importRuntimeOnly(imported.side, "import-1");
    await deleted(imported.side);
    const atStart = await listed({ unbound: true, observedAtStart: true });
    await deleted(atStart.side);
    for (const { side } of [imported, atStart]) {
      expect(keyOf(side, B)).toBeNull();
      expect(side.current(B)).toBe(false);
    }
    expect(imported.remote.wakes()).toBe(atStart.remote.wakes());
  });

  it("without the import or the observation, the deletion unkeys the adopted file with no wake (control)", async () => {
    const { side, remote, stored } = await listed();
    expect(keyOf(side, B)).toBe(stored);
    await deleted(side);
    expect(keyOf(side, B)).toBeNull();
    expect(side.current(B)).toBe(false);
    expect(remote.wakes()).toBe(0);
  });

  it("a miss the import brings no result for stays unkeyed, and a later hit is pinned (review 0.1.755 B1)", async () => {
    const { side, stored, results, counts, runner } = await listed({
      forget: true,
      unbound: true,
    });
    await importRuntimeOnly(side, "import-1");
    expect(keyOf(side, B), "no result: no key").toBeNull();
    expect(side.current(B)).toBe(false);
    side.store.results.putMany(
      results.map((r) => ({ ...r, provenance: { ...r.provenance, worktreeId: "ci" } })),
    );
    await side.scheduler.requestImports([""], ["import-2"]);
    await side.rest();
    expect(keyOf(side, B), "the second import's hit").toBe(stored);
    expect(side.current(B)).toBe(true);
    await deleted(side);
    expect(keyOf(side, B), "pinned: the deletion unkeys it").toBeNull();
    expect(side.current(B)).toBe(false);
    expect(calls(counts)).toEqual({});
    expect(runner.runs).toEqual([]);
  });

  it("leaves the file unkeyed when the import brought no result at its key", async () => {
    const { side, counts, remote } = await listed({ forget: true });
    await side.scheduler.requestImports([""], ["import-1"]);
    await side.rest();
    expect(side.current(B)).toBe(false);
    expect(keyOf(side, B)).toBeNull();
    expect(readerOf(side)?.key).toBeNull();
    expect(calls(counts)).toEqual({});
    expect(remote.wakes()).toBe(0);
  });
});
