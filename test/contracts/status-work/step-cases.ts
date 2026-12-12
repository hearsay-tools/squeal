import { onHoldText } from "../../../src/core/status/holds.js";
import {
  batchText,
  nextStep,
  remainderSeconds,
  type Step,
} from "../../../src/core/status/next-step.js";
import {
  fill,
  fromBase,
  reasonWords,
  stepCommand,
  stepText,
} from "../../../src/core/status/next-step-text.js";
import { startText } from "../../../src/core/status/outstanding-text.js";
import { slotHoldersText } from "../../../src/core/status/slot-holders.js";
import {
  keptYieldText,
  laneText,
  noKeptYieldText,
  overrunText,
  runText,
  waitedRunText,
} from "../../../src/core/status/tier-text.js";
import type {
  BatchPlace,
  FileOverrun,
  LastYield,
  SlowSlotHolders,
  Standing,
  StatusHold,
  WaitedRun,
} from "../../../src/core/types/standing.js";
import type { StatusSnapshot } from "../../../src/core/types/status.js";
import type { Kinds, TextCase } from "../status-text/case.js";
import { T } from "./daemon-cases.js";
import { BATCHES, HOLDS, LAST_YIELDS, OVERRUNS, SLOTS, T2 } from "./fixtures.js";
import { standingCases } from "./standing-cases.js";

/*
 * Row 032-19: `nextStep` over every standing, its words (`next-step-text.ts`),
 * the tier texts (`tier-text.ts`) and the helpers they call. Clock texts run
 * in Warsaw time around the 2026-10-25 fall-back change, where 02:30 is read
 * twice.
 */

type In = Record<string, unknown>;

export const STEP_KINDS: Kinds = {
  nextStep: (i) => nextStep(i.standing as Standing, { named: i.named as boolean }),
  stepText: (i) => stepText(i.step as Step, i.paths as string[], i.command as string),
  reasonWords: (i) =>
    reasonWords(
      nextStep(i.standing as Standing, { named: false }),
      i.paths as string[],
      i.command as string,
    ),
  stepCommand: (i) => stepCommand(i.step as Step, i.paths as string[], i.command as string),
  fill: (i) => fill(i.text as string, i.cmd as string | null, i.command as string, i.it as string),
  fromBase: (i) => fromBase(i.base as string | undefined, i.path as string),
  laneText: (i) => laneText(i.lane as string),
  runText: (i) =>
    runText(
      i.lane as string,
      i.since as number | null,
      i.files as number | undefined,
      i.ended as number | undefined,
    ),
  waitedRunText: (i) => waitedRunText(i.run as WaitedRun),
  keptYieldText: (i) => keptYieldText(i.last as LastYield),
  noKeptYieldText: (i) => noKeptYieldText(i.since as number),
  overrunText: (i) => overrunText(i.overrun as FileOverrun),
  batchText: (i) => batchText(i.batch as BatchPlace | undefined),
  remainderSeconds: (i) => remainderSeconds(i.ms as number),
  slotHoldersText: (i) => slotHoldersText(i.slot as SlowSlotHolders),
  onHoldText: (i) => onHoldText(i.hold as StatusHold),
  startText: (i) => startText(i.daemon as StatusSnapshot["daemon"], i.locked as boolean),
};

const WARSAW = "Europe/Warsaw";

const c = (kind: string, name: string, input: In, tz?: string): TextCase =>
  tz === undefined ? { kind, name, input } : { kind, name, input, tz };

const file = (n: number) => `test/t${n}.test.ts`;

export function stepCases(): TextCase[] {
  const sq = "squeal";
  const paths = (n: number) => Array.from({ length: n }, (_, i) => file(i));
  const steps: Record<string, Step> = {
    retry: { kind: "retry" },
    "retry with all and a note": { kind: "retry", note: " ({it} may time out again)", all: 1 },
    "retry with all": { kind: "retry", all: 40 },
    "retry again": { kind: "retry", again: true },
    command: {
      kind: "command",
      args: "run --all --wait",
      text: "{command} waits for {its} run of {it}",
    },
    "command said": { kind: "command", args: "run --slow", text: "", said: true },
    shell: { kind: "shell", command: "pnpm install", text: "{command} installs them" },
    none: { kind: "none", text: "`{squeal} status --json` lists {its} state" },
    "none, empty": { kind: "none", text: "" },
  };
  const stepRows = Object.entries(steps).flatMap(([name, step]) =>
    [0, 1, 3, 4].map((n) =>
      c("stepText", `${name}, ${n} paths`, { step, paths: paths(n), command: sq }),
    ),
  );
  const oddPaths = ["a b.test.ts", "x$&y.test.ts", "{it}.test.ts", "q'$`.test.ts"];
  return [
    ...standingCases(),
    ...stepRows,
    c("stepText", "retry, paths that quote, a dollar and a placeholder", {
      step: steps.retry,
      paths: oddPaths.slice(0, 3),
      command: sq,
    }),
    c("stepText", "command, a dollar in the CLI's name", {
      step: steps.command,
      paths: [],
      command: "a$'b",
    }),
    ...Object.entries(steps).map(([name, step]) =>
      c("stepCommand", name, { step, paths: paths(2), command: "npx squeal" }),
    ),
    c("stepCommand", "retry, four paths", { step: steps.retry, paths: paths(4), command: sq }),
    c("stepCommand", "retry, odd paths", {
      step: steps["retry again"],
      paths: oddPaths.slice(1, 2),
      command: sq,
    }),
    c("reasonWords", "stale, one path with a dollar", {
      standing: { kind: "stale", verdict: "fail", lookupOnly: false },
      paths: ["a$&b.test.ts"],
      command: sq,
    }),
    c("reasonWords", "no-daemon, no path", {
      standing: { kind: "no-daemon", since: null, revision: 3 },
      paths: [],
      command: sq,
    }),
    ...(
      [
        ["no command", "do {command} for {it}", null, "it"],
        ["a command, them", "{command}; {squeal}; {its} {it}", "squeal retry a", "them"],
        ["each dollar pattern", "<{command}>", "x $$ $& $` $' $1 $< $", "it"],
        ["a placeholder inside the command", "{command} {it}", "squeal {it} {squeal}", "it"],
        ["a pattern after the last match", "a{it}b{it}c", null, "$'"],
        ["no placeholder", "plain", "c", "it"],
        ["lone surrogates", "\ud800{its}\udc00", "\udfff", "them"],
      ] as const
    ).map(([name, text, cmd, it]) => c("fill", name, { text, cmd, command: sq, it })),
    c("fill", "a CLI name with patterns", {
      text: "{squeal} {squeal}",
      cmd: null,
      command: "$`-$'",
      it: "it",
    }),
    ...(
      [
        ["no base", undefined, "src/a.test.ts"],
        ["the root", "", "src/a.test.ts"],
        ["an absolute base", "/home/x", "src/a.test.ts"],
        ["a parent of the path", "src", "src/a.test.ts"],
        ["a deeper parent", "src/a", "src/a/b/c.test.ts"],
        ["a sibling", "test", "src/x.test.ts"],
        ["two levels apart", "a/b", "c/d.test.ts"],
        ["the path itself", "src/a.test.ts", "src/a.test.ts"],
        ["a prefix that is not a parent", "src/ab", "src/a/x.ts"],
        ["a prefix of a name", "src/a", "src/ab/x.ts"],
        ["dots and slashes in the base", "./src//a/./", "src/a/x.ts"],
        ["a base that climbs back", "src/../test", "test/x.ts"],
        ["a trailing slash", "src/", "src/x.ts"],
        ["non-ASCII", "zażółć", "zażółć/gęślą.test.ts"],
        ["lone surrogates", "\ud800", "\ud800/\udc00.ts"],
      ] as const
    ).map(([name, base, path]) =>
      c("fromBase", name, base === undefined ? { path } : { base, path }),
    ),
    ...[
      "vitest",
      "",
      "slow:",
      "slow:vitest",
      "slowpoke",
      "group:",
      "group:e2e",
      "group:e2e:",
      "group:e2e:vitest",
      "group:a:b:c",
      "group:\ud800:x",
      "groups:e2e",
    ].map((lane) => c("laneText", JSON.stringify(lane), { lane })),
    c("runText", "one file", { lane: "vitest", since: T }, WARSAW),
    c("runText", "no time", { lane: "slow:vitest", since: null, files: 1 }),
    c(
      "runText",
      "four files, one ended",
      { lane: "vitest", since: T2, files: 4, ended: 1 },
      WARSAW,
    ),
    c(
      "runText",
      "two files, none counted",
      { lane: "group:e2e:vitest", since: T, files: 2 },
      WARSAW,
    ),
    c("runText", "NaN files", { lane: "vitest", since: null, files: Number.NaN }),
    c("runText", "zero files", { lane: "vitest", since: null, files: 0, ended: 0 }),
    c("waitedRunText", "a tier", { run: { lane: "vitest", since: T, files: 4, ended: 2 } }, WARSAW),
    c("waitedRunText", "one file", { run: { lane: "vitest", since: T2, files: 1 } }, WARSAW),
    ...Object.entries(LAST_YIELDS).map(([name, last]) =>
      c("keptYieldText", name, { last }, WARSAW),
    ),
    c("noKeptYieldText", "after the change", { since: T2 }, WARSAW),
    ...Object.entries(OVERRUNS).map(([name, o]) => c("overrunText", name, { overrun: o }, WARSAW)),
    c("batchText", "none", {}, WARSAW),
    ...Object.entries(BATCHES).map(([name, batch]) => c("batchText", name, { batch }, WARSAW)),
    ...(
      [
        ["half a second", 499],
        ["a half rounds up", 1_500],
        ["negative", -2_000],
        ["rounds to -0", -400],
        ["NaN", Number.NaN],
      ] as const
    ).map(([name, ms]) => c("remainderSeconds", name, { ms })),
    ...Object.entries(SLOTS).map(([name, slot]) => c("slotHoldersText", name, { slot })),
    ...Object.entries(HOLDS).map(([name, hold]) => c("onHoldText", name, { hold })),
    ...(
      [
        ["alive, not locked", { state: "alive", lastHeartbeatAt: T }, false],
        ["alive, locked", { state: "alive", lastHeartbeatAt: T }, true],
        ["down, nothing read", { state: "down", since: null }, false],
        ["down, locked", { state: "down", since: null }, true],
        ["down, starting", { state: "down", since: T, startingSince: T2 }, false],
        [
          "down, a hook's spawn mark",
          { state: "down", since: T, startingSince: T2, startMark: "spawn" },
          false,
        ],
        ["down, locked with a start mark", { state: "down", since: T, startMark: "start" }, true],
        [
          "a start stopped, with a time",
          { state: "down", since: T, startingSince: T2, startStopped: true },
          false,
        ],
        ["a start stopped, no time", { state: "down", since: null, startStopped: true }, true],
        [
          "a start stopped at an invalid time",
          { state: "down", since: null, startingSince: 1e16, startStopped: true },
          false,
        ],
      ] as const
    ).map(([name, daemon, locked]) => c("startText", name, { daemon, locked })),
  ];
}
