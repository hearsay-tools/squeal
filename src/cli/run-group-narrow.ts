import { readPolicy } from "../core/daemon/policy.js";
import { NARROW_NOT_SUPPORTED } from "../core/daemon/run-group.js";
import type { CoveredFiles } from "../core/store/covered-files.js";
import { plural } from "../core/text.js";
import type { ResolvedGroup } from "../core/types/check-groups.js";
import type { AbsolutePath, RelativePath, RevisionNumber } from "../core/types/common.js";
import type { RunGroupResponse } from "../core/types/daemon.js";
import type { NarrowRun } from "../core/types/scheduler.js";
import {
  type BlockedContainer,
  blockedContainerForPath,
  blockedContainerNote,
} from "./container-blocked.js";
import { daemonSocket } from "./daemon-access.js";
import type { CliIo } from "./main.js";
import { worktreePath } from "./named-selection.js";
import { andList, pendingText, type TakenGroup, takenRequest } from "./run-group.js";
import { type GroupWait, waitForGroup } from "./run-group-wait.js";
import { statusCommand } from "./status-command.js";
import { LEFT_FOR } from "./status-wait-groups.js";
import { requestFiles } from "./wait/covered.js";
import { askWithin, socketBound } from "./wait/socket.js";

/*
 * Spec 019 D6 "Narrow run" (row 019-49): `squeal run <group> <path>...
 * [--wait [<ms>]]` runs now only the test files of the group that the paths
 * select, through the daemon's `run-group-paths` request. A daemon before it
 * answers "unknown request type" and runs nothing; the command says it
 * predates narrow runs, as `GROUP_NOT_SUPPORTED` says for groups.
 */

/** How long to wait for the scheduler to take the request without `--wait`. */
const RECORD_WAIT_MS = 10_000;

/** What `runNarrowCommand` needs: a test group, the paths as given, and `--wait`'s bound. */
export interface NarrowArgs {
  readonly root: AbsolutePath;
  readonly group: ResolvedGroup;
  readonly paths: readonly string[];
  /** `null` without `--wait`; `Infinity` for a bare `--wait`. */
  readonly waitMs: number | null;
}

/**
 * Prints what the paths selected and what they leave: the group's other
 * files they reach, other groups' files with their own narrow run, and the
 * paths that select nothing. With `--wait`, waits for the selected files
 * only and gives their verdict (`waitForGroup`), exit codes as `run <group>
 * --wait`: 0 all current and passing, 1 with a known failure, 3 no verdict,
 * also when no path selects a file of the group. Without `--wait`, 0 once
 * the daemon took it, 1 when it did not. A path outside the worktree is a
 * usage error (2).
 */
export async function runNarrowCommand(
  { root, group, paths, waitMs }: NarrowArgs,
  io: CliIo,
  usageError: (problem: string) => number,
): Promise<number> {
  const cwd = (io.cwd ?? process.cwd()) as AbsolutePath;
  const rel: RelativePath[] = [];
  for (const path of paths) {
    const inside = worktreePath(root, cwd, path);
    if (inside === null) return usageError(`"${path}" is not inside the worktree ${root}`);
    rel.push(inside);
  }
  const asked = await requestNarrow({ root, group, paths: rel, waitMs });
  return narrowAnswer(asked, { group, waitMs, base: null }, io);
}

/** A narrow request the scheduler took: its selection and what `--wait` waits for. */
export interface NarrowTaken {
  readonly root: AbsolutePath;
  readonly socketPath: AbsolutePath;
  readonly deadline: number;
  readonly requested: TakenGroup["requested"];
  readonly narrow: NarrowRun;
  readonly files: GroupWait["files"];
  /** Row 011-328: the request's record of its files, when it was read. */
  readonly covered: CoveredFiles | null;
}

/** `requestNarrow`'s answer: taken, still pending at the deadline, or why no verdict. */
export type NarrowAsked =
  | { readonly taken: NarrowTaken }
  | { readonly root: AbsolutePath; readonly pending: RunGroupResponse }
  | { readonly problem: string };

/**
 * Row 026-07: asks the daemon to run the test files of `group` that the
 * root-relative `paths` select (`run-group-paths`), and waits for the
 * scheduler to take it, by `waitMs` or `RECORD_WAIT_MS`.
 */
export async function requestNarrow({
  root,
  group,
  paths,
  waitMs,
}: {
  readonly root: AbsolutePath;
  readonly group: ResolvedGroup;
  readonly paths: readonly RelativePath[];
  readonly waitMs: number | null;
}): Promise<NarrowAsked> {
  const { name } = group;
  const deadline = Date.now() + (waitMs ?? RECORD_WAIT_MS);
  const socketPath = await daemonSocket(root, socketBound(deadline));
  const request = { type: "run-group-paths", group: name, paths } as const;
  const first = await askWithin(socketPath, request, deadline);
  if (first === null)
    return { problem: `no daemon running for ${root}; start one with squeal start` };
  if ("unanswered" in first) {
    return {
      problem: `the daemon did not answer the request to run group ${name} for these paths${first.unanswered}; it may still take it once its current work allows`,
    };
  }
  const taken = await takenRequest(socketPath, first, deadline, name, NARROW_NOT_SUPPORTED);
  if (typeof taken === "string") return { problem: taken };
  if ("pending" in taken) return { root, pending: taken.pending };
  // A daemon that took it without a selection ran the whole group's request: not a narrow run.
  if (taken.narrow === undefined) return { problem: NARROW_NOT_SUPPORTED };
  const { requested } = taken;
  // Row 011-328: the selection as the request's record has it, read once; the answer's without one.
  const guess = { kind: "list", files: taken.narrow.selected } as const;
  const { files, covered } = requestFiles(
    { root, coveredId: requested.coveredId, deadline },
    guess,
  );
  const narrow = recordedNarrow(taken.narrow, covered);
  return { taken: { root, socketPath, deadline, requested, narrow, files, covered } };
}

/**
 * The text answer to a narrow request: what the paths selected and left,
 * and with `--wait` the selected files' verdict first. `base` (row 026-07):
 * the line naming a pre-PR run's merge base, printed before what the paths
 * select; the group's other files then also wait for CI.
 */
export async function narrowAnswer(
  asked: NarrowAsked,
  {
    group,
    waitMs,
    base,
  }: {
    readonly group: ResolvedGroup;
    readonly waitMs: number | null;
    readonly base: string | null;
  },
  io: CliIo,
): Promise<number> {
  const { name } = group;
  if ("problem" in asked) {
    if (waitMs === null) {
      io.stderr(`squeal: ${asked.problem}\n`);
      return 1;
    }
    io.stdout(`No verdict: ${asked.problem}\n`);
    return 3;
  }
  if ("pending" in asked) {
    io.stdout(pendingText(asked.root, asked.pending, waitMs !== null));
    return waitMs === null ? 0 : 3;
  }
  const { socketPath, deadline, requested, narrow, files } = asked.taken;
  const env = io.env ?? process.env;
  const command = statusCommand(env);
  const blocked = blockedPaths(asked.taken.root, narrow.unmatched, env);
  const text = narrowText(group, requested, narrow, command, base !== null, blocked);
  const line = `${base ?? ""}${text}`;
  if (waitMs === null) {
    io.stdout(line);
    return 0;
  }
  if (narrow.selected.length === 0) {
    io.stdout(
      `Selected test files of group ${name} have no verdict: these paths select none\n${line}`,
    );
    return 3;
  }
  return waitForGroup(
    {
      root: asked.taken.root,
      socketPath,
      group: name,
      queued: requested.queued,
      deadline,
      line,
      files,
      narrow: { unmatched: narrow.unmatched },
    },
    io,
  );
}

/**
 * Row 005-156: each of `unmatched` a container project selects, whose
 * target lists no file yet (spec 027 D4.2). File reads only: the policy and
 * `containers.json`; Docker never starts.
 */
export function blockedPaths(
  root: AbsolutePath,
  unmatched: readonly RelativePath[],
  env: NodeJS.ProcessEnv,
): ReadonlyMap<string, BlockedContainer> {
  const blocked = new Map<string, BlockedContainer>();
  if (unmatched.length === 0) return blocked;
  const policy = readPolicy(root);
  for (const path of unmatched) {
    const info = blockedContainerForPath(root, path, policy, env);
    if (info !== null) blocked.set(path, info);
  }
  return blocked;
}

/**
 * Row 011-328: the answer's narrow run with its selection, its current
 * files and its not-run files with their reasons as the request's record
 * has them; the answer's own without a record. The record holds the
 * selection only: the files the paths reach, other groups' selections and
 * the unmatched paths stay the answer's.
 */
function recordedNarrow(narrow: NarrowRun, covered: CoveredFiles | null): NarrowRun {
  if (covered === null) return narrow;
  const { files } = covered;
  return {
    ...narrow,
    selected: files.map((file) => file.testFile),
    current: files.filter((file) => file.state === "current").length,
    notRun: files.flatMap((file) =>
      file.state === "not-queued" ? [{ testFile: file.testFile, reason: file.reason }] : [],
    ),
  };
}

/**
 * The answer's lines (019 D6): what the paths select of the group and when
 * it runs; the group's other files they reach, which still wait for its
 * moment or `squeal run <group>`; other groups' selections, each with its
 * narrow run; and the paths that select nothing. Row 005-156: a path of
 * `blocked` names its container project and why its files are not listed.
 */
export function narrowText(
  group: ResolvedGroup,
  requested: { readonly revision: RevisionNumber; readonly queued: number },
  narrow: NarrowRun,
  command: string,
  orCi = false,
  blocked: ReadonlyMap<string, BlockedContainer> = new Map(),
): string {
  const { name } = group;
  const selected = narrow.selected.length;
  const { queued } = requested;
  // Review 0.1.411, B2: current as the daemon classified it, never inferred from what was queued.
  const { current, notRun } = narrow;
  const when =
    group.after.length === 0
      ? "now"
      : `once ${andList(group.after)} ${group.after.length === 1 ? "has" : "have"} nothing pending`;
  const head = `Group ${name} at revision ${requested.revision}: `;
  const parts = [
    ...(current > 0 ? [`${current} current`] : []),
    ...(notRun.length > 0 ? [`${notRun.length} not run`] : []),
    ...(queued > 0
      ? [`${queued} queued${promotedText(queued, narrow.promoted)}, which run ${when}`]
      : []),
  ];
  const what =
    selected === 0
      ? "these paths select no test file of it."
      : current === selected
        ? `these paths select ${plural(selected, "test file")}, ${selected === 1 ? "current" : "all current"}; none runs again.`
        : `these paths select ${plural(selected, "test file")}; ${parts.join(", ")}.`;
  const lines = [`${head}${what}`, ...notRunLines(notRun)];
  if (narrow.reached > 0) {
    const other = LEFT_FOR[group.at];
    const n = narrow.reached;
    lines.push(
      `${plural(n, `other test file`)} of group ${name} ${n === 1 ? "reads" : "read"} these paths; ${n === 1 ? "it waits" : "they wait"} for ${other === null ? "" : `${other} or `}\`${command} run ${name}\`${orCi ? " or CI; this narrow run did not run them" : ""}.`,
    );
  }
  for (const other of narrow.others) {
    const them = other.files === 1 ? "it" : "them";
    lines.push(
      `Group ${other.group} has ${plural(other.files, "test file")} these paths select: \`${command} run ${other.group} ${other.paths.join(" ")}\` runs ${them}.`,
    );
  }
  lines.push(...unmatchedLines(narrow.unmatched, blocked, command));
  return `${lines.join("\n")}\n`;
}

/**
 * The paths that select nothing; row 005-156: those of a container project
 * whose target lists no file yet name it, never "no test file of any group".
 */
function unmatchedLines(
  unmatched: readonly RelativePath[],
  blocked: ReadonlyMap<string, BlockedContainer>,
  command: string,
): string[] {
  const none = unmatched.filter((path) => !blocked.has(path));
  const n = none.length;
  return [
    ...(n === 0
      ? []
      : [`${none.join(", ")} ${n === 1 ? "selects" : "select"} no test file of any group.`]),
    ...unmatched.flatMap((path) => {
      const info = blocked.get(path);
      return info === undefined ? [] : [`${path} ${blockedContainerNote(info, command)}.`];
    }),
  ];
}

/**
 * Row 011-397 (gh-181): how many of the `queued` files the request moved
 * ahead of the other queued files (011 C15 batch); nothing from a daemon
 * before it, or with none promoted.
 */
function promotedText(queued: number, promoted: number | undefined): string {
  if (promoted === undefined || promoted === 0) return "";
  const which = promoted >= queued ? "" : ` ${promoted} of them`;
  return `,${which} promoted ahead of the other queued files`;
}

/**
 * Review 0.1.411, B2: the selected files that could not be queued, by
 * reason, as not current and not run.
 */
function notRunLines(notRun: NarrowRun["notRun"]): string[] {
  const byReason = new Map<string, string[]>();
  for (const { testFile, reason } of notRun) {
    byReason.set(reason, [...(byReason.get(reason) ?? []), testFile.path]);
  }
  return [...byReason].map(([reason, paths]) => {
    const one = paths.length === 1;
    return `${andList(paths)} ${one ? "is" : "are"} not current and ${one ? "does" : "do"} not run, because ${reason}.`;
  });
}
