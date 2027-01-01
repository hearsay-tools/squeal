import { describe, expect, it } from "vitest";
import { merge } from "../../src/core/daemon/composite-runner.js";
import type { CoreEnvironmentInputs } from "../../src/core/types/keys.js";
import type { RunReport } from "../../src/core/types/runner.js";
import {
  A,
  B,
  C,
  duration,
  EMPTY,
  env,
  fileError,
  focus,
  parts,
  result,
  seen,
  setupFailure,
  skip,
} from "./report-merge-fixture.js";

/*
 * The report merge (GLOSSARY.md; row 011-330): one rule per `RunReport`
 * field. A cell compares whole reports with `toStrictEqual`, so a key
 * present or absent is part of it. Each part sets only its row's field over
 * an empty report; every other field of the merged report stays empty.
 */

const LINUX: CoreEnvironmentInputs = {
  squealVersion: "0.1.620",
  nodeVersion: "v26.13.0",
  platform: "linux",
  arch: "x64",
  installedDependencies: "deps",
  env: {},
};
const DARWIN: CoreEnvironmentInputs = { ...LINUX, platform: "darwin", arch: "arm64" };

/** One cell: each part's `K` over an empty report, and the merged report's `K`. */
interface Case<K extends keyof RunReport> {
  readonly name: string;
  readonly parts: readonly Partial<Pick<RunReport, K>>[];
  readonly merged: Partial<Pick<RunReport, K>>;
}

/** Rows for every field: a `RunReport` field with none fails the typecheck. */
const TABLE: { readonly [K in keyof RunReport]-?: readonly Case<K>[] } = {
  envLoaded: [
    {
      name: "no startup proof across processes",
      parts: [{ envLoaded: { ".env": null } }, {}],
      merged: {},
    },
  ],
  startMoved: [
    { name: "one part's", parts: [{}, { startMoved: ["a"] }], merged: { startMoved: ["a"] } },
  ],
  end: [
    { name: "one part's", parts: [{ end: "timed-out" }], merged: { end: "timed-out" } },
    {
      name: "a later part's worse end",
      parts: [{}, { end: "timed-out" }],
      merged: { end: "timed-out" },
    },
    {
      name: "the worst of three, an earlier one",
      parts: [{ end: "crashed" }, { end: "timed-out" }, {}],
      merged: { end: "crashed" },
    },
  ],
  durationMs: [
    { name: "one part's", parts: [{ durationMs: 7 }], merged: { durationMs: 7 } },
    {
      name: "summed over two",
      parts: [{ durationMs: 7 }, { durationMs: 5 }],
      merged: { durationMs: 12 },
    },
    {
      name: "summed over three",
      parts: [{ durationMs: 7 }, { durationMs: 5 }, { durationMs: 1 }],
      merged: { durationMs: 13 },
    },
  ],
  completedFiles: [
    { name: "one part's", parts: [{ completedFiles: [A] }], merged: { completedFiles: [A] } },
    {
      name: "in the parts' order, not sorted",
      parts: [{ completedFiles: [C] }, { completedFiles: [B] }],
      merged: { completedFiles: [C, B] },
    },
    {
      name: "over three, one empty",
      parts: [{ completedFiles: [C] }, { completedFiles: [] }, { completedFiles: [A, B] }],
      merged: { completedFiles: [C, A, B] },
    },
  ],
  results: [
    { name: "one part's", parts: [{ results: [result(A)] }], merged: { results: [result(A)] } },
    {
      name: "in the parts' order",
      parts: [{ results: [result(C)] }, { results: [result(A)] }],
      merged: { results: [result(C), result(A)] },
    },
    {
      name: "over three, one empty",
      parts: [{ results: [result(A)] }, { results: [] }, { results: [result(B), result(C)] }],
      merged: { results: [result(A), result(B), result(C)] },
    },
  ],
  fileErrors: [
    {
      name: "one part's",
      parts: [{ fileErrors: [fileError(A)] }],
      merged: { fileErrors: [fileError(A)] },
    },
    {
      name: "a later part's",
      parts: [{ fileErrors: [] }, { fileErrors: [fileError(C)] }],
      merged: { fileErrors: [fileError(C)] },
    },
    {
      name: "over three, in the parts' order",
      parts: [
        { fileErrors: [fileError(C)] },
        { fileErrors: [fileError(A)] },
        { fileErrors: [fileError(B)] },
      ],
      merged: { fileErrors: [fileError(C), fileError(A), fileError(B)] },
    },
  ],
  failure: [
    {
      name: "one part's, named by its adapter",
      parts: [{ failure: "run exceeded 1000 ms" }],
      merged: { failure: "vitest: run exceeded 1000 ms" },
    },
    {
      name: "only the failing part named",
      parts: [{ failure: null }, { failure: "node exited with signal SIGSEGV" }],
      merged: { failure: "node-test: node exited with signal SIGSEGV" },
    },
    {
      name: "the failing parts joined in order",
      parts: [{ failure: "first" }, {}, { failure: "third" }],
      merged: { failure: "vitest: first; pytest: third" },
    },
  ],
  fileDurations: [
    { name: "absent when no part has them", parts: [{}, {}], merged: {} },
    {
      name: "present when a part has them, even empty",
      parts: [{ fileDurations: [] }],
      merged: { fileDurations: [] },
    },
    {
      name: "a later part's",
      parts: [{}, { fileDurations: [duration(C)] }],
      merged: { fileDurations: [duration(C)] },
    },
    {
      name: "over three, one without",
      parts: [{ fileDurations: [duration(A)] }, {}, { fileDurations: [duration(B)] }],
      merged: { fileDurations: [duration(A), duration(B)] },
    },
  ],
  observed: [
    { name: "absent when no part has them", parts: [{}, {}], merged: {} },
    {
      name: "present when a part has them, even empty",
      parts: [{ observed: [] }],
      merged: { observed: [] },
    },
    {
      name: "a later part's",
      parts: [{}, { observed: [seen(C)] }],
      merged: { observed: [seen(C)] },
    },
    {
      name: "over three, one without",
      parts: [{ observed: [seen(A)] }, {}, { observed: [seen(B)] }],
      merged: { observed: [seen(A), seen(B)] },
    },
  ],
  loaded: [
    { name: "absent when no part has them", parts: [{}, {}], merged: {} },
    { name: "absent when every list is empty", parts: [{ loaded: [] }], merged: {} },
    {
      name: "a later part's",
      parts: [{}, { loaded: [{ testFile: C, paths: [C.path] }] }],
      merged: { loaded: [{ testFile: C, paths: [C.path] }] },
    },
    {
      name: "over three, one empty",
      parts: [
        { loaded: [{ testFile: B, paths: [B.path] }] },
        { loaded: [] },
        { loaded: [{ testFile: A, paths: [A.path] }] },
      ],
      merged: {
        loaded: [
          { testFile: B, paths: [B.path] },
          { testFile: A, paths: [A.path] },
        ],
      },
    },
  ],
  reads: [
    { name: "absent when no part has them", parts: [{}, {}], merged: {} },
    {
      name: "present when a part has them, even empty",
      parts: [{ reads: [] }],
      merged: { reads: [] },
    },
    { name: "a later part's", parts: [{}, { reads: [seen(C)] }], merged: { reads: [seen(C)] } },
    {
      name: "over three, one without",
      parts: [{ reads: [seen(A)] }, {}, { reads: [seen(B)] }],
      merged: { reads: [seen(A), seen(B)] },
    },
  ],
  environmentObserved: [
    { name: "absent when no part has them", parts: [{}, {}], merged: {} },
    { name: "absent when every list is empty", parts: [{ environmentObserved: [] }], merged: {} },
    {
      name: "a later part's",
      parts: [{}, { environmentObserved: [env("node")] }],
      merged: { environmentObserved: [env("node")] },
    },
    {
      name: "over three, one empty, not joined by project",
      parts: [
        { environmentObserved: [env("node")] },
        { environmentObserved: [] },
        { environmentObserved: [env("node")] },
      ],
      merged: { environmentObserved: [env("node"), env("node")] },
    },
  ],
  skippedFiles: [
    { name: "absent when no part has them", parts: [{}, {}], merged: {} },
    { name: "absent when every list is empty", parts: [{ skippedFiles: [] }], merged: {} },
    {
      name: "a later part's",
      parts: [{}, { skippedFiles: [skip(C)] }],
      merged: { skippedFiles: [skip(C)] },
    },
    {
      name: "over three, one empty",
      parts: [{ skippedFiles: [skip(A)] }, { skippedFiles: [] }, { skippedFiles: [skip(C)] }],
      merged: { skippedFiles: [skip(A), skip(C)] },
    },
  ],
  withheld: [
    { name: "absent when no part has them", parts: [{}, {}], merged: {} },
    { name: "absent when every list is empty", parts: [{ withheld: [] }], merged: {} },
    { name: "a later part's", parts: [{}, { withheld: [C] }], merged: { withheld: [C] } },
    {
      name: "over three, one empty",
      parts: [{ withheld: [B] }, { withheld: [] }, { withheld: [A] }],
      merged: { withheld: [B, A] },
    },
  ],
  // Row 026-113: each remote part's per-file check, a local part's none.
  remoteRuntimeUnmade: [
    { name: "absent when no part has them", parts: [{}, {}], merged: {} },
    { name: "absent when every list is empty", parts: [{ remoteRuntimeUnmade: [] }], merged: {} },
    {
      name: "a remote part's beside a local part's none, an empty check kept",
      parts: [{}, { remoteRuntimeUnmade: [{ testFile: C, paths: [] }] }],
      merged: { remoteRuntimeUnmade: [{ testFile: C, paths: [] }] },
    },
    {
      name: "over three, one empty",
      parts: [
        { remoteRuntimeUnmade: [{ testFile: B, paths: [".runtime/x.json"] }] },
        { remoteRuntimeUnmade: [] },
        { remoteRuntimeUnmade: [{ testFile: A, paths: [] }] },
      ],
      merged: {
        remoteRuntimeUnmade: [
          { testFile: B, paths: [".runtime/x.json"] },
          { testFile: A, paths: [] },
        ],
      },
    },
  ],
  focused: [
    { name: "absent when no part has them", parts: [{}, {}], merged: {} },
    { name: "absent when every list is empty", parts: [{ focused: [] }], merged: {} },
    {
      name: "a later part's, a zero match included",
      parts: [{}, { focused: [focus(C, 0)] }],
      merged: { focused: [focus(C, 0)] },
    },
    {
      name: "over three, one empty",
      parts: [{ focused: [focus(A, 1)] }, { focused: [] }, { focused: [focus(C, 2)] }],
      merged: { focused: [focus(A, 1), focus(C, 2)] },
    },
  ],
  startupFailure: [
    { name: "absent when no part failed to start", parts: [{}, {}], merged: {} },
    {
      name: "one part's",
      parts: [{ startupFailure: setupFailure("unit", [A]) }],
      merged: { startupFailure: setupFailure("unit", [A]) },
    },
    {
      name: "a later part's when the first started",
      parts: [{}, { startupFailure: setupFailure("node", [C]) }],
      merged: { startupFailure: setupFailure("node", [C]) },
    },
    {
      name: "the first of two parts that each failed to start (task 001-382)",
      parts: [
        { startupFailure: setupFailure("unit", [A]) },
        { startupFailure: setupFailure("node", [C]) },
      ],
      merged: { startupFailure: setupFailure("unit", [A]) },
    },
    {
      name: "the first among three",
      parts: [
        {},
        { startupFailure: setupFailure("node", [C]) },
        { startupFailure: setupFailure("unit", [A]) },
      ],
      merged: { startupFailure: setupFailure("node", [C]) },
    },
  ],
  startedProjects: [
    { name: "absent when no part has them", parts: [{}, {}], merged: {} },
    { name: "absent when every list is empty", parts: [{ startedProjects: [] }], merged: {} },
    {
      name: "one part's, sorted",
      parts: [{ startedProjects: ["unit", "node"] }],
      merged: { startedProjects: ["node", "unit"] },
    },
    {
      name: "each project once over two",
      parts: [{ startedProjects: ["unit"] }, { startedProjects: ["node", "unit"] }],
      merged: { startedProjects: ["node", "unit"] },
    },
    {
      name: "over three, one without",
      parts: [{ startedProjects: ["web"] }, {}, { startedProjects: ["node"] }],
      merged: { startedProjects: ["node", "web"] },
    },
  ],
  // Spec 026 D10 (row 026-14): the machine each part ran on.
  executedCore: [
    { name: "absent when no part names one", parts: [{}, {}], merged: {} },
    {
      name: "the one machine both parts ran on",
      parts: [{ executedCore: LINUX }, { executedCore: LINUX }],
      merged: { executedCore: LINUX },
    },
    {
      name: "absent over two machines",
      parts: [{ executedCore: LINUX }, { executedCore: DARWIN }],
      merged: {},
    },
    { name: "absent when a part names none", parts: [{ executedCore: LINUX }, {}], merged: {} },
  ],
  fileCores: [
    { name: "absent when no part names one", parts: [{}, {}], merged: {} },
    {
      name: "each part's files in the parts' order",
      parts: [
        { fileCores: [{ testFile: A, core: LINUX }] },
        {},
        { fileCores: [{ testFile: C, core: DARWIN }] },
      ],
      merged: {
        fileCores: [
          { testFile: A, core: LINUX },
          { testFile: C, core: DARWIN },
        ],
      },
    },
  ],
  // Row 026-28 (spec 026 D12): the one remote all parts ran on, else each remote file's.
  remote: [
    { name: "absent when no part names one", parts: [{}, {}], merged: {} },
    {
      name: "the one remote both parts ran on",
      parts: [{ remote: "vm-1" }, { remote: "vm-1" }],
      merged: { remote: "vm-1" },
    },
    {
      name: "absent over two remotes",
      parts: [{ remote: "vm-1" }, { remote: "vm-2" }],
      merged: {},
    },
    { name: "absent when a part ran here", parts: [{ remote: "vm-1" }, {}], merged: {} },
  ],
  fileRemotes: [
    { name: "absent when no part names one", parts: [{}, {}], merged: {} },
    {
      name: "each part's files in the parts' order",
      parts: [
        { fileRemotes: [{ testFile: A, remote: "vm-1" }] },
        {},
        { fileRemotes: [{ testFile: C, remote: "vm-2" }] },
      ],
      merged: {
        fileRemotes: [
          { testFile: A, remote: "vm-1" },
          { testFile: C, remote: "vm-2" },
        ],
      },
    },
  ],
  notRun: [
    { name: "absent when no part names one", parts: [{}, {}], merged: {} },
    {
      name: "the one reason when one part names one",
      parts: [{}, { notRun: { kind: "remote-refused", remote: "box", why: "disk full" } }],
      merged: { notRun: { kind: "remote-refused", remote: "box", why: "disk full" } },
    },
    {
      name: "every part's reason, in the parts' order (review 0.1.684 B2)",
      parts: [
        {
          notRun: {
            kind: "unbound",
            summary: "stack dormant: waiting for lease: local 2/2",
            waitsForLease: true,
            call: "run",
          },
        },
        { notRun: { kind: "remote-refused", remote: "box", why: "disk full" } },
      ],
      merged: {
        notRun: {
          kind: "several",
          reasons: [
            {
              kind: "unbound",
              summary: "stack dormant: waiting for lease: local 2/2",
              waitsForLease: true,
              call: "run",
            },
            { kind: "remote-refused", remote: "box", why: "disk full" },
          ],
        },
      },
    },
    {
      name: "a part that is several already is flattened",
      parts: [
        {
          notRun: {
            kind: "several",
            reasons: [
              { kind: "container", note: "docker unavailable" },
              {
                kind: "unbound",
                summary: "stack dormant: waiting for lease: local 2/2",
                waitsForLease: true,
                call: "run",
              },
            ],
          },
        },
        { notRun: { kind: "cancelled" } },
      ],
      merged: {
        notRun: {
          kind: "several",
          reasons: [
            { kind: "container", note: "docker unavailable" },
            {
              kind: "unbound",
              summary: "stack dormant: waiting for lease: local 2/2",
              waitsForLease: true,
              call: "run",
            },
            { kind: "cancelled" },
          ],
        },
      },
    },
  ],
};

const CELLS = Object.entries(TABLE).flatMap(
  ([field, cases]: [string, readonly Case<keyof RunReport>[]]) =>
    cases.map((cell) => ({ field, ...cell })),
);

describe("the report merge, one rule per field (row 011-330)", () => {
  it.each(CELLS)("$field: $name", ({ parts: fields, merged }) => {
    expect(merge(parts(fields))).toStrictEqual({ ...EMPTY, ...merged });
  });

  it("tags only the remote part's completed files of a split with a part here (row 026-28)", () => {
    const here = { ...EMPTY, completedFiles: [A] };
    const there = { ...EMPTY, completedFiles: [B, C], remote: "agent37:eu:vm:l1l8w0bsw8" };
    const merged = merge([
      { adapter: { name: "here" }, report: here },
      { adapter: { name: "remote" }, report: there },
    ]);
    expect(merged.remote).toBeUndefined();
    expect(merged.fileRemotes).toEqual([
      { testFile: B, remote: "agent37:eu:vm:l1l8w0bsw8" },
      { testFile: C, remote: "agent37:eu:vm:l1l8w0bsw8" },
    ]);
  });
});
