import { expect } from "vitest";
import { encodeSegment, keyFromSegments } from "../../src/core/keys/check-key.js";
import {
  configFieldHash,
  type EnvironmentDescriptor,
} from "../../src/core/keys/environment-descriptor.js";
import { KEY_FORMAT_VERSION } from "../../src/core/keys/key-format.js";
import { stateFromResult } from "../../src/core/state/derive.js";
import { readImports } from "../../src/core/status/imports.js";
import { recordWorktreeEnvironments } from "../../src/core/store/environments.js";
import type { ResultsBundle } from "../../src/core/store/transfer-bundle.js";
import { importResults } from "../../src/core/store/transfer-import.js";
import { importRekeys } from "../../src/core/store/transfer-rekeys.js";
import type { WorktreeId } from "../../src/core/types/common.js";
import type { KnownState } from "../../src/core/types/state.js";
import type { ImportStatus } from "../../src/core/types/status.js";
import type { Store } from "../../src/core/types/store.js";
import { fakeCommonDir, open } from "../store/helpers.js";
import { readImports as readImports753 } from "./fixtures/imports-0.1.753.js";

/*
 * Row 018-79 repairs R1 and R3 (reviews 0.1.754 and 0.1.754-r2, B1): one
 * store that a 0.1.753 status reader (`fixtures/imports-0.1.753.ts`) and
 * this release's both read. One exported test file, `t/a.test.ts`, read
 * `data/value.txt` in CI; CI rejects focused tests, the worktrees allow
 * them, a difference D10 lets an imported pass re-key across.
 */

export const A = "aaaaaaaaaaaaaaaa";
export const B = "bbbbbbbbbbbbbbbb";
export const TEST = "t/a.test.ts";
export const REF = { project: "", path: TEST };
export const DATA = "data/value.txt";
/** The export's list. */
export const LIST = [DATA, TEST];
/** Paths a worktree's list may add to the export's, each at the export's commit. */
export const EXTRAS = Array.from({ length: 12 }, (_, i) => `data/extra-${i}.txt`);
const BLOBS: ReadonlyMap<string, string> = new Map([
  [TEST, "1".repeat(40)],
  [DATA, "2".repeat(40)],
  ...EXTRAS.map((p, i) => [p, (i + 3).toString(16).repeat(40)] as const),
]);

function descriptor(allowOnly: boolean, ci: boolean): EnvironmentDescriptor {
  return {
    keyFormat: KEY_FORMAT_VERSION,
    project: "",
    runnerName: "vitest",
    runnerVersion: "4.1.10",
    adapterVersion: "7",
    nodeVersion: "v24.22.1",
    platform: "linux",
    arch: "x64",
    installedDependencies: "deps",
    env: { names: [], hash: "none" },
    config: { root: "r", allowOnly: configFieldHash(allowOnly) },
    files: [],
    ci,
    browser: false,
  };
}

export const exportedKey = keyFromSegments(
  "env-ci",
  REF,
  LIST.map((p) => encodeSegment(p, BLOBS.get(p) ?? null)),
  "",
  "",
);

const bundle: ResultsBundle = {
  format: "squeal-results/1",
  header: {
    squealVersion: "0.0.0",
    keyFormat: KEY_FORMAT_VERSION,
    commit: "c".repeat(40),
    dirty: false,
    createdAt: 1,
    source: { kind: "local" },
  },
  environments: [{ project: "", hash: "env-ci", descriptor: descriptor(false, true) }],
  testFiles: [
    {
      ...REF,
      key: exportedKey,
      closure: { paths: LIST, complete: true, method: "static imports plus declared inputs" },
      observed: {},
      keyParts: { dependencies: "", runtime: "" },
    },
  ],
  observedStartup: [],
  results: [
    {
      project: "",
      testPath: TEST,
      kind: "test",
      fullName: "passes",
      location: null,
      key: exportedKey,
      outcome: "pass",
      durationMs: 3,
    },
  ],
};

/** `worktrees` (A and B by default) in one environment D10 lets CI's passes re-key to. */
export function store(worktrees: readonly WorktreeId[] = [A, B]): Store {
  const s = open(fakeCommonDir());
  for (const w of worktrees) {
    recordWorktreeEnvironments(s, w, [{ hash: "env-dev", descriptor: descriptor(true, false) }], 1);
  }
  return s;
}

/** `worktreeId` imports the export under one id, `imp` by default, re-keying over `list`. */
export function importAs(
  s: Store,
  worktreeId: WorktreeId,
  list: readonly string[],
  now = 10,
  importId = "imp",
): void {
  importResults(s, bundle, {
    importId,
    fileHash: "h",
    now,
    rekeying: { worktreeId, blobs: BLOBS, gitEntry: null, closure: () => list },
  });
}

/** `worktreeId` keys the file at `key`, as its daemon would, and derives its states. */
export function keyed(s: Store, worktreeId: WorktreeId, key: string): KnownState[] {
  s.testFileKeys.upsertMany([{ worktreeId, testFile: REF, key, revision: 1, pending: null }]);
  return s.testFileKeys
    .list(worktreeId)
    .flatMap((k) =>
      s.results.byKey(k.key, 0).map((r) => stateFromResult(worktreeId, 1, r, k, null)),
    );
}

/** What each release's status reads for `worktreeId`. */
export function both(s: Store, worktreeId: WorktreeId, states: readonly KnownState[]) {
  const keys = s.testFileKeys.list(worktreeId);
  return {
    old: readImports753(s, worktreeId, keys, states),
    now: readImports(s, worktreeId, keys, states),
  };
}

export const current = (imports: readonly ImportStatus[]) =>
  imports.map((i) => ({ currentFiles: i.currentFiles, notCurrent: i.notCurrent }));

/**
 * How many of a worktree's files the 0.1.753 reader counts current, over
 * every import it lists: an import's further identities among them (row
 * 018-79 R3).
 */
export const oldCurrent = (imports: readonly ImportStatus[]) =>
  imports.reduce((n, i) => n + i.currentFiles, 0);

export const CURRENT = {
  currentFiles: 1,
  notCurrent: expect.objectContaining({ environment: 0, closure: 0, content: 0 }),
};

/** `worktreeId`'s re-key of the file, which its daemon keys the file at. */
export function rekeyOf(s: Store, worktreeId: WorktreeId): string {
  const [own] = importRekeys(s, worktreeId, "imp");
  expect(own).toMatchObject({ refused: null });
  return own?.key ?? "";
}
