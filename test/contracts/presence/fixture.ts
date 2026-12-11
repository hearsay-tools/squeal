import { mkdirSync, mkdtempSync, realpathSync, rmSync, utimesSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { acquireDaemonLock, type DaemonLock } from "../../../src/core/daemon/lock.js";
import { resolveCommonDir } from "../../../src/core/fs/git-layout.js";
import { decidePresence } from "../../../src/core/presence/decide.js";
import { readPresenceFacts } from "../../../src/core/presence/facts.js";
import { spawnMarkFor, startMarkFor, stopMarkFor } from "../../../src/core/presence/marks.js";
import { statusView } from "../../../src/core/presence/views.js";
import { liveDaemonVersion } from "../../../src/core/status/ignored-config.js";
import { isStoreOpenFailure, openStore } from "../../../src/core/store/open.js";
import { lockFileFor } from "../../../src/core/store/paths.js";
import type { AbsolutePath, EpochMs } from "../../../src/core/types/common.js";
import type { Store } from "../../../src/core/types/store.js";
import type { WorktreeRecord } from "../../../src/core/types/store-records.js";
import { dumpRows } from "../store/row-dump.js";
import {
  FAKE_PID,
  FAKE_START,
  fakeProcess,
  type ProcessKind,
  type RealProcesses,
} from "./processes.js";

/*
 * Row 032-12: one presence case built on disk and read as status reads it
 * (`daemonOf` in `src/core/status/snapshot.ts`, unexported, so its three
 * lines are repeated here with `lockFree` counted). The golden input holds
 * the dumped store rows with the fixture's path written `$FIXTURE`, the
 * marks' text, the lock's state and the processes a start mark names.
 */

/** The worktree id every case uses, and the tables a case writes. */
export const ID = "0123456789abcdef";
const TABLES = new Set(["worktrees", "meta", "runs"]);

/** A start mark naming a process of `process`, with its start time the same, another, null or absent. */
export interface StartSpec {
  readonly process: ProcessKind;
  readonly startTime: "same" | "other" | null | "absent";
}

export interface RunSpec {
  readonly id: string;
  readonly revision: number;
  readonly testFiles: readonly { readonly project: string; readonly path: string }[];
  readonly startedAt: number;
  readonly ended?: boolean;
}

/** One case. Paths in `row` are under the fixture: `root` and `commonDir` relative to it. */
export interface DaemonCase {
  readonly name: string;
  readonly now: number;
  /** `worktree` has `.git`, so a rowless read finds its common dir; `plain` has none. */
  readonly root?: "worktree" | "plain";
  readonly row?: (paths: { commonDir: string; root: string; dir: string }) => WorktreeRecord;
  /** `meta` rows written after the row (so they replace its token row). */
  readonly meta?: Readonly<Record<string, string>>;
  readonly runs?: readonly RunSpec[];
  readonly starting?: StartSpec | string;
  readonly startingMtimeMs?: number;
  readonly spawned?: string;
  readonly stopped?: string;
  readonly lock?: "none" | "free" | "held";
  /** The row's common dir is gone (a removed worktree): it is not made on disk. */
  readonly commonDirGone?: boolean;
}

function startText(spec: StartSpec, pid: number, start: number): string {
  const mark: Record<string, unknown> = { pid };
  if (spec.startTime === "same") mark.startTime = start;
  else if (spec.startTime === "other") mark.startTime = start + 1;
  else if (spec.startTime === null) mark.startTime = null;
  return JSON.stringify(mark);
}

interface Built {
  readonly dir: string;
  readonly root: AbsolutePath;
  readonly commonDir: AbsolutePath;
  readonly store: Store;
}

/** The fixture's directories and its store with `c`'s row, meta rows and runs. */
function buildStore(c: DaemonCase, dir: string): Built {
  const root = join(dir, c.root === "plain" ? "plain" : "worktree") as AbsolutePath;
  const commonDir = join(dir, "worktree", ".git") as AbsolutePath;
  mkdirSync(commonDir, { recursive: true });
  mkdirSync(root, { recursive: true });
  writeFileSync(join(commonDir, "HEAD"), "ref: refs/heads/main\n");
  const store = openStore(commonDir, { busyTimeoutMs: 10_000 });
  if (isStoreOpenFailure(store)) throw new Error(`${c.name}: ${JSON.stringify(store)}`);
  const rowCommonDir = c.commonDirGone ? join(dir, "gone", ".git") : commonDir;
  const row = c.row?.({ commonDir: rowCommonDir, root, dir }) ?? null;
  if (row !== null) store.worktrees.upsert(row);
  for (const [key, value] of Object.entries(c.meta ?? {})) store.meta.set(key, value);
  for (const run of c.runs ?? []) {
    store.runs.start({
      id: run.id,
      worktreeId: ID,
      revision: run.revision,
      testFiles: run.testFiles,
      checkpointId: null,
      logDir: join(dir, "logs", run.id) as AbsolutePath,
      startedAt: run.startedAt as EpochMs,
    });
    if (run.ended === true) store.runs.finish(run.id, "completed", (run.startedAt + 1) as EpochMs);
  }
  return { dir, root, commonDir, store };
}

function write(path: string, text: string): void {
  mkdirSync(dirname(path), { recursive: true });
  writeFileSync(path, text);
}

/** Writes `c`'s marks beside `lockFile`; returns them as the golden records them. */
function writeMarks(c: DaemonCase, lockFile: AbsolutePath, real: RealProcesses) {
  const marks: Record<string, unknown> = {};
  const processes: Record<string, unknown> = {};
  if (c.starting !== undefined) {
    if (typeof c.starting === "string") {
      write(startMarkFor(lockFile), c.starting);
      marks.starting = c.starting;
    } else {
      const { pid, start } = real.of(c.starting.process);
      write(startMarkFor(lockFile), startText(c.starting, pid, start));
      marks.starting = startText(c.starting, FAKE_PID, FAKE_START);
      const fake = fakeProcess(c.starting.process);
      if (fake !== null) processes[String(FAKE_PID)] = fake;
    }
    const mtime = c.startingMtimeMs ?? c.now;
    utimesSync(startMarkFor(lockFile), mtime / 1000, mtime / 1000);
    marks.startingMtimeMs = mtime;
  }
  if (c.spawned !== undefined) {
    write(spawnMarkFor(lockFile), c.spawned);
    marks.spawned = c.spawned;
  }
  if (c.stopped !== undefined) {
    write(stopMarkFor(lockFile), c.stopped);
    marks.stopped = c.stopped;
  }
  return { marks, processes };
}

/** The lock at `lockFile` as `lock` says: absent, made and released, or held (returned). */
function takeLock(c: DaemonCase, lockFile: AbsolutePath): DaemonLock | null {
  if ((c.lock ?? "none") === "none") return null;
  const taken = acquireDaemonLock(lockFile);
  if (taken === null) throw new Error(`${c.name}: the lock is taken`);
  if (c.lock === "held") return taken;
  taken.release();
  return null;
}

/** `daemonOf`, with the lock probe counted. */
function readDaemon(store: Store, root: AbsolutePath, now: EpochMs) {
  const worktree = store.worktrees.get(ID);
  const rowless = worktree === null ? (resolveCommonDir(root) ?? undefined) : undefined;
  const facts = readPresenceFacts(store, ID, now, worktree, rowless);
  let lockProbed = false;
  const counted = {
    ...facts,
    lockFree: () => {
      lockProbed = true;
      return facts.lockFree();
    },
  };
  const daemon = statusView(decidePresence(counted, now));
  return { daemon, liveDaemonVersion: liveDaemonVersion(worktree, daemon), lockProbed };
}

/** The store rows of `TABLES`, the fixture's path written `$FIXTURE`. */
function dumped({ dir, commonDir }: Built): unknown[] {
  return dumpRows("store.sqlite", join(commonDir, "squeal", "store.sqlite"), new Set())
    .map((line) => JSON.parse(line.replaceAll(dir, "$FIXTURE")) as { table: string; row: unknown })
    .filter((line) => TABLES.has(line.table))
    .map(({ table, row }) => ({ table, row }));
}

/** The golden line of `c`, built and read with the real processes `real`. */
export function daemonLine(c: DaemonCase, real: RealProcesses): object {
  const dir = realpathSync(mkdtempSync(join(tmpdir(), "squeal-presence-")));
  try {
    const built = buildStore(c, dir);
    try {
      const row = built.store.worktrees.get(ID);
      const lockFile = lockFileFor(row?.commonDir ?? built.commonDir, ID);
      const { marks, processes } = writeMarks(c, lockFile, real);
      const held = takeLock(c, lockFile);
      let output: ReturnType<typeof readDaemon>;
      try {
        output = readDaemon(built.store, built.root, c.now as EpochMs);
      } finally {
        held?.release();
      }
      const lock = c.lock ?? "none";
      const input = { now: c.now, worktreeId: ID, root: c.root ?? "worktree" };
      return {
        kind: "daemon",
        name: c.name,
        input: { ...input, rows: dumped(built), marks, lock, processes },
        output,
      };
    } finally {
      built.store.close();
    }
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}
