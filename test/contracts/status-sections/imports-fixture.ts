import type { EnvironmentDescriptor } from "../../../src/core/keys/environment-descriptor.js";
import { KEY_FORMAT_VERSION } from "../../../src/core/keys/key-format.js";
import { observedMetaKey } from "../../../src/core/keys/observed.js";
import { runtimeFilesMetaKey } from "../../../src/core/keys/runtime-applied.js";
import { stateFromResult } from "../../../src/core/state/derive.js";
import { recordWorktreeEnvironments } from "../../../src/core/store/environments.js";
import type { ExportedTestFile, ResultsBundle } from "../../../src/core/store/transfer-bundle.js";
import { importResults } from "../../../src/core/store/transfer-import.js";
import type { Store } from "../../../src/core/types/store.js";
import { WORKTREE } from "../store/fixture.js";
import { ENCODED } from "../store/row-dump.js";

/*
 * The store contract's dump knows no `imports.header`: its scratch store holds
 * no import row (`test/contracts/store/`). An import's header is JSON text, so
 * the dump these cases take would refuse it as unlisted; named here until the
 * store contract lists it (no `rows.jsonl` line changes when it does).
 */
(ENCODED as Record<string, string>)["store.sqlite/imports.header"] = "json-if-object";

/*
 * Row 032-14: the stores of the imports cases, after
 * `test/status/import-reasons.test.ts`: this worktree's keys, environments,
 * a closure list and an observed entry of its own, and exports of six files,
 * one per reason a file is not current here. Every time is pinned.
 */

export const COMMIT = "c".repeat(40);
export const METHOD = "static imports plus declared inputs";

export function descriptor(
  project: string,
  parts: Partial<EnvironmentDescriptor> = {},
): EnvironmentDescriptor {
  return {
    keyFormat: KEY_FORMAT_VERSION,
    project,
    runnerName: "vitest",
    runnerVersion: "4.0.0",
    adapterVersion: "1",
    nodeVersion: "v24.22.1",
    platform: "linux",
    arch: "x64",
    installedDependencies: "deps",
    env: { names: [], hash: "none" },
    config: { allowOnly: "a" },
    files: [],
    ci: false,
    ...parts,
  };
}

export const file = (
  project: string,
  path: string,
  key: string,
  parts: Partial<ExportedTestFile> = {},
): ExportedTestFile => ({
  project,
  path,
  key,
  closure: { paths: [path], complete: true, method: METHOD },
  observed: {},
  ...parts,
});

/** The six files of `test/status/import-reasons.test.ts`, one per reason. */
export const SIX: readonly ExportedTestFile[] = [
  file("", "t/current.test.ts", "k-current"),
  file("other", "t/env.test.ts", "k-env", {
    closure: { paths: ["x"], complete: true, method: METHOD },
  }),
  file("", "t/closure.test.ts", "k-closure", {
    closure: { paths: ["t/closure.test.ts", "src/a.ts"], complete: true, method: METHOD },
  }),
  file("", "t/observed.test.ts", "k-observed", { observed: { observed: ["src/x.ts"] } }),
  file("", "t/content.test.ts", "k-content"),
  file("", "t/nokey.test.ts", "k-nokey"),
];

export interface BundleOf {
  /** Parts of the CI-side environment of project `other`. */
  readonly ci?: Partial<EnvironmentDescriptor>;
  /** Parts of the CI-side environment of project `""`. */
  readonly main?: Partial<EnvironmentDescriptor>;
  readonly files?: readonly ExportedTestFile[];
  /** `local` for a local export; else a GitHub run `runId`. */
  readonly source?: "local" | { readonly runId: string | null; readonly repository: string | null };
  readonly commit?: string | null;
  /** The export's environment hash of project `""`; `env-same`, this worktree's, by default. */
  readonly mainHash?: string;
  /** The export's environment hash of project `other`; `env-ci` by default. A store keeps the first descriptor of a hash. */
  readonly ciHash?: string;
}

export function bundle(how: BundleOf = {}): ResultsBundle {
  const testFiles = [...(how.files ?? SIX)];
  const commit = how.commit === undefined ? COMMIT : how.commit;
  const github = how.source === undefined || how.source === "local" ? null : how.source;
  return {
    format: "squeal-results/1",
    header: {
      squealVersion: "0.0.0",
      keyFormat: KEY_FORMAT_VERSION,
      commit: commit as string,
      dirty: false,
      createdAt: 1,
      source:
        how.source === "local"
          ? { kind: "local" }
          : {
              kind: "github",
              repository: github === null ? "o/r" : github.repository,
              runId: github === null ? "77" : github.runId,
              ref: "refs/heads/main",
              event: "push",
              sha: COMMIT,
            },
    },
    environments: [
      { project: "", hash: how.mainHash ?? "env-same", descriptor: descriptor("", how.main ?? {}) },
      {
        project: "other",
        hash: how.ciHash ?? "env-ci",
        descriptor: descriptor("other", how.ci ?? {}),
      },
    ],
    testFiles,
    observedStartup: [],
    results: testFiles.map((f) => ({
      project: f.project,
      testPath: f.path,
      kind: "test" as const,
      fullName: "passes",
      location: null,
      key: f.key,
      outcome: "pass" as const,
      durationMs: 3,
    })),
  };
}

/** This worktree's side; `other` is its descriptor of project `other`. */
export function here(store: Store, other: Partial<EnvironmentDescriptor> = {}): void {
  recordWorktreeEnvironments(
    store,
    WORKTREE,
    [
      { hash: "env-same", descriptor: descriptor("") },
      { hash: "env-dev", descriptor: descriptor("other", other) },
    ],
    1,
  );
  const ref = (path: string) => ({ project: "", path });
  store.testFiles.put({
    testFile: ref("t/closure.test.ts"),
    closure: {
      testFile: ref("t/closure.test.ts"),
      paths: ["t/closure.test.ts"],
      complete: true,
      method: METHOD,
    },
    updatedAt: 1,
    updatedBy: WORKTREE,
  });
  store.meta.set(observedMetaKey(""), JSON.stringify({ "t/observed.test.ts": ["src/y.ts"] }));
  const keys: [string, string, string | null][] = [
    ["", "t/current.test.ts", "k-current"],
    ["other", "t/env.test.ts", "k-env-here"],
    ["", "t/closure.test.ts", "k-closure-here"],
    ["", "t/observed.test.ts", "k-observed-here"],
    ["", "t/content.test.ts", "k-content-here"],
    ["", "t/nokey.test.ts", null],
  ];
  store.testFileKeys.upsertMany(
    keys.map(([project, path, key]) => ({
      worktreeId: WORKTREE,
      testFile: { project, path },
      key,
      revision: 1,
      pending: null,
    })),
  );
}

/** Imports `b` as `importId` at the pinned time `now`. */
export function imported(store: Store, b: ResultsBundle, importId: string, now: number): void {
  importResults(store, b, { importId, fileHash: `h-${importId}`, now });
}

/** The states this worktree's daemon derives from the results at its keys, stored. */
export function adopt(store: Store): void {
  const states = store.testFileKeys
    .list(WORKTREE)
    .flatMap((k) =>
      k.key === null
        ? []
        : store.results.byKey(k.key, 0).map((r) => stateFromResult(WORKTREE, 1, r, k, null)),
    );
  store.knownStates.upsertMany(states);
}

/** A result this worktree's own run stored for `t/current.test.ts` at the exported key. */
export function ownResult(store: Store, outcome: "pass" | "fail"): void {
  store.results.putMany([
    {
      check: { kind: "test", project: "", testPath: "t/current.test.ts", fullName: "passes" },
      key: "k-current",
      outcome,
      durationMs: 1,
      location: null,
      fingerprint: null,
      summary: outcome === "fail" ? "expected 1 to be 2" : null,
      errors: [],
      provenance: {
        worktreeId: WORKTREE,
        revision: 1,
        commit: COMMIT,
        dirty: false,
        runId: "r",
        recordedAt: 2,
      },
    },
  ]);
}

/** The applied runtime-file record naming conflicts of `t/nokey.test.ts` (spec 026 D28.3). */
export function runtimeConflicts(store: Store): void {
  store.meta.set(
    runtimeFilesMetaKey(WORKTREE),
    JSON.stringify({
      signature: "sig",
      readers: [
        {
          testFile: { project: "", path: "t/nokey.test.ts" },
          conflicts: [
            { path: "var/socket", reason: "not a regular file" },
            { path: "fixtures/b.json", reason: "missing" },
            { path: "fixtures/c.json", reason: "excluded" },
          ],
        },
        {
          testFile: { project: "", path: "t/content.test.ts" },
          conflicts: [{ path: "fixtures/a.json", reason: "missing" }],
        },
        { testFile: { project: "", path: "t/current.test.ts" } },
      ],
      notes: [],
    }),
  );
}
