import { execFileSync } from "node:child_process";
import { mkdirSync, realpathSync, symlinkSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { setTimeout as delay } from "node:timers/promises";
import { isStoreOpenFailure, openStore } from "../../../../src/core/store/open.js";
import type { WorktreeId } from "../../../../src/core/types/common.js";
import type { CheckKey, TestFileRef } from "../../../../src/core/types/keys.js";
import type { RunReport } from "../../../../src/core/types/runner.js";
import type { RunnerTraits } from "../../../../src/core/types/runner-traits.js";
import type { Store } from "../../../../src/core/types/store.js";
import type { Provenance, ResultRecord } from "../../../../src/core/types/store-records.js";

/* What the case kinds share: a store of the tree's own schema, a fixture worktree, a row's projections. */

export async function until(holds: () => boolean, what: string): Promise<void> {
  for (const end = Date.now() + 60_000; !holds(); await delay(20)) {
    if (Date.now() > end) throw new Error(`timed out waiting for ${what}`);
  }
}

/** Row 020-43's file-start hook: `told` gets each file's start, and its end through what it returns. */
export function tell(told: string[], ref: TestFileRef): () => void {
  told.push(`started ${ref.path}`);
  return () => told.push(`ended ${ref.path}`);
}

/** Row 018-38: a run's log folder under a store that is not there, `<scratch>/gone/runs/<at>`. */
export const goneLogDir = (scratch: string, at: number) =>
  join(scratch, "gone", "runs", String(at));

export const KEY: CheckKey = "validity-key";

/** `KEY`'s file's key at a format read as one (011 C3 as amended 2026-10-20, task 011-38). */
export const LISTED_KEY: CheckKey = "validity-key-listed";

export const provenance = (worktree: string, recordedAt = 1_000, runId = "validity-run") =>
  ({
    worktreeId: worktree as WorktreeId,
    revision: 1,
    commit: null,
    dirty: false,
    runId,
    recordedAt,
  }) satisfies Provenance;

export const REPORT: RunReport = {
  end: "completed",
  durationMs: 50,
  completedFiles: [],
  results: [],
  fileErrors: [],
  failure: null,
};

/** A store of the tree's own schema under `dir`, migrated as a daemon opens one. */
export function scratchStore(dir: string): Store {
  mkdirSync(dir, { recursive: true });
  const store = openStore(dir, { busyTimeoutMs: 10_000 });
  if (isStoreOpenFailure(store)) throw new Error(`store: ${JSON.stringify(store)}`);
  return store;
}

/** Writes `files` under `root`, which is created; returns its real path. */
export function writeTree(root: string, files: Readonly<Record<string, string>>): string {
  mkdirSync(root, { recursive: true });
  for (const [path, text] of Object.entries(files)) {
    mkdirSync(dirname(join(root, path)), { recursive: true });
    writeFileSync(join(root, path), text);
  }
  return realpathSync(root);
}

/** Runs git in `root` with a fixed identity, as a fixture repository needs one. */
export function git(root: string, args: readonly string[]): string {
  return execFileSync(
    "git",
    ["-c", "user.name=validity", "-c", "user.email=validity@example.com", ...args],
    { cwd: root, encoding: "utf8" },
  );
}

/**
 * Row 032-880: a folder beside the worktree, which holds `linked`'s files and
 * is `sub` in it by a link. Its first file is `link.mjs` too, by one of its own.
 */
export function linkOutside(
  root: string,
  scratch: string,
  linked: Readonly<Record<string, string>> | undefined,
): void {
  const [first] = Object.keys(linked ?? {});
  if (linked === undefined || first === undefined) return;
  const outside = writeTree(join(scratch, "outside"), linked);
  symlinkSync(outside, join(root, "sub"), "dir");
  symlinkSync(join(outside, first), join(root, "link.mjs"));
}

/** A row as a decision reads it: identity, outcome, fingerprint (compared through `sameFingerprint`). */
export function verdictOf(row: ResultRecord) {
  return { check: row.check, outcome: row.outcome, fingerprint: row.fingerprint };
}

/** What a row carries for its reader and no decision reads. */
export function wordingOf(row: ResultRecord) {
  return {
    summary: row.summary,
    errors: row.errors,
    location: row.location,
    durationMs: row.durationMs,
  };
}

/**
 * For coverage only (row 011-329): every trait the adapter answers, for
 * `files`. Traits decide no stored row (spec 011 C14), so what they answer
 * is dropped. An adapter of a release before row 011-329 has no `traits`,
 * and is asked nothing.
 */
export function traitsAsked(
  adapter: { readonly traits?: RunnerTraits },
  files: readonly TestFileRef[],
): void {
  const { traits } = adapter;
  const [first] = files;
  if (traits === undefined || first === undefined) return;
  traits.omittedTestFiles();
  traits.slowWidth(files);
  traits.tierWidth(first, 2);
  traits.tierPart(first);
  traits.besideBacklog(first);
  traits.backlogSlot(first);
  traits.focuses(first);
  traits.lane(first);
  traits.backgroundRunsRemotely?.(first);
  traits.remoteGrant?.(first);
}
