import { rmSync } from "node:fs";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { expect } from "vitest";
import { createFsHasher } from "../../src/core/hash/hasher.js";
import {
  type AppliedRuntimeFiles,
  runtimeFilesMetaKey,
} from "../../src/core/keys/runtime-applied.js";
import { statCandidates } from "../../src/core/revision/reconcile.js";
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
  dormantSide,
  FILES,
  fakeListing,
  keyOf,
  listingOf,
  UNIT,
} from "./dormant-fixture.js";
import { groupPolicy } from "./group-lanes-fixture.js";

/*
 * What the dormant runtime-file tests share (`dormant-listing-runtime.test.ts`,
 * `woken-runtime-missing.test.ts`). Spec 026 D28.3 as amended 2026-12-03 (row
 * 026-101): a dormant lookup keys
 * a runtime-selected file with a stored closure tentatively and keeps the
 * key only where it finds a stored result. B reads the runtime file
 * `data.json`; A is selected by no rule.
 */

export const DATA = "data.json";
export const rule = (paths: readonly string[] = [DATA]): RuntimeFileRule => ({
  project: "",
  tests: [B],
  paths: [...paths],
});
export const policyOf = (rules: readonly RuntimeFileRule[] = [rule()]): Partial<Policy> => ({
  ...groupPolicy({ checks: [UNIT] }),
  baseline: { onStart: "lookup-only" },
  runtimeFiles: rules,
});

export interface Options {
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
export async function listed(options: Options = {}) {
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
export function observeData(store: CatchUpSide["store"]): void {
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
export function applied(side: CatchUpSide): AppliedRuntimeFiles {
  const raw = side.store.meta.get(runtimeFilesMetaKey(side.worktreeId));
  if (raw === null) throw new Error("no runtime applications written");
  return JSON.parse(raw) as AppliedRuntimeFiles;
}

export const readerOf = (side: CatchUpSide) =>
  applied(side).readers.find((reader) => reader.testFile.path === B);

/** A watch batch reporting `path`, then the side at rest. */
export async function edited(side: CatchUpSide, path: string): Promise<void> {
  await side.scheduler.handleBatch({
    trigger: "watch",
    paths: await statCandidates([path], createFsHasher(side.root, "sha1")),
  });
  await side.rest();
}
