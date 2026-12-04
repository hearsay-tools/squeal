import type { Kept } from "../../daemon/config-file.js";
import { isRecord } from "../../fs/json.js";
import type { AbsolutePath } from "../../types/common.js";
import { SLOT_PROVIDER } from "./provider.js";
import { providerOf } from "./providers/index.js";
import {
  ENTRY_KEYS,
  type LaneStart,
  LIST_WHEN_DORMANT_PROBLEM,
  laneOf,
  listWhenDormantOf,
  loadRemoteSettings,
  normalize,
  type RemoteLane,
  type RemoteSettings,
  remoteUrls,
  startOf,
} from "./settings.js";

/*
 * Spec 026 Part 4, D18 (row 026-49): named pools shared by every repository
 * on the host, and per repository an ordered `stack` of them.
 *
 *     { "pools": { "local": { "provider": "local", "maxLeases": 2 },
 *                  "lan-1": { "target": "box", "maxLeases": 4 } },
 *       "repositories": { "/work/app": { "stack": ["local", "lan-1"] } } }
 *
 * A legacy repository entry reads as an anonymous stack of one pool with no
 * name and no cap (D18.4). Nothing here is wired into the daemon yet:
 * `remoteLaneFor` keeps answering legacy entries only until row 026-52.
 */

/** D18.3, D21: what a stack does when every pool is full. */
export type WhenFull = "wait" | "local" | "not-run";
export const WHEN_FULL: readonly WhenFull[] = ["wait", "local", "not-run"];

/** D18.2: the pool of this machine; it accepts only `provider` and `maxLeases`. */
export interface LocalPool {
  readonly name: string;
  readonly provider: "local";
  /** The most worktrees that hold the pool at once, over every repository; absent: no cap. */
  readonly maxLeases?: number;
}

/**
 * D18.2: a remote pool, a `RemoteLane` plus its name and `maxLeases`. The
 * anonymous pool of a legacy entry (D18.4) has neither.
 */
export interface LanePool extends RemoteLane {
  readonly name?: string;
  readonly maxLeases?: number;
  /**
   * D25.1 (row 026-64): the pool sets no `environmentMode`, so each stack
   * that names it fills its own default (`stackOf`): `"match-local"` beside
   * a `local` pool, `"remote-key"` otherwise. Until then `environmentMode`
   * holds `"remote-key"`.
   */
  readonly defaultsEnvironmentMode?: true;
}

export type RemotePool = LocalPool | LanePool;

/** D18.4: both repository entry shapes as one. */
export interface RemoteStack {
  /** Tried in order; a legacy entry's one pool has no name and no cap. */
  readonly pools: readonly RemotePool[];
  readonly start: LaneStart;
  readonly whenFull: WhenFull;
  /**
   * D25.2 (row 026-64): whether a dormant worktree lists its tests on this
   * machine; the entry's, for a legacy entry its lane's. A loaded stack has
   * it; absent: `true`.
   */
  readonly listWhenDormant?: boolean;
}

/** The provider kind of the local pool. */
export const LOCAL_POOL = "local";

/** Whether `pool` is the local pool (its kind is the only thing a router reads of it, D20.1). */
export function isLocalPool(pool: RemotePool): pool is LocalPool {
  return pool.provider === LOCAL_POOL;
}

/** D18.1: a pool's name appears in status lines and in remote tree names. */
export const POOL_NAME = /^[A-Za-z0-9][A-Za-z0-9._-]*$/;

/** What the `pools` leaf keeps: the pools by name and the names it left out. */
export interface PoolsKept {
  readonly pools: Readonly<Record<string, RemotePool>>;
  readonly leftOut: readonly string[];
}

/** D18.1, D18.2: the `pools` leaf; a bad pool is one problem and is left out. */
export function poolsLeaf(value: unknown): string | Kept {
  if (!isRecord(value)) return "an object from pool name to pool";
  const pools: Record<string, RemotePool> = {};
  const leftOut: string[] = [];
  const problems: string[] = [];
  for (const [name, entry] of Object.entries(value)) {
    const made = poolOf(name, entry);
    if ("problem" in made) {
      problems.push(`"pools[${name}]" ${made.problem}; it is left out`);
      leftOut.push(name);
      continue;
    }
    pools[name] = made.pool;
    if (made.note !== undefined) problems.push(`"pools[${name}]" ${made.note}`);
  }
  return { kept: { pools, leftOut } satisfies PoolsKept, problems };
}

function poolOf(
  name: string,
  entry: unknown,
): { pool: RemotePool; note?: string } | { problem: string } {
  if (!POOL_NAME.test(name)) {
    return {
      problem:
        "has a bad name: it starts with a letter or digit and holds only letters, digits, '.', '_' and '-'",
    };
  }
  if (!isRecord(entry)) return { problem: `must be an object, got ${JSON.stringify(entry)}` };
  const cap = entry.maxLeases;
  if (cap !== undefined && !(Number.isInteger(cap) && (cap as number) >= 1)) {
    return { problem: '"maxLeases" must be a whole number of 1 or more' };
  }
  const maxLeases = cap === undefined ? {} : { maxLeases: cap as number };
  if (entry.provider === LOCAL_POOL) {
    const other = Object.keys(entry).find((key) => key !== "provider" && key !== "maxLeases");
    if (other !== undefined) {
      return {
        problem: `is a "local" pool: it takes only "provider" and "maxLeases", not "${other}"`,
      };
    }
    return { pool: { name, provider: LOCAL_POOL, ...maxLeases } };
  }
  if (Object.hasOwn(entry, "start")) {
    return { problem: 'names "start", which belongs to the repository\'s stack, not a pool' };
  }
  if (Object.hasOwn(entry, "listWhenDormant")) {
    return {
      problem: 'names "listWhenDormant", which belongs to the repository\'s entry, not a pool',
    };
  }
  const keys = ENTRY_KEYS.filter((key) => key !== "start" && key !== "listWhenDormant");
  const made = laneOf(entry, [...keys, "maxLeases"]);
  if ("problem" in made) return made;
  const unset = entry.environmentMode === undefined ? { defaultsEnvironmentMode: true } : {};
  return {
    pool: { ...made.lane, name, ...maxLeases, ...unset } as LanePool,
    ...(made.note === undefined ? {} : { note: made.note }),
  };
}

const STACK_KEYS = ["stack", "start", "whenFull", "listWhenDormant"];

/** D18.3: each stacked entry checked against the pools kept; a bad one is one problem and is left out. */
export function stacksOf(
  stacked: Readonly<Record<string, Record<string, unknown>>>,
  pools: Readonly<Record<string, RemotePool>>,
  leftOut: readonly string[],
): { stacks: Record<string, RemoteStack>; problems: string[] } {
  const stacks: Record<string, RemoteStack> = {};
  const problems: string[] = [];
  for (const [key, entry] of Object.entries(stacked)) {
    const made = stackOf(entry, pools, leftOut);
    if (typeof made === "string") problems.push(`"repositories[${key}]" ${made}; it is left out`);
    else stacks[key] = made;
  }
  return { stacks, problems };
}

function stackOf(
  entry: Record<string, unknown>,
  pools: Readonly<Record<string, RemotePool>>,
  leftOut: readonly string[],
): RemoteStack | string {
  const other = Object.keys(entry).find((key) => !STACK_KEYS.includes(key));
  if (other !== undefined) {
    return `names "${other}" beside "stack": a stacked entry has only "stack", "start", "whenFull" and "listWhenDormant"`;
  }
  const names = entry.stack;
  if (!Array.isArray(names) || names.length === 0 || !names.every((n) => typeof n === "string")) {
    return '"stack" must be a non-empty array of pool names';
  }
  const kept: RemotePool[] = [];
  for (const [i, name] of (names as string[]).entries()) {
    if (names.indexOf(name) !== i) return `"stack" names "${name}" twice`;
    const pool = Object.hasOwn(pools, name) ? pools[name] : undefined;
    if (pool === undefined) {
      return leftOut.includes(name)
        ? `"stack" names "${name}", a pool left out for its own problem`
        : `"stack" names "${name}", which "pools" does not have`;
    }
    kept.push(pool);
  }
  const filled = withDefaultModes(kept);
  const mixed = mixedEnvironments(filled);
  if (mixed !== null) return mixed;
  const start = startOfStack(entry.start, kept);
  if (start === null) return '"start" must be "on-demand" or "eager"';
  // Review 0.1.671 B1: only an absent key takes the default; `null` is a wrong type (001 D11).
  const whenFull = entry.whenFull === undefined ? "wait" : entry.whenFull;
  if (!(WHEN_FULL as readonly unknown[]).includes(whenFull)) {
    return '"whenFull" must be "wait", "local" or "not-run"';
  }
  const listWhenDormant = listWhenDormantOf(entry.listWhenDormant);
  if (listWhenDormant === null) return LIST_WHEN_DORMANT_PROBLEM;
  return { pools: filled, start, whenFull: whenFull as WhenFull, listWhenDormant };
}

/**
 * D25.1: each pool that sets no `environmentMode` takes the stack's default,
 * `"match-local"` beside a `local` pool (this machine's key space), else
 * `"remote-key"`; an explicit value stands for `mixedEnvironments` to judge.
 */
function withDefaultModes(pools: readonly RemotePool[]): RemotePool[] {
  const environmentMode = pools.some(isLocalPool) ? "match-local" : "remote-key";
  return pools.map((pool) =>
    isLocalPool(pool) || pool.defaultsEnvironmentMode !== true
      ? pool
      : { ...pool, environmentMode },
  );
}

/** Decision 2: one stack's results are keyed one way wherever they ran. */
function mixedEnvironments(pools: readonly RemotePool[]): string | null {
  const modes = new Set(pools.flatMap((pool) => (isLocalPool(pool) ? [] : [pool.environmentMode])));
  if (modes.size > 1) return '"stack" mixes pools of different "environmentMode"';
  if (pools.some(isLocalPool) && modes.has("remote-key")) {
    return '"stack" has a "local" pool beside pools of "environmentMode" "remote-key"; they must be "match-local"';
  }
  return null;
}

/**
 * D18.3: by default, one pool's provider's `start` (spec 029 D1: `eager`
 * for `ssh` and `command`); `on-demand` for several pools or a `local`
 * one; `null` for a bad value.
 */
function startOfStack(value: unknown, pools: readonly RemotePool[]): LaneStart | null {
  if (value === "on-demand" || value === "eager") return value;
  if (value !== undefined) return null;
  const only = pools.length === 1 ? pools[0] : undefined;
  if (only === undefined || isLocalPool(only)) return "on-demand";
  return providerOf(only.provider)?.defaults.start ?? "on-demand";
}

/**
 * D18.4: the stack `settings` name for the repository at `repositoryRoot`
 * whose Git common directory is `commonDir`, by its root first, then by any
 * of its remotes' URLs, whichever its entry's shape. A legacy entry is one
 * pool with no name and no cap, its `start` from `startOf`. `null`: none.
 */
export function stackFor(
  settings: RemoteSettings,
  repositoryRoot: AbsolutePath,
  commonDir: AbsolutePath,
): { readonly key: string; readonly stack: RemoteStack } | null {
  const root = normalize(repositoryRoot);
  const byRoot = stackAt(settings, root);
  if (byRoot !== null) return { key: root, stack: byRoot };
  for (const url of remoteUrls(commonDir)) {
    const stack = stackAt(settings, url);
    if (stack !== null) return { key: url, stack };
  }
  return null;
}

function stackAt(settings: RemoteSettings, key: string): RemoteStack | null {
  const lane = Object.hasOwn(settings.repositories, key) ? settings.repositories[key] : undefined;
  if (lane !== undefined) {
    const listWhenDormant = lane.listWhenDormant ?? true;
    return { pools: [lane], start: startOf(lane), whenFull: "wait", listWhenDormant };
  }
  return (Object.hasOwn(settings.stacks, key) ? settings.stacks[key] : undefined) ?? null;
}

/**
 * D19.8: the one way from a registry record to its configuration. A record
 * with `pool` reads that pool (a machine record only while the pool's
 * provider is still the record's); one without reads its repository's
 * legacy entry, else the first pool of its repository's stack with the
 * record's provider. `null`: an orphan, kept and named (D23.2).
 */
export function laneOfRecord(
  settings: RemoteSettings,
  record: { readonly pool?: string; readonly repositoryKey: string; readonly provider: string },
): RemotePool | null {
  if (record.pool !== undefined) {
    const pool = Object.hasOwn(settings.pools, record.pool)
      ? settings.pools[record.pool]
      : undefined;
    if (pool === undefined) return null;
    return record.provider === SLOT_PROVIDER || record.provider === pool.provider ? pool : null;
  }
  const key = record.repositoryKey;
  const lane = Object.hasOwn(settings.repositories, key) ? settings.repositories[key] : undefined;
  if (lane !== undefined) return lane;
  const stack = Object.hasOwn(settings.stacks, key) ? settings.stacks[key] : undefined;
  return stack?.pools.find((pool) => pool.provider === record.provider) ?? null;
}

/**
 * D19.8 for a machine record: its pool's or entry's lane, `undefined` when
 * `laneOfRecord` has no answer or answers a pool not of the record's
 * provider (a slot record's, or the `local` pool).
 */
export function machineLaneOf(
  settings: RemoteSettings,
  record: { readonly pool?: string; readonly repositoryKey: string; readonly provider: string },
): LanePool | undefined {
  const pool = laneOfRecord(settings, record);
  return pool === null || isLocalPool(pool) || pool.provider !== record.provider ? undefined : pool;
}

/**
 * D18.6: the pool's `maxLeases` as `pools.json` (or its fallback `remote.json`, D30.1) says it now, read at the
 * claim so daemons started before and after an edit enforce one cap.
 * `loaded`, the value the daemon loaded, when the file cannot be read or no
 * longer has the pool; `undefined`: no cap.
 */
export function maxLeasesOf(
  env: NodeJS.ProcessEnv,
  pool: string,
  loaded: number | undefined,
): number | undefined {
  const { pools } = loadRemoteSettings(env);
  const now = Object.hasOwn(pools, pool) ? pools[pool] : undefined;
  return now === undefined ? loaded : now.maxLeases;
}
