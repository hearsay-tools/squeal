import { join } from "node:path";
import type { AbsolutePath, EpochMs } from "../../../src/core/types/common.js";
import type { DaemonRecord, WorktreeRecord } from "../../../src/core/types/store-records.js";
import { ID } from "./fixture.js";

/*
 * Row 032-12: what the daemon presence cases are built from. The clock
 * is pinned at `NOW`; the daemon heartbeats every 5 s, so its grace is 10 s.
 */

export const NOW = 1_765_402_400_000;
export const STARTED = NOW - 600_000;
export const VERSION = "0.1.800";
export const TOKEN = "tok-1";
export const INCARNATION = `${VERSION}@${STARTED}#${TOKEN}`;

const key = (prefix: string) => `${prefix}${ID}`;
export const EXIT = key("daemon-exit:");
export const STOPPED = key("daemon-stopped:");
export const HANDOFF = key("daemon-handoff:");
export const SHORT = key("daemon-handoff-short:");
export const FEED = key("feed-delivered:");
export const NOTES = key("notes.");
export const TOKEN_KEY = key("daemon-token:");

type Paths = { commonDir: string; root: string; dir: string };

/** A change of the recorded daemon; `token: null` records it with none (a release before it). */
type DaemonChange = Omit<Partial<DaemonRecord>, "token"> & { readonly token?: string | null };

/** A row recording a daemon whose last heartbeat was `ago` ms before `NOW`. */
export function recorded(ago: number, { token = TOKEN, ...daemon }: DaemonChange = {}) {
  return ({ commonDir, root, dir }: Paths): WorktreeRecord => ({
    id: ID,
    root: root as AbsolutePath,
    commonDir: commonDir as AbsolutePath,
    isMain: true,
    registeredAt: (STARTED - 1_000) as EpochMs,
    daemon: {
      socketPath: join(dir, "daemon.sock") as AbsolutePath,
      startedAt: STARTED as EpochMs,
      heartbeatAt: (NOW - ago) as EpochMs,
      heartbeatIntervalMs: 5_000,
      squealVersion: VERSION,
      ...(token === null ? {} : { token }),
      ...daemon,
    },
  });
}

/** A row whose daemon cleared its record, its last heartbeat `ago` ms before `NOW`. */
export function cleared(ago: number) {
  return (paths: Paths): WorktreeRecord => ({
    ...recorded(ago)(paths),
    daemon: null,
    lastHeartbeatAt: (NOW - ago) as EpochMs,
  });
}

export const spawnAt = (ago: number) => JSON.stringify({ at: NOW - ago });
export const stopAt = (ago: number, more: object = {}) =>
  JSON.stringify({ at: NOW - ago, tree: "abc", ...more });
export const note = (ago: number, more: object = {}) => ({
  at: NOW - ago,
  revision: 3,
  text: "n",
  ...more,
});
export const exitNote = (ago: number) => note(ago, { exitOf: INCARNATION });
export const claim = (from: string, ago: number, bound: number) =>
  JSON.stringify({ from, to: "0.1.801", at: NOW - ago, boundAt: NOW + bound });
const FILES = [{ project: "", path: "test/a.test.ts" }];
export const RUNS = [
  { id: "run-old", revision: 1, testFiles: FILES, startedAt: STARTED - 5_000 },
  { id: "run-a", revision: 2, testFiles: FILES, startedAt: STARTED + 1_000 },
  { id: "run-done", revision: 2, testFiles: FILES, startedAt: STARTED + 2_000, ended: true },
  { id: "run-b", revision: 3, testFiles: [], startedAt: STARTED + 3_000 },
];
export const LATE = 30_000;

export const base = { now: NOW };
