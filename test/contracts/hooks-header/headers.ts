import { codeRegistrationLine } from "../../../src/core/delivery/code-format.js";
import { formatRegistration, notValidatedLine } from "../../../src/core/delivery/format.js";
import { headerParts, headerRestarts, showsOwnCount } from "../../../src/core/delivery/header.js";
import { livenessToldRow } from "../../../src/core/delivery/liveness.js";
import type { Headed } from "../../../src/core/delivery/session-rows/at-registration.js";
import { CLEAR } from "../../../src/core/delivery/session-rows/row.js";
import { groupTiersState, slowTierState } from "../../../src/core/delivery/slow-told.js";
import { lintRegistrationLine } from "../../../src/core/lint/surface/format.js";
import { toldAtRegistration } from "../../../src/core/presence/views.js";
import type { Delta, Registration } from "../../../src/core/types/delivery.js";
import type { KnownFailure, StatusHeader } from "../../../src/core/types/status.js";
import {
  fullSuiteReason,
  knownFailuresReason,
  statusText,
} from "../../../src/harness/shared/text.js";
import { fitUncovered } from "../../../src/harness/shared/uncovered-edit.js";

export const command = "'/bin/sq one'";
export const alive = { state: "alive", lastHeartbeatAt: 90000 };
export const down = { state: "down", since: 3456000 };
export const merge = {
  cause: "merge",
  since: 0,
  revision: 7,
  paths: ["x", "b", "c"],
  pathCount: 4,
};
const files = { current: 1, pending: 2, stale: 1, unknown: 1 };
const tier = { testFiles: 2, current: 0, currentAt: null, pending: 1, notRun: 1, activity: null };
const base = {
  revision: 7,
  daemon: alive,
  testFileCounts: files,
  fullSuite: { lastCompletedRevision: null },
};
const gone = {
  ...down,
  died: { runs: [{ id: "r", revision: 2, testFiles: [{ project: "p", path: "file.ts" }] }] },
};
const daemonCases = [
  down,
  { ...down, since: null },
  gone,
  { ...down, startingSince: 20 },
  { ...down, startingSince: 12000, startSlow: true },
  { ...down, startingSince: 3000, startStopped: true },
  { ...down, resting: true },
  { ...down, stopped: true },
  { ...down, stopped: true, untilStart: true },
  { ...down, heartbeatLate: { ageMs: 59999 } },
  { ...down, heartbeatLate: { ageMs: 60000 } },
  { ...alive, short: { of: "id", claimed: "2", version: "1", since: 0 } },
  { ...down, stopping: { from: "1", to: "2", since: 2000, overdue: true } },
  { ...alive, late: { since: 1000 } },
];
const recorded = {
  worktreeId: "w",
  worktreeRoot: null,
  revision: 6,
  recordedAt: 1000,
  loadPerCpu: 1.75,
  noEarlierPass: true,
};
const failures = [
  "current",
  "pending",
  "stale",
  "current",
  "current",
  "current",
  "current",
  "current",
].map((validity, i) => ({
  check: {
    project: "",
    testPath: `it 's ${i}.ts`,
    ...(i === 3
      ? { kind: "file" }
      : i === 4
        ? { kind: "setup" }
        : { kind: "test", fullName: "fails" }),
  },
  validity,
  observedAt: 6,
  summary: "bad",
  location: null,
  ...(i < 2 ? { recorded, changesInClosure: ["x", "y"] } : { recordedUnknown: true }),
}));
function slot(header: StatusHeader) {
  const row = livenessToldRow.registration;
  if (!("at" in row) || row.at !== "headed") throw new Error("registration phase changed");
  const next = row.next({ header, told: { startingSince: 7 } } as unknown as Headed, () => "alive");
  return next === CLEAR ? null : next;
}
function header(fields: object, known: unknown[] = [], max = 10000, side = false) {
  const header = { ...base, ...fields } as unknown as StatusHeader;
  const knownFailures = known as KnownFailure[];
  const registration = {
    header,
    knownFailures,
    consumer: { worktreeId: "w", sessionId: "s", agentId: "main" },
    schemaVersion: 1,
    ...(side
      ? {
          code: { v: 1, over: 2, threshold: 20 },
          lint: { v: 1, failing: 1, stale: 3 },
          ignoredConfig: [{ key: "ignored", version: "1", by: "command" }],
        }
      : {}),
  } as Registration;
  const daemon = header.daemon;
  return {
    kind: "header",
    command,
    header,
    known,
    code: registration.code && codeRegistrationLine(registration.code, command),
    lint: registration.lint && lintRegistrationLine(registration.lint, command),
    ignoredConfig: registration.ignoredConfig,
    max,
    expected: {
      registration: formatRegistration(registration, max, command, 90000),
      status: statusText(header, knownFailures, command),
      reason: known.length
        ? knownFailuresReason(
            header.revision,
            knownFailures.filter((f) => f.validity === "current"),
            knownFailures.filter((f) => f.validity !== "current"),
          )
        : null,
      suite: fullSuiteReason(header, command),
      told: daemon ? toldAtRegistration(daemon) : null,
      mark: slot(header),
      slow: slowTierState(header.slowTier),
      groups: groupTiersState(header.groupTiers),
      warning:
        daemon?.state === "down"
          ? notValidatedLine(daemon, command, { deathTold: headerRestarts(daemon) })
          : null,
    },
  };
}
export function headers() {
  const rows: unknown[] = daemonCases.flatMap((daemon) => [
    header({ daemon }),
    header({ daemon, testFilesListed: false }),
  ]);
  rows.push(
    header({ testFilesListed: false, remoteState: "dormant" }),
    header({ remoteState: "dormant", remoteLeaseWait: "local 2/2" }),
    header({
      awaitingInstall: true,
      missingInstalls: ["a", "b", "c", "d"],
      installCommand: "pnpm install",
    }),
    header({
      installedLockfile: "node_modules/.package-lock.json",
      changedPaths: ["a", "b", "c", "d"],
      ignoredPaths: ["a"],
      optimizerOff: "optimizer off",
    }),
    header({ testFileCounts: { ...files, current: 0, pending: 0, stale: 0, unknown: 0 } }),
    header({ testFileCounts: { ...files, current: 2, pending: 0, stale: 0, unknown: 0 } }),
    header({
      daemon: { ...alive, late: { since: 0 } },
      runnerPartPending: true,
      listingRunners: ["Vitest", "pytest"],
    }),
    header(
      {
        slowTier: { ...tier, stopWaitMs: 2000 },
        groupTiers: [{ ...tier, name: "browser", at: "manual", after: [], quietMs: 500 }],
        fullSuite: { lastCompletedRevision: 1 },
      },
      failures,
    ),
    header({ testFilesListed: false }, failures.slice(0, 1)),
    header({}, failures, 710),
    header({ optimizerOff: "optimizer off" }, failures.slice(0, 1), 10000, true),
  );
  const news = {
    ...base,
    changedPaths: ["x"],
    commitLine: { text: "Commit abc: tested" },
  } as unknown as StatusHeader;
  for (const input of [
    {},
    { countsOwed: true },
    { ownEdits: { files: 3, owed: 0, since: 0 }, commitChanged: true },
    { ownEdits: { files: 5, owed: 2, unknown: 1, since: 2 } },
    { ownEdits: { files: 2, owed: 2 }, sawEdit: { queued: 2 } },
  ]) {
    const told = input as Partial<Delta>;
    rows.push({
      kind: "news",
      command,
      header: news,
      input,
      expected: {
        ...headerParts(news, command, "news", told),
        shown: showsOwnCount(news, "news", told),
      },
    });
  }
  for (const paths of [
    ["a.ts"],
    ["a", "b", "c", "d"],
    ["x".repeat(800), "b".repeat(300)],
    [`${"😀".repeat(700)}.py`],
  ])
    rows.push({ kind: "fit", command, paths, expected: fitUncovered(paths) });
  return rows;
}
