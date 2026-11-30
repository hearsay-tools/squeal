import { describe, expect, it } from "vitest";
import type { SideFile } from "../../src/cli/proof-side.js";
import { proofWords } from "../../src/cli/proof-side-words.js";
import type { SideState } from "../../src/cli/status-at-report.js";
import { statusWords } from "../../src/cli/status-at-side-words.js";
import {
  type CommitSideState,
  decide,
  type FileFacts,
  type SideFacts,
} from "../../src/core/commit-side/side.js";
import type { RelativePath, WorktreeId } from "../../src/core/types/common.js";

const COMMIT = "0123456789abcdef0123456789abcdef01234567";
const OWN = "wt-own" as WorktreeId;
const PATH = "test/a.test.ts" as RelativePath;

interface Row {
  readonly name: string;
  readonly side: SideFacts;
  readonly file: FileFacts;
  readonly state: CommitSideState;
  readonly status: SideState;
  readonly proof: SideFile;
}

const unknownProof = (reason: string): SideFile => ({
  end: { end: "unknown", reason },
  from: null,
  stored: false,
  notStored: null,
  runs: 0,
});

const rows: readonly Row[] = [
  {
    // W5: status-at-commit-rows.ts:127; proof-green.ts:265
    name: "W5: daemon tree changed",
    side: {
      source: "daemon",
      commit: COMMIT,
      setup: { phase: "changed", changed: { path: "package-lock.json", by: "install" } },
    },
    file: {},
    state: {
      state: "not comparable",
      why: {
        kind: "changed",
        changed: { path: "package-lock.json", by: "install" },
        condition: false,
      },
    },
    status: {
      state: "not comparable",
      reason: "install changed the checkout: package-lock.json",
    },
    proof: unknownProof("install changed the checkout: package-lock.json"),
  },
];

describe("commit-side decide and command words", () => {
  for (const row of rows) {
    it(row.name, () => {
      const state = decide(row.side, row.file);
      expect(state).toEqual(row.state);
      expect(statusWords(state, { commit: row.side.commit, own: OWN })).toEqual(row.status);
      expect(proofWords(state, { commit: row.side.commit, path: PATH })).toEqual(row.proof);
    });
  }
});
