import {
  followedGroupsText,
  groupRunText,
  groupTierLines,
  groupWhenText,
  requestedOf,
} from "../../../src/core/state/group-text.js";
import {
  holdsText,
  slotWaitText,
  slowAffectedText,
  slowTierText,
} from "../../../src/core/state/slow-text.js";
import type { SlowSlotHolders } from "../../../src/core/types/standing.js";
import type {
  GroupTierState,
  SlotWait,
  SlowPendingCounts,
  StatusHeader,
} from "../../../src/core/types/status.js";
import type { Kinds, TextCase } from "./case.js";

/*
 * Row 032-17: the slow-tier line (`slowTierText`), the slow files among
 * the affected checks (`slowAffectedText`) and the group lines
 * (`groupTierLines`), with the exported helpers they share. A header
 * holds only the fields the texts read.
 */

type Header = StatusHeader & { readonly slowSlot?: SlowSlotHolders };
type Group = GroupTierState;

export const TIER_KINDS: Kinds = {
  slowTierText: (i) => slowTierText(i.header as Header, i.command as string),
  slowAffectedText: (i) =>
    slowAffectedText(i.slow as SlowPendingCounts | undefined, i.command as string),
  groupTierLines: (i) =>
    groupTierLines(i.header as Header, i.command as string, i.only as string[] | undefined),
  slotWaitText: (i) => slotWaitText(i.slot as string, i.why as SlotWait),
  holdsText: (i) => holdsText(i.maxHolds as number | undefined),
  followedGroupsText: (i) => followedGroupsText(i.after as string[]),
  groupWhenText: (i) => groupWhenText(i.group as Group),
  groupRunText: (i) => groupRunText(i.group as Group, i.command as string, i.open as number),
  requestedOf: (i) => requestedOf(i.group as Group),
};

const LONE = "\udc00";
/** 2026-07-01 12:34:56 UTC, 14:34 in Warsaw. */
const SINCE = Date.UTC(2026, 6, 1, 12, 34, 56);
const TZ = "Europe/Warsaw";

const lane = (over: Record<string, unknown> = {}) => ({
  testFiles: 4,
  current: 0,
  pending: 4,
  notRun: 0,
  currentAt: null,
  activity: null,
  ...over,
});
const running = (over: Record<string, unknown> = {}) => ({
  kind: "running",
  path: "e2e/a.test.ts",
  since: SINCE,
  lastDurationMs: 72_000,
  ...over,
});
const waiting = (wait: string, slot?: SlotWait) => ({
  kind: "waiting",
  for: wait,
  ...(slot === undefined ? {} : { slot }),
});
const header = (over: Record<string, unknown>) => ({ revision: 7, ...over });
const live = (permits: number, self?: true) => ({
  kind: "live",
  permits,
  pid: 1,
  worktreeId: "w",
  root: null,
  since: 0,
  heldMs: 0,
  ...(self === undefined ? {} : { self }),
});

const slow = (
  name: string,
  tier: Record<string, unknown> | undefined,
  over: Record<string, unknown> = {},
): TextCase => ({
  kind: "slowTierText",
  name,
  input: {
    header: header({ ...(tier === undefined ? {} : { slowTier: tier }), ...over }),
    command: "squeal",
  },
  tz: TZ,
});

function slowCases(): TextCase[] {
  const slots: SlotWait[] = ["in use", "free", "held", "turn"];
  return [
    slow("no slow tier", undefined),
    slow("none listed", lane({ testFiles: 0, pending: 0 })),
    slow("none listed, not run", lane({ testFiles: 0, pending: 0, notRun: 2 })),
    slow("all current", lane({ current: 4, pending: 0, currentAt: 3 })),
    slow("current over a range", lane({ current: 2, pending: 2, currentAt: 3, currentUpTo: 6 })),
    slow("current at no revision", lane({ current: 1, pending: 3 })),
    slow("pending, no activity", lane()),
    slow("running one", lane({ pending: 1, testFiles: 1, activity: running() })),
    slow("running one, no earlier run", lane({ activity: running({ lastDurationMs: null }) })),
    slow(
      "running three, late",
      lane({ pending: 3, testFiles: 3, activity: running({ paths: ["a.ts", "b.ts", "c.ts"] }) }),
      { daemon: { state: "down" } },
    ),
    slow(
      "running two of more pending",
      lane({ activity: running({ paths: ["a.ts", `ż${LONE}.ts`] }) }),
      { daemon: { state: "alive" } },
    ),
    slow(
      "running with an empty paths list",
      lane({ pending: 0, activity: running({ paths: [] }) }),
    ),
    ...["fast", "idle", "slot", "pool", "load"].map((w) =>
      slow(`waiting for ${w}`, lane({ activity: waiting(w) })),
    ),
    ...slots.map((why) =>
      slow(`waiting for the slot, ${why}`, lane({ activity: waiting("slot", why) })),
    ),
    slow("waiting for a slot others hold", lane({ activity: waiting("slot", "in use") }), {
      slowSlot: { permits: 2, holders: [live(1), live(1)] },
    }),
    slow("waiting for a slot this worktree holds", lane({ activity: waiting("slot") }), {
      slowSlot: { permits: 2, holders: [live(1), live(1, true)] },
    }),
    slow("waiting for a slot a stale holder shares", lane({ activity: waiting("slot") }), {
      slowSlot: { permits: 2, holders: [live(1), { ...live(1), kind: "stale" }] },
    }),
    slow("waiting for a slot partly held", lane({ activity: waiting("slot") }), {
      slowSlot: { permits: 2, holders: [live(1), { kind: "missing", permits: 0 }] },
    }),
    slow("waiting for a slot with no permits", lane({ activity: waiting("slot") }), {
      slowSlot: { permits: 0, holders: [] },
    }),
    slow("waiting, late", lane({ activity: waiting("idle") }), { daemon: { state: "down" } }),
    slow("not run, none pending", lane({ pending: 0, notRun: 4 })),
    slow("not run and pending", lane({ pending: 2, notRun: 2 })),
    slow("Stop waits, once", lane({ stopWaitMs: 120_000 })),
    slow("Stop waits, one hold", { ...lane({ stopWaitMs: 90_500 }), maxHolds: 1 }),
    slow("Stop waits, three holds", { ...lane({ stopWaitMs: 59_000 }), maxHolds: 3 }),
    slow("pauses only", { ...lane({ current: 1, pending: 3, currentAt: 2 }), pausesOnly: true }),
    slow("one open file", lane({ testFiles: 2, current: 1, pending: 1, currentAt: 5 })),
    slow("more current than listed", lane({ testFiles: 2, current: 3, pending: 0, currentAt: 5 })),
    {
      ...slow("a command with a lone surrogate", lane()),
      input: { header: header({ slowTier: lane() }), command: `sq${LONE}` },
    },
  ];
}

function affectedCases(): TextCase[] {
  const counts = (testFiles: number, files?: readonly { project: string; path: string }[]) => ({
    testFiles,
    checks: 9,
    testFilesWithoutChecks: 0,
    ...(files === undefined ? {} : { files }),
  });
  const f = (path: string, project = "") => ({ project, path });
  const rows: [string, unknown][] = [
    ["none", undefined],
    ["zero", counts(0)],
    ["one, not named", counts(1)],
    ["three, not named", counts(3)],
    ["one named", counts(1, [f("a.ts")])],
    ["two named", counts(2, [f("a.ts"), f("b.ts", "web")])],
    ["three named", counts(3, [f("a.ts"), f("b.ts"), f(`ż${LONE}.ts`)])],
    ["two of five named", counts(5, [f("a.ts"), f("b.ts")])],
    ["an empty list", counts(2, [])],
  ];
  return rows.map(([name, s]) => ({
    kind: "slowAffectedText",
    name,
    input: s === undefined ? { command: "squeal" } : { slow: s, command: "squeal" },
  }));
}

const group = (name: string, at: string, over: Record<string, unknown> = {}) => ({
  ...lane(),
  name,
  at,
  after: [],
  quietMs: 0,
  ...over,
});

function groupCases(): TextCase[] {
  const lines = (
    name: string,
    groups: unknown[],
    over: Record<string, unknown> = {},
    only?: string[],
  ): TextCase => ({
    kind: "groupTierLines",
    name,
    input: {
      header: header({ groupTiers: groups, ...over }),
      command: "squeal",
      ...(only === undefined ? {} : { only }),
    },
    tz: TZ,
  });
  const g = group;
  return [
    lines("no groups", []),
    {
      kind: "groupTierLines",
      name: "no groupTiers",
      input: { header: header({}), command: "squeal" },
    },
    lines("all current or none listed", [
      g("unit", "edit", { current: 4, pending: 0, currentAt: 2 }),
      g("none", "edit", { testFiles: 0, pending: 0 }),
    ]),
    lines("edit, running after a quiet bound", [
      g("e2e", "edit", {
        quietMs: 30_000,
        after: ["unit"],
        activity: running(),
        pending: 1,
        testFiles: 1,
      }),
    ]),
    lines(
      "edit, running several, late",
      [g("e2e", "edit", { activity: running({ paths: ["a.ts", "b.ts", "c.ts", "d.ts"] }) })],
      { daemon: { state: "down" } },
    ),
    lines("pause after two groups, waiting for them", [
      g("browser", "pause", { after: ["unit", "api"], activity: waiting("fast") }),
    ]),
    lines("stop after three groups", [
      g("browser", "stop", { after: ["a", "b", "c"], activity: waiting("fast") }),
    ]),
    lines("waiting for an earlier group", [g("browser", "pause", { activity: waiting("fast") })]),
    lines(
      "waiting for the slot, each why",
      (["in use", "free", "held", "turn"] as const).map((why) =>
        g(`g-${why}`, "edit", { activity: waiting("slot", why) }),
      ),
    ),
    lines(
      "waiting for capacity, idle, pool, load",
      ["slot", "idle", "pool", "load"].map((w) => g(`g-${w}`, "edit", { activity: waiting(w) })),
    ),
    lines("commit, waiting for a commit", [
      g("int", "commit", { pendingOutside: ["a.ts", "b.ts", "c.ts", "d.ts"] }),
    ]),
    lines("commit, outside names not all", [g("int", "commit", { pendingOutside: ["a.ts"] })]),
    lines("commit, some requested", [
      g("int", "commit", { requested: 1, pendingOutside: ["b.ts", "c.ts", "d.ts"] }),
    ]),
    lines("commit, some requested, not run", [
      g("int", "commit", { requested: 2, notRun: 1, testFiles: 5 }),
    ]),
    lines("commit, all requested", [g("int", "commit", { requested: 4 })]),
    lines("commit, all requested, not run, Stop waits", [
      g("int", "commit", { requested: 9, notRun: 2, testFiles: 6, stopWaitMs: 60_000 }),
    ]),
    lines("commit, running", [g("int", "commit", { activity: running() })]),
    lines("manual, pending", [g("perf", "manual", { pendingOutside: [] })]),
    lines("manual, none pending, not run", [g("perf", "manual", { pending: 0, notRun: 4 })]),
    lines("manual, requested one", [g("perf", "manual", { requested: 1 })]),
    lines("edit, current, pending and not run", [
      g("e2e", "edit", {
        testFiles: 6,
        current: 2,
        currentAt: 3,
        currentUpTo: 5,
        pending: 2,
        notRun: 2,
      }),
    ]),
    lines("one open file at edit", [
      g("e2e", "edit", { testFiles: 2, current: 1, currentAt: 1, pending: 1 }),
    ]),
    lines("only the named group", [g("a", "edit"), g("b", "pause")], {}, ["b"]),
    lines("only none", [g("a", "edit")], {}, []),
    lines("a name with a lone surrogate", [
      g(`ż${LONE}`, "pause", { after: [`u${LONE}`], activity: waiting("slot") }),
    ]),
  ];
}

function helperCases(): TextCase[] {
  const helper = (kind: string, name: string, input: Record<string, unknown>): TextCase => ({
    kind,
    name,
    input,
  });
  return [
    ...(["in use", "free", "held", "turn"] as const).map((why) =>
      helper("slotWaitText", why, { slot: `the ${LONE} group's slot`, why }),
    ),
    helper("holdsText", "none", {}),
    ...[0, 1, 2, 1.5, -1].map((maxHolds) => helper("holdsText", String(maxHolds), { maxHolds })),
    helper("holdsText", "not a number", { maxHolds: Number.NaN }),
    helper("followedGroupsText", "none", { after: [] }),
    helper("followedGroupsText", "one", { after: ["unit"] }),
    helper("followedGroupsText", "three", { after: ["a", "b", `c${LONE}`] }),
    ...["edit", "pause", "stop", "commit", "manual"].map((at) =>
      helper("groupWhenText", at, { group: group("g", at, { after: ["unit"], quietMs: 1500 }) }),
    ),
    helper("groupWhenText", "edit without a quiet bound", { group: group("g", "edit") }),
    helper("groupRunText", "edit, running, one", {
      group: group("g", "edit", { activity: running() }),
      command: "squeal",
      open: 1,
    }),
    helper("groupRunText", "edit, waiting", {
      group: group("g", "edit", { activity: waiting("idle") }),
      command: "squeal",
      open: 2,
    }),
    helper("groupRunText", "edit, not run", {
      group: group("g", "edit", { notRun: 1 }),
      command: "squeal",
      open: 2,
    }),
    helper("groupRunText", "pause", { group: group("g", "pause"), command: "sq", open: 3 }),
    helper("groupRunText", "commit, all requested", {
      group: group("g", "commit", { requested: 4 }),
      command: "squeal",
      open: 4,
    }),
    helper("requestedOf", "none", { group: group("g", "commit") }),
    helper("requestedOf", "fewer", { group: group("g", "commit", { requested: 2 }) }),
    helper("requestedOf", "more than pending", { group: group("g", "commit", { requested: 9 }) }),
  ];
}

export function tierCases(): TextCase[] {
  return [...slowCases(), ...affectedCases(), ...groupCases(), ...helperCases()];
}
