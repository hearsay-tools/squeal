import type { RevisionNumber } from "../../src/core/types/common.js";
import { A, B, C, fail, key, ref, repoWith } from "../cli/status-wait-fixture.js";
import { check, fileCheck, state } from "../status/helpers.js";
import type { VerdictCase } from "./types.js";

/** Cases 1–7: core file classes and words (row 011-475). */
export const CLASS_CASES: readonly VerdictCase[] = [
  {
    id: "1",
    name: "every selected file current and passing",
    seed: () => repoWith([], [B, C]),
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
    id: "2",
    name: "a current failing test; a second file passing",
    seed: () => {
      const seeded = repoWith([], [B, C]);
      fail(seeded.store, seeded.repo.mainId, check(B, "holds"));
      return seeded;
    },
    selected: [ref(B), ref(C)],
    expected: {
      files: [
        { path: B, state: "current", verdict: "fail" },
        { path: C, state: "current", verdict: "pass" },
      ],
      counts:
        '{"revision":4,"testFiles":2,"byClass":{"current":2,"pending":0,"stale":0,"unknown":0},"unlisted":false,"failures":{"tests":1,"testFiles":0}}',
      pollCounts:
        '{"revision":4,"testFiles":2,"byClass":{"current":2,"pending":0,"stale":0,"unknown":0},"unlisted":false}',
      result: "fail",
      code: 1,
      verdictCode: 1,
    },
  },
  {
    id: "3",
    name: "a file-level check failing (test file that did not load)",
    seed: () => {
      const seeded = repoWith([], [C]);
      key(seeded.store, seeded.repo.mainId, B, null);
      seeded.store.knownStates.upsertMany([
        state(seeded.repo.mainId, fileCheck(B), {
          outcome: "fail",
          observedAt: 4,
          fingerprint: "SyntaxError: bad import",
          summary: "SyntaxError: bad import",
        }),
      ]);
      return seeded;
    },
    selected: [ref(B), ref(C)],
    expected: {
      files: [
        { path: B, state: "current", verdict: "fail" },
        { path: C, state: "current", verdict: "pass" },
      ],
      counts:
        '{"revision":4,"testFiles":2,"byClass":{"current":2,"pending":0,"stale":0,"unknown":0},"unlisted":false,"failures":{"tests":0,"testFiles":1}}',
      pollCounts:
        '{"revision":4,"testFiles":2,"byClass":{"current":2,"pending":0,"stale":0,"unknown":0},"unlisted":false}',
      result: "fail",
      code: 1,
      verdictCode: 1,
    },
  },
  {
    id: "4",
    name: "one file pending (queued); one pending (running)",
    seed: () => {
      const seeded = repoWith([A], [C]);
      key(seeded.store, seeded.repo.mainId, B, "running");
      seeded.store.knownStates.upsertMany([
        state(seeded.repo.mainId, check(B, "holds"), {
          validity: "pending",
          pendingPhase: "running",
          observedAt: 3,
        }),
      ]);
      return seeded;
    },
    selected: [ref(A), ref(B)],
    expected: {
      files: [
        { path: A, state: "pending", standing: "queued" },
        { path: B, state: "pending", standing: "running" },
      ],
      counts:
        '{"revision":4,"testFiles":2,"byClass":{"current":0,"pending":2,"stale":0,"unknown":0},"unlisted":false,"failures":{"tests":0,"testFiles":0}}',
      pollCounts:
        '{"revision":4,"testFiles":2,"byClass":{"current":0,"pending":2,"stale":0,"unknown":0},"unlisted":false}',
      result: "none: pending",
      code: 3,
      verdictCode: 3,
    },
  },
  {
    id: "5",
    name: "one file stale with a last word of pass; one stale with a last word of fail",
    seed: () => {
      const seeded = repoWith([], []);
      key(seeded.store, seeded.repo.mainId, A, null);
      key(seeded.store, seeded.repo.mainId, B, null);
      seeded.store.knownStates.upsertMany([
        state(seeded.repo.mainId, check(A, "holds"), {
          validity: "stale",
          outcome: "pass",
          observedAt: 3,
        }),
        state(seeded.repo.mainId, check(B, "holds"), {
          validity: "stale",
          outcome: "fail",
          observedAt: 3,
          fingerprint: "Error: old",
          summary: "Error: old",
        }),
      ]);
      return seeded;
    },
    selected: [ref(A), ref(B)],
    expected: {
      files: [
        { path: A, state: "stale", verdict: "pass", standing: "stale" },
        { path: B, state: "stale", verdict: "fail", standing: "stale" },
      ],
      // CORNER: readVerdict counts stale failing checks in failures.tests without checking validity === "current".
      counts:
        '{"revision":4,"testFiles":2,"byClass":{"current":0,"pending":0,"stale":2,"unknown":0},"unlisted":false,"failures":{"tests":1,"testFiles":0}}',
      pollCounts:
        '{"revision":4,"testFiles":2,"byClass":{"current":0,"pending":0,"stale":2,"unknown":0},"unlisted":false}',
      result: "none: not-current",
      code: 3,
      verdictCode: 3,
    },
  },
  {
    id: "6",
    name: "one file unknown (keyed, no check); one not listed; one listed without a key",
    seed: () => {
      const seeded = repoWith([], []);
      key(seeded.store, seeded.repo.mainId, A, null);
      seeded.store.testFileKeys.upsertMany([
        {
          worktreeId: seeded.repo.mainId,
          testFile: ref(C),
          key: null,
          revision: 4 as RevisionNumber,
          pending: null,
        },
      ]);
      return seeded;
    },
    selected: [ref(A), ref(B), ref(C)],
    expected: {
      files: [
        { path: A, state: "unknown", standing: "never-run" },
        { path: B, state: "unknown" },
        { path: C, state: "unknown", standing: "runner" },
      ],
      counts:
        '{"revision":4,"testFiles":3,"byClass":{"current":0,"pending":0,"stale":0,"unknown":3},"unlisted":false,"failures":{"tests":0,"testFiles":0}}',
      pollCounts:
        '{"revision":4,"testFiles":3,"byClass":{"current":0,"pending":0,"stale":0,"unknown":3},"unlisted":false}',
      result: "none: not-current",
      code: 3,
      verdictCode: 3,
    },
  },
  {
    id: "6b",
    name: "one file unknown because a check has validity unknown",
    seed: () => {
      const seeded = repoWith([], [B]);
      key(seeded.store, seeded.repo.mainId, A, null);
      seeded.store.knownStates.upsertMany([
        state(seeded.repo.mainId, check(A, "holds"), {
          validity: "unknown",
          outcome: "unknown",
          observedAt: null,
        }),
      ]);
      return seeded;
    },
    selected: [ref(A), ref(B)],
    expected: {
      files: [
        { path: A, state: "unknown", standing: "no-result" },
        { path: B, state: "current", verdict: "pass" },
      ],
      counts:
        '{"revision":4,"testFiles":2,"byClass":{"current":1,"pending":0,"stale":0,"unknown":1},"unlisted":false,"failures":{"tests":0,"testFiles":0}}',
      pollCounts:
        '{"revision":4,"testFiles":2,"byClass":{"current":1,"pending":0,"stale":0,"unknown":1},"unlisted":false}',
      result: "none: not-current",
      code: 3,
      verdictCode: 3,
    },
  },
  {
    id: "7",
    name: "a file whose checks are all skips: current, word skip, the set passes",
    seed: () => {
      const seeded = repoWith([], []);
      key(seeded.store, seeded.repo.mainId, C, null);
      seeded.store.knownStates.upsertMany([
        state(seeded.repo.mainId, check(C, "later"), { outcome: "skip", observedAt: 4 }),
      ]);
      return seeded;
    },
    selected: [ref(C)],
    expected: {
      files: [{ path: C, state: "current", verdict: "skip" }],
      counts:
        '{"revision":4,"testFiles":1,"byClass":{"current":1,"pending":0,"stale":0,"unknown":0},"unlisted":false,"failures":{"tests":0,"testFiles":0}}',
      pollCounts:
        '{"revision":4,"testFiles":1,"byClass":{"current":1,"pending":0,"stale":0,"unknown":0},"unlisted":false}',
      result: "pass",
      code: 0,
      verdictCode: 0,
    },
  },
];
