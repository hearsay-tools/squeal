/*
 * Spec 026 D12.1 (row 026-20, lessons D2): the one line plain `squeal
 * status` prints for a worktree's remote, as `Remote: <line>`. The daemon
 * writes it as the note of `REMOTE_SUMMARY_TOPIC` each time a lane's state,
 * the machine or its disk changes; status reads the latest. It names the
 * provider and machine (the target until one is acquired), the state, the
 * lanes and runners, where planning runs, the environment mode, and the last
 * proof or the reason of a refusal, a loss or a degraded disk. An empty
 * note says the worktree has no remote lane any more.
 *
 * This module imports no runtime code, so status reads the topic with none
 * of the lane's dependencies.
 */

/** The note topic of the remote's one status line (D12.1). */
export const REMOTE_SUMMARY_TOPIC = "remote-lane:summary";

/** Where a remote stands, as D12.1 names it; `not connected` before a deferred lane's first run. */
export type RemoteState =
  | "awake"
  | "sleeping"
  | "connecting"
  | "not connected"
  | "degraded-disk"
  | "refused"
  | "unreachable"
  | "released";

/** One lane's state, as `RemoteLaneRunner.report` gives it. */
export interface LaneReport {
  readonly state: "ready" | "asleep" | "connecting" | "not connected" | "refused" | "unreachable";
  /** Why it is refused or unreachable. */
  readonly reason?: string;
  /** When its connection's first run was proven. */
  readonly provenAt?: number;
  /** Under `remote-key`, the remote machine its results are keyed to: `linux/x64, Node v26.13.0`. */
  readonly machine?: string;
  /**
   * Row 026-59: a slow disk refused it; from this time the next run or wait
   * connects again and measures the disk.
   */
  readonly nextCheckAt?: number;
}

export interface SummaryInput {
  readonly provider: string;
  /** The machine's id once acquired; else the lane's target, else `null`. */
  readonly machine: string | null;
  readonly lanes: readonly string[];
  readonly runners: readonly string[];
  readonly planning: "local" | "remote";
  readonly environmentMode: "match-local" | "remote-key";
  /** The runner's own lanes' states; a per-pass lane's are left out. */
  readonly reports: readonly LaneReport[];
  /** A degraded disk the lanes run on anyway (`onSlowDisk: "warn"`); `null`: none. */
  readonly degradedDisk: string | null;
  /** The daemon's exit released the machine. */
  readonly released: boolean;
  /** Row 026-59: the machine sleeps on idle, so `squeal pools sleep` ends its refused incarnation. */
  readonly sleepsOnIdle?: boolean;
}

/** The state and reason of the remote: the worst of its lanes, a refusal first. */
export function remoteState(input: SummaryInput): {
  readonly state: RemoteState;
  readonly reason?: string;
  /** Row 026-59: a slow disk's refusal: when the next run or wait measures it again. */
  readonly nextCheckAt?: number;
} {
  if (input.released) return { state: "released" };
  const { reports } = input;
  for (const state of ["refused", "unreachable"] as const) {
    const found = reports.find((r) => r.state === state);
    if (found === undefined) continue;
    const checks = reports.flatMap((r) => (r.nextCheckAt === undefined ? [] : [r.nextCheckAt]));
    const next =
      state === "refused" && checks.length > 0 ? { nextCheckAt: Math.min(...checks) } : {};
    return { state, ...reasonOf(found.reason), ...next };
  }
  if (reports.some((r) => r.state === "connecting")) return { state: "connecting" };
  if (reports.some((r) => r.state === "ready")) {
    return input.degradedDisk === null
      ? { state: "awake" }
      : { state: "degraded-disk", reason: input.degradedDisk };
  }
  if (reports.length > 0 && reports.every((r) => r.state === "asleep"))
    return { state: "sleeping" };
  return { state: "not connected" };
}

/**
 * `command cmd:lan-1: awake; background and edit runs of vitest, node-test;
 * planning remote; environment match-local; proven at <ISO time>`.
 */
export function remoteSummaryLine(input: SummaryInput): string {
  const { state, reason, nextCheckAt } = remoteState(input);
  const who = input.machine === null ? input.provider : `${input.provider} ${input.machine}`;
  const keyed = input.reports.find((r) => r.machine !== undefined)?.machine;
  const proven = input.reports.flatMap((r) => (r.provenAt === undefined ? [] : [r.provenAt]));
  const last = state === "awake" || state === "degraded-disk" ? Math.max(...proven) : null;
  return [
    `${who}: ${state}${reason === undefined ? "" : ` (${reason})`}`,
    ...(nextCheckAt === undefined ? [] : [nextCheckText(nextCheckAt, input.sleepsOnIdle === true)]),
    `${listText(input.lanes)} runs of ${input.runners.join(", ")}`,
    `planning ${input.planning}`,
    `environment ${input.environmentMode}${keyed === undefined ? "" : ` (${keyed})`}`,
    ...(last === null || !Number.isFinite(last)
      ? []
      : [`proven at ${new Date(last).toISOString()}`]),
  ].join("; ");
}

/**
 * Row 026-59: the summary's part that names a slow disk's next check, `disk
 * measured again at the first run or wait from <ISO>`, and on a machine that
 * sleeps on idle `, or at once after squeal pools sleep` (spec 026 D30.2;
 * `squeal remote sleep` before it); `nextCheckOf` reads both.
 */
export function nextCheckText(at: number, sleepsOnIdle: boolean): string {
  const force = sleepsOnIdle ? `, ${FORCE_TEXT}` : "";
  return `${NEXT_CHECK_TEXT} ${new Date(at).toISOString()}${force}`;
}

const NEXT_CHECK_TEXT = "disk measured again at the first run or wait from";
const FORCE_TEXT = "or at once after squeal pools sleep";
/** D30.2: a line stored before the rename names `squeal remote sleep`; both read as a force. */
const FORCE_PATTERN = "or at once after squeal (?:pools|remote) sleep";
const NEXT_CHECK = new RegExp(`; ${NEXT_CHECK_TEXT} (\\S+?)(, ${FORCE_PATTERN})?(?:;|$)`);

/** Row 026-59: the next disk check a summary line names (`nextCheckText`); `null`: none. */
export function nextCheckOf(
  summary: string | undefined,
): { readonly at: string; readonly force: boolean } | null {
  const m = summary === undefined ? null : NEXT_CHECK.exec(summary);
  if (m === null) return null;
  return { at: m[1] as string, force: m[2] !== undefined };
}

function reasonOf(reason: string | undefined): { reason?: string } {
  return reason === undefined || reason === "" ? {} : { reason };
}

/** `a, b and c`. */
function listText(parts: readonly string[]): string {
  return parts.length < 2
    ? parts.join("")
    : `${parts.slice(0, -1).join(", ")} and ${parts[parts.length - 1]}`;
}

/** Spec 026 D14.6, D17.1: what status says of a dormant remote. */
export const DORMANT_TEXT = "dormant: starts on first code edit or squeal run";

/** Spec 026 D17.1: prefix of `idleReleasedLine`, shared with `summaryFacts` and `remoteLines`. */
export const IDLE_RELEASED_PREFIX = "remote machine released after ";

/**
 * Spec 026 D23.1 (row 026-52): the note topic of the pool a stacked
 * entry's daemon is bound to; an empty note says it is bound to none.
 * The daemon keeps it beside the summary line (`remote-status.ts`).
 */
export const REMOTE_POOL_TOPIC = "remote-lane:pool";

/** D23.1: the pools of a stack by name: `local, lan-1, agent37-squeal`. */
export function poolNames(pools: readonly { readonly name?: string; readonly provider: string }[]) {
  return pools.map((pool) => pool.name ?? pool.provider).join(", ");
}

/**
 * Where a stacked entry's daemon stands (D20, D21, D23.1): dormant before
 * its first walk; walking; bound to a remote pool (its pool's own line),
 * to `local` (`lease` its slot as `1 of 2`), or here by `whenFull:
 * "local"`; or bound to none after a walk, and dormant again.
 */
export type StackState =
  | { readonly kind: "dormant" }
  | { readonly kind: "walking" }
  | { readonly kind: "remote"; readonly pool: string; readonly line: string }
  | { readonly kind: "local"; readonly pool: string; readonly lease: string | null }
  /** `forbidden` (D30.3): bound here by a flip to `remote.allowed: false`, not by `whenFull: "local"`. */
  | { readonly kind: "here"; readonly forbidden?: boolean }
  | { readonly kind: "none"; readonly whenFull: string }
  | { readonly kind: "waiting"; readonly pools: readonly string[] };

/**
 * D23.1: the summary line of a stacked entry. `passed` names each pool the
 * walk passed and why (`local full 2/2`, `lan-1 unreachable (...)`). A
 * dormant line, and the line after a walk that bound none, match `^\S+
 * dormant: ` (`summaryFacts`), so a listing wait settles at once.
 * D21.3: waiting for a lease, each pool's state as `local 2/2`, `lan-1
 * unreachable` or `lan-1 lacks jest`.
 */
export function stackSummaryLine(
  state: StackState,
  pools: string,
  passed: readonly string[],
): string {
  const why = passed.join("; ");
  const after = passed.length === 0 ? "" : ` (passed ${why})`;
  switch (state.kind) {
    case "dormant":
      return `stack ${DORMANT_TEXT} (${pools})`;
    case "walking":
      return `stack: finding a free pool of ${pools}`;
    case "remote":
      // D17.1: the idle release's line stands alone, as status prints it bare.
      return state.line.startsWith(IDLE_RELEASED_PREFIX)
        ? state.line
        : `pool ${state.pool}: ${state.line}${after}`;
    case "local":
      return `pool ${state.pool}: runs are here${state.lease === null ? "" : ` (lease ${state.lease})`}${after}`;
    case "here":
      return state.forbidden === true
        ? `stack: runs are here${after}`
        : `stack: runs are here, no pool free (${why}; whenFull "local")`;
    case "none":
      return `stack dormant: no pool free (${why}); not run until the next code edit or squeal run (whenFull "${state.whenFull}")`;
    case "waiting":
      return `stack dormant: ${LEASE_WAIT_TEXT}: ${state.pools.join(", ")}`;
  }
}

/** D21.3: what a stack waiting for a lease says, in its summary and in a reason of files not run. */
export const LEASE_WAIT_TEXT = "waiting for lease";

/**
 * Row 026-81 (card 1, slice 2): the remote's standing as read from its
 * summary line by the one reader (`summaryFacts`), beside the code that
 * writes the line.
 */
export interface RemoteFacts {
  /** The summary line these facts describe. */
  readonly line: string;
  /** What precedes `: <state>` in a lane's line; `null` when none. */
  readonly remote: string | null;
  readonly state: RemoteState | null;
  readonly reason: string | null;
  readonly nextCheck: { readonly at: string; readonly force: boolean } | null;
  readonly planningRemote: boolean;
  readonly dormant: boolean;
  /** Pools a stack waits on for a lease (`local 2/2, lan-1 unreachable`); `null`: none. */
  readonly leaseWait: string | null;
  /** Pools' state when no pool was free under `whenFull: "not-run"`; `null`: none. */
  readonly noPoolFree: string | null;
  readonly idleReleased: boolean;
}

const SUMMARY_STATE =
  /: (awake|sleeping|connecting|not connected|degraded-disk|refused|unreachable|released)(?: \((.*?)\))?(?:;|$)/;
const PLANNING_REMOTE = /; planning remote(?:;|$)/;
const DORMANT_LINE = /^\S+ (?:dormant|\([^()]*, dormant\)): /;
const LEASE_WAIT = /^\S+ dormant: waiting for lease: (.*)$/;
const NO_POOL_FREE =
  /^\S+ dormant: no pool free \((.*)\); not run until the next code edit or squeal run/;

/** Row 026-81: the one reader of a remote summary line; every caller reads facts through it. */
export function summaryFacts(line: string): RemoteFacts {
  const m = SUMMARY_STATE.exec(line);
  const state = m === null ? null : (m[1] as RemoteState);
  const leaseMatch = LEASE_WAIT.exec(line);
  const freeMatch = NO_POOL_FREE.exec(line);
  return {
    line,
    remote: m === null ? null : line.slice(0, m.index),
    state,
    reason: m === null ? null : (m[2] ?? null),
    nextCheck: state === "refused" ? nextCheckOf(line) : null,
    planningRemote: PLANNING_REMOTE.test(line),
    dormant: DORMANT_LINE.test(line),
    leaseWait: leaseMatch === null ? null : (leaseMatch[1] ?? ""),
    noPoolFree: freeMatch === null ? null : (freeMatch[1] ?? ""),
    idleReleased: line.startsWith(IDLE_RELEASED_PREFIX),
  };
}
