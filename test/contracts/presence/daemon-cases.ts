import { base, cleared, LATE, NOW, RUNS, recorded, STOPPED, spawnAt, stopAt } from "./case-kit.js";
import type { DaemonCase } from "./fixture.js";
import { SHUTDOWN_CASES } from "./shutdown-cases.js";

/*
 * Row 032-12: the daemon presence cases, as status reads them. The clock
 * is pinned at `NOW`; the daemon heartbeats every 5 s, so its grace is 10 s.
 */

/** Who never registered, a start by the marks, and a start mark's process. */
const starts: DaemonCase[] = [
  { ...base, name: "never-registered" },
  { ...base, name: "never-registered-no-git", root: "plain" },
  { ...base, name: "never-registered-no-git-stop-file", root: "plain", stopped: stopAt(1_000) },
  { ...base, name: "never-registered-lock-held", lock: "held" },
  { ...base, name: "spawned", spawned: spawnAt(2_000) },
  { ...base, name: "spawned-at-grace", spawned: spawnAt(10_000) },
  { ...base, name: "spawned-past-grace", spawned: spawnAt(10_001) },
  { ...base, name: "spawned-in-future", spawned: spawnAt(-9_000) },
  { ...base, name: "spawned-malformed", spawned: '{"at":"x"}' },
  { ...base, name: "spawned-infinite", spawned: '{"at":1e999}' },
  { ...base, name: "spawned-no-git", root: "plain", spawned: spawnAt(2_000) },
  { ...base, name: "spawned-before-last-heartbeat", row: cleared(1_000), spawned: spawnAt(2_000) },
  { ...base, name: "spawned-after-last-heartbeat", row: cleared(3_000), spawned: spawnAt(2_000) },
  {
    ...base,
    name: "starting",
    starting: { process: "alive", startTime: "same" },
    startingMtimeMs: NOW - 5_000,
  },
  {
    ...base,
    name: "starting-slow",
    starting: { process: "alive", startTime: "same" },
    startingMtimeMs: NOW - 60_001,
  },
  {
    ...base,
    name: "starting-at-slow-bound",
    starting: { process: "alive", startTime: "same" },
    startingMtimeMs: NOW - 60_000,
  },
  {
    ...base,
    name: "starting-process-stopped",
    starting: { process: "stopped", startTime: "same" },
    startingMtimeMs: NOW - 5_000,
  },
  {
    ...base,
    name: "start-mark-replaced-process",
    starting: { process: "alive", startTime: "other" },
  },
  { ...base, name: "start-mark-zombie", starting: { process: "zombie", startTime: "same" } },
  { ...base, name: "start-mark-dead-process", starting: { process: "dead", startTime: "same" } },
  {
    ...base,
    name: "start-mark-no-start-time",
    starting: { process: "alive", startTime: "absent" },
  },
  { ...base, name: "start-mark-null-start-time", starting: { process: "alive", startTime: null } },
  { ...base, name: "start-mark-not-json", starting: "{pid" },
  { ...base, name: "start-mark-array", starting: "[4242]" },
  { ...base, name: "start-mark-pid-text", starting: '{"pid":"4242","startTime":1000}' },
  { ...base, name: "start-mark-pid-zero", starting: '{"pid":0,"startTime":1000}' },
  { ...base, name: "start-mark-pid-fraction", starting: '{"pid":4242.5,"startTime":1000}' },
  {
    ...base,
    name: "start-mark-over-spawn",
    starting: { process: "alive", startTime: "same" },
    startingMtimeMs: NOW - 4_000,
    spawned: spawnAt(1_000),
  },
  {
    ...base,
    name: "start-mark-dead-spawn-current",
    starting: { process: "dead", startTime: "same" },
    spawned: spawnAt(1_000),
  },
];

/** A recorded daemon: alive, late, dead, replaced, removed. */
const records: DaemonCase[] = [
  { ...base, name: "alive", row: recorded(3_000) },
  { ...base, name: "alive-at-grace", row: recorded(10_000) },
  { ...base, name: "late-heartbeat-lock-held", row: recorded(10_001), lock: "held" },
  { ...base, name: "late-heartbeat-no-lock-file", row: recorded(LATE) },
  { ...base, name: "dead-lock-free", row: recorded(LATE), lock: "free", runs: RUNS },
  { ...base, name: "dead-no-token", row: recorded(LATE, { token: null }), lock: "free" },
  {
    ...base,
    name: "dead-replaced-start-mark",
    row: recorded(LATE),
    lock: "free",
    starting: { process: "alive", startTime: "other" },
  },
  {
    ...base,
    name: "late-with-live-start-mark",
    row: recorded(LATE),
    lock: "free",
    starting: { process: "alive", startTime: "same" },
    startingMtimeMs: NOW - 2_000,
  },
  {
    ...base,
    name: "late-with-spawn-mark",
    row: recorded(LATE),
    lock: "free",
    spawned: spawnAt(1_000),
  },
  { ...base, name: "removed-worktree", row: recorded(LATE), commonDirGone: true },
  { ...base, name: "removed-worktree-cleared", row: cleared(LATE), commonDirGone: true },
  { ...base, name: "cleared", row: cleared(LATE), lock: "free" },
  { ...base, name: "alive-other-interval", row: recorded(25_000, { heartbeatIntervalMs: 12_500 }) },
];

/** Stops by request. */
const stops: DaemonCase[] = [
  { ...base, name: "stopped-by-request", row: cleared(60_000), stopped: stopAt(30_000) },
  {
    ...base,
    name: "stopped-until-start",
    row: cleared(1_000),
    stopped: stopAt(30_000, { untilStart: true }),
  },
  { ...base, name: "stop-voided-by-heartbeat", row: cleared(1_000), stopped: stopAt(30_000) },
  { ...base, name: "stop-legacy-meta", row: cleared(60_000), meta: { [STOPPED]: stopAt(30_000) } },
  {
    ...base,
    name: "stop-file-malformed-legacy-meta",
    row: cleared(60_000),
    stopped: "{",
    meta: { [STOPPED]: stopAt(30_000, { untilStart: true }) },
  },
  { ...base, name: "stop-file-at-text", row: cleared(60_000), stopped: '{"at":"1"}' },
  { ...base, name: "stop-alive", row: recorded(1_000), stopped: stopAt(30_000) },
  {
    ...base,
    name: "stop-with-start-current",
    row: cleared(60_000),
    stopped: stopAt(30_000),
    starting: { process: "alive", startTime: "same" },
    startingMtimeMs: NOW - 2_000,
  },
  {
    ...base,
    name: "stop-with-spawn-current",
    row: cleared(60_000),
    stopped: stopAt(30_000),
    spawned: spawnAt(1_000),
  },
  {
    ...base,
    name: "stop-over-dead-daemon",
    row: recorded(LATE),
    stopped: stopAt(10_000),
    lock: "free",
    runs: RUNS,
  },
  {
    ...base,
    name: "stop-over-late-daemon",
    row: recorded(LATE),
    stopped: stopAt(10_000),
    lock: "held",
  },
];

export const DAEMON_CASES: readonly DaemonCase[] = [
  ...starts,
  ...records,
  ...stops,
  ...SHUTDOWN_CASES,
];
