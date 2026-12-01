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
  /** Row 026-59: the machine sleeps on idle, so `squeal remote sleep` ends its refused incarnation. */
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
 * Row 026-81 (card 1, slice 2): the remote's standing as a stored value beside
 * its summary line. A reader uses a stored value only when its `line` equals
 * the summary row's text (`storedFacts`); otherwise `storedFacts` reads the
 * line with the one set of text patterns.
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
  /** The bound pool, when the writer knows it. */
  readonly pool?: string;
}

/** Blank facts template for a non-lane summary line. */
export function baseFacts(line: string): RemoteFacts {
  return {
    line,
    remote: null,
    state: null,
    reason: null,
    nextCheck: null,
    planningRemote: false,
    dormant: false,
    leaseWait: null,
    noPoolFree: null,
    idleReleased: false,
  };
}

/** Spec 026 D17.1: prefix of `idleReleasedLine`, shared with `storedFacts` and `stackSummaryLine`. */
export const IDLE_RELEASED_PREFIX = "remote machine released after ";

/**
 * `command cmd:lan-1: awake; background and edit runs of vitest, node-test;
 * planning remote; environment match-local; proven at <ISO time>`.
 */
export function remoteSummaryLine(input: SummaryInput): string {
  return laneFacts(input).line;
}

/** Row 026-81: the summary line and facts of `input` (`remoteSummaryLine`). */
export function laneFacts(input: SummaryInput): RemoteFacts {
  const { state, reason, nextCheckAt } = remoteState(input);
  const who = input.machine === null ? input.provider : `${input.provider} ${input.machine}`;
  const keyed = input.reports.find((r) => r.machine !== undefined)?.machine;
  const proven = input.reports.flatMap((r) => (r.provenAt === undefined ? [] : [r.provenAt]));
  const last = state === "awake" || state === "degraded-disk" ? Math.max(...proven) : null;
  const force = input.sleepsOnIdle === true;
  const nextCheck =
    nextCheckAt === undefined ? null : { at: new Date(nextCheckAt).toISOString(), force };
  const line = [
    `${who}: ${state}${reason === undefined ? "" : ` (${reason})`}`,
    ...(nextCheckAt === undefined ? [] : [nextCheckText(nextCheckAt, force)]),
    `${listText(input.lanes)} runs of ${input.runners.join(", ")}`,
    `planning ${input.planning}`,
    `environment ${input.environmentMode}${keyed === undefined ? "" : ` (${keyed})`}`,
    ...(last === null || !Number.isFinite(last)
      ? []
      : [`proven at ${new Date(last).toISOString()}`]),
  ].join("; ");
  return {
    ...baseFacts(line),
    remote: who,
    state,
    reason: reason ?? null,
    nextCheck,
    planningRemote: input.planning === "remote",
  };
}

/**
 * Row 026-59: the summary's part that names a slow disk's next check, `disk
 * measured again at the first run or wait from <ISO>`, and on a machine that
 * sleeps on idle `, or at once after squeal remote sleep`; `nextCheckOf` reads it.
 */
export function nextCheckText(at: number, sleepsOnIdle: boolean): string {
  const force = sleepsOnIdle ? `, ${FORCE_TEXT}` : "";
  return `${NEXT_CHECK_TEXT} ${new Date(at).toISOString()}${force}`;
}

const NEXT_CHECK_TEXT = "disk measured again at the first run or wait from";
const FORCE_TEXT = "or at once after squeal remote sleep";
const NEXT_CHECK = new RegExp(`; ${NEXT_CHECK_TEXT} (\\S+?)(, ${FORCE_TEXT})?(?:;|$)`);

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
  | {
      readonly kind: "remote";
      readonly pool: string;
      readonly line: string;
      readonly facts?: RemoteFacts;
    }
  | { readonly kind: "local"; readonly pool: string; readonly lease: string | null }
  | { readonly kind: "here" }
  | { readonly kind: "none"; readonly whenFull: string }
  | { readonly kind: "waiting"; readonly pools: readonly string[] };

/**
 * D23.1: the summary line of a stacked entry. `passed` names each pool the
 * walk passed and why (`local full 2/2`, `lan-1 unreachable (...)`). A
 * dormant line, and the line after a walk that bound none, match `^\S+
 * dormant: ` (`storedFacts`), so a listing wait settles at once.
 * D21.3: waiting for a lease, each pool's state as `local 2/2`, `lan-1
 * unreachable` or `lan-1 lacks jest`.
 */
export function stackSummaryLine(
  state: StackState,
  pools: string,
  passed: readonly string[],
): string {
  return stackFacts(state, pools, passed).line;
}

/** Row 026-81: the summary line and facts of a stacked entry (`stackSummaryLine`). */
export function stackFacts(
  state: StackState,
  pools: string,
  passed: readonly string[],
): RemoteFacts {
  const why = passed.join("; ");
  const after = passed.length === 0 ? "" : ` (passed ${why})`;
  switch (state.kind) {
    case "dormant":
      return { ...baseFacts(`stack ${DORMANT_TEXT} (${pools})`), dormant: true };
    case "walking":
      return baseFacts(`stack: finding a free pool of ${pools}`);
    case "remote": {
      const inner = state.facts ?? storedFacts(undefined, state.line);
      // D17.1: the idle release's line stands alone, as status prints it bare.
      if (inner.idleReleased) {
        return { ...baseFacts(state.line), idleReleased: true, pool: state.pool };
      }
      const line = `pool ${state.pool}: ${state.line}${after}`;
      return {
        ...baseFacts(line),
        remote: inner.remote === null ? null : `pool ${state.pool}: ${inner.remote}`,
        state: inner.state,
        reason: inner.reason,
        nextCheck: inner.nextCheck,
        planningRemote: inner.planningRemote,
        pool: state.pool,
      };
    }
    case "local": {
      const lease = state.lease === null ? "" : ` (lease ${state.lease})`;
      return {
        ...baseFacts(`pool ${state.pool}: runs are here${lease}${after}`),
        pool: state.pool,
      };
    }
    case "here":
      return baseFacts(`stack: runs are here, no pool free (${why}; whenFull "local")`);
    case "none":
      return {
        ...baseFacts(
          `stack dormant: no pool free (${why}); not run until the next code edit or squeal run (whenFull "${state.whenFull}")`,
        ),
        dormant: true,
        noPoolFree: why,
      };
    case "waiting": {
      const wait = state.pools.join(", ");
      return {
        ...baseFacts(`stack dormant: ${LEASE_WAIT_TEXT}: ${wait}`),
        dormant: true,
        leaseWait: wait,
      };
    }
  }
}

/** D21.3: what a stack waiting for a lease says, in its summary and in a reason of files not run. */
export const LEASE_WAIT_TEXT = "waiting for lease";

const REMOTE_STATES = new Set<string>([
  "awake",
  "sleeping",
  "connecting",
  "not connected",
  "degraded-disk",
  "refused",
  "unreachable",
  "released",
]);
const SUMMARY_STATE =
  /: (awake|sleeping|connecting|not connected|degraded-disk|refused|unreachable|released)(?: \((.*?)\))?(?:;|$)/;
const PLANNING_REMOTE = /; planning remote(?:;|$)/;
const DORMANT_LINE = /^\S+ (?:dormant|\([^()]*, dormant\)): /;
const LEASE_WAIT = /^\S+ dormant: waiting for lease: (.*)$/;
const NO_POOL_FREE =
  /^\S+ dormant: no pool free \((.*)\); not run until the next code edit or squeal run/;

function isNullableString(value: unknown): value is string | null {
  return value === null || typeof value === "string";
}

function isNextCheck(value: unknown): value is { readonly at: string; readonly force: boolean } {
  if (typeof value !== "object" || value === null) return false;
  const v = value as Record<string, unknown>;
  return typeof v.at === "string" && typeof v.force === "boolean";
}

function isRemoteStateOrNull(value: unknown): value is RemoteState | null {
  return value === null || (typeof value === "string" && REMOTE_STATES.has(value));
}

function isRemoteFacts(value: unknown): value is RemoteFacts {
  if (typeof value !== "object" || value === null) return false;
  const v = value as Record<string, unknown>;
  return (
    typeof v.line === "string" &&
    isNullableString(v.remote) &&
    isRemoteStateOrNull(v.state) &&
    isNullableString(v.reason) &&
    (v.nextCheck === null || isNextCheck(v.nextCheck)) &&
    typeof v.planningRemote === "boolean" &&
    typeof v.dormant === "boolean" &&
    isNullableString(v.leaseWait) &&
    isNullableString(v.noPoolFree) &&
    typeof v.idleReleased === "boolean" &&
    (v.pool === undefined || typeof v.pool === "string")
  );
}

/**
 * Row 026-81: `stored` when it is a facts value whose `line` is `line`; else
 * what `line` says. The one reader of summary text.
 */
export function storedFacts(stored: unknown, line: string): RemoteFacts {
  if (isRemoteFacts(stored) && stored.line === line) return stored;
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
