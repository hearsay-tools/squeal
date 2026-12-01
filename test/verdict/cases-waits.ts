import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { inheritedStale, KEY, row } from "../cli/status-wait-ask-fixture.js";
import { A, ADDS, B, ref, repoWith, SLOW_FILE } from "../cli/status-wait-fixture.js";
import { state } from "../status/helpers.js";
import { untakenRun } from "./seed.js";
import type { VerdictCase } from "./types.js";

/** Cases 15–19: untaken asked runs, slow files left for a pause, and empty selections (row 011-475). */
export const WAIT_CASES: readonly VerdictCase[] = [
  {
    id: "15",
    name: "stale file whose asked run the daemon has not taken",
    seed: () => {
      const seeded = repoWith([], [B]);
      inheritedStale(seeded.store, seeded.repo.mainId);
      return seeded;
    },
    selected: [ref(A), ref(B)],
    outcome: "timeout",
    untaken: [untakenRun(ref(A), KEY, "stale")],
    expected: {
      files: [
        { path: A, state: "pending", standing: "asked" },
        { path: B, state: "current", verdict: "pass" },
      ],
      counts:
        '{"revision":4,"testFiles":2,"byClass":{"current":1,"pending":1,"stale":0,"unknown":0},"unlisted":false,"failures":{"tests":0,"testFiles":0}}',
      pollCounts:
        '{"revision":4,"testFiles":2,"byClass":{"current":1,"pending":0,"stale":1,"unknown":0},"unlisted":false}',
      result: "none: pending",
      code: 3,
      verdictCode: 3,
    },
  },
  {
    id: "16",
    name: "CORNER: untaken asked file reads unknown at the same key at the read",
    seed: () => {
      const seeded = repoWith([], [B]);
      row(seeded.store, seeded.repo.mainId, null);
      seeded.store.knownStates.upsertMany([
        state(seeded.repo.mainId, ADDS, {
          validity: "unknown",
          outcome: "unknown",
          observedAt: null,
        }),
      ]);
      return seeded;
    },
    selected: [ref(A), ref(B)],
    outcome: "timeout",
    untaken: [untakenRun(ref(A), KEY, "stale")],
    expected: {
      files: [
        { path: A, state: "pending", standing: "asked" },
        { path: B, state: "current", verdict: "pass" },
      ],
      // CORNER: heldAsVerdict subtracts e.state ("stale") even though the file now reads unknown, giving stale: -1.
      counts:
        '{"revision":4,"testFiles":2,"byClass":{"current":1,"pending":1,"stale":-1,"unknown":1},"unlisted":false,"failures":{"tests":0,"testFiles":0}}',
      pollCounts:
        '{"revision":4,"testFiles":2,"byClass":{"current":1,"pending":0,"stale":0,"unknown":1},"unlisted":false}',
      result: "none: pending",
      code: 3,
      verdictCode: 3,
    },
  },
  {
    id: "17",
    name: "CORNER: untaken asked file is not among the held files",
    seed: () => {
      const seeded = repoWith([], [B]);
      inheritedStale(seeded.store, seeded.repo.mainId);
      return seeded;
    },
    selected: [ref(A), ref(B)],
    held: [ref(B)],
    outcome: "timeout",
    untaken: [untakenRun(ref(A), KEY, "stale")],
    expected: {
      files: [
        { path: A, state: "pending", standing: "asked" },
        { path: B, state: "current", verdict: "pass" },
      ],
      // CORNER: heldAsVerdict subtracts e.state and adds pending even for a file excluded from held, giving stale: -1 and pending: 1.
      counts:
        '{"revision":4,"testFiles":1,"byClass":{"current":1,"pending":1,"stale":-1,"unknown":0},"unlisted":false,"failures":{"tests":0,"testFiles":0}}',
      pollCounts:
        '{"revision":4,"testFiles":1,"byClass":{"current":1,"pending":0,"stale":0,"unknown":0},"unlisted":false}',
      result: "none: pending",
      code: 3,
      verdictCode: 3,
    },
  },
  {
    id: "18",
    name: "slow file left for a pause: answered in files, not counted",
    seed: () => {
      const seeded = repoWith([SLOW_FILE], [B]);
      writeFileSync(
        join(seeded.repo.main, "squeal.config.json"),
        JSON.stringify({ slow: { include: [SLOW_FILE], trigger: "idle" } }),
      );
      return seeded;
    },
    selected: [ref(B), ref(SLOW_FILE)],
    held: [ref(B)],
    expected: {
      files: [
        { path: B, state: "current", verdict: "pass" },
        { path: SLOW_FILE, state: "pending", standing: "slow" },
      ],
      counts:
        '{"revision":4,"testFiles":1,"byClass":{"current":1,"pending":0,"stale":0,"unknown":0},"unlisted":false,"failures":{"tests":0,"testFiles":0}}',
      pollCounts:
        '{"revision":4,"testFiles":1,"byClass":{"current":1,"pending":0,"stale":0,"unknown":0},"unlisted":false}',
      result: "pass",
      code: 0,
      verdictCode: 0,
    },
  },
  {
    id: "19a",
    name: "empty selection (settled)",
    seed: () => repoWith([], [B]),
    selected: [],
    expected: {
      files: [],
      counts:
        '{"revision":4,"testFiles":0,"byClass":{"current":0,"pending":0,"stale":0,"unknown":0},"unlisted":false,"failures":{"tests":0,"testFiles":0}}',
      pollCounts:
        '{"revision":4,"testFiles":0,"byClass":{"current":0,"pending":0,"stale":0,"unknown":0},"unlisted":false}',
      result: "pass",
      code: 0,
      verdictCode: 0,
    },
  },
  {
    id: "19b",
    name: "empty selection (unmatched)",
    seed: () => repoWith([], [B]),
    selected: [],
    outcome: "unmatched",
    unmatched: 1,
    expected: {
      files: [],
      counts:
        '{"revision":4,"testFiles":0,"byClass":{"current":0,"pending":0,"stale":0,"unknown":0},"unlisted":false,"failures":{"tests":0,"testFiles":0}}',
      pollCounts:
        '{"revision":4,"testFiles":0,"byClass":{"current":0,"pending":0,"stale":0,"unknown":0},"unlisted":false}',
      result: "none: unmatched",
      code: 3,
      verdictCode: 0,
    },
  },
];
