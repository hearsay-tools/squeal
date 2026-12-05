import { describe, expect, it } from "vitest";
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
 * Row 018-79 repair R1 (review 0.1.754 B1): worktrees of one clone share a
 * store, and a 0.1.753 daemon among them reads `import_files` as the key,
 * environment and list the importing worktree stored its results at. The
 * candidate wrote the export's own there, so 0.1.753 read an adopted pass
 * as "environment differs" whenever D10 had let it re-key. Here the
 * 0.1.753 reader (`fixtures/imports-0.1.753.ts`) and this release's read one
 * store: the import re-keyed across a D10-tolerated difference (CI rejects
 * focused tests, the worktrees allow them), then a second worktree whose
 * list lacks an exported input imports the same export, before or after.
 */

const A = "aaaaaaaaaaaaaaaa";
const B = "bbbbbbbbbbbbbbbb";
const TEST = "t/a.test.ts";
const REF = { project: "", path: TEST };
const DATA = "data/value.txt";
const LIST = [DATA, TEST];
const BLOBS: ReadonlyMap<string, string> = new Map([
  [TEST, "1".repeat(40)],
  [DATA, "2".repeat(40)],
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

const exportedKey = keyFromSegments(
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

/** Both worktrees in one environment D10 lets CI's passes re-key to. */
function store(): Store {
  const s = open(fakeCommonDir());
  recordWorktreeEnvironments(s, A, [{ hash: "env-dev", descriptor: descriptor(true, false) }], 1);
  recordWorktreeEnvironments(s, B, [{ hash: "env-dev", descriptor: descriptor(true, false) }], 1);
  return s;
}

/** `worktreeId` imports the export under one id, re-keying over `list`. */
function importAs(s: Store, worktreeId: WorktreeId, list: readonly string[]): void {
  importResults(s, bundle, {
    importId: "imp",
    fileHash: "h",
    now: 10,
    rekeying: { worktreeId, blobs: BLOBS, closure: () => list },
  });
}

/** `worktreeId` keys the file at `key`, as its daemon would, and derives its states. */
function keyed(s: Store, worktreeId: WorktreeId, key: string): KnownState[] {
  s.testFileKeys.upsertMany([{ worktreeId, testFile: REF, key, revision: 1, pending: null }]);
  return s.testFileKeys
    .list(worktreeId)
    .flatMap((k) =>
      s.results.byKey(k.key, 0).map((r) => stateFromResult(worktreeId, 1, r, k, null)),
    );
}

/** What each release's status reads for `worktreeId`. */
function both(s: Store, worktreeId: WorktreeId, states: readonly KnownState[]) {
  const keys = s.testFileKeys.list(worktreeId);
  return {
    old: readImports753(s, worktreeId, keys, states),
    now: readImports(s, worktreeId, keys, states),
  };
}

const current = (imports: readonly ImportStatus[]) =>
  imports.map((i) => ({ currentFiles: i.currentFiles, notCurrent: i.notCurrent }));

const CURRENT = {
  currentFiles: 1,
  notCurrent: expect.objectContaining({ environment: 0, closure: 0, content: 0 }),
};

/** A's re-key, which its daemon keys the file at. */
function rekeyOfA(s: Store): string {
  const [own] = importRekeys(s, A, "imp");
  expect(own).toMatchObject({ refused: null });
  return own?.key ?? "";
}

describe("a 0.1.753 status reader sharing the store (018-79 R1, review 0.1.754 B1)", () => {
  it("reads a file re-keyed across a D10-tolerated difference current, as its own import", () => {
    const s = store();
    importAs(s, A, LIST);
    const key = rekeyOfA(s);
    expect(key).not.toBe(exportedKey);
    const { old, now } = both(s, A, keyed(s, A, key));
    expect(current(old)).toEqual([CURRENT]);
    expect(current(now)).toEqual([CURRENT]);
    expect(old[0]?.environmentDifferences).toEqual([]);
  });

  it("still reads A's file current when B, its list lacking an exported input, imports after A", () => {
    const s = store();
    importAs(s, A, LIST);
    importAs(s, B, [TEST]);
    expect(importRekeys(s, B, "imp")).toMatchObject([{ refused: "list" }]);
    const { old, now } = both(s, A, keyed(s, A, rekeyOfA(s)));
    expect(current(old)).toEqual([CURRENT]);
    expect(current(now)).toEqual([CURRENT]);
    // B reads its own refusal: the list differs, never the environment.
    const ofB = both(s, B, keyed(s, B, "k-b"));
    expect(current(ofB.now)).toEqual([
      { currentFiles: 0, notCurrent: expect.objectContaining({ environment: 0, closure: 1 }) },
    ]);
  });

  it("reads A's file current when B imported first", () => {
    const s = store();
    importAs(s, B, [TEST]);
    importAs(s, A, LIST);
    const { old, now } = both(s, A, keyed(s, A, rekeyOfA(s)));
    expect(current(old)).toEqual([CURRENT]);
    expect(current(now)).toEqual([CURRENT]);
  });

  it("reads B, which made no re-key of its own, current at A's re-key when B keys the file there", () => {
    const s = store();
    importAs(s, A, LIST);
    // B's list equals A's, so its daemon keys the file where A's re-key put the results.
    const { old, now } = both(s, B, keyed(s, B, rekeyOfA(s)));
    expect(importRekeys(s, B)).toEqual([]);
    expect(current(old)).toEqual([CURRENT]);
    expect(current(now)).toEqual([CURRENT]);
  });
});
