import {
  type OutstandingTextOptions,
  outstandingLines,
} from "../../../src/core/status/outstanding-text.js";
import type { OutstandingGroup, OutstandingStanding } from "../../../src/core/types/standing.js";
import type { StatusSnapshot } from "../../../src/core/types/status.js";
import type { Kinds, TextCase } from "../status-text/case.js";
import { T } from "./daemon-cases.js";
import { at, HOLDS, T2 } from "./fixtures.js";
import { STANDINGS } from "./standing-cases.js";

/*
 * Row 032-19: `outstandingLines`, status's `Outstanding:` block: groups from
 * the snapshot or its own fields, the daemon's line in each state, the
 * checkpoint's age at its minute and hour edges, pending retries and the load
 * gate's split, the reason words by kind, `fromBase` paths, and the count
 * past six groups. Warsaw time around the 2026-10-25 fall-back change.
 */

type In = Record<string, unknown>;

export const OUTSTANDING_KINDS: Kinds = {
  outstandingLines: (i) =>
    outstandingLines(
      i.snapshot as StatusSnapshot,
      i.now as number,
      i.command as string,
      i.options as OutstandingTextOptions | undefined,
    ),
};

const NOW = T2 + 600_000;
const alive = { state: "alive", lastHeartbeatAt: T };
const down = { state: "down", since: T };
const ref = (path: string, project = "") => ({ project, path });
const files = (n: number) =>
  Array.from({ length: n }, (_, i) => ref(`test/o${i}.test.ts`, i === 1 ? "web" : ""));
const group = (standing: OutstandingStanding, n = 0): OutstandingGroup => ({
  standing,
  files: files(n),
});
const noDaemon = { kind: "no-daemon", since: T, revision: 6 } as const;
const stopping = { from: "0.1.700", since: T, to: "0.1.701", overdue: false };

const retry = (over: In = {}) =>
  ({
    kind: "retry",
    reason: "load",
    noResult: false,
    runningSince: null,
    elsewhere: false,
    ...over,
  }) as OutstandingStanding;

const pendingRetries = (loadAverage: number | null, gates: [number, number | undefined][]) => ({
  retries: gates.map(([n, gateClosedAt]) => ({
    testFile: files(n + 1)[n],
    reason: "load",
    askedAt: T,
    claimedBy: null,
    requests: 1,
    ...(gateClosedAt === undefined ? {} : { gateClosedAt }),
  })),
  loadAverage,
  cpus: 8,
});

interface Case {
  readonly snapshot: In;
  readonly now?: number;
  readonly command?: string;
  readonly options?: OutstandingTextOptions;
}

const CASES: Record<string, Case> = {
  "nothing outstanding": { snapshot: { daemon: alive, outstanding: [] } },
  "no field, alive and listed": { snapshot: { daemon: alive } },
  "no field, alive, not listed": { snapshot: { daemon: alive, testFilesListed: false } },
  "no field, down": { snapshot: { daemon: down } },
  "no field, down, never validated": { snapshot: { daemon: { state: "down", since: null } } },
  "no field, alive and stopping": { snapshot: { daemon: { ...alive, stopping } } },
  "no field, down and stopping, overdue": {
    snapshot: { daemon: { ...down, stopping: { ...stopping, to: undefined, overdue: true } } },
  },
  "no daemon, alive": { snapshot: { daemon: alive, outstanding: [group(noDaemon)] } },
  "no daemon, stopped until start": {
    snapshot: {
      daemon: { ...down, stopped: true, untilStart: true },
      outstanding: [group(noDaemon)],
    },
  },
  "no daemon, stopped until an edit": {
    snapshot: { daemon: { ...down, stopped: true }, outstanding: [group(noDaemon)] },
    command: "npx squeal",
  },
  "no daemon, a late heartbeat": {
    snapshot: {
      daemon: { ...down, heartbeatLate: { ageMs: 14_000 } },
      outstanding: [group(noDaemon)],
    },
  },
  "no daemon, a late heartbeat, no time": {
    snapshot: {
      daemon: { state: "down", since: null, heartbeatLate: { ageMs: 8_000_000 } },
      outstanding: [group(noDaemon)],
    },
  },
  "no daemon, a late heartbeat while locked": {
    snapshot: {
      daemon: { ...down, heartbeatLate: { ageMs: 14_000 } },
      outstanding: [group(noDaemon)],
    },
    options: { locked: true },
  },
  "no daemon, died": {
    snapshot: {
      daemon: {
        ...down,
        died: { runs: [{ id: "r-9", revision: 5, testFiles: files(6) }] },
        startingSince: T2,
      },
      outstanding: [group(noDaemon)],
    },
  },
  "no daemon, died between runs, a start stopped at an invalid time": {
    snapshot: {
      daemon: { ...down, died: { runs: [] }, startStopped: true, startingSince: 1e16 },
      outstanding: [group(noDaemon)],
    },
  },
  "no daemon, a start stopped": {
    snapshot: {
      daemon: { ...down, startStopped: true, startingSince: T2 },
      outstanding: [group(noDaemon)],
    },
  },
  "no daemon, a hook's spawn mark": {
    snapshot: {
      daemon: { ...down, startingSince: T2, startMark: "spawn" },
      outstanding: [group(noDaemon)],
    },
  },
  "no daemon, locked": {
    snapshot: { daemon: down, outstanding: [group(noDaemon)] },
    options: { locked: true },
  },
  "no daemon, an invalid time": {
    snapshot: { daemon: down, outstanding: [group({ ...noDaemon, since: -9e15 })] },
  },
  "no daemon, stopping while handing over": {
    snapshot: { daemon: { ...alive, stopping }, outstanding: [group(noDaemon, 2)] },
  },
  listing: { snapshot: { daemon: alive, outstanding: [group({ kind: "listing" })] } },
  "a checkpoint not read": {
    snapshot: { daemon: alive, outstanding: [group({ kind: "checkpoint" }, 3)] },
  },
  "retry running": {
    snapshot: {
      daemon: alive,
      outstanding: [group(retry({ waits: { kind: "running", since: T }, runningSince: T2 }), 1)],
    },
  },
  "retry running, no wait read": {
    snapshot: {
      daemon: alive,
      outstanding: [group(retry({ runningSince: T2, noResult: true }), 2)],
    },
  },
  "retry queued elsewhere": {
    snapshot: {
      daemon: alive,
      outstanding: [group(retry({ elsewhere: true, reason: "environment" }), 4)],
    },
  },
  "retry held behind a tier": {
    snapshot: {
      daemon: alive,
      outstanding: [group(retry({ waits: { kind: "tier", since: T } }), 1)],
    },
  },
  "retry held by a group": {
    snapshot: {
      daemon: alive,
      outstanding: [
        group(
          retry({
            waits: { kind: "group", group: "e2e", at: "commit", after: ["unit"], lane: null },
          }),
          1,
        ),
      ],
    },
  },
  "retry, environment": {
    snapshot: { daemon: alive, outstanding: [group(retry({ reason: "environment" }), 1)] },
  },
  "retry, load, not known": {
    snapshot: {
      daemon: alive,
      outstanding: [group(retry(), 2)],
      pendingRetries: pendingRetries(null, []),
    },
  },
  "retry, load allows": {
    snapshot: {
      daemon: alive,
      outstanding: [group(retry(), 2)],
      pendingRetries: pendingRetries(7.5, [[0, NOW - 700_000]]),
    },
  },
  "retry, load gate closed, split by each file's wait": {
    snapshot: {
      daemon: alive,
      outstanding: [group(retry(), 5)],
      pendingRetries: pendingRetries(12, [
        [0, NOW - 600_000],
        [1, NOW - 120_000],
        [2, NOW - 59_000],
        [3, NOW - 1_000_000],
        [3, NOW - 30_000],
      ]),
    },
  },
  "retry, load gate closed, none met yet": {
    snapshot: {
      daemon: alive,
      outstanding: [group(retry(), 2)],
      pendingRetries: pendingRetries(8, []),
    },
  },
  "retry, load gate closed, a retry with no result is not split": {
    snapshot: {
      daemon: alive,
      outstanding: [group(retry({ noResult: true }), 2)],
      pendingRetries: pendingRetries(12, [[0, NOW - 600_000]]),
    },
  },
  "standings with files, from a base": {
    snapshot: {
      daemon: alive,
      outstanding: [
        group(at(STANDINGS, "stale, failed, lookup-only"), 1),
        group(at(STANDINGS, "never-run, lookup-only"), 4),
        group(at(STANDINGS, "no-install, a command"), 2),
        group(at(STANDINGS, "no-result"), 1),
        group(at(STANDINGS, "no-result, another reason"), 1),
        group(at(STANDINGS, "unlisted, one runner, a run and a remainder"), 3),
      ],
    },
    options: { base: "test" },
  },
  "standings, every word form": {
    snapshot: {
      daemon: alive,
      outstanding: [
        group(at(STANDINGS, "setup-failed"), 1),
        group(at(STANDINGS, "runner, remote refused"), 2),
        group(at(STANDINGS, "runner, no reason recorded"), 1),
        group(at(STANDINGS, "timed-out, busy"), 5),
        group(at(STANDINGS, "running, a group lane"), 1),
        group(at(STANDINGS, "running, a tier that named"), 3),
        group(at(STANDINGS, "queued behind a tier that turn"), 2),
        group(at(STANDINGS, "queued, quiet after an edit"), 1),
        group(at(STANDINGS, "slow, in the e2e group at manual"), 2),
        group(at(STANDINGS, "slow, the slot held"), 1),
        group({ kind: "on-hold", hold: at(HOLDS, "merge, one path") }, 1),
        group(at(STANDINGS, "remote-unbound"), 1),
        group(at(STANDINGS, "claim, a bound"), 1),
        group(at(STANDINGS, "asked"), 1),
        group(at(STANDINGS, "no-install, no command")),
        group(at(STANDINGS, "running, overrun"), 1),
      ],
    },
    options: { all: true, base: "/abs" },
  },
};

const counted = at(CASES, "standings, every word form");
CASES["seven groups, counted past six"] = {
  snapshot: { ...counted.snapshot },
  options: { base: "" },
};

for (const [name, ms] of [
  ["just under a minute", 59_499],
  ["a minute", 59_500],
  ["just under an hour", 3_599_499],
  ["an hour", 3_599_500],
  ["just under two hours", 7_199_999],
  ["two hours", 7_200_000],
  ["two and a half hours", 9_000_000],
  ["in the future", -5_000],
] as const) {
  CASES[`a checkpoint started ${name} ago`] = {
    snapshot: {
      daemon: alive,
      checkpoint: {
        id: "c",
        kind: name === "a minute" ? "baseline" : "run-all",
        revision: 4,
        startedAt: NOW - ms,
        done: 3,
        total: name === "an hour" ? 1 : 40,
        owed: false,
      },
      outstanding: [group({ kind: "checkpoint" })],
    },
  };
}

export function outstandingCases(): TextCase[] {
  return Object.entries(CASES).map(([name, c]) => ({
    kind: "outstandingLines",
    name,
    input: {
      snapshot: { revision: 6, ...c.snapshot },
      now: c.now ?? NOW,
      command: c.command ?? "squeal",
      ...(c.options === undefined ? {} : { options: c.options }),
    },
    tz: "Europe/Warsaw",
  }));
}
