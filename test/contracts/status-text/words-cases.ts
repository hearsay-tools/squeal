import { formatCheck, parseCheck } from "../../../src/core/state/check-name.js";
import { clockText } from "../../../src/core/state/slow-text.js";
import {
  cap,
  durationText,
  excludedFilesText,
  excludedProjectsText,
  listPaths,
  plural,
  shellWord,
  testFileText,
  timeText,
  utcTimeText,
} from "../../../src/core/text.js";
import type { CheckId } from "../../../src/core/types/check.js";
import type { TestFileRef } from "../../../src/core/types/keys.js";
import type { Kinds, TextCase } from "./case.js";

/*
 * Row 032-17: `src/core/text.ts`, `state/check-name.ts` and the clock
 * texts (`timeText`, `utcTimeText`, `clockText`), each from the real
 * function.
 */

const LONE = "\ud800";
const PAIR = "😀";

export const WORD_KINDS: Kinds = {
  plural: (i) => plural(i.count as number, i.word as string),
  testFileText: (i) => testFileText(i.file as TestFileRef),
  cap: (i) => cap(i.text as string, i.max as number),
  durationText: (i) => durationText(i.ms as number, i.round === "floor" ? Math.floor : Math.round),
  shellWord: (i) => shellWord(i.word as string),
  listPaths: (i) => listPaths(i.paths as string[], i.max as number | undefined),
  excludedProjectsText: (i) => excludedProjectsText(i.entries as string[]),
  excludedFilesText: (i) => excludedFilesText(i.globs as string[]),
  timeText: (i) => timeText(i.at as number),
  utcTimeText: (i) => utcTimeText(i.at as number),
  clockText: (i) => clockText(i.at as number),
  formatCheck: (i) => formatCheck(i.check as CheckId),
  parseCheck: (i) => parseCheck(i.name as string),
};

const each = <T>(
  kind: string,
  rows: readonly (readonly [string, T])[],
  input: (t: T) => Record<string, unknown>,
  tz?: string,
): TextCase[] =>
  rows.map(([name, t]) => ({ kind, name, input: input(t), ...(tz === undefined ? {} : { tz }) }));

/** 2026-03-29 01:00 UTC: Warsaw moves from +01:00 to +02:00. */
const SPRING = Date.UTC(2026, 2, 29, 1, 0, 0);
/** 2026-10-25 01:00 UTC: back to +01:00. */
const AUTUMN = Date.UTC(2026, 9, 25, 1, 0, 0);

const INSTANTS: readonly (readonly [string, number])[] = [
  ["epoch", 0],
  ["a second before spring forward", SPRING - 1000],
  ["at spring forward", SPRING],
  ["a second before fall back", AUTUMN - 1000],
  ["at fall back", AUTUMN],
  ["midsummer noon", Date.UTC(2026, 6, 1, 12, 34, 56)],
  ["a fraction of a millisecond", 1.9],
  ["a negative fraction", -0.5],
  ["a millisecond before the epoch", -1],
  ["1900, local mean time", Date.UTC(1900, 0, 1)],
  ["the last valid instant", 8.64e15],
  ["the first valid instant", -8.64e15],
  ["past the range", 8.64e15 + 1],
  ["not a number", Number.NaN],
  ["infinity", Number.POSITIVE_INFINITY],
];

const ZONES = ["UTC", "Europe/Warsaw", "Asia/Kolkata", "America/St_Johns"];

const clockCases = (kind: string): TextCase[] =>
  ZONES.flatMap((tz) =>
    each(
      kind,
      INSTANTS.map(([n, at]) => [`${n} in ${tz}`, at] as const),
      (at) => ({ at }),
      tz,
    ),
  );

const check = (kind: CheckId["kind"], project: string, testPath: string, fullName = ""): CheckId =>
  kind === "test" ? { kind, project, testPath, fullName } : { kind, project, testPath };

export function wordCases(): TextCase[] {
  return [
    ...each(
      "plural",
      [
        ["zero", 0],
        ["one", 1],
        ["two", 2],
        ["a half", 0.5],
        ["minus one", -1],
        ["negative zero", -0],
        ["a large count", 1e21],
        ["not a number", Number.NaN],
      ] as const,
      (count) => ({ count, word: "check" }),
    ),
    ...each(
      "testFileText",
      [
        ["default project", { project: "", path: "src/a.test.ts" }],
        ["a project", { project: "web", path: "src/a.test.ts" }],
        ["non-ASCII path", { project: "zażółć", path: `src/ąę/${PAIR}.test.ts` }],
        ["lone surrogate", { project: LONE, path: `a${LONE}.ts` }],
      ] as const,
      (file) => ({ file }),
    ),
    ...each(
      "cap",
      [
        ["shorter", ["abc", 5]],
        ["exactly max", ["abcde", 5]],
        ["cut", ["abcdefgh", 6]],
        ["cut inside a pair", [`ab${PAIR}cd`, 6]],
        ["max below three", ["abcdef", 2]],
        ["max zero", ["abcdef", 0]],
        ["lone surrogate kept", [`${LONE}${LONE}xyz`, 4]],
        ["non-ASCII", ["żółwie żółte", 8]],
        // Review Wave 3 N2: `max` is any number; `slice` coerces `max - 3`.
        ["max NaN", ["abcdef", Number.NaN]],
        ["max a fraction", ["abcdef", 4.5]],
        ["max a fraction that rounds the end to -0", ["abc", 2.5]],
        ["max a fraction above the length", ["abc", 3.5]],
        ["max -0", ["abcdef", -0]],
        ["max negative, end before the start", ["abcdef", -10]],
        ["max negative fraction", ["abcdef", -1.5]],
        ["max Infinity", ["abcdef", Number.POSITIVE_INFINITY]],
        ["max -Infinity", ["abcdef", Number.NEGATIVE_INFINITY]],
        ["max past 2^53", ["abcdef", 1e300]],
      ] as const,
      ([text, max]) => ({ text, max }),
    ),
    ...each(
      "durationText",
      [
        ["zero", [0, "round"]],
        ["a half second rounds up", [500, "round"]],
        ["just under a minute", [59_499, "round"]],
        ["rounds to a minute", [59_500, "round"]],
        ["a minute and seconds", [72_000, "round"]],
        ["ten minutes", [600_000, "round"]],
        ["floor holds under the bound", [599_999, "floor"]],
        ["floor at the bound", [600_000, "floor"]],
        ["negative", [-5000, "round"]],
        ["a small negative rounds to -0", [-400, "round"]],
        ["an hour", [3_600_000, "round"]],
        ["huge", [1e25, "round"]],
        ["not a number", [Number.NaN, "round"]],
        ["infinity", [Number.POSITIVE_INFINITY, "floor"]],
        ["a half below zero", [-500, "round"]],
        ["fractional", [1234.5, "floor"]],
      ] as const,
      ([ms, round]) => ({ ms, round }),
    ),
    ...each(
      "shellWord",
      [
        ["safe", "src/a-b_c.test.ts"],
        ["with a space", "a b"],
        ["with a quote", "it's"],
        ["empty", ""],
        ["signs", "@%+=:,./-"],
        ["dollar", "$HOME"],
        ["non-ASCII", "ż.ts"],
        ["lone surrogate", `a${LONE}`],
      ] as const,
      (word) => ({ word }),
    ),
    ...each(
      "listPaths",
      [
        ["none", [[], undefined]],
        ["one", [["a"], undefined]],
        ["five", [["a", "b", "c", "d", "e"], undefined]],
        ["six", [["a", "b", "c", "d", "e", "f"], undefined]],
        ["max two of four", [["a", "b", "c", `d${LONE}`], 2]],
        // Review Wave 3 N2: `max` is any number; `slice` coerces it, the count is a double.
        ["max NaN", [["a", "b"], Number.NaN]],
        ["max a fraction", [["a", "b", "c"], 1.5]],
        ["max -0", [["a", "b"], -0]],
        ["max negative", [["a", "b", "c"], -1]],
        ["max negative past the start", [["a", "b", "c"], -5]],
        ["max negative fraction", [["a", "b", "c"], -1.5]],
        ["max Infinity", [["a", "b"], Number.POSITIVE_INFINITY]],
        ["max -Infinity", [["a", "b"], Number.NEGATIVE_INFINITY]],
        ["max zero", [["a", "b"], 0]],
      ] as const,
      ([paths, max]) => (max === undefined ? { paths } : { paths, max }),
    ),
    ...each(
      "excludedProjectsText",
      [
        ["none", []],
        ["one name", ["web"]],
        ["two names", ["web", "api"]],
        ["three names", ["a", "b", "c"]],
        ["one pattern", ["e2e-*"]],
        ["two patterns", ["e2e-*", "*-slow"]],
        ["names and patterns", ["web", "e2e-*", "api"]],
        ["quotes and surrogates", [`we"b`, `${LONE}*`]],
      ] as const,
      (entries) => ({ entries }),
    ),
    ...each(
      "excludedFilesText",
      [
        ["none", []],
        ["one", ["**/*.e2e.ts"]],
        ["two", ["a/**", "b/**"]],
        ["three", ["a", "b", "c"]],
        ["four", ["a", "b", "c", "d"]],
        ["five", ["a", "b", "c", "d", "e"]],
        ["non-ASCII", ["ż/**", `${LONE}`]],
      ] as const,
      (globs) => ({ globs }),
    ),
    ...clockCases("timeText"),
    ...clockCases("clockText"),
    ...each("utcTimeText", INSTANTS, (at) => ({ at })),
    ...each(
      "formatCheck",
      [
        ["test, default project", check("test", "", "src/a.test.ts", "suite > works")],
        ["test, a project", check("test", "web", "src/a.test.ts", "works")],
        ["file-level", check("file", "", "src/a.test.ts")],
        ["file-level, a project", check("file", "web", "src/a.test.ts")],
        ["setup", check("setup", "", "test/setup.ts")],
        ["setup without a path", check("setup", "web", "")],
        [
          "non-ASCII and a lone surrogate",
          check("test", `p${LONE}`, "src/ż.test.ts", `${PAIR} > ${LONE}`),
        ],
      ] as const,
      (c) => ({ check: c }),
    ),
    ...each(
      "parseCheck",
      [
        ["empty", ""],
        ["only spaces", "  　 "],
        ["a test", "src/a.test.ts > suite > works"],
        ["a project's test", "[web] src/a.test.ts > works"],
        ["file-level", "src/a.test.ts (file-level)"],
        ["a bare path", "src/a.test.ts"],
        ["setup", "[web] test/setup.ts (global setup)"],
        ["setup without a path", "(global setup)"],
        ["a bracket without a space", "[web]src/a.ts"],
        ["a bracket and nothing after", "[web] "],
        ["a second bracket", "[a]b] x > y"],
        ["an empty project", "[] a.ts > t"],
        ["trimmed", "﻿ a.ts > t \n"],
        ["setup with space before", "a.ts   \t(global setup)"],
        ["arrow in the name", "a.ts > b > c"],
        ["lone surrogate", `[${LONE}] a${LONE}.ts > ${PAIR}`],
      ] as const,
      (name) => ({ name }),
    ),
  ];
}
