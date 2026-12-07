import { realpathSync } from "node:fs";
import { join } from "node:path";
import { expect } from "vitest";
import { observedMetaKey } from "../../src/core/keys/observed.js";
import { RunnerGate } from "../../src/core/scheduler/runner-gate.js";
import { ImportsSeen } from "../../src/core/shared/imports-seen.js";
import type { SharedReader } from "../../src/core/shared/reader.js";
import { readStatus } from "../../src/core/status/snapshot.js";
import { connectionOf } from "../../src/core/store/store.js";
import type { DormantListingCall } from "../../src/core/types/dormant-listing.js";
import { DEFAULT_POLICY, type Policy } from "../../src/core/types/policy.js";
import type { ImportStatus } from "../../src/core/types/status.js";
import { fileName, type Side, side } from "../scheduler/claims-fixture.js";
import { COUNT, environmentWith, publishedRun } from "./daemon-kit.js";
import { readerOf, scratch } from "./reader-kit.js";
import { cloneOf, git } from "./remote.js";

/*
 * Row 018-80 (`research/import-shared-closure-proof.md`, limit 2): a fresh
 * clone of a project whose CI publishes its results, a worktree that walked
 * its files and stored their lists first, and a dormant worktree beside it
 * that keys them by those lists, wired to its reader as `daemon.ts` wires
 * them. What the tests of the dormant worktree's first import share.
 */

const LOOKUP_ONLY = { baseline: { onStart: "lookup-only" as const } };
/** CI's resolved config, and the developer's: `watch` differs within D10, so the import re-keys. */
export const CI = environmentWith('{"pool":"threads","watch":false}');
export const DEV = environmentWith('{"pool":"threads","watch":true}');

/** A remote's dormancy as `remote/dormant.ts` gives it, its wakes counted. */
function dormancy() {
  let woken = false;
  let wakes = 0;
  return {
    remote: {
      dormancy: {
        dormant: () => !woken,
        wake: () => {
          woken = true;
          wakes++;
        },
      },
    },
    wakes: () => wakes,
  };
}

/** A daemon's `requestImports` as the dormant worktree's reader callback took it. */
export interface ImportTaken {
  readonly ms: number;
  /** The store statements that ran meanwhile, by their first words. */
  readonly statements: readonly string[];
}

/**
 * A lookup-only daemon of the worktree at `root` with `count` files whose
 * remote is dormant: it keys its files from the stored lists by the local
 * listing (spec 026 D28.3), and a reader of it, wired as `daemon.ts` wires
 * it. The reader's callback takes the import's observed reads, then its
 * retry request; each `requestImports` is timed. `more` joins the policy
 * (row 018-82: `runtimeFiles`).
 */
export async function dormantOf(root: string, count = COUNT, more: Partial<Policy> = {}) {
  const policy: Policy = { ...DEFAULT_POLICY, ...LOOKUP_ONLY, ...more };
  const gate = new RunnerGate(() => policy);
  const { remote, wakes } = dormancy();
  gate.attachRemote(remote);
  let made: Side | null = null;
  const listing: DormantListingCall = async () => {
    if (made === null) return null;
    return {
      environments: await made.runner.environment(),
      testFiles: await made.runner.testFiles(),
      omitted: 0,
    };
  };
  let told: SharedReader | null = null;
  const logs: string[] = [];
  const d = side(root, {
    count,
    policy: { ...LOOKUP_ONLY, ...more },
    onListsChanged: (refs) => told?.listsChanged(refs),
    dormant: { runnerGate: gate, dormantListing: listing, log: (line) => logs.push(line) },
  });
  made = d;
  d.runner.environment = DEV;
  const seen = new ImportsSeen(d.store);
  const retries: Promise<void>[] = [];
  const taken: ImportTaken[] = [];
  const retry = async () => {
    await seen.take(async (projects, imports) => {
      const conn = connectionOf(d.store);
      const run = conn.run.bind(conn);
      const statements: string[] = [];
      conn.run = (sql, ...params) => {
        statements.push(sql.trim().split(/\s+/).slice(0, 3).join(" "));
        return run(sql, ...params);
      };
      const start = performance.now();
      try {
        const answer = await d.scheduler.requestImports(projects, imports);
        taken.push({ ms: performance.now() - start, statements });
        return answer;
      } finally {
        conn.run = run;
      }
    });
    await d.scheduler.requestImportRetries();
  };
  await d.scheduler.start();
  await d.scheduler.dormantListingSettled();
  await d.quiet();
  const reader = readerOf(root, {
    store: d.store,
    imported: () => void retries.push(retry()),
    closure: (ref) => d.scheduler.keyIndex()?.closure(ref)?.paths,
    now: () => d.now(),
    log: (text) => logs.push(text),
  });
  told = reader.reader;
  /** The reader's import, each retry it asked for, and the scheduler at its quiet point. */
  const imported = async () => {
    await reader.run();
    await reader.reader.idle();
    await Promise.all(retries);
    await d.quiet();
  };
  return { d, reader, imported, wakes, logs, taken };
}

/**
 * CI's run of `count` files that each read `INPUT` beyond their closure,
 * published; a fresh clone (its own store) whose other worktree walked every
 * file and stored its lists first (a lookup-only start, no run, no import:
 * the store holds no observed entry); the clone's main worktree, at the
 * exported commit, to start dormant.
 */
export async function freshClone(count = COUNT) {
  const s = scratch();
  const commit = await publishedRun(s, CI, undefined, count);
  const dev = realpathSync(cloneOf(s, "main"));
  const writer = join(realpathSync(s.dir), "writer");
  git(dev, ["worktree", "add", "-q", "-b", "writer", writer]);
  const w = side(writer, { count, policy: LOOKUP_ONLY });
  w.runner.environment = DEV;
  await w.scheduler.start();
  await w.quiet();
  expect(w.store.testFiles.get({ project: "", path: fileName(0) })?.closure.paths).toEqual([
    fileName(0),
  ]);
  expect(w.store.meta.get(observedMetaKey(""))).toBeNull();
  w.stopBeat();
  await w.scheduler.close();
  return { commit, dev };
}

/** The one import's status in `root`. */
export function importOf(root: string): ImportStatus {
  const status = readStatus(root, { imports: "all" });
  if (!("imports" in status) || status.imports.length !== 1) {
    throw new Error(`no one import: ${JSON.stringify(status)}`);
  }
  return status.imports[0] as ImportStatus;
}
