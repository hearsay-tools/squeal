import { relative, resolve } from "node:path";
import { readPartsIn } from "../core/ci/parts.js";
import { COUNTER_VERSION } from "../core/code/count/index.js";
import {
  COVERAGE_PROVIDER_VERSION,
  COVERAGE_RECORD_VERSION,
} from "../core/code/coverage/record.js";
import { evaluate } from "../core/code/gate/evaluate.js";
import { TeardownWarnings } from "../core/code/gate/evidence.js";
import { refusedText } from "../core/code/gate/parts-refused.js";
import type { EngineVersions, GateRunReport } from "../core/code/gate/report.js";
import {
  RERUN_STORED_FLAG,
  retriedText,
  storedFailuresText,
  storedRerunText,
} from "../core/code/gate/retry.js";
import type { LogRetention } from "../core/code/gate/run-log.js";
import type { GateAdapters } from "../core/code/gate/runners.js";
import { type BaseAsk, gateAtBase } from "../core/code/gate/session.js";
import { narrow as narrowChanged } from "../core/code/gate/session-base.js";
import type { ChangedSet, GateVerdict } from "../core/code/gate/types.js";
import { squealVersion } from "../core/daemon/version.js";
import { findWorktreeRoot } from "../core/fs/git-layout.js";
import type { HostLoad } from "../core/retry/load.js";
import { shellWord } from "../core/text.js";
import type { AbsolutePath, RelativePath } from "../core/types/common.js";
import { CODE_GATE_USAGE, parseGateArgs } from "./code-gate-args.js";
import { exceptionsOf } from "./code-gate-exceptions.js";
import { keptLogsLine } from "./code-gate-log.js";
import { takeParentPid, watchParent } from "./code-gate-parent.js";
import { rerunCommand } from "./code-gate-prerun.js";
import { relaunchGate, runAsChild, takeReportFd } from "./code-gate-relaunch.js";
import { ADAPTERS, GATE_KEYING } from "./code-gate-runners.js";
import { formatGateReport } from "./code-gate-text.js";
import { baseWords } from "./code-gate-told.js";
import type { CliIo } from "./main.js";
import { statusCommand } from "./status-command.js";

/** D1: the paths narrow the changed set to those files or directories; none keeps all. */
export function narrow(changed: ChangedSet, paths: readonly RelativePath[]): ChangedSet {
  return narrowChanged(changed, paths);
}

/*
 * Spec 020 D1 (row 020-05): `squeal code --base <ref>`, the one-shot gate.
 * It wires the inventory (D2), the collector (D3) and the evaluator (D5 to
 * D7) with no daemon; it reads `ci record`'s parts (D13.2) and the stores
 * (D11.7), and keeps each test file it runs to completion in the stores
 * (D17.3). It exits with the verdict: 0 pass, 1 violations, 3 incomplete,
 * 2 on a usage or setup error. Its arguments are `code-gate-args.ts`'s.
 */

/** `squeal code` runs the gate when `--base` is among its arguments. */
export const isGate = (args: readonly string[]) =>
  args.some((a) => a === "--base" || a.startsWith("--base="));

/** D1: the exit code of each verdict. */
const EXIT: Readonly<Record<GateVerdict, number>> = { pass: 0, violations: 1, incomplete: 3 };

/**
 * The CLI's io, with what a caller in this process may give the gate of
 * the host instead of reading it (row 020-54 repair, review 0.1.468 B1).
 */
export interface GateIo extends CliIo {
  /**
   * The host's load, read to run once more a file that failed under load
   * (D3.4, row 020-54). Absent, the daemon's own (`hostLoad`). A `--json`
   * relaunch's child reads the host's own: this does not cross processes.
   */
  readonly hostLoad?: () => HostLoad;
  /**
   * Row 020-59, for tests: the files one run takes (`CollectOptions.chunkFiles`).
   * Absent, only a long stored estimate splits a run. Like `hostLoad`, it does not
   * cross to a `--json` relaunch's child.
   */
  readonly chunkFiles?: number;
}

/** Each path relative to `root`, or the first that is outside it. */
function underRoot(
  root: AbsolutePath,
  cwd: string,
  paths: readonly string[],
): RelativePath[] | { readonly outside: string } {
  const relatives = paths.map((p) => relative(root, resolve(cwd, p)));
  const outside = relatives.findIndex((p) => p === ".." || p.startsWith("../"));
  return outside < 0 ? relatives : { outside: paths[outside] as string };
}

const versions = (): EngineVersions => ({
  squeal: squealVersion(),
  counter: COUNTER_VERSION,
  coverageProvider: COVERAGE_PROVIDER_VERSION,
  coverageRecord: COVERAGE_RECORD_VERSION,
});

/**
 * `squeal code --base <ref> [<path>...] [--test <file>...] [--parts
 * <dir>...] [--timeout <seconds>] [--exceptions <file>] [--json]` (spec 020
 * D1, D8). Runs tests, with no daemon, for up to the budget; a file whose
 * evidence `ci record`'s parts certify here (D13.2), or with results and a
 * record at its key in the stores (D11.7), does not run. Policy problems
 * and the runners' notes go to stderr; stdout holds the report alone.
 * D14.4 (#182): with `--json` in the CLI process (`io.relaunch`), the gate
 * runs in a child whose stdout is this process's stderr, so nothing a test
 * setup or its processes write reaches stdout. The child is marked and
 * never does so again.
 */
export async function codeGateCommand(
  args: readonly string[],
  io: GateIo,
  adapters: GateAdapters = ADAPTERS,
): Promise<number> {
  const reportFd = takeReportFd();
  // D17.5: what runs once the report is out: written here, or sent on the child's pipe.
  const afterReport: (() => Promise<void>)[] = [];
  try {
    if (reportFd !== undefined && reportFd !== null) {
      // Row 023-04 (spec 023 D6): the child, with its group, ends once the CLI process is gone,
      // until it exits: the keep after the report (D17.5) writes to the store too.
      const parent = takeParentPid();
      if (parent !== undefined) watchParent(parent);
      const run = (stdout: (text: string) => void) =>
        gate(args, { ...io, stdout }, adapters, afterReport);
      return await runAsChild(reportFd, run);
    }
    if (reportFd === undefined && io.relaunch !== undefined && wantsJson(args)) {
      return await relaunchGate(io.relaunch, args, io);
    }
    return await gate(args, io, adapters, afterReport);
  } finally {
    for (const step of afterReport.splice(0)) await step();
  }
}

/** Whether `args` parse, with `--json`. */
function wantsJson(args: readonly string[]): boolean {
  const parsed = parseGateArgs(args);
  return !("error" in parsed) && parsed.json;
}

/**
 * The gate in this process: `codeGateCommand`'s work, its report written to
 * `io.stdout`. What must wait for the report goes to `afterReport` (D17.5).
 */
async function gate(
  args: readonly string[],
  io: GateIo,
  adapters: GateAdapters,
  afterReport: (() => Promise<void>)[],
): Promise<number> {
  const fail = (text: string, usage = false) => {
    io.stderr(`squeal code: ${text}\n${usage ? `\nUsage: ${CODE_GATE_USAGE}\n` : ""}`);
    return 2;
  };
  const parsed = parseGateArgs(args);
  if ("error" in parsed) return fail(parsed.error, true);
  const cwd = io.cwd ?? process.cwd();
  const root = findWorktreeRoot(cwd);
  if (root === null) return fail(`${cwd} is not inside a git worktree`);
  const paths = underRoot(root, cwd, parsed.paths);
  if ("outside" in paths) return fail(`"${paths.outside}" is outside the worktree ${root}`, true);
  const tests = underRoot(root, cwd, parsed.tests);
  if ("outside" in tests) return fail(`"${tests.outside}" is outside the worktree ${root}`, true);
  const exceptions = await exceptionsOf(cwd, parsed.exceptions);
  if (exceptions !== undefined && "error" in exceptions) return fail(exceptions.error);
  // D13.2: a parts directory that is missing, empty or holds a part that does not read is a setup error.
  const parts = readPartsIn((parsed.parts ?? []).map((dir) => resolve(cwd, dir)));
  if (typeof parts === "string") return fail(parts);

  // Row 020-50 (#207): the files of each worker Vitest timed out terminating, until its close.
  const teardowns = new TeardownWarnings();
  const ask: BaseAsk = {
    root,
    ref: parsed.ref,
    paths,
    tests,
    groups: parsed.groups ?? [],
    narrow: parsed.narrow === true,
    parts,
    budgetSeconds: parsed.budgetSeconds,
    rerunStoredFailures: parsed.rerunStoredFailures === true,
    // Review 0.1.696 B1: the session asks for both where the old driver read `io.env`, after
    // the base policy and the durations store: first for the stores, then for the rerun command
    // (rows 020-45, 020-46). Neither is read on a refusal before that.
    env: () => io.env ?? process.env,
    rerunCommand: () => rerunCommand(parsed, statusCommand(io.env ?? process.env)),
    runners: { gate: adapters, keying: GATE_KEYING },
    // Read by the session as the last of the collector's options, as the old driver read them.
    seams: () => ({
      ...(io.hostLoad === undefined ? {} : { hostLoad: io.hostLoad }),
      ...(io.chunkFiles === undefined ? {} : { chunkFiles: io.chunkFiles }),
    }),
  };

  // `io.stderr` is read at each line, as the old driver's notes read it.
  const words = baseWords((text) => io.stderr(text), teardowns);
  const outcome = await gateAtBase(ask, words, (run) => {
    // Row 020-50 (#207): whether each warned file's result counts, before the report.
    teardowns.tell(run.evidence.testFiles, io.stderr);
    const createdAt = new Date((io.now ?? Date.now)()).toISOString();
    const times = { createdAt, durationsMs: run.runMs };
    const report = evaluate(run.changed, run.evidence, run.policy, versions(), times, exceptions);
    const command = (flag: string) =>
      `${statusCommand(io.env ?? process.env)} code ${[...args.map(shellWord), flag].join(" ")}`;
    const json = command("--json");
    io.stdout(
      parsed.json ? `${JSON.stringify(report, null, 2)}\n` : formatGateReport(report, json),
    );
    afterVerdict(report.runs, run.logRetention, io, command(RERUN_STORED_FLAG));
    return EXIT[report.verdict];
  });
  if ("refused" in outcome) return fail(outcome.refused, outcome.usage);
  // D17.5: the completed files are kept once the report is out, so a busy store never delays it.
  afterReport.push(outcome.keep);
  return outcome.reported;
}

/**
 * What stderr tells after the verdict, so `--json` keeps stdout to the
 * report: why the parts did not give files they hold, one bounded line per
 * reason (row 020-49, #205); the files that ran once more because they
 * failed under load (row 020-54, #210); the failures the stores gave,
 * run once more with `--rerun-stored-failures` or named with `rerunStored`,
 * the command that does (row 020-60, #200, #214); then the kept logs (#197).
 */
function afterVerdict(
  runs: readonly GateRunReport[],
  retention: LogRetention | null,
  io: CliIo,
  rerunStored: string,
): void {
  const refused = refusedText(runs);
  if (refused !== "") io.stderr(refused);
  // Row 020-54 (#210): the files that failed under load and ran once more, in one line.
  const retried = retriedText(runs);
  if (retried !== "") io.stderr(retried);
  // Row 020-60: the stored failures that ran once more, then those that did not, with the command.
  for (const line of [storedRerunText(runs), storedFailuresText(runs, rerunStored)]) {
    if (line !== "") io.stderr(line);
  }
  const kept = keptLogsLine(runs, retention);
  if (kept !== null) io.stderr(kept);
}
