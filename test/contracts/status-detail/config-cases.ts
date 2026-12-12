import { codeStatusLines, coverageStatusLines } from "../../../src/core/status/code-status.js";
import { configProblemsLine } from "../../../src/core/status/config-problems.js";
import { ignoredConfigLines } from "../../../src/core/status/ignored-config.js";
import { importDefaultLines, importLines } from "../../../src/core/status/import-lines.js";
import { lintStatusPart } from "../../../src/core/status/lint-status.js";
import { nodeMismatchLines } from "../../../src/core/status/node-mismatch.js";
import { squealMismatchLines } from "../../../src/core/status/squeal-mismatch.js";
import type { Kinds, TextCase } from "../status-text/case.js";
import { CODE, COVERAGE, IMPORT, LINT, NOT_CURRENT_NONE, NOW } from "./snapshot.js";

/*
 * Row 032-21: the imports, shared-result, code, coverage, lint and
 * configuration lines, each from the real function.
 */

// biome-ignore lint/suspicious/noExplicitAny: the cases are plain JSON in the snapshot's shapes.
type Any = any;

export const CONFIG_KINDS: Kinds = {
  importLines: (i) => importLines(i.s as Any),
  importDefaultLines: (i) => importDefaultLines(i.s as Any),
  nodeMismatchLines: (i) => nodeMismatchLines(i.shared as Any, i.command as string),
  squealMismatchLines: (i) => squealMismatchLines(i.shared as Any, i.full as boolean),
  codeStatusLines: (i) => codeStatusLines(i.s as Any, i.command as string),
  coverageStatusLines: (i) => coverageStatusLines(i.s as Any, i.command as string),
  lintStatusPart: (i) => lintStatusPart(i.s as Any, i.command as string),
  ignoredConfigLines: (i) =>
    ignoredConfigLines(i.result as Any, i.command as string, i.own as string),
  configProblemsLine: (i) => configProblemsLine(i.result as Any, i.command as string),
};

const rows = (
  kind: string,
  list: readonly (readonly [string, Record<string, unknown>])[],
): TextCase[] => list.map(([name, input]) => ({ kind, name, input }));

const imp = (parts: Record<string, unknown>, notCurrent: Record<string, number> = {}) => ({
  ...IMPORT,
  ...parts,
  notCurrent: { ...NOT_CURRENT_NONE, ...notCurrent },
});

const NODE_DIFF = "Node v22.19.0 in the export, v26.13.0 here";

const node = (state: string, wanted?: string, parts: Record<string, unknown> = {}) => ({
  ref: "ci/main",
  node: {
    needed: "v22.19.0",
    daemon: "v26.13.0",
    pin: wanted === undefined ? { state } : { state, wanted },
    testFiles: 4,
    imports: 1,
    ...parts,
  },
});

const MISMATCH = {
  ref: "ci/main",
  squeal: {
    ci: { version: "0.1.700", keyFormat: 12 },
    here: { version: "0.1.712", keyFormat: 13 },
    commit: "9f8e7d6c5b4a3210",
    at: NOW - 1000,
  },
};

const rule = (key: string, parts: Record<string, unknown> = {}) => ({
  key,
  by: "command",
  version: "0.1.712",
  ...parts,
});

export function configCases(): TextCase[] {
  return [
    ...rows("importLines", [
      ["none", { s: {} }],
      ["all current", { s: { imports: [imp({})] } }],
      [
        "every reason",
        {
          s: {
            imports: [
              imp(
                { currentFiles: 0, currentResults: 0, environmentDifferences: ["Node a", "CPU b"] },
                {
                  sameKeyKept: 1,
                  sameKeyNotAdopted: 2,
                  environment: 3,
                  closure: 4,
                  observed: 5,
                  keysPending: 6,
                  content: 7,
                  noKey: 8,
                },
              ),
            ],
          },
        },
      ],
      [
        "environment, none named; missing inputs",
        {
          s: {
            imports: [
              imp(
                {
                  noKeyInputs: [
                    { path: "db.sqlite", reason: "is missing" },
                    { path: "x", reason: "changed" },
                  ],
                },
                { environment: 1, noKey: 2 },
              ),
              imp(
                { source: "second", currentFiles: 1, testFiles: 1, noKeyInputs: [] },
                { noKey: 1 },
              ),
            ],
          },
        },
      ],
    ]),
    ...rows("importDefaultLines", [
      ["none", { s: {} }],
      ["environment keeps none apart", { s: { imports: [imp({})] } }],
      [
        "the first import",
        {
          s: {
            imports: [
              imp(
                { environmentDifferences: ["CPU arm64 in the export, x64 here"] },
                { environment: 3 },
              ),
              imp({}, { environment: 9 }),
            ],
          },
        },
      ],
      [
        "newest import, one matches",
        {
          s: {
            newestImport: imp(
              { currentFiles: 1, environmentDifferences: ["a", "b", "c", "d"] },
              { environment: 2, sameKeyKept: 0 },
            ),
          },
        },
      ],
      [
        "imports win over newestImport",
        {
          s: {
            imports: [imp({})],
            newestImport: imp({ environmentDifferences: ["x"] }, { environment: 1 }),
          },
        },
      ],
      [
        "empty imports, newestImport",
        {
          s: {
            imports: [],
            newestImport: imp({ environmentDifferences: ["x"] }, { environment: 1 }),
          },
        },
      ],
      ["none named", { s: { imports: [imp({ environmentDifferences: [] }, { environment: 2 })] } }],
      [
        "Node said by the shared line",
        {
          s: {
            shared: node("none"),
            imports: [
              imp(
                {
                  environmentDifferences: [NODE_DIFF, `web: ${NODE_DIFF}`, "CPU"],
                  node: { exported: "v22.19.0", here: "v26.13.0", only: false },
                },
                { environment: 2, sameKeyKept: 1, sameKeyNotAdopted: 1 },
              ),
            ],
          },
        },
      ],
      [
        "only Node",
        {
          s: {
            shared: node("none"),
            imports: [
              imp(
                {
                  environmentDifferences: [NODE_DIFF, "CPU"],
                  node: { exported: "v22.19.0", here: "v26.13.0", only: true },
                },
                { environment: 2 },
              ),
            ],
          },
        },
      ],
      [
        "Node, no shared node",
        {
          s: {
            shared: { ref: "ci/main" },
            imports: [
              imp(
                {
                  environmentDifferences: [NODE_DIFF],
                  node: { exported: "v22.19.0", here: "v26.13.0", only: true },
                },
                { environment: 2 },
              ),
            ],
          },
        },
      ],
      [
        "shared node, import without node",
        {
          s: {
            shared: node("none"),
            imports: [imp({ environmentDifferences: [NODE_DIFF] }, { environment: 1 })],
          },
        },
      ],
    ]),
    ...rows("nodeMismatchLines", [
      ["none", { command: "squeal" }],
      ["no node", { shared: { ref: "ci/main" }, command: "squeal" }],
      ["no pin", { shared: node("none"), command: "squeal" }],
      [
        "a range",
        { shared: node("range", '>=22 "x"', { imports: 3, testFiles: 1 }), command: "squeal" },
      ],
      ["too old", { shared: node("too-old", "v18.0.0"), command: "squeal" }],
      ["missing", { shared: node("missing", "22.19.0"), command: "npx squeal" }],
      ["session", { shared: node("session"), command: "squeal" }],
      ["pinned, the daemon's", { shared: node("pinned", "26.13.0"), command: "squeal" }],
      [
        "pinned, another",
        { shared: node("pinned", "v22.19.0", { imports: 2 }), command: "squeal" },
      ],
      ["pinned, no wanted", { shared: node("pinned"), command: "squeal" }],
      ["range, no wanted", { shared: node("range"), command: "squeal" }],
    ]),
    ...rows("squealMismatchLines", [
      ["none", { full: true }],
      ["no mismatch", { shared: { ref: "ci/main" }, full: true }],
      ["default", { shared: MISMATCH, full: false }],
      ["full", { shared: MISMATCH, full: true }],
    ]),
    ...rows("codeStatusLines", [
      ["off", { s: {}, command: "squeal" }],
      ["nothing counted", { s: { code: { ...CODE, files: 0, over: 0 } }, command: "squeal" }],
      [
        "nothing counted, one uncountable",
        { s: { code: { ...CODE, files: 0, uncountable: 1 } }, command: "squeal" },
      ],
      ["first count", { s: { code: { ...CODE, over: 0, pending: 260 } }, command: "squeal" }],
      [
        "first count, uncountable",
        { s: { code: { ...CODE, over: 0, pending: 260, uncountable: 2 } }, command: "squeal" },
      ],
      ["over, session", { s: { code: CODE }, command: "squeal" }],
      [
        "one over, oldest, counting",
        { s: { code: { ...CODE, over: 1, since: "oldest", pending: 5 } }, command: "squeal" },
      ],
      [
        "no since, unknown, uncountable",
        {
          s: { code: { ...CODE, since: null, unknown: 3, uncountable: 1 } },
          command: "npx squeal",
        },
      ],
      [
        "one unknown, uncountable zero",
        { s: { code: { ...CODE, unknown: 1, uncountable: 0 } }, command: "squeal" },
      ],
      ["a fractional threshold", { s: { code: { ...CODE, threshold: 12.5 } }, command: "squeal" }],
    ]),
    ...rows("coverageStatusLines", [
      ["off", { s: {}, command: "squeal" }],
      ["no coverage", { s: { code: CODE }, command: "squeal" }],
      [
        "one key without coverage",
        {
          s: { code: { ...CODE, withoutCoverage: ["crap.enabled"], coverage: COVERAGE } },
          command: "squeal",
        },
      ],
      [
        "two keys",
        {
          s: { code: { ...CODE, withoutCoverage: ["crap.enabled", "coverage.untested"] } },
          command: "squeal",
        },
      ],
      [
        "empty without",
        { s: { code: { ...CODE, withoutCoverage: [], coverage: COVERAGE } }, command: "squeal" },
      ],
      ["both checks", { s: { code: { ...CODE, coverage: COVERAGE } }, command: "squeal" }],
      [
        "no check",
        { s: { code: { ...CODE, coverage: { ...COVERAGE, checks: [] } } }, command: "squeal" },
      ],
      [
        "crap only",
        {
          s: { code: { ...CODE, coverage: { ...COVERAGE, checks: ["crap"] } } },
          command: "squeal",
        },
      ],
      [
        "uncovered only",
        {
          s: { code: { ...CODE, coverage: { ...COVERAGE, checks: ["uncovered"], uncovered: 1 } } },
          command: "squeal",
        },
      ],
      [
        "three checks",
        {
          s: {
            code: { ...CODE, coverage: { ...COVERAGE, checks: ["uncovered", "crap", "crap"] } },
          },
          command: "squeal",
        },
      ],
      [
        "two of one",
        {
          s: { code: { ...CODE, coverage: { ...COVERAGE, checks: ["crap", "crap"] } } },
          command: "squeal",
        },
      ],
      [
        "every wait and cause",
        {
          s: {
            code: {
              ...CODE,
              coverage: {
                ...COVERAGE,
                waitingForImports: { files: 1, testFiles: 1 },
                waitingForRuns: 2,
                waitingForRecords: 1,
                unknown: { unread: 2, "no-record": 1, skipped: 0, unkeyed: 4, "no-loader": 1 },
                notRead: ["e2e", "smoke"],
              },
            },
          },
          command: "npx squeal",
        },
      ],
      [
        "one of each",
        {
          s: {
            code: {
              ...CODE,
              coverage: {
                ...COVERAGE,
                waitingForImports: { files: 3, testFiles: 2 },
                waitingForRuns: 1,
                waitingForRecords: 4,
                unknown: { skipped: 1 },
                notRead: [],
              },
            },
          },
          command: "squeal",
        },
      ],
    ]),
    ...rows("lintStatusPart", [
      ["off", { s: {}, command: "squeal" }],
      [
        "off with tools",
        {
          s: {
            lint: { ...LINT, off: "no config.\nsecond line", toolsOff: ["oxlint: not installed."] },
          },
          command: "squeal",
        },
      ],
      [
        "unreadable",
        {
          s: { lint: { ...LINT, unreadable: "  SQLITE_BUSY: locked..  \nmore", toolsOff: ["x"] } },
          command: "squeal",
        },
      ],
      ["counted", { s: { lint: LINT }, command: "squeal" }],
      [
        "every part",
        {
          s: {
            lint: {
              ...LINT,
              since: "oldest",
              stale: 3,
              pending: 20,
              awaitingPause: 1,
              awaitingRun: [
                { group: "lint-all", checks: 2 },
                { group: "x", checks: 1 },
              ],
              unknown: 4,
              reasons: [
                { reason: "eslint.config.js does not load: boom.", files: 3 },
                { reason: "one", files: 1 },
              ],
              failed: "the runner crashed.\nstack",
              toolsOff: ["oxlint off"],
              linting: {
                done: 340,
                total: 600,
                cpuWait: { since: NOW, busy: 20.5, limit: 18.456, cause: "ceiling" },
              },
            },
          },
          command: "squeal",
        },
      ],
      [
        "no since, pause of two",
        { s: { lint: { ...LINT, since: null, awaitingPause: 2, pending: 2 } }, command: "squeal" },
      ],
      [
        "first lint, not started",
        { s: { lint: { ...LINT, failing: 0, linting: { done: 0, total: 0 } } }, command: "squeal" },
      ],
      [
        "first lint, waiting for CPU without busy",
        {
          s: {
            lint: {
              ...LINT,
              failing: 0,
              linting: {
                done: 3,
                total: 10,
                cpuWait: { since: NOW, busy: null, limit: 2.005, cause: "ceiling" },
              },
            },
          },
          command: "squeal",
        },
      ],
      [
        "first lint, share",
        {
          s: {
            lint: {
              ...LINT,
              failing: 0,
              linting: {
                done: 3,
                total: 10,
                cpuWait: { since: NOW, busy: 1, limit: 2, cause: "share" },
              },
            },
          },
          command: "squeal",
        },
      ],
      [
        "linting, stale, queue",
        {
          s: {
            lint: {
              ...LINT,
              failing: 0,
              stale: 1,
              linting: {
                done: 3,
                total: 1,
                cpuWait: { since: NOW, busy: 1, limit: 2, cause: "queue" },
              },
            },
          },
          command: "squeal",
        },
      ],
      [
        "not linted below zero",
        { s: { lint: { ...LINT, pending: 1, awaitingPause: 3 } }, command: "squeal" },
      ],
      ["not linted NaN", { s: { lint: { ...LINT, pending: Number.NaN } }, command: "squeal" }],
      [
        "a lone full stop",
        {
          s: {
            lint: {
              ...LINT,
              reasons: [
                { reason: ".", files: 1 },
                { reason: "  a. ﻿", files: 2 },
              ],
            },
          },
          command: "squeal",
        },
      ],
    ]),
    ...rows("ignoredConfigLines", [
      ["none", { result: {}, command: "squeal", own: "0.1.712" }],
      [
        "one unknown key",
        { result: { ignoredConfig: [rule("runtimeFile")] }, command: "squeal", own: "0.1.712" },
      ],
      [
        "several, one daemon",
        {
          result: {
            ignoredConfig: [
              rule("a"),
              rule("b", { daemonVersion: "0.1.700" }),
              rule("c"),
              rule("d", { daemonVersion: "0.1.700" }),
            ],
          },
          command: "npx squeal",
          own: "0.1.712",
        },
      ],
      [
        "past five keys",
        {
          result: { ignoredConfig: ["a", "b", "c", "d", "e", "f", "g"].map((k) => rule(k)) },
          command: "squeal",
          own: "0.1.712",
        },
      ],
      [
        "daemon rules",
        {
          result: {
            ignoredConfig: [
              rule("runtimeFiles", {
                by: "daemon",
                version: "0.1.300",
                addedIn: "0.1.369",
                cost: "extra re-runs",
              }),
              rule("other", { by: "daemon", version: "0.1.300" }),
              rule("typo"),
            ],
          },
          command: "squeal",
          own: "0.1.712",
        },
      ],
    ]),
    ...rows("configProblemsLine", [
      ["none", { result: {}, command: "squeal" }],
      [
        "one",
        { result: { configProblems: ["coverage.enabled must be a boolean"] }, command: "squeal" },
      ],
      [
        "several",
        { result: { configProblems: ["a is wrong", "b is wrong"] }, command: "npx squeal" },
      ],
      [
        "an unknown key named apart",
        {
          result: {
            configProblems: ['unknown key "typo"', 'unknown key "daemonOnly"', "c is wrong"],
            ignoredConfig: [rule("typo"), rule("daemonOnly", { by: "daemon" })],
          },
          command: "squeal",
        },
      ],
      [
        "every problem named apart",
        {
          result: { configProblems: ['unknown key "typo"'], ignoredConfig: [rule("typo")] },
          command: "squeal",
        },
      ],
    ]),
  ];
}
