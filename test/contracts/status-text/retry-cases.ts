import type { HostLoad } from "../../../src/core/retry/load.js";
import type { RetryReason } from "../../../src/core/retry/records.js";
import {
  agoText,
  busyLoad,
  type GateWait,
  holdText,
  loadPerCpuText,
  loadText,
  RECORDED_UNKNOWN_TEXT,
  type RetryCommandWords,
  ranWhereText,
  recordedText,
  waitsText,
} from "../../../src/core/retry/text.js";
import type { RetryWait } from "../../../src/core/types/standing.js";
import type { RecordedFacts } from "../../../src/core/types/status.js";
import type { Kinds, TextCase } from "./case.js";

/*
 * Row 032-17: the retry words status prints (`src/core/retry/text.ts`):
 * a known failure's facts (`recordedText`), the load (`loadText`,
 * `loadPerCpuText`), what holds a queued run (`holdText`) and what a
 * pending request waits for (`waitsText`).
 */

type Held = Exclude<RetryWait, { kind: "running" }>;

export const RETRY_KINDS: Kinds = {
  loadText: (i) => loadText(i.load as HostLoad),
  loadPerCpuText: (i) => loadPerCpuText(i.loadPerCpu as number | null),
  busyLoad: (i) => busyLoad(i.loadPerCpu as number | null),
  agoText: (i) => agoText(i.ms as number),
  ranWhereText: (i) => ranWhereText(i.remote as string, i.label as string),
  waitsText: (i) =>
    waitsText(
      i.reason as RetryReason,
      i.load as HostLoad,
      (i.gate as GateWait | undefined) ?? null,
    ),
  holdText: (i) => holdText(i.wait as Held, i.command as string),
  recordedText: (i) =>
    recordedText(
      i.facts as RecordedFacts,
      i.here as string,
      i.now as number,
      i.words as RetryCommandWords,
    ),
  constant: (i) => ({ RECORDED_UNKNOWN_TEXT })[i.name as "RECORDED_UNKNOWN_TEXT"],
};

const LONE = "\ud83d";
const SINCE = Date.UTC(2026, 9, 25, 0, 59, 59);

/** Numbers for `toFixed(2)`: halves, edges, large, tiny, negative, and JSON's missing ones. */
const FIXED: readonly number[] = [
  0,
  -0,
  1,
  0.125,
  0.375,
  1.005,
  2.675,
  9.995,
  9.996,
  99.999,
  12.4,
  -0.125,
  -0.001,
  1e-7,
  1e20,
  1e21,
  123456789.125,
  Number.NaN,
  Number.POSITIVE_INFINITY,
  Number.NEGATIVE_INFINITY,
];

const c = (kind: string, name: string, input: Record<string, unknown>, tz?: string): TextCase => ({
  kind,
  name,
  input,
  ...(tz === undefined ? {} : { tz }),
});

function loadCases(): TextCase[] {
  return [
    ...FIXED.map((oneMinute) =>
      c("loadText", `one minute ${Object.is(oneMinute, -0) ? "-0" : oneMinute}`, {
        load: { oneMinute, cpus: 8 },
      }),
    ),
    c("loadText", "one CPU", { load: { oneMinute: 0.5, cpus: 1 } }),
    c("loadText", "not known", { load: { oneMinute: null, cpus: 1 } }),
    c("loadText", "not known on a fraction of CPUs", { load: { oneMinute: null, cpus: 1.5 } }),
    ...FIXED.map((loadPerCpu) =>
      c("loadPerCpuText", `${Object.is(loadPerCpu, -0) ? "-0" : loadPerCpu}`, { loadPerCpu }),
    ),
    c("loadPerCpuText", "not recorded", { loadPerCpu: null }),
    ...[null, 0.5, 0.999, 1, 2, Number.NaN].map((loadPerCpu) =>
      c("busyLoad", String(loadPerCpu), { loadPerCpu }),
    ),
  ];
}

function agoCases(): TextCase[] {
  const rows: [string, number][] = [
    ["now", 0],
    ["just under a minute", 59_999],
    ["a minute", 60_000],
    ["119 minutes", 119 * 60_000 + 59_999],
    ["two hours", 120 * 60_000],
    ["just under two days", 48 * 3_600_000 - 1],
    ["two days", 48 * 3_600_000],
    ["a year", 365 * 86_400_000],
    ["in the future", -5 * 60_000],
    ["not a number", Number.NaN],
    ["infinity", Number.POSITIVE_INFINITY],
    ["huge", 1e300],
  ];
  return rows.map(([name, ms]) => c("agoText", name, { ms }));
}

function waitsCases(): TextCase[] {
  const busy = { oneMinute: 12.4, cpus: 8 };
  const now = 1_000_000_000;
  const w = (name: string, reason: string, load: unknown, gate?: unknown) =>
    c("waitsText", name, { reason, load, ...(gate === undefined ? {} : { gate }) });
  return [
    w("environment", "environment", busy),
    w("load not known", "load", { oneMinute: null, cpus: 4 }),
    w("load below", "load", { oneMinute: 3.2, cpus: 8 }),
    w("load at the CPU count", "load", { oneMinute: 8, cpus: 8 }),
    w("no gate", "load", busy),
    w("gate never closed", "load", busy, { since: null, now }),
    w("gate closed a while", "load", busy, { since: now - 125_000, now }),
    w("gate closed, files apart", "load", busy, {
      since: now - 300_000,
      latest: now - 60_000,
      now,
    }),
    w("gate closed, files at one time", "load", busy, {
      since: now - 300_000,
      latest: now - 300_400,
      now,
    }),
    w("gate at its bound", "load", busy, { since: now - 600_000, now }),
    w("gate just under its bound", "load", busy, { since: now - 599_999, now }),
  ];
}

function holdCases(): TextCase[] {
  const h = (name: string, wait: unknown, command = "squeal") =>
    c("holdText", name, { wait, command }, "Europe/Warsaw");
  const grp = (lane: unknown, at = "edit", after: string[] = []) => ({
    kind: "group",
    group: "e2e",
    at,
    after,
    lane,
  });
  return [
    h("tier", { kind: "tier", since: SINCE }),
    h("fast, no run open", { kind: "fast", since: null }),
    h("fast, a run open", { kind: "fast", since: SINCE + 1000 }),
    h("slow", { kind: "slow", since: SINCE }),
    h("slot, why not recorded", { kind: "slot" }),
    ...["in use", "free", "held", "turn"].map((slot) => h(`slot, ${slot}`, { kind: "slot", slot })),
    h("pool", { kind: "pool" }),
    h("load", { kind: "load" }),
    h("idle", { kind: "idle" }),
    h("unknown", { kind: "unknown" }),
    h("group, commit", grp(null, "commit")),
    h("group, manual", grp(null, "manual")),
    h("group, edit, no lane", grp(null)),
    h("group, running", grp({ kind: "running", since: SINCE })),
    h(
      "group, waiting for earlier groups",
      grp({ kind: "waiting", for: "fast" }, "pause", ["unit", "api"]),
    ),
    h("group, waiting for an earlier group", grp({ kind: "waiting", for: "fast" })),
    h("group, slot", grp({ kind: "waiting", for: "slot" })),
    h("group, slot in use", grp({ kind: "waiting", for: "slot", slot: "in use" })),
    ...["pool", "load", "idle"].map((f) => h(`group, ${f}`, grp({ kind: "waiting", for: f }))),
    h("group, a lone surrogate command", grp({ kind: "waiting", for: "load" }), `sq${LONE}`),
  ];
}

function recordedCases(): TextCase[] {
  const now = Date.UTC(2026, 11, 12, 10, 0, 0);
  const facts = (over: Record<string, unknown> = {}) => ({
    worktreeId: "w-here",
    worktreeRoot: null,
    revision: 4,
    recordedAt: now - 180_000,
    loadPerCpu: 0.25,
    ...over,
  });
  const words = (path = "src/a.test.ts") => ({ command: "squeal", path });
  const r = (name: string, f: unknown, w = words()) =>
    c("recordedText", name, { facts: f, here: "w-here", now, words: w });
  const outcomes = ["pending", "passed", "failed", "unknown", "cancelled"];
  return [
    r("here, quiet load", facts()),
    r("another worktree, its root", facts({ worktreeId: "w-2", worktreeRoot: "../other ż" })),
    r("another worktree, no root", facts({ worktreeId: `w-${LONE}` })),
    r("no recorded time", facts({ recordedAt: undefined })),
    r("load not recorded", facts({ loadPerCpu: null })),
    r("busy load, no retry", facts({ loadPerCpu: 1 })),
    r("busy load, a path to quote", facts({ loadPerCpu: 2.5 }), words("src/it's a.test.ts")),
    r("busy load, a lone surrogate path", facts({ loadPerCpu: 2.5 }), words(`src/${LONE}.ts`)),
    r("busy load, no earlier pass", facts({ loadPerCpu: 3, noEarlierPass: true })),
    r("no earlier pass, quiet load", facts({ noEarlierPass: true })),
    r("a remote", facts({ remote: "vm-1" })),
    r("a managed container", facts({ remote: "container backend", loadPerCpu: 1.5 })),
    ...outcomes.flatMap((outcome) =>
      ["load", "environment"].map((reason) =>
        r(`retry ${reason}, ${outcome}`, facts({ loadPerCpu: 2, retry: { reason, outcome } })),
      ),
    ),
    r("recorded in the future", facts({ recordedAt: now + 600_000 })),
    r(
      "recorded days ago, a fractional revision",
      facts({ recordedAt: now - 5 * 86_400_000, revision: 4.5 }),
    ),
    c("ranWhereText", "container", { remote: "container backend", label: "on remote" }),
    c("ranWhereText", "remote", { remote: "vm-1", label: "on" }),
    c("ranWhereText", "container without its space", { remote: "containerx", label: "on remote" }),
    c("constant", "RECORDED_UNKNOWN_TEXT", { name: "RECORDED_UNKNOWN_TEXT" }),
  ];
}

export function retryCases(): TextCase[] {
  return [...loadCases(), ...agoCases(), ...waitsCases(), ...holdCases(), ...recordedCases()];
}
