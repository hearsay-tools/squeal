import { stopOf } from "../../../src/core/presence/views.js";
import { DEATH_CAUSE, deathText } from "../../../src/core/status/died.js";
import {
  ageText,
  holdAcrossEditsText,
  lateHeartbeatDetail,
  startStoppedText,
  untilStartText,
} from "../../../src/core/status/status-detail.js";
import {
  shortText,
  stoppingNext,
  stoppingState,
  stoppingText,
} from "../../../src/core/status/stopping.js";
import type {
  DaemonLiveness,
  DaemonShort,
  DaemonStopping,
} from "../../../src/core/types/status.js";
import type { Kinds, TextCase } from "../status-text/case.js";

/*
 * Row 032-19: the daemon texts both status renderers share (`squeal_text::daemon`):
 * `died.ts`, `stopping.ts`, the daemon helpers of `status-detail.ts`, `stopOf`,
 * and `toISOString`, which they print with and which throws past its range.
 */

type In = Record<string, unknown>;

export const DAEMON_KINDS: Kinds = {
  toISOString: (i) => new Date(i.ms as number).toISOString(),
  ageText: (i) => ageText(i.ms as number),
  untilStartText: (i) => untilStartText(i.command as string),
  holdAcrossEditsText: (i) => holdAcrossEditsText(i.command as string),
  lateHeartbeatDetail: (i) =>
    lateHeartbeatDetail({ ageMs: i.ageMs as number }, i.since as number | null),
  startStoppedText: (i) => startStoppedText(i.since as number | null),
  deathText: (i) => deathText(i.died as never),
  constant: (i) => ({ DEATH_CAUSE })[i.name as "DEATH_CAUSE"],
  stoppingState: (i) => stoppingState(i.stopping as DaemonStopping, i.age as string | undefined),
  stoppingNext: (i) => stoppingNext(i.stopping as DaemonStopping, i.command as string),
  stoppingText: (i) =>
    stoppingText(i.stopping as DaemonStopping, i.command as string, i.age as string | undefined),
  shortText: (i) => shortText(i.short as DaemonShort, i.command as string),
  stopOf: (i) => stopOf(i.live as DaemonLiveness | undefined),
};

/** 2026-10-25 00:30 UTC, half an hour before Warsaw's fall-back change. */
export const T = Date.UTC(2026, 9, 25, 0, 30);

const c = (kind: string, name: string, input: In): TextCase => ({ kind, name, input });

const files = (n: number) =>
  Array.from({ length: n }, (_, i) => ({
    project: i % 2 === 1 ? "web" : "",
    path: `test/t${i}.test.ts`,
  }));

export function daemonCases(): TextCase[] {
  const stopping = { from: "0.1.700", since: T, overdue: false };
  const handing = { ...stopping, to: "0.1.701", boundAt: T + 130_000 };
  const down = { state: "down", since: null };
  return [
    ...(
      [
        ["epoch", 0],
        ["an instant", T],
        ["a fraction below zero", -1.5],
        ["a half below zero", -0.5],
        ["the range's end", 8.64e15],
        ["the range's start", -8.64e15],
        ["year -1", -62198755200000],
        ["year 10000", 253402300800000],
        ["past the range", 8.64e15 + 1],
        ["NaN", Number.NaN],
        ["Infinity", Number.POSITIVE_INFINITY],
      ] as const
    ).map(([name, ms]) => c("toISOString", name, { ms })),
    ...(
      [
        ["zero", 0],
        ["a half second", 500],
        ["just under a minute", 59_499],
        ["a minute rounded", 59_500],
        ["a minute and a half", 90_000],
        ["just under two hours", 7_199_999],
        ["two hours", 7_200_000],
        ["two and a half hours", 9_000_000],
        ["a day", 86_400_000],
        ["negative", -5_000],
        ["NaN", Number.NaN],
        ["Infinity", Number.POSITIVE_INFINITY],
      ] as const
    ).map(([name, ms]) => c("ageText", name, { ms })),
    c("untilStartText", "a command", { command: "npx squeal" }),
    c("holdAcrossEditsText", "a command", { command: "squeal" }),
    c("lateHeartbeatDetail", "with a time", { ageMs: 14_000, since: T }),
    c("lateHeartbeatDetail", "hours, no time", { ageMs: 8_000_000, since: null }),
    c("lateHeartbeatDetail", "an invalid time", { ageMs: 1_000, since: 1e16 }),
    c("startStoppedText", "no time", { since: null }),
    c("startStoppedText", "a time", { since: T }),
    c("startStoppedText", "an invalid time", { since: -1e16 }),
    c("deathText", "between runs", { died: { runs: [] } }),
    c("deathText", "one run", {
      died: { runs: [{ id: "r-1", revision: 4, testFiles: files(1) }] },
    }),
    c("deathText", "five files", {
      died: { runs: [{ id: "r-1", revision: 4, testFiles: files(5) }] },
    }),
    c("deathText", "two runs, seven files", {
      died: {
        runs: [
          { id: "r-1", revision: 4, testFiles: files(2) },
          { id: "r-2", revision: 5, testFiles: files(7) },
        ],
      },
    }),
    c("deathText", "a run of no files", {
      died: { runs: [{ id: "r", revision: 1, testFiles: [] }] },
    }),
    c("constant", "DEATH_CAUSE", { name: "DEATH_CAUSE" }),
    c("stoppingState", "stopping", { stopping }),
    c("stoppingState", "handing over, overdue, with an age", {
      stopping: { ...handing, overdue: true },
      age: "3 min",
    }),
    c("stoppingState", "an invalid time", { stopping: { ...stopping, since: 9e15 } }),
    c("stoppingNext", "stopping", { stopping, command: "squeal" }),
    c("stoppingNext", "handing over", { stopping: handing, command: "squeal" }),
    c("stoppingNext", "overdue", { stopping: { ...handing, overdue: true }, command: "squeal" }),
    c("stoppingText", "handing over with an age", {
      stopping: handing,
      command: "squeal",
      age: "5 s",
    }),
    c("stoppingText", "stopping", { stopping, command: "squeal" }),
    c("shortText", "a short handoff", {
      short: { of: "0.1.700", version: "0.1.700", claimed: "0.1.701", since: T },
      command: "squeal",
    }),
    c("stopOf", "no daemon read", {}),
    c("stopOf", "alive", { live: { state: "alive", lastHeartbeatAt: T } }),
    c("stopOf", "down, not stopped", { live: down }),
    c("stopOf", "stopped until an edit", { live: { ...down, stopped: true } }),
    c("stopOf", "stopped until start", { live: { ...down, stopped: true, untilStart: true } }),
    c("stopOf", "a start is current", { live: { ...down, stopped: true, startingSince: T } }),
  ];
}
