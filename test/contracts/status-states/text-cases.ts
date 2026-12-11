import { writeCommitReports } from "../../../src/core/commit/store.js";
import {
  recordUnknownFiles,
  type UnknownFileRecord,
} from "../../../src/core/scheduler/unknown-files.js";
import type { Built, Case } from "./cases.js";
import { keys, LIVE_DAEMON, NOW, type Scratch, SLOW_POLICY, seed } from "./fixture.js";

/*
 * Review wave-2b B1 and N1: free text a daemon stored, read as JavaScript
 * strings, and the commit line. A JavaScript string may hold a lone surrogate,
 * which `JSON.stringify` keeps as `\udXXX`; a Rust `String` cannot, so these
 * cases hold one in an unknown file's runner reason (a legacy not-run sentence
 * whose captures cut around it, and two reasons apart only in one), in a
 * no-result reason, and in a failed commit report's text. Every row goes
 * through the writer the daemon uses (`recordUnknownFiles`,
 * `writeCommitReports`).
 */

const LIVE = { state: "alive", lastHeartbeatAt: LIVE_DAEMON.heartbeatAt } as const;

/** A configured group, so the header carries `groupTiers` and with them `commitLine`. */
const GROUP_POLICY = {
  ...SLOW_POLICY,
  checks: [{ name: "browser", runner: "vitest", tests: ["test/browser/**"], at: "manual" }],
};

const COMMIT = "0123456789abcdef0123456789abcdef01234567";

function unknownFile(path: string, fields: Partial<UnknownFileRecord>): UnknownFileRecord {
  return {
    testFile: { project: "", path },
    key: `key-${path}`,
    reason: "",
    ran: false,
    samples: [],
    revision: 2,
    at: NOW - 5_000,
    ...fields,
  };
}

/** Unknown files whose recorded reasons hold lone surrogates. */
function loneSurrogateReasons(scratch: Scratch): Built {
  const { repo, store } = seed(scratch);
  const legacy = "src/l.test.ts";
  const high = "src/h.test.ts";
  const replaced = "src/r.test.ts";
  const later = "src/n.test.ts";
  keys(store, repo.mainId, { [legacy]: null, [high]: null, [replaced]: null, [later]: null });
  recordUnknownFiles(
    store,
    repo.mainId,
    [
      unknownFile(legacy, {
        reason:
          'remote b\uD800x unreachable during the run of 3 files (cut 😀 \uDC00); not run here (whenLost "not-run")',
        cause: "runner",
      }),
      unknownFile(high, { reason: "pool p\uDBFF refused", cause: "runner", notRun: null }),
      unknownFile(replaced, { reason: "pool p� refused", cause: "runner", notRun: null }),
      unknownFile(later, { reason: "inputs \uD83D moved", ran: true }),
    ],
    () => true,
  );
  return { repo, store, daemon: LIVE };
}

/** The newest stored commit report is `report`. */
function commitReport(report: object): (scratch: Scratch) => Built {
  return (scratch) => {
    const { repo, store } = seed(scratch, GROUP_POLICY);
    writeCommitReports(store.meta, repo.mainId, COMMIT, {
      commit: COMMIT,
      revision: 2,
      at: NOW - 2_000,
      ...report,
    } as Parameters<typeof writeCommitReports>[3]);
    return { repo, store, daemon: LIVE };
  };
}

const TESTS = { files: 9, failures: 1, notDetermined: 0, running: 0, unknown: 0 };

export const TEXT_CASES: readonly Case[] = [
  { name: "text-lone-surrogate-reasons", build: loneSurrogateReasons },
  {
    name: "commit-failed-report",
    build: commitReport({ failed: "git diff exited with 128" }),
  },
  {
    name: "commit-failed-lone-surrogate",
    build: commitReport({ failed: "git said \uDC00 then 😀 and \uD800" }),
  },
  {
    name: "commit-counted-lint",
    build: commitReport({
      tests: { ...TESTS, running: 2, unknown: 1 },
      lint: {
        findings: 2,
        notDetermined: 1,
        running: 1,
        tools: [
          { tool: "oxlint", files: 7, findings: 2, notDetermined: 0, running: 0 },
          { tool: "eslint", files: 3, findings: 0, notDetermined: 1, running: 1, unlisted: 1 },
        ],
      },
    }),
  },
  {
    name: "commit-lint-not-run",
    build: commitReport({
      tests: TESTS,
      lint: { findings: 0, notDetermined: 0, running: 0, tools: [], notRun: "off: \uD800 config" },
    }),
  },
  {
    name: "commit-not-determined",
    build: commitReport({
      tests: {
        ...TESTS,
        notDetermined: 4,
        untracked: 1,
        unanswered: 1,
        notDeterminedFiles: [
          { project: "", path: "src/a.test.ts", through: ["src/a.ts", "package.json"], more: 2 },
          { project: "app", path: "app/b.test.ts", through: [], deleted: true },
        ],
      },
    }),
  },
];
