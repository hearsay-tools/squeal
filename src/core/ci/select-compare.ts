import { createHash } from "node:crypto";
import { compilesInputGlobs } from "../daemon/policy.js";
import { isRecord } from "../fs/json.js";
import { globToRegExp } from "../keys/glob.js";
import type { RelativePath } from "../types/common.js";
import type { PolicyInputs } from "../types/policy.js";
import type { CarryState } from "./select-types.js";

/*
 * Spec 018 D37 items 1 and 2 (row 018-91): what changed between an export's
 * checkout `E` and `--to`, read from a commit diff when `E`'s commit is in
 * this clone, else from the export's `carryState` (D40) against `--to`'s
 * tree. Both answer the same questions, so the keep rule never asks which.
 */

/** `squeal.config.json`, at the repository root only. */
export const CONFIG_FILE = "squeal.config.json";

/** D37 item 1: lockfiles and toolchain files, by name at any depth. */
const TRIGGER_NAMES = new Set([
  "pnpm-lock.yaml",
  "package-lock.json",
  "yarn.lock",
  "bun.lock",
  "bun.lockb",
  "uv.lock",
  "poetry.lock",
  ".npmrc",
  "pnpm-workspace.yaml",
  ".node-version",
  ".nvmrc",
  ".python-version",
  "pyproject.toml",
]);

/** Whether a change to `path` re-keys every file: a lockfile or toolchain file at any depth. */
export function isTriggerPath(path: RelativePath): boolean {
  const name = path.slice(path.lastIndexOf("/") + 1);
  return TRIGGER_NAMES.has(name) || /^requirements.*\.txt$/s.test(name);
}

/** `squeal.config.json` at one commit: its object (`null` when absent), or why it is unusable. */
export type ConfigAt =
  | { readonly config: Readonly<Record<string, unknown>> | null }
  | { readonly invalid: string };

export function isInvalid(config: ConfigAt): config is { readonly invalid: string } {
  return "invalid" in config;
}

/** The config's text as `ConfigAt`. */
export function parseConfig(text: string | null): ConfigAt {
  if (text === null) return { config: null };
  let parsed: unknown;
  try {
    parsed = JSON.parse(text);
  } catch (error) {
    return { invalid: `${CONFIG_FILE} is not valid JSON (${(error as Error).message})` };
  }
  if (!isRecord(parsed)) return { invalid: `${CONFIG_FILE} is not a JSON object` };
  return { config: parsed };
}

/** The keys whose change selects by path rather than re-keying all (D37 item 1). */
function withoutPathKeys(config: Readonly<Record<string, unknown>> | null): unknown {
  if (config === null) return {};
  const {
    inputs: _i,
    coverage: _c,
    lint: _l,
    complexity: _x,
    ...rest
  }: Record<string, unknown> = config;
  if (isRecord(rest.ci)) {
    const { proof: _p, ...ci } = rest.ci;
    if (Object.keys(ci).length === 0) delete rest.ci;
    else rest.ci = ci;
  }
  return rest;
}

function canonical(value: unknown): string {
  if (Array.isArray(value)) return `[${value.map(canonical).join(",")}]`;
  if (isRecord(value)) {
    const keys = Object.keys(value).sort();
    return `{${keys.map((k) => `${JSON.stringify(k)}:${canonical(value[k])}`).join(",")}}`;
  }
  return JSON.stringify(value) ?? "null";
}

/**
 * D40's `configHash`: SHA-256 of the config's canonical JSON (keys sorted)
 * without `inputs`, `coverage`, `lint`, `complexity` and `ci.proof`; an
 * absent config hashes as `{}`.
 */
export function configTriggerHash(config: Readonly<Record<string, unknown>> | null): string {
  return createHash("sha256")
    .update(canonical(withoutPathKeys(config)))
    .digest("hex");
}

/** The config's `inputs` as D35 reads them (`[]` unset), or why they do not load. */
export function inputsOfConfig(
  config: Readonly<Record<string, unknown>> | null,
): PolicyInputs | string {
  const value = config?.inputs;
  if (value === undefined) return [];
  const isList = (v: unknown): v is string[] =>
    Array.isArray(v) && v.every((item) => typeof item === "string");
  const lists = isList(value)
    ? [value]
    : isRecord(value) && Object.values(value).every(isList)
      ? (Object.values(value) as string[][])
      : null;
  if (lists === null) return '"inputs" is neither a list of globs nor a map of them';
  for (const list of lists) {
    const problem = compilesInputGlobs(list);
    if (problem !== null) return `"inputs": ${problem}`;
  }
  if (isRecord(value)) {
    for (const key of Object.keys(value)) {
      try {
        globToRegExp(key);
      } catch (error) {
        return `"inputs": ${(error as Error).message}`;
      }
    }
  }
  return value as PolicyInputs;
}

/** `--to`'s tree: its commit, files and directories with their object ids, and its config. */
export interface ToTree {
  readonly commit: string;
  /** Every tracked file (blobs, links, submodules) by path, with its object id. */
  readonly files: ReadonlyMap<RelativePath, string>;
  /** Every directory as its listing path (`dir/`, root `./`), with its tree id. */
  readonly trees: ReadonlyMap<RelativePath, string>;
  readonly config: ConfigAt;
}

/** What changed between one export's checkout and `--to`. */
export interface Comparison {
  readonly via: "commit" | "carry";
  /** Whether a file path differs: content, added or removed; unknown counts as changed. */
  fileChanged(path: RelativePath): boolean;
  /** Whether a listing `dir/` (`./`) differs (D37 item 4). */
  listingChanged(listing: RelativePath): boolean;
  /** Whether `path`, present at `--to`, is known to be new since `E` (a reason's label only). */
  added(path: RelativePath): boolean;
  /** Paths at `--to` that may be new since `E`: through `carryState`, unknown ones too. */
  readonly addedPaths: readonly RelativePath[];
  /** Whether any changed path, present or gone, matches `matches`. */
  anyChanged(matches: (path: RelativePath) => boolean): boolean;
  /** D37 item 1: the first trigger that changed, with detail, or `null`. */
  readonly trigger: string | null;
  /** `E`'s `inputs`, or why they do not load. */
  readonly inputs: PolicyInputs | string;
}

/** Each listing an added or deleted path changes: every ancestor `dir/`, and `./`. */
function changedListings(paths: Iterable<RelativePath>): Set<RelativePath> {
  const listings = new Set<RelativePath>();
  for (const path of paths) {
    listings.add("./");
    for (let i = path.indexOf("/"); i !== -1; i = path.indexOf("/", i + 1)) {
      listings.add(path.slice(0, i + 1));
    }
  }
  return listings;
}

/**
 * The comparison of a commit diff, `git diff-tree -r --no-renames`: status
 * by path (`A`, `D`, else modified), and `E`'s config.
 */
export function commitComparison(
  diff: ReadonlyMap<RelativePath, string>,
  fromConfig: ConfigAt,
  to: ToTree,
): Comparison {
  const addedPaths = [...diff].filter(([, s]) => s === "A").map(([p]) => p);
  const listings = changedListings(
    [...diff].filter(([, s]) => s === "A" || s === "D").map(([p]) => p),
  );
  let trigger: string | null = null;
  for (const path of diff.keys()) {
    if (isTriggerPath(path)) {
      trigger = `global-trigger: ${path}`;
      break;
    }
  }
  if (trigger === null && diff.has(CONFIG_FILE)) trigger = configTrigger(fromConfig, to.config);
  const added = new Set(addedPaths);
  return {
    via: "commit",
    fileChanged: (path) => diff.has(path),
    listingChanged: (listing) => listings.has(listing),
    added: (path) => added.has(path),
    addedPaths,
    anyChanged: (matches) => [...diff.keys()].some(matches),
    trigger,
    inputs: isInvalid(fromConfig) ? fromConfig.invalid : inputsOfConfig(fromConfig.config),
  };
}

function configTrigger(from: ConfigAt, to: ConfigAt): string | null {
  if (isInvalid(from) || isInvalid(to)) return `global-trigger: ${CONFIG_FILE}`;
  return configTriggerHash(from.config) === configTriggerHash(to.config)
    ? null
    : `global-trigger: ${CONFIG_FILE}`;
}

/**
 * The comparison through `carryState` (D37 item 2): a path's blob id against
 * `--to`'s, a listing's tree id, the complete trigger maps and the config
 * hash. A path or listing the state does not name is unknown: changed.
 */
export function carryComparison(state: CarryState, to: ToTree): Comparison {
  const known = (path: RelativePath) => Object.hasOwn(state.blobs, path);
  const fileChanged = (path: RelativePath) =>
    !known(path) || state.blobs[path] !== (to.files.get(path) ?? null);
  const addedPaths = [...to.files.keys()].filter((p) => !known(p) || state.blobs[p] === null);
  const gone = Object.entries(state.blobs)
    .filter(([path, oid]) => oid !== null && !to.files.has(path))
    .map(([path]) => path);
  return {
    via: "carry",
    fileChanged,
    listingChanged: (listing) =>
      !Object.hasOwn(state.trees, listing) || state.trees[listing] !== to.trees.get(listing),
    added: (path) => known(path) && state.blobs[path] === null && to.files.has(path),
    addedPaths,
    anyChanged: (matches) =>
      [...to.files.keys()].some((p) => matches(p) && fileChanged(p)) || gone.some(matches),
    trigger: carryTrigger(state, to),
    inputs: state.policyInputs,
  };
}

function carryTrigger(state: CarryState, to: ToTree): string | null {
  const now = [...to.files].filter(([path]) => isTriggerPath(path));
  for (const [path, oid] of now) {
    if (state.triggers[path] !== oid) return `global-trigger: ${path}`;
  }
  const present = new Set(now.map(([path]) => path));
  for (const path of Object.keys(state.triggers)) {
    if (!present.has(path)) return `global-trigger: ${path}`;
  }
  if (isInvalid(to.config) || state.configHash !== configTriggerHash(to.config.config)) {
    return `global-trigger: ${CONFIG_FILE}`;
  }
  return null;
}
