import { describe, expect, it } from "vitest";
import type { SideFile } from "../../src/cli/proof-side.js";
import { type ProofWordsContext, proofWords } from "../../src/cli/proof-side-words.js";
import type { SideState } from "../../src/cli/status-at-report.js";
import { statusWords } from "../../src/cli/status-at-side-words.js";
import {
  type CommitSideState,
  decide,
  type FileFacts,
  type SideFacts,
} from "../../src/core/commit-side/side.js";
import type {
  AbsolutePath,
  EpochMs,
  RelativePath,
  RevisionNumber,
  WorktreeId,
} from "../../src/core/types/common.js";
import type { CheckKey } from "../../src/core/types/keys.js";
import type { ResultRecord } from "../../src/core/types/store-records.js";

export const COMMIT = "0123456789abcdef0123456789abcdef01234567";
export const AT = COMMIT.slice(0, 9);
export const OWN = "wt-own" as WorktreeId;
export const OTHER = "wt-other" as WorktreeId;
export const COMMIT_WT = "wt-commit" as WorktreeId;
export const PATH = "test/a.test.ts" as RelativePath;
export const KEY = "key-aaaa1111" as CheckKey;
export const TREE_ROOT = "/tmp/commit-wt" as AbsolutePath;

export interface Row {
  readonly name: string;
  readonly side: SideFacts;
  readonly file: FileFacts;
  readonly state: CommitSideState;
  readonly status: SideState;
  readonly proof: SideFile;
  readonly proofContext?: Partial<ProofWordsContext>;
}

export const daemonSide = (over: Partial<SideFacts> = {}): SideFacts => ({
  source: "daemon",
  commit: COMMIT,
  setup: { phase: "ready" },
  ...over,
});

export const checkoutSide = (over: Partial<SideFacts> = {}): SideFacts => ({
  source: "checkout",
  commit: COMMIT,
  ...over,
});

export const keyedFile = (over: Partial<FileFacts> = {}): FileFacts => ({
  listing: { kind: "keyed", key: KEY },
  ...over,
});

export const unlistedFile = (over: Partial<FileFacts> = {}): FileFacts => ({
  inCommit: true,
  listing: { kind: "unlisted" },
  ...over,
});

export const unknownProof = (reason: string): SideFile => ({
  end: { end: "unknown", reason },
  from: null,
  stored: false,
  notStored: null,
  runs: 0,
});

export function makeRecord(opts: {
  readonly outcome: "pass" | "fail";
  readonly worktreeId: WorktreeId;
  readonly recordedAt: number;
  readonly fullName?: string;
}): ResultRecord {
  const fullName = opts.fullName ?? "adds numbers";
  return {
    check: { kind: "test", project: "", testPath: PATH, fullName },
    key: KEY,
    outcome: opts.outcome,
    durationMs: 10,
    location: null,
    fingerprint: null,
    summary: opts.outcome === "fail" ? "expected 1 to be 2" : null,
    errors:
      opts.outcome === "fail"
        ? [
            {
              name: "AssertionError",
              message: "expected 1 to be 2",
              stack: null,
              location: null,
              diff: null,
            },
          ]
        : [],
    provenance: {
      worktreeId: opts.worktreeId,
      revision: 1 as RevisionNumber,
      commit: COMMIT,
      dirty: false,
      runId: "run-1",
      recordedAt: opts.recordedAt as EpochMs,
    },
  };
}

export const PASS_COMMIT = makeRecord({ outcome: "pass", worktreeId: COMMIT_WT, recordedAt: 200 });
export const PASS_OWN = makeRecord({ outcome: "pass", worktreeId: OWN, recordedAt: 300 });
export const PASS_OTHER = makeRecord({ outcome: "pass", worktreeId: OTHER, recordedAt: 150 });
export const FAIL_OWN = makeRecord({ outcome: "fail", worktreeId: OWN, recordedAt: 250 });

export function runTable(title: string, rows: readonly Row[]): void {
  describe(title, () => {
    for (const row of rows) {
      it(row.name, () => {
        const state = decide(row.side, row.file);
        expect(state).toEqual(row.state);
        expect(statusWords(state, { commit: row.side.commit, own: OWN })).toEqual(row.status);
        expect(
          proofWords(state, { commit: row.side.commit, path: PATH, ...row.proofContext }),
        ).toEqual(row.proof);
      });
    }
  });
}
