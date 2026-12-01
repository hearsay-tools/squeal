import { recordInstallWait } from "../../src/core/scheduler/install-wait.js";
import type { RevisionNumber } from "../../src/core/types/common.js";
import { B, C, ref, repoWith } from "../cli/status-wait-fixture.js";
import { state } from "../status/helpers.js";
import { setupCheck, UNRELATED_CHANGE, unlistedRepo } from "./seed.js";
import type { VerdictCase } from "./types.js";

/** Cases 8–14: global setups, pending listings, and awaited installs (row 011-475). */
export const SETUP_AND_LISTING_CASES: readonly VerdictCase[] = [
  {
    id: "8",
    name: "failed global setup of the selected files' project at the setup file's path",
    seed: () => {
      const seeded = repoWith([], [B, C]);
      seeded.store.knownStates.upsertMany([
        state(seeded.repo.mainId, setupCheck("test/global-setup.ts"), {
          outcome: "fail",
          observedAt: 4,
          fingerprint: "Error: db down",
          summary: "Error: db down",
        }),
      ]);
      return seeded;
    },
    selected: [ref(B), ref(C)],
    expected: {
      files: [
        { path: B, state: "current", verdict: "pass" },
        { path: C, state: "current", verdict: "pass" },
      ],
      counts:
        '{"revision":4,"testFiles":2,"byClass":{"current":2,"pending":0,"stale":0,"unknown":0},"unlisted":false,"failures":{"tests":0,"testFiles":0,"setups":1}}',
      pollCounts:
        '{"revision":4,"testFiles":2,"byClass":{"current":2,"pending":0,"stale":0,"unknown":0},"unlisted":false}',
      result: "fail",
      code: 1,
      verdictCode: 1,
    },
  },
  {
    id: "9",
    name: "failed global setup of another project: not counted for these files",
    seed: () => {
      const seeded = repoWith([], [B, C]);
      seeded.store.knownStates.upsertMany([
        state(seeded.repo.mainId, setupCheck("other/global-setup.ts", "other"), {
          outcome: "fail",
          observedAt: 4,
          fingerprint: "Error: other db",
          summary: "Error: other db",
        }),
      ]);
      return seeded;
    },
    selected: [ref(B), ref(C)],
    expected: {
      files: [
        { path: B, state: "current", verdict: "pass" },
        { path: C, state: "current", verdict: "pass" },
      ],
      counts:
        '{"revision":4,"testFiles":2,"byClass":{"current":2,"pending":0,"stale":0,"unknown":0},"unlisted":false,"failures":{"tests":0,"testFiles":0}}',
      pollCounts:
        '{"revision":4,"testFiles":2,"byClass":{"current":2,"pending":0,"stale":0,"unknown":0},"unlisted":false}',
      result: "pass",
      code: 0,
      verdictCode: 0,
    },
  },
  {
    id: "10",
    name: "whole worktree (files null): failed setup counts whatever its project",
    seed: () => {
      const seeded = repoWith([], [B, C]);
      seeded.store.knownStates.upsertMany([
        state(seeded.repo.mainId, setupCheck("other/global-setup.ts", "other"), {
          outcome: "fail",
          observedAt: 4,
          fingerprint: "Error: other db",
          summary: "Error: other db",
        }),
      ]);
      return seeded;
    },
    selected: null,
    fixed: false,
    expected: {
      files: [
        { path: B, state: "current", verdict: "pass" },
        { path: C, state: "current", verdict: "pass" },
      ],
      counts:
        '{"revision":4,"testFiles":2,"byClass":{"current":2,"pending":0,"stale":0,"unknown":0},"unlisted":false,"failures":{"tests":0,"testFiles":0,"setups":1}}',
      pollCounts:
        '{"revision":4,"testFiles":2,"byClass":{"current":2,"pending":0,"stale":0,"unknown":0},"unlisted":false}',
      result: "fail",
      code: 1,
      verdictCode: 1,
    },
  },
  {
    id: "11",
    name: "CORNER: failed global setup at a listed, selected test file's path",
    seed: () => {
      const seeded = repoWith([], [B, C]);
      seeded.store.knownStates.upsertMany([
        state(seeded.repo.mainId, setupCheck(B), {
          outcome: "fail",
          observedAt: 4,
          fingerprint: "Error: db down",
          summary: "Error: db down",
        }),
      ]);
      return seeded;
    },
    selected: [ref(B), ref(C)],
    expected: {
      // CORNER: standing reads states.files.get(id).all, so a failed setup at B's path makes B's verdict "fail".
      files: [
        { path: B, state: "current", verdict: "fail" },
        { path: C, state: "current", verdict: "pass" },
      ],
      // CORNER: readVerdict counts a setup at a selected path once as testFiles (not "test") and again as setups.
      counts:
        '{"revision":4,"testFiles":2,"byClass":{"current":2,"pending":0,"stale":0,"unknown":0},"unlisted":false,"failures":{"tests":0,"testFiles":1,"setups":1}}',
      pollCounts:
        '{"revision":4,"testFiles":2,"byClass":{"current":2,"pending":0,"stale":0,"unknown":0},"unlisted":false}',
      result: "fail",
      code: 1,
      verdictCode: 1,
    },
  },
  {
    id: "12",
    name: "CORNER: passing global setup with validity pending at a listed test file's path",
    seed: () => {
      const seeded = repoWith([], [B, C]);
      seeded.store.knownStates.upsertMany([
        state(seeded.repo.mainId, setupCheck(B), {
          outcome: "pass",
          validity: "pending",
          pendingPhase: "queued",
          observedAt: 4,
        }),
      ]);
      return seeded;
    },
    selected: [ref(B), ref(C)],
    expected: {
      // CORNER: both standing and tally class B from .all, so the pending setup turns B pending.
      files: [
        { path: B, state: "pending", standing: "queued" },
        { path: C, state: "current", verdict: "pass" },
      ],
      counts:
        '{"revision":4,"testFiles":2,"byClass":{"current":1,"pending":1,"stale":0,"unknown":0},"unlisted":false,"failures":{"tests":0,"testFiles":0}}',
      pollCounts:
        '{"revision":4,"testFiles":2,"byClass":{"current":1,"pending":1,"stale":0,"unknown":0},"unlisted":false}',
      result: "none: pending",
      code: 3,
      verdictCode: 3,
    },
  },
  {
    id: "13a",
    name: "listing pending: fixed selection whose closures it cannot change",
    seed: () => unlistedRepo([UNRELATED_CHANGE]),
    selected: [ref(B), ref(C)],
    fixed: true,
    expected: {
      files: [
        { path: B, state: "current", verdict: "pass" },
        { path: C, state: "current", verdict: "pass" },
      ],
      counts:
        '{"revision":5,"testFiles":2,"byClass":{"current":2,"pending":0,"stale":0,"unknown":0},"unlisted":false,"failures":{"tests":0,"testFiles":0}}',
      pollCounts:
        '{"revision":5,"testFiles":2,"byClass":{"current":2,"pending":0,"stale":0,"unknown":0},"unlisted":false}',
      result: "pass",
      code: 0,
      verdictCode: 0,
    },
  },
  {
    id: "13b",
    name: "listing pending: fixed selection whose closures an added path may change",
    seed: () => unlistedRepo([{ path: "src/choice.ts", oldHash: null, newHash: "n" }]),
    selected: [ref(B), ref(C)],
    fixed: true,
    expected: {
      files: [
        { path: B, state: "current", verdict: "pass" },
        { path: C, state: "current", verdict: "pass" },
      ],
      counts:
        '{"revision":5,"testFiles":2,"byClass":{"current":2,"pending":0,"stale":0,"unknown":0},"unlisted":true,"failures":{"tests":0,"testFiles":0}}',
      pollCounts:
        '{"revision":5,"testFiles":2,"byClass":{"current":2,"pending":0,"stale":0,"unknown":0},"unlisted":true}',
      result: "none: unlisted",
      code: 3,
      verdictCode: 3,
    },
  },
  {
    id: "13c",
    name: "listing pending: fixed selection with a named row written after refined",
    seed: () => {
      const seeded = unlistedRepo([UNRELATED_CHANGE]);
      const [row] = seeded.store.testFileKeys.list(seeded.repo.mainId, [ref(B)]);
      if (row === undefined) throw new Error("no key row for B");
      seeded.store.testFileKeys.upsertMany([{ ...row, revision: 5 as RevisionNumber }]);
      return seeded;
    },
    selected: [ref(B), ref(C)],
    fixed: true,
    expected: {
      files: [
        { path: B, state: "current", verdict: "pass" },
        { path: C, state: "current", verdict: "pass" },
      ],
      counts:
        '{"revision":5,"testFiles":2,"byClass":{"current":2,"pending":0,"stale":0,"unknown":0},"unlisted":true,"failures":{"tests":0,"testFiles":0}}',
      pollCounts:
        '{"revision":5,"testFiles":2,"byClass":{"current":2,"pending":0,"stale":0,"unknown":0},"unlisted":true}',
      result: "none: unlisted",
      code: 3,
      verdictCode: 3,
    },
  },
  {
    id: "13d",
    name: "listing pending: selection that is not fixed",
    seed: () => unlistedRepo([UNRELATED_CHANGE]),
    selected: [ref(B), ref(C)],
    fixed: false,
    expected: {
      files: [
        { path: B, state: "current", verdict: "pass" },
        { path: C, state: "current", verdict: "pass" },
      ],
      counts:
        '{"revision":5,"testFiles":2,"byClass":{"current":2,"pending":0,"stale":0,"unknown":0},"unlisted":true,"failures":{"tests":0,"testFiles":0}}',
      pollCounts:
        '{"revision":5,"testFiles":2,"byClass":{"current":2,"pending":0,"stale":0,"unknown":0},"unlisted":true}',
      result: "none: unlisted",
      code: 3,
      verdictCode: 3,
    },
  },
  {
    id: "14",
    name: "install awaited: unlisted whatever the set",
    seed: () => {
      const seeded = repoWith([], [B, C]);
      recordInstallWait(seeded.store, seeded.repo.mainId, ["."], "npm ci");
      return seeded;
    },
    selected: [ref(B), ref(C)],
    fixed: true,
    expected: {
      files: [
        { path: B, state: "current", verdict: "pass" },
        { path: C, state: "current", verdict: "pass" },
      ],
      counts:
        '{"revision":4,"testFiles":2,"byClass":{"current":2,"pending":0,"stale":0,"unknown":0},"unlisted":true,"failures":{"tests":0,"testFiles":0}}',
      pollCounts:
        '{"revision":4,"testFiles":2,"byClass":{"current":2,"pending":0,"stale":0,"unknown":0},"unlisted":true}',
      result: "none: unlisted",
      code: 3,
      verdictCode: 3,
    },
  },
];
