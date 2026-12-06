import type { Case } from "../../case.js";

const A = "test/a.test.ts";
const contract = JSON.stringify(["squeal-runtime-files/1", [".runtime/port.json"]]);
const missingAtPick = JSON.stringify([
  "squeal-runtime-files/1",
  [".runtime/port.json"],
  { missing: [".runtime/port.json"] },
]);
export const RUNTIME_STORES: readonly Case[] = [
  {
    kind: "store",
    name: "a policy changed while runtime-only observation grew",
    why: "gh-105: observed growth cannot move a run across runtime policy identity",
    input: {
      completed: [A],
      files: [
        { path: A, runtimePolicy: contract, currentRuntimePolicy: "", growth: { growth: [] } },
      ],
    },
  },
  {
    kind: "store",
    name: "a new protected module revokes a runtime exclusion",
    why: "gh-105: a run cannot certify the key that excluded its newly discovered module",
    input: {
      completed: [A],
      files: [
        {
          path: A,
          runtimePolicy: contract,
          currentRuntimePolicy: "",
          growth: { growth: [".runtime/port.json"], firstSeen: [".runtime/port.json"] },
        },
      ],
    },
  },
  {
    kind: "store",
    name: "a raw-only read keeps the same runtime contract",
    why: "gh-105: a raw-only observation persists with no first-seen rerun",
    input: {
      completed: [A],
      files: [
        {
          path: A,
          runtimePolicy: contract,
          currentRuntimePolicy: contract,
          growth: { growth: [] },
        },
      ],
    },
  },
  {
    kind: "store",
    name: "a runtime file missing at pick appears during the run",
    why: "row 026-110: the run's own start-up created it; the result belongs to neither identity and the file runs again",
    input: {
      completed: [A],
      files: [{ path: A, runtimePolicy: missingAtPick, currentRuntimePolicy: contract }],
    },
  },
  {
    kind: "store",
    name: "a runtime identity that does not parse still moves",
    why: "row 026-110: the start identity does not parse, the end identity names .runtime/port.json; the unreadable start cannot certify the result, so the decision still moves",
    input: {
      completed: [A],
      files: [{ path: A, runtimePolicy: "not an identity", currentRuntimePolicy: contract }],
    },
  },
];
