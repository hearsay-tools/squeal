import type { PoolWait, Standing } from "../../../src/core/types/standing.js";
import type { TextCase } from "../status-text/case.js";
import { T } from "./daemon-cases.js";
import { at, BATCHES, HOLDS, LAST_YIELDS, OVERRUNS, SLOTS, T2 } from "./fixtures.js";

/*
 * Row 032-19: one standing per branch of `nextStep`'s table, each run named
 * and not (a named wait's step and status's), in Warsaw time around the
 * fall-back change.
 */

const POOL: PoolWait = { busyCores: 23.6, cpus: 24, hostSlots: 12, grants: 7, since: T2 };

/** Every standing the cases run, by name. */
export const STANDINGS: Record<string, Standing> = {
  "no-daemon, never validated": { kind: "no-daemon", since: null, revision: 3 },
  "no-daemon, since a time": { kind: "no-daemon", since: T, revision: 3 },
  "no-daemon, an invalid time": { kind: "no-daemon", since: 9e15, revision: 3 },
  "unlisted, nothing in flight": { kind: "unlisted", revision: 5, callBoundMs: 120_000 },
  "unlisted, one runner, a run and a remainder": {
    kind: "unlisted",
    revision: 5,
    callBoundMs: 1_500,
    run: { lane: "vitest", since: T, files: 4, ended: 1 },
    yields: { kind: "remainder", remainderMs: 45_400 },
    runners: ["Vitest"],
  },
  "unlisted, three runners, an overrun yield": {
    kind: "unlisted",
    revision: 5,
    callBoundMs: -500,
    yields: { kind: "overrun", yieldsAt: T2 },
    runners: ["Vitest", "pytest", "node:test"],
  },
  "unlisted, two runners, a one-file run": {
    kind: "unlisted",
    revision: 5,
    callBoundMs: 60_001,
    run: { lane: "slow:vitest", since: T2, files: 1 },
    runners: ["Vitest", "pytest"],
  },
  "unlisted, no runner named": { kind: "unlisted", revision: 5, callBoundMs: 1, runners: [] },
  "stale, passed": { kind: "stale", verdict: "pass", lookupOnly: false },
  "stale, failed, lookup-only": { kind: "stale", verdict: "fail", lookupOnly: true, notCurrent: 1 },
  "stale, skipped": { kind: "stale", verdict: "skip", lookupOnly: false, notCurrent: 40 },
  "stale, no verdict": { kind: "stale", verdict: null, lookupOnly: false },
  "never-run": { kind: "never-run", lookupOnly: false },
  "never-run, lookup-only": { kind: "never-run", lookupOnly: true, notCurrent: 12 },
  "timed-out, no load": { kind: "timed-out", reason: "timed out after 60 s", load: null },
  "timed-out, busy": {
    kind: "timed-out",
    reason: "timed out after 60 s",
    load: { oneMinute: 12.345, cpus: 8 },
    notCurrent: 3,
  },
  "timed-out, at the CPU count": {
    kind: "timed-out",
    reason: "t",
    load: { oneMinute: 1, cpus: 1 },
  },
  "timed-out, below the CPU count": {
    kind: "timed-out",
    reason: "t",
    load: { oneMinute: 7.99, cpus: 8 },
  },
  "timed-out, load not known": {
    kind: "timed-out",
    reason: "t",
    load: { oneMinute: null, cpus: 8 },
  },
  "no-result": { kind: "no-result", reason: "no result: the runner reported none" },
  "no-result, another reason": { kind: "no-result", reason: "its run crashed", notCurrent: 2 },
  "setup-failed": { kind: "setup-failed" },
  "runner, no reason recorded": { kind: "runner", reason: "the runner call failed" },
  "runner, remote unreachable": {
    kind: "runner",
    reason: "r",
    notRun: { kind: "remote-unreachable", remote: "box" },
  },
  "runner, remote lost, not run": {
    kind: "runner",
    reason: "r",
    notRun: { kind: "remote-lost", remote: "box", files: 2, why: "w", whenLost: "not-run" },
  },
  "runner, remote lost, run locally": {
    kind: "runner",
    reason: "r",
    notRun: { kind: "remote-lost", remote: "box", files: 2, why: "w", whenLost: "local" },
  },
  "runner, remote refused": {
    kind: "runner",
    reason: "r",
    notRun: { kind: "remote-refused", remote: "box", why: "w" },
  },
  "runner, not planned, not connected": {
    kind: "runner",
    reason: "r",
    notRun: { kind: "not-planned", remote: "box", state: "not connected", why: "w" },
  },
  "runner, not planned, unreachable": {
    kind: "runner",
    reason: "r",
    notRun: { kind: "not-planned", remote: "box", state: "unreachable", why: "w", since: "x" },
  },
  "runner, pool full": {
    kind: "runner",
    reason: "r",
    notRun: { kind: "pool-full", remote: "box", pool: "p", whenFull: "wait" },
  },
  "runner, several, a refusal after none": {
    kind: "runner",
    reason: "r",
    notRun: {
      kind: "several",
      reasons: [{ kind: "cancelled" }, { kind: "remote-refused", remote: "box", why: "w" }],
    },
  },
  "runner, several, none an outage": {
    kind: "runner",
    reason: "r",
    notRun: {
      kind: "several",
      reasons: [
        { kind: "container", note: "n" },
        { kind: "lane-closed", remote: "box" },
        { kind: "unbound", summary: "s", waitsForLease: true, call: "run" },
      ],
    },
  },
  "runner, several, not connected first": {
    kind: "runner",
    reason: "r",
    notRun: {
      kind: "several",
      reasons: [
        { kind: "not-planned", remote: "box", state: "not connected", why: "w" },
        { kind: "remote-unreachable", remote: "b2" },
      ],
    },
  },
  "no-install, no command": { kind: "no-install", command: null },
  "no-install, a command": { kind: "no-install", command: "pnpm install --frozen-lockfile" },
  "running, one file": { kind: "running", lane: "vitest", since: T },
  "running, no time": { kind: "running", lane: "vitest", since: null, files: 1 },
  "running, a tier of four, a batch, a yield kept elsewhere": {
    kind: "running",
    lane: "vitest",
    since: T,
    files: 4,
    ended: 1,
    batch: at(BATCHES, "batch 2 of 3, running"),
    yieldsSince: T2,
  },
  "running, a kept yield": {
    kind: "running",
    lane: "vitest",
    since: T,
    files: 3,
    lastYield: at(LAST_YIELDS, "one file, ended"),
    yieldsSince: T2,
  },
  "running, overrun": {
    kind: "running",
    lane: "vitest",
    since: T,
    overrun: at(OVERRUNS, "600x a 0.4 s usual"),
    lastYield: at(LAST_YIELDS, "overrun rule, to the runner part"),
  },
  "running, slow, setup without a file": {
    kind: "running",
    lane: "slow:vitest",
    since: T,
    setup: { file: "" },
    yields: { kind: "yields" },
  },
  "running, slow, setup with a file, a pool wait": {
    kind: "running",
    lane: "slow:",
    since: T,
    files: 2,
    setup: { file: "global setup.ts" },
    pool: POOL,
  },
  "running, a group lane": {
    kind: "running",
    lane: "group:e2e:vitest",
    since: T2,
    setup: { file: "g.ts" },
  },
  "running, a group lane that yields": {
    kind: "running",
    lane: "group:e2e:vitest",
    since: T2,
    files: 2,
    yields: { kind: "cut" },
  },
  "running, several, no yield read": { kind: "running", lane: "vitest", since: T, files: 2 },
  "running, a pool wait with no core count": {
    kind: "running",
    lane: "vitest",
    since: T,
    pool: { ...POOL, busyCores: null },
  },
  "queued, promoted, no tier": { kind: "queued", lane: "vitest", behind: null, promoted: true },
  "queued, promoted in batch 2": {
    kind: "queued",
    lane: "vitest",
    behind: null,
    promoted: true,
    batch: at(BATCHES, "batch 2 of 3"),
  },
  "queued, quiet after an edit": { kind: "queued", lane: "vitest", behind: null, quietUntil: T2 },
  "queued, quiet before catch-up": {
    kind: "queued",
    lane: "slow:vitest",
    behind: null,
    quietUntil: T,
    quietCatchUp: true,
    promoted: false,
  },
  "queued, the pool refused": { kind: "queued", lane: "vitest", behind: null, pool: POOL },
  "queued, nothing recorded": { kind: "queued", lane: "vitest", behind: null },
  "queued behind one file": { kind: "queued", lane: "vitest", behind: T, files: 1 },
  "queued behind a tier, promoted in batch 1": {
    kind: "queued",
    lane: "group:e2e:vitest",
    behind: T2,
    files: 4,
    promoted: true,
    batch: at(BATCHES, "batch 1 of 3, not started"),
  },
  "queued behind a tier of unknown size": { kind: "queued", lane: "vitest", behind: T },
  "queued, a kept yield": {
    kind: "queued",
    lane: "vitest",
    behind: null,
    lastYield: at(LAST_YIELDS, "four files, still stopping, to an edit"),
  },
  asked: { kind: "asked" },
  "claim, no bound": { kind: "claim", worktree: "/wt/b", until: null },
  "claim, a bound": { kind: "claim", worktree: "/wt/b", until: T2 },
  slow: { kind: "slow" },
  "slow, when the agent pauses, the slot held": {
    kind: "slow",
    pausesOnly: true,
    slot: at(SLOTS, "one live elsewhere, running two of five"),
  },
  "slow, the slot held": { kind: "slow", slot: at(SLOTS, "several permits, mixed") },
  "on-hold, merge": { kind: "on-hold", hold: at(HOLDS, "merge, five of seven paths") },
  "on-hold, command": { kind: "on-hold", hold: at(HOLDS, "command with a pid") },
  "remote-unbound": { kind: "remote-unbound", reason: "the stack waits for a lease" },
  checkpoint: { kind: "checkpoint" },
};

for (const kind of ["yields", "cut", "turn", "runner", "named"] as const) {
  STANDINGS[`running, a tier that ${kind}`] = {
    kind: "running",
    lane: "vitest",
    since: T,
    files: 3,
    yields: { kind },
  };
  STANDINGS[`queued behind a tier that ${kind}`] = {
    kind: "queued",
    lane: "vitest",
    behind: T,
    files: 3,
    yields: { kind },
  };
}
STANDINGS["running, one file, a remainder"] = {
  kind: "running",
  lane: "vitest",
  since: T,
  yields: { kind: "remainder", remainderMs: 29_499 },
};
STANDINGS["queued behind a tier with an overrun yield"] = {
  kind: "queued",
  lane: "vitest",
  behind: T,
  files: 3,
  yields: { kind: "overrun", yieldsAt: T2 },
};
for (const at of ["edit", "pause", "stop", "commit", "manual"] as const) {
  STANDINGS[`slow, in the e2e group at ${at}`] = { kind: "slow", group: { name: "e2e", at } };
}

export function standingCases(): TextCase[] {
  return Object.entries(STANDINGS).flatMap(([name, standing]) =>
    [true, false].map((named) => ({
      kind: "nextStep",
      name: `${name}, ${named ? "named" : "status"}`,
      input: { standing, named },
      tz: "Europe/Warsaw",
    })),
  );
}
