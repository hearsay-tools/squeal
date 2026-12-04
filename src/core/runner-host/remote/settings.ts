import { lstatSync, readFileSync, realpathSync } from "node:fs";
import { dirname, isAbsolute, join, resolve } from "node:path";
import {
  describeProblems,
  type Kept,
  loadConfigFile,
  type Shape,
} from "../../daemon/config-file.js";
import { userConfigPath } from "../../daemon/user-config.js";
import { isMissing } from "../../fs/errors.js";
import { isRecord } from "../../fs/json.js";
import type { AbsolutePath } from "../../types/common.js";
import { KINDS, type RunnerKind } from "../../types/runner-kinds.js";
import { type PoolsKept, poolsLeaf, type RemotePool, type RemoteStack, stacksOf } from "./pools.js";
import { PROVIDER_KINDS, providerOf } from "./providers/index.js";

/*
 * Spec 021 D9 (row 021-13): a remote lane is off until the user names one.
 * The SSH target is the user's, not the repository's, so it lives beside
 * the user-level config: `$XDG_CONFIG_HOME/squeal/pools.json` (default
 * `~/.config/squeal/pools.json`; spec 026 D30.1, with `remote.json`, its
 * name before, read when `pools.json` is absent), never committed. Per repository, named
 * by its root path or one of its remote URLs: the target, the runner, the
 * lanes it serves, what happens when it is lost (D13), and where the
 * remote's Node and cache are. A repository's `squeal.config.json` may
 * forbid it (`remote.allowed: false`). Under 001 D11's loader rules: a bad
 * entry is one problem and is left out; the others are kept.
 *
 *     { "repositories": { "/home/me/app": { "target": "build-box" } } }
 */

/** Spec 026 D30.1: the user's pools and remote lanes. */
export const POOLS_FILE = "pools.json";
/** D30.1: the file's name before `pools.json`, read only when `pools.json` is absent. */
export const REMOTE_FILE = "remote.json";

/** D30.1: the note when both files exist. */
export const BOTH_FILES_PROBLEM = `${REMOTE_FILE} also exists and is ignored while ${POOLS_FILE} is present`;

/** What the remote's lane does when its host is lost or hung (spec 021 D13). */
export type WhenLost = "local" | "not-run";

/** The runners a remote may serve (spec 026 D6.4; Jest since spec 028 D7.4). */
export const REMOTE_RUNNERS = KINDS;
export type RemoteRunner = RunnerKind;
/** The tiers a remote may serve (spec 026 D6.4). */
export const REMOTE_TIERS = ["background", "edit", "slow", "group"] as const;
export type RemoteTier = (typeof REMOTE_TIERS)[number];

/** Spec 026 D11: the connect-time disk check. */
export interface DiskCheck {
  readonly enabled: boolean;
  readonly maxWriteMs: number;
  readonly onSlowDisk: "warn" | "refuse";
}

/** One repository's remote lane. */
export interface RemoteLane {
  /** Spec 026 D6.4: the provider kind, `ssh` when the entry names none. */
  readonly provider: string;
  /**
   * The config the provider gets: the entry's `providerConfig` over its
   * `node` and `cache`, and for `ssh` its top-level `target`.
   */
  readonly providerConfig: Readonly<Record<string, unknown>>;
  /** The SSH destination of an `ssh` lane: a `Host` of the user's ssh config, or `user@host`. */
  readonly target?: string;
  /** The runners whose tiers go remote; `runner` names one (spec 021 D12). */
  readonly runners: readonly RemoteRunner[];
  /** The tiers it serves; 021 D12: `background`, the start and restart baselines and the backlog. */
  readonly lanes: readonly RemoteTier[];
  readonly planning: "local" | "remote";
  readonly coverage: "off" | "remote";
  /**
   * Spec 026 D10, D25.1: `"remote-key"` unless the entry says otherwise; a
   * pool's default is its stack's (`stackFor`), `"match-local"` beside a
   * `local` pool.
   */
  readonly environmentMode: "match-local" | "remote-key";
  /**
   * Spec 026 D25.2 (row 026-64): whether a dormant worktree lists its tests
   * on this machine. A legacy entry's; a pool never has it. A loaded entry
   * has it; absent: `true`.
   */
  readonly listWhenDormant?: boolean;
  /**
   * Spec 026 D14.1: whether the lane connects at the daemon's start or at
   * the first test work owed. Absent: the provider's default (`startOf`).
   */
  readonly start?: LaneStart;
  /** Absent: the machine's default (`idleSleepMinutesOf`). */
  readonly idleSleepMinutes?: number;
  /**
   * Row 026-43: the hours a kept machine may go with no daemon before the
   * prune deletes it; `0` never. Row 026-45 (D15.7): an alias of
   * `keepHours`, which wins when both are set; read `keepHoursOf`.
   */
  readonly deleteUnusedHours?: number;
  /**
   * Spec 026 D15.7 (row 026-45): the most unleased shareable machines kept
   * per provider, repository and template. A loaded lane has it; absent: 1.
   */
  readonly keep?: number;
  /** D15.7: the hours an unleased machine is kept; `0` never by age. A loaded lane has it; absent: 8. */
  readonly keepHours?: number;
  readonly diskCheck: DiskCheck;
  readonly whenLost: WhenLost;
  /** The user's Node on the remote: `node` on the login's `PATH`, or a path. */
  readonly node: string;
  /** The remote cache directory, relative to the remote home or absolute; Squeal's part is `squeal/` in it. */
  readonly cache: string;
}

/**
 * Row 021-25: the cache's default is a directory of its own under the
 * remote home, not `.cache`, which hosts such as boat.dev drop when they
 * save a machine (`boat-trial.md` D4): its loss sent Squeal's copy and the
 * whole tree again, and installed again, at each restore.
 */
export const LANE_DEFAULTS = {
  provider: "ssh",
  runners: ["vitest"],
  lanes: ["background"],
  environmentMode: "remote-key",
  listWhenDormant: true,
  diskCheck: { enabled: true, maxWriteMs: 10, onSlowDisk: "warn" },
  whenLost: "local",
  node: "node",
  cache: ".squeal-remote",
  keep: 1,
  keepHours: 8,
} as const satisfies Partial<RemoteLane>;

/**
 * D6.4: `idleSleepMinutes`, else (D15.5, row 026-45) 5 for a machine that
 * sleeps on idle (Agent37's `auto_sleep` minimum), 0 for one that does not.
 */
export function idleSleepMinutesOf(lane: RemoteLane, sleepOnIdle: boolean): number {
  return lane.idleSleepMinutes ?? (sleepOnIdle ? 5 : 0);
}

/** D15.7: the lane's `keepHours`, else its `deleteUnusedHours` (026-43's name), else 8; `0` never deletes. */
export function keepHoursOf(lane: RemoteLane): number {
  return lane.keepHours ?? lane.deleteUnusedHours ?? LANE_DEFAULTS.keepHours;
}

/** Row 026-43's name of `keepHoursOf`. */
export const deleteUnusedHoursOf = keepHoursOf;

/** D15.7: the lane's `keep`, else 1. */
export function keepOf(lane: RemoteLane): number {
  return lane.keep ?? LANE_DEFAULTS.keep;
}

/** Spec 026 D14.1: when a lane's remote starts. */
export type LaneStart = "on-demand" | "eager";

/**
 * D14.1: the lane's `start`, else its provider's default (spec 029 D1):
 * `on-demand` for `agent37`, `eager` for `ssh` and `command` (a `command`
 * machine's `sleepOnIdle` is known only after its `acquire` runs).
 */
export function startOf(lane: Pick<RemoteLane, "provider" | "start">): LaneStart {
  return lane.start ?? providerOf(lane.provider)?.defaults.start ?? "eager";
}

/** A display name for the lane's notes before a machine is acquired: the target, else the provider. */
export function laneLabel(lane: RemoteLane): string {
  return lane.target ?? lane.provider;
}

export interface RemoteSettings {
  readonly path: AbsolutePath;
  /**
   * The legacy entries (spec 026 D18.3), by repository root path (as
   * `realpath` gives it) or remote URL. A stacked entry is in `stacks`.
   */
  readonly repositories: Readonly<Record<string, RemoteLane>>;
  /** Spec 026 D18.1 (row 026-49): the pools kept, by name. */
  readonly pools: Readonly<Record<string, RemotePool>>;
  /** D18.3: the stacked entries kept, keyed as `repositories`. */
  readonly stacks: Readonly<Record<string, RemoteStack>>;
  readonly problems: readonly string[];
}

/** D30.1: `pools.json` beside the user-level `config.json` (`userConfigPath`). */
export function poolsSettingsPath(env: NodeJS.ProcessEnv = process.env): AbsolutePath {
  return join(dirname(userConfigPath(env)), POOLS_FILE);
}

/** D30.1: `remote.json`, the fallback, beside `pools.json`. */
export function legacyRemoteSettingsPath(env: NodeJS.ProcessEnv = process.env): AbsolutePath {
  return join(dirname(userConfigPath(env)), REMOTE_FILE);
}

/** The file a writer of the user's settings writes: `pools.json` (D30.1). */
export const remoteSettingsPath = poolsSettingsPath;

/** Whether something is at `path`, as `lstat` sees it: a link, even dangling, is; an unreadable file is. */
function present(path: string): boolean {
  try {
    lstatSync(path);
    return true;
  } catch (error) {
    return !isMissing(error);
  }
}

/**
 * Reads `pools.json`, else (D30.1) `remote.json` when only it exists;
 * never throws; no file names no lane. A `pools.json` that is present is
 * read, also when it cannot be read or parsed: it is never passed over for
 * `remote.json`, which is then noted as ignored.
 */
export function loadRemoteSettings(env: NodeJS.ProcessEnv = process.env): RemoteSettings {
  const poolsPath = poolsSettingsPath(env);
  const legacyPath = legacyRemoteSettingsPath(env);
  const primary = present(poolsPath);
  const path = primary || !present(legacyPath) ? poolsPath : legacyPath;
  const { value, problems } = loadConfigFile(path, SHAPE, DEFAULTS);
  const both = primary && present(legacyPath) ? [BOTH_FILES_PROBLEM] : [];
  const { lanes, stacked } = value.repositories;
  const { pools, leftOut } = value.pools;
  const made = stacksOf(stacked, pools, leftOut);
  return {
    path,
    repositories: lanes,
    pools,
    stacks: made.stacks,
    problems: [...problems, ...made.problems, ...both],
  };
}

/** The settings' problems as one note's text, or `null`. */
export function settingsNote(settings: RemoteSettings): string | null {
  return settings.problems.length === 0
    ? null
    : `${settings.path}: ${describeProblems(settings.problems)}`;
}

/**
 * The lane `settings` name for the repository at `repositoryRoot` whose Git
 * common directory is `commonDir`: by its root first, then by any of its
 * remotes' URLs. `null`: none, the default.
 */
export function remoteLaneFor(
  settings: RemoteSettings,
  repositoryRoot: AbsolutePath,
  commonDir: AbsolutePath,
): { readonly key: string; readonly lane: RemoteLane } | null {
  const byRoot = settings.repositories[normalize(repositoryRoot)];
  if (byRoot !== undefined) return { key: normalize(repositoryRoot), lane: byRoot };
  for (const url of remoteUrls(commonDir)) {
    const lane = settings.repositories[url];
    if (lane !== undefined) return { key: url, lane };
  }
  return null;
}

/** The `url` of each `[remote "<name>"]` in the common directory's `config`. */
export function remoteUrls(commonDir: AbsolutePath): string[] {
  let text: string;
  try {
    text = readFileSync(join(commonDir, "config"), "utf8");
  } catch {
    return [];
  }
  const urls: string[] = [];
  let remote = false;
  for (const line of text.split("\n")) {
    const section = /^\s*\[\s*([^\]\s"]+)(?:\s+"([^"]*)")?\s*\]/.exec(line);
    if (section !== null) {
      remote = section[1]?.toLowerCase() === "remote";
      continue;
    }
    const url = remote ? /^\s*url\s*=\s*(.*?)\s*$/i.exec(line) : null;
    if (url?.[1]) urls.push(url[1].replace(/^"(.*)"$/, "$1"));
  }
  return urls;
}

/**
 * The keys of a legacy repository entry (D18.3); a remote pool takes them
 * but `start` (D18.2) and `listWhenDormant` (D25.2).
 */
export const ENTRY_KEYS = [
  "provider",
  "providerConfig",
  "target",
  "runner",
  "runners",
  "lanes",
  "start",
  "planning",
  "coverage",
  "environmentMode",
  "listWhenDormant",
  "idleSleepMinutes",
  "deleteUnusedHours",
  "keep",
  "keepHours",
  "diskCheck",
  "whenLost",
  "node",
  "cache",
] as const;

/** `value` as `"all"` or a non-empty array of `known`; `null` when it is neither. */
function setOf<T extends string>(value: unknown, known: readonly T[]): readonly T[] | null {
  if (value === "all") return known;
  if (!Array.isArray(value) || value.length === 0) return null;
  return value.every((v) => (known as readonly unknown[]).includes(v)) ? (value as T[]) : null;
}

/** `value` when it is one of `known`, `fallback` when absent, `null` when it is something else. */
function oneOf<T extends string>(value: unknown, known: readonly T[], fallback: T): T | null {
  if (value === undefined) return fallback;
  return (known as readonly unknown[]).includes(value) ? (value as T) : null;
}

const quoted = (known: readonly string[]) => known.map((k) => `"${k}"`).join(", ");

type Made<T> = T | { readonly problem: string };
type Entry = Record<string, unknown>;

/**
 * Why `entry` is not a lane, or the lane it makes and (row 026-45) a problem
 * that keeps it. `keys`: the keys it may have; a remote pool's (D18.2) are
 * `ENTRY_KEYS` without `start`, with `maxLeases`, which the lane leaves to the pool.
 */
export function laneOf(
  entry: unknown,
  keys: readonly string[] = ENTRY_KEYS,
): { lane: RemoteLane; note?: string } | { problem: string } {
  if (!isRecord(entry)) return { problem: `must be an object, got ${JSON.stringify(entry)}` };
  const unknown = Object.keys(entry).find((key) => !keys.includes(key));
  if (unknown !== undefined) return { problem: `has unknown key "${unknown}"` };
  const machine = machineOf(entry);
  if ("problem" in machine) return machine;
  const tiers = tiersOf(entry);
  if ("problem" in tiers) return tiers;
  const start = startEntry(entry.start);
  if (typeof start === "string") return { problem: start };
  const listing = listWhenDormantOf(entry.listWhenDormant);
  if (listing === null) return { problem: LIST_WHEN_DORMANT_PROBLEM };
  const lifecycle = lifecycleOf(entry, machine.provider);
  if ("problem" in lifecycle) return lifecycle;
  const note =
    entry.keepHours !== undefined && entry.deleteUnusedHours !== undefined
      ? 'names both "keepHours" and "deleteUnusedHours"; "keepHours" is used'
      : undefined;
  return {
    lane: {
      ...machine,
      ...tiers,
      ...start,
      ...(keys.includes("listWhenDormant") ? { listWhenDormant: listing } : {}),
      ...lifecycle,
    },
    ...(note === undefined ? {} : { note }),
  };
}

/** D14.1: the entry's `start`, absent when it names none; why not, as text. */
function startEntry(value: unknown): { start?: LaneStart } | string {
  if (value === undefined) return {};
  if (value === "on-demand" || value === "eager") return { start: value };
  return '"start" must be "on-demand" or "eager"';
}

/** D25.2: an entry's `listWhenDormant`, `true` when absent; `null` for anything but a boolean. */
export function listWhenDormantOf(value: unknown): boolean | null {
  if (value === undefined) return LANE_DEFAULTS.listWhenDormant;
  return typeof value === "boolean" ? value : null;
}

export const LIST_WHEN_DORMANT_PROBLEM = '"listWhenDormant" must be true or false';

/** D6.4: the provider and its config, with the entry's `node`, `cache` and `target`. */
function machineOf(
  entry: Entry,
): Made<Pick<RemoteLane, "provider" | "providerConfig" | "target" | "node" | "cache">> {
  const kind = entry.provider ?? LANE_DEFAULTS.provider;
  const provider = typeof kind === "string" ? providerOf(kind) : null;
  if (provider === null) return { problem: `"provider" must be one of ${quoted(PROVIDER_KINDS)}` };
  if (entry.target !== undefined && provider.kind !== "ssh") {
    return {
      problem: '"target" applies to provider "ssh" only; name the machine in "providerConfig"',
    };
  }
  if (entry.providerConfig !== undefined && !isRecord(entry.providerConfig)) {
    return { problem: '"providerConfig" must be an object' };
  }
  const providerConfig: Record<string, unknown> = {
    node: entry.node ?? LANE_DEFAULTS.node,
    cache: entry.cache ?? LANE_DEFAULTS.cache,
    ...(entry.target === undefined ? {} : { target: entry.target }),
    ...(entry.providerConfig as Entry | undefined),
  };
  const problem = provider.validate(providerConfig);
  if (problem !== null) return { problem };
  const { target } = providerConfig;
  return {
    provider: provider.kind,
    providerConfig,
    ...(provider.kind === "ssh" && typeof target === "string" ? { target } : {}),
    node: providerConfig.node as string,
    cache: providerConfig.cache as string,
  };
}

/** D6.4: the runners and tiers that go remote, and where they plan and map coverage. */
function tiersOf(
  entry: Entry,
): Made<Pick<RemoteLane, "runners" | "lanes" | "planning" | "coverage" | "environmentMode">> {
  if (entry.runner !== undefined && entry.runners !== undefined) {
    return { problem: 'names both "runner" and "runners"; keep "runners"' };
  }
  const named = entry.runner === undefined ? entry.runners : [entry.runner];
  const runners = setOf(named ?? LANE_DEFAULTS.runners, REMOTE_RUNNERS);
  if (runners === null) {
    return { problem: `"runners" must be "all" or some of ${quoted(REMOTE_RUNNERS)}` };
  }
  const lanes = setOf(entry.lanes ?? LANE_DEFAULTS.lanes, REMOTE_TIERS);
  if (lanes === null)
    return { problem: `"lanes" must be "all" or some of ${quoted(REMOTE_TIERS)}` };
  // D6.4: an edit tier plans and maps coverage on the remote unless told otherwise.
  const editing = lanes.includes("edit");
  const planning = oneOf(entry.planning, ["local", "remote"], editing ? "remote" : "local");
  if (planning === null) return { problem: '"planning" must be "local" or "remote"' };
  const coverage = oneOf(entry.coverage, ["off", "remote"], editing ? "remote" : "off");
  if (coverage === null) return { problem: '"coverage" must be "off" or "remote"' };
  const environmentMode = oneOf(
    entry.environmentMode,
    ["match-local", "remote-key"],
    LANE_DEFAULTS.environmentMode,
  );
  if (environmentMode === null) {
    return { problem: '"environmentMode" must be "match-local" or "remote-key"' };
  }
  return { runners, lanes, planning, coverage, environmentMode };
}

/** D6.4, 021 D13: idle sleep, the disk check, and what happens when the remote is lost. */
function lifecycleOf(
  entry: Entry,
  provider: string,
): Made<Pick<RemoteLane, "idleSleepMinutes" | "keep" | "keepHours" | "diskCheck" | "whenLost">> {
  const idle = entry.idleSleepMinutes;
  if (idle !== undefined && !nonNegative(idle)) {
    return { problem: '"idleSleepMinutes" must be a number of 0 or more' };
  }
  const unused = entry.deleteUnusedHours;
  if (unused !== undefined && !nonNegative(unused)) {
    return { problem: '"deleteUnusedHours" must be a number of 0 or more (0: never delete)' };
  }
  const hours = entry.keepHours;
  if (hours !== undefined && !nonNegative(hours)) {
    return { problem: '"keepHours" must be a number of 0 or more (0: never delete by age)' };
  }
  const keep = entry.keep;
  if (keep !== undefined && !(Number.isInteger(keep) && (keep as number) >= 0)) {
    return { problem: '"keep" must be a whole number of 0 or more' };
  }
  const diskCheck = diskCheckOf(entry.diskCheck, provider);
  if (typeof diskCheck === "string") return { problem: diskCheck };
  const whenLost = oneOf(entry.whenLost, ["local", "not-run"], LANE_DEFAULTS.whenLost);
  if (whenLost === null) return { problem: '"whenLost" must be "local" or "not-run"' };
  return {
    ...(idle === undefined ? {} : { idleSleepMinutes: idle as number }),
    keep: (keep as number | undefined) ?? LANE_DEFAULTS.keep,
    keepHours: (hours ?? unused ?? LANE_DEFAULTS.keepHours) as number,
    diskCheck,
    whenLost,
  };
}

function nonNegative(value: unknown): boolean {
  return typeof value === "number" && Number.isFinite(value) && value >= 0;
}

/**
 * Spec 026 D11.2: the disk check's defaults on `provider`, with its
 * provider's `onSlowDisk` (spec 029 D1): `agent37` refuses a slow disk,
 * others warn.
 */
export function diskCheckDefaults(provider: string): DiskCheck {
  const onSlowDisk = providerOf(provider)?.defaults.onSlowDisk ?? "warn";
  return onSlowDisk === LANE_DEFAULTS.diskCheck.onSlowDisk
    ? LANE_DEFAULTS.diskCheck
    : { ...LANE_DEFAULTS.diskCheck, onSlowDisk };
}

/** `diskCheck` with the defaults of `provider` filled in, or why it is not one. */
function diskCheckOf(value: unknown, provider: string): DiskCheck | string {
  const defaults = diskCheckDefaults(provider);
  if (value === undefined) return defaults;
  if (!isRecord(value)) return '"diskCheck" must be an object';
  const unknown = Object.keys(value).find(
    (k) => !["enabled", "maxWriteMs", "onSlowDisk"].includes(k),
  );
  if (unknown !== undefined) return `"diskCheck" has unknown key "${unknown}"`;
  const check = { ...defaults, ...value };
  if (typeof check.enabled !== "boolean") return '"diskCheck.enabled" must be true or false';
  if (!(typeof check.maxWriteMs === "number" && check.maxWriteMs > 0)) {
    return '"diskCheck.maxWriteMs" must be a positive number';
  }
  if (check.onSlowDisk !== "warn" && check.onSlowDisk !== "refuse") {
    return '"diskCheck.onSlowDisk" must be "warn" or "refuse"';
  }
  return check as DiskCheck;
}

/** What the `repositories` leaf keeps: the legacy lanes, and each stacked entry as written (D18.3). */
interface RepositoriesKept {
  readonly lanes: Readonly<Record<string, RemoteLane>>;
  /** Checked against the pools kept, after the load (`stacksOf`). */
  readonly stacked: Readonly<Record<string, Record<string, unknown>>>;
}

/**
 * `repositories`: from a root path or a remote URL to a lane; a bad entry is
 * left out. D18.3: an entry with `stack` is a stacked entry, kept as written.
 */
const repositories = (value: unknown): string | Kept => {
  if (!isRecord(value)) return "an object from repository root path or remote URL to a lane";
  const kept: Record<string, RemoteLane> = {};
  const stacked: Record<string, Record<string, unknown>> = {};
  const problems: string[] = [];
  for (const [key, entry] of Object.entries(value)) {
    if (isRecord(entry) && Object.hasOwn(entry, "stack")) {
      stacked[isAbsolute(key) ? normalize(key) : key] = entry;
      continue;
    }
    const made = laneOf(entry);
    if ("problem" in made) {
      problems.push(`"repositories[${key}]" ${made.problem}; it is left out`);
      continue;
    }
    kept[isAbsolute(key) ? normalize(key) : key] = made.lane;
    if (made.note !== undefined) problems.push(`"repositories[${key}]" ${made.note}`);
  }
  return { kept: { lanes: kept, stacked } satisfies RepositoriesKept, problems };
};

/** `pools` is read at the call, so the import of `pools.ts` (which imports this module) may come in either order. */
const SHAPE: Shape = { repositories, pools: (value) => poolsLeaf(value) };
const DEFAULTS: { repositories: RepositoriesKept; pools: PoolsKept } = {
  repositories: { lanes: {}, stacked: {} },
  pools: { pools: {}, leftOut: [] },
};

/** A repository key's root path as `realpath` gives it, else resolved. */
export function normalize(path: string): string {
  try {
    return realpathSync(path);
  } catch {
    return resolve(path);
  }
}
