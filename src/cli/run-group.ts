import { IMPLICIT_LINT_GROUP, namedGroup } from "../core/daemon/check-groups.js";
import { readPolicy } from "../core/daemon/policy.js";
import { GROUP_NOT_SUPPORTED, NARROW_NOT_SUPPORTED } from "../core/daemon/run-group.js";
import { groupView } from "../core/scheduler/slow.js";
import { plural } from "../core/text.js";
import type { ResolvedGroup } from "../core/types/check-groups.js";
import type { AbsolutePath } from "../core/types/common.js";
import type { DaemonResponse, RunGroupResponse } from "../core/types/daemon.js";
import type { Policy } from "../core/types/policy.js";
import { daemonSocket, worktreeRoot } from "./daemon-access.js";
import { deadlineText } from "./group-pending.js";
import type { CliIo } from "./main.js";
import { runBaseCommand } from "./run-group-base.js";
import { runNarrowCommand } from "./run-group-narrow.js";
import { waitForGroup } from "./run-group-wait.js";
import type { RunLanes } from "./run-lanes.js";
import { runLintGroupCommand } from "./run-lint-group.js";
import { requestFiles } from "./wait/covered.js";
import { askWithin, socketBound } from "./wait/socket.js";
import { untilTaken } from "./wait/wait.js";

/**
 * `run <group>`'s usage line, printed after `run`'s usage with a group's
 * errors only, so `run`'s own errors read as before groups (row 019-15).
 */
const GROUP_USAGE =
  "       squeal run <group> --base <ref> [--wait [<ms>]] [--json]\n       squeal run <group> [<path>...] [--wait [<ms>]]\n";
/** How long to wait for the scheduler to take the request without `--wait`. */
const RECORD_WAIT_MS = 10_000;

/** `run`'s arguments once `--wait` and its milliseconds are taken out (`takeAllWait`). */
export interface GroupArgs {
  /** `null` without `--wait`; `Infinity` for a bare `--wait`. */
  readonly waitMs: number | null;
  readonly rest: readonly string[];
}

/**
 * `run`'s arguments when they name a group (spec 019 D6): no lane flag, and
 * a word that is not a flag; else `null`, and `runCommand` reads them.
 */
export function groupArgs(lanes: RunLanes | null, wait: GroupArgs | string): GroupArgs | null {
  if (lanes !== null || typeof wait === "string") return null;
  return wait.rest.some((arg) => !arg.startsWith("-")) ? wait : null;
}

/**
 * Row 026-07: the group's name, its paths, and `--base <ref>` and `--json`;
 * else the usage problem: an unknown flag, `--base` without a ref, given
 * twice or with paths, or `--json` without `--base`.
 */
function baseOptions(args: readonly string[]):
  | {
      readonly base: string | null;
      readonly json: boolean;
      readonly name: string;
      readonly paths: string[];
    }
  | string {
  let base: string | null = null;
  let json = false;
  const rest: string[] = [];
  for (let i = 0; i < args.length; i++) {
    const arg = args[i] as string;
    if (arg === "--json") json = true;
    else if (arg === "--base") {
      const ref = args[i + 1];
      if (ref === undefined || ref.startsWith("-")) return "--base needs a ref";
      if (base !== null) return "--base is given twice";
      base = ref;
      i++;
    } else rest.push(arg);
  }
  const flag = rest.find((arg) => arg.startsWith("-"));
  if (flag !== undefined) return `unknown argument "${flag}" with a group`;
  const [name = "", ...paths] = rest;
  // Row 026-07 (026 D4): `--base` selects the paths itself.
  if (base !== null && paths.length > 0) {
    return `--base takes no paths: squeal run ${name} --base ${base}`;
  }
  if (json && base === null) return "--json needs --base <ref>";
  return { base, json, name, paths };
}

/** What the scheduler queued for the request (`RunGroupResponse.requested`). */
type Requested = NonNullable<RunGroupResponse["requested"]>;

/**
 * `squeal run <group> [--wait [<ms>]]` (spec 019 D6): group `<group>`'s test
 * files run now, whatever its moment, through the daemon's `run-group`
 * request; `run --slow` does this for the default `slow` group. Prints what
 * the scheduler queued. With `--wait`, then waits up to `<ms>` from the
 * start, or without a bound, until none of the group's test files is
 * pending, and gives the group's verdict (`waitForGroup`).
 *
 * Exit code 0 when requested, 1 when no daemon runs or the request failed,
 * 2 on a usage error: an unknown group, which the error lists the groups
 * for. With `--wait`, 0 when every test file of the group is current and
 * none fails, 1 with known failures, 3 when Squeal has no verdict, as `run
 * --all --wait`. A lint group goes to `runLintGroupCommand` (row 019-22).
 */
export async function runGroupCommand(args: GroupArgs, io: CliIo, usage: string): Promise<number> {
  const usageError = (problem: string): number => {
    io.stderr(`squeal run: ${problem}\n${usage}${GROUP_USAGE}`);
    return 2;
  };
  const options = baseOptions(args.rest);
  if (typeof options === "string") return usageError(options);
  const { name, paths } = options;
  const root = worktreeRoot(undefined, io);
  if (root === null) return 1;
  const policy = readPolicy(root);
  const { groups } = groupView(policy);
  // Row 017-40: `lint` also names the implicit lint check, whose tools no declared group owns.
  const group = namedGroup(policy, groups, name);
  if (group === null) {
    const why = name === IMPLICIT_LINT_GROUP ? noImplicitLint(policy) : "";
    return usageError(
      `no group "${name}"${why}; the groups are ${andList(groups.map((g) => g.name))}`,
    );
  }
  if (group.index === null && group.select.kind === "lint" && options.base !== null) {
    return usageError(
      `the implicit lint check takes no --base: squeal run ${name} lints every pending file of it`,
    );
  }
  // Row 019-49 (019 D6 "Narrow run"): a lint group runs whole.
  if (options.base !== null) {
    const run = { root, group, ref: options.base, waitMs: args.waitMs, json: options.json };
    return runBaseCommand(run, io, usageError);
  }
  if (group.select.kind === "lint" && paths.length > 0) {
    return usageError(`group ${name} is a lint group, which takes no paths: squeal run ${name}`);
  }
  if (group.select.kind === "lint")
    return runLintGroupCommand({ root, group, waitMs: args.waitMs }, io);
  if (paths.length > 0) {
    return runNarrowCommand({ root, group, paths, waitMs: args.waitMs }, io, usageError);
  }
  const wait = args.waitMs;
  const noVerdict = (text: string): number => {
    if (wait === null) {
      io.stderr(`squeal: ${text}\n`);
      return 1;
    }
    io.stdout(`No verdict: ${text}\n`);
    return 3;
  };
  // Row 019-24 item 3 (review 0.1.397 S1): one deadline bounds every socket request and sleep.
  const deadline = Date.now() + (wait ?? RECORD_WAIT_MS);
  const socketPath = await daemonSocket(root, socketBound(deadline));
  const first = await askWithin(socketPath, { type: "run-group", group: name }, deadline);
  if (first === null)
    return noVerdict(`no daemon running for ${root}; start one with squeal start`);
  if ("unanswered" in first) {
    return noVerdict(
      `the daemon did not answer the request to run group ${name}${first.unanswered}; it may still take it once its current work allows`,
    );
  }
  const taken = await takenRequest(socketPath, first, deadline, name);
  if (typeof taken === "string") return noVerdict(taken);
  if ("pending" in taken) {
    io.stdout(pendingText(root, taken.pending, wait !== null));
    return wait === null ? 0 : 3;
  }
  const state = taken.requested;
  const line = requestedText(group, state);
  if (wait === null) {
    io.stdout(line);
    return 0;
  }
  // Row 011-328: the request's files, read once from its record; the group's by the policy without one.
  const guess = { kind: "group", group: name } as const;
  const { files } = requestFiles({ root, coveredId: state.coveredId, deadline }, guess);
  return waitForGroup(
    { root, socketPath, group: name, queued: state.queued, deadline, line, files },
    io,
  );
}

/**
 * `Group <name> requested at revision <n>: <k> test files queued; they run
 * now.`, or once the groups it runs after (D1 `after`) have nothing pending.
 * Row 011-324: an answer that names the install it waits for says so.
 */
function requestedText(group: ResolvedGroup, { revision, queued, installWait }: Requested): string {
  const { name, after } = group;
  if (installWait !== undefined) {
    return `No test files of group ${name} run at revision ${revision}: ${installWait}.\n`;
  }
  if (queued === 0) {
    return `No test files of group ${name} to run at revision ${revision}: the group has none or all are current.\n`;
  }
  const when =
    after.length === 0
      ? "now"
      : `once ${andList(after)} ${after.length === 1 ? "has" : "have"} nothing pending`;
  return `Group ${name} requested at revision ${revision}: ${plural(queued, "test file")} queued; they run ${when}.\n`;
}

/**
 * A request the scheduler had not taken by the deadline, as its last answer
 * gives it: a receipt without `--wait`; with it, no verdict, what held the
 * request and the next action (row 011-302).
 */
export function pendingText(root: AbsolutePath, answer: RunGroupResponse, waited: boolean): string {
  const { group, requestId } = answer;
  return waited
    ? `Group ${group} has no verdict: ${deadlineText(root, answer, null)}\n`
    : `Group ${group} requested (request ${requestId}); the daemon takes it once its current work allows\n`;
}

/** A `run-group` answer once the scheduler took the request. */
export type TakenGroup = RunGroupResponse & { readonly requested: Requested };

/**
 * Waits until the scheduler took the request or `deadline` (epoch ms)
 * passed (`untilTaken`): its answer then, `pending` with the request's last
 * answer, or why it failed. Each poll and sleep ends by the deadline; a
 * poll with no answer by then is `pending` (row 019-24). A daemon that does
 * not know the request is `unsupported`: `GROUP_NOT_SUPPORTED` for
 * `run-group`, `NARROW_NOT_SUPPORTED` for `run-group-paths` (row 019-49).
 * A failed request names `group` (row 011-337).
 */
export async function takenRequest(
  socketPath: AbsolutePath,
  first: DaemonResponse,
  deadline: number,
  group: string,
  unsupported: string = GROUP_NOT_SUPPORTED,
): Promise<TakenGroup | { readonly pending: RunGroupResponse } | string> {
  const outcome = await untilTaken({ loop: "run-group", socketPath, first, deadline });
  switch (outcome.kind) {
    case "taken":
      return outcome.answer as TakenGroup;
    case "pending":
      return { pending: outcome.answer };
    // A daemon from before check groups, or before narrow runs, does not know the request.
    case "unsupported":
      return unsupported;
    case "refused":
      return runFailed(group, outcome.error);
    case "unknown group":
      return `the daemon's policy has no group "${outcome.answer.group}" yet; it reloads squeal.config.json when it sees the file change`;
    case "failed": {
      const { error } = outcome;
      const known = error === GROUP_NOT_SUPPORTED || error === NARROW_NOT_SUPPORTED;
      return known ? error : runFailed(group, error);
    }
    case "stopped":
      return "the daemon stopped before taking the request";
    case "unanswered":
      return `the daemon did not answer about request ${outcome.answer.requestId}${outcome.words}; the request is pending, and the daemon takes it once its current work allows`;
  }
}

/** Row 011-337: the group's name, not the literal `<group>`. */
function runFailed(group: string, error: string): string {
  return `squeal run ${group} failed: ${error}`;
}

/**
 * Row 017-40: why `squeal run lint` has no implicit lint check to run, after
 * `no group "lint"`.
 */
function noImplicitLint({ lint }: Policy): string {
  if (!lint.enabled) return " (lint is off: lint.enabled is false in squeal.config.json)";
  if (lint.tools.length === 0) return " (lint.tools in squeal.config.json names no tool)";
  return " (every tool in lint.tools belongs to a declared lint group)";
}

/** `a`, `a and b`, `a, b and c`. */
export function andList(words: readonly string[]): string {
  if (words.length <= 1) return words.join("");
  return `${words.slice(0, -1).join(", ")} and ${words[words.length - 1]}`;
}
