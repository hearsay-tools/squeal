import { createHash } from "node:crypto";
import { gunzipSync, gzipSync } from "node:zlib";
import type { CarryState } from "../ci/select-types.js";
import { compare } from "../fs/compare.js";
import type { EnvironmentDescriptor } from "../keys/environment-descriptor.js";
import { holdsAbsoluteOperand } from "../keys/test-patterns.js";
import type { CheckId } from "../types/check.js";
import type { ProjectName, RelativePath } from "../types/common.js";
import type { CheckKey, EnvironmentHash } from "../types/keys.js";
import { type ExportHeader, isHeader } from "./imports.js";

/*
 * Spec 018 D2: the export file. One gzipped JSON object, `format:
 * "squeal-results/1"`. Never in it: failure text, run logs, environment
 * values, absolute paths, the worktree id, the user, HOME.
 */

export const RESULTS_FORMAT = "squeal-results/1";

/** The three per-file observed maps an export carries. */
export const OBSERVED_MAPS = ["observed", "observedDirect", "observedModules"] as const;
export type ObservedMap = (typeof OBSERVED_MAPS)[number];
export type ObservedEntries = Partial<Record<ObservedMap, readonly RelativePath[]>>;

/**
 * The two segments of a check key beside its environment hash and closure
 * (`keyFromSegments`): the installed-dependency segment (task 001-105) and
 * the runtime segment. A store does not keep them, so only an exporter that
 * computes keys gives them (018 D11); absent, both are empty.
 */
export interface KeyParts {
  readonly dependencies: string;
  readonly runtime: string;
}

/** One exported test file: its key, closure list and observed entries. */
export interface ExportedTestFile {
  readonly project: ProjectName;
  readonly path: RelativePath;
  readonly key: CheckKey;
  /** `null` when the store held no closure list for the file. */
  readonly closure: {
    readonly paths: readonly RelativePath[];
    readonly complete: boolean;
    readonly method: string;
  } | null;
  /** The file's entry in each observed map that has one. */
  readonly observed: ObservedEntries;
  /** The key's other segments, for re-keying at import (018 D11); absent, both empty. */
  readonly keyParts?: KeyParts;
}

/** One exported result: a pass or skip at its file's key. */
export interface ExportedResult {
  readonly project: ProjectName;
  readonly testPath: RelativePath;
  readonly kind: CheckId["kind"];
  /** The test's full name; `null` for a file or setup check. */
  readonly fullName: string | null;
  readonly location: {
    readonly path: RelativePath;
    readonly line: number;
    readonly column: number;
  } | null;
  readonly key: CheckKey;
  readonly outcome: "pass" | "skip";
  readonly durationMs: number;
}

/**
 * Spec 018 D36: the test-file patterns a project's runner used, so a
 * stateless reader can tell a new test file (`compileTestPatterns`). Globs
 * match a path relative to `cwd`; an `exclude` removes the files it
 * matches.
 */
export interface ExportedTestPatterns {
  /** Relative to the repository root; absent: the root. */
  readonly cwd?: RelativePath;
  readonly include: readonly string[];
  readonly exclude?: readonly string[];
  /** Whether wildcards match a segment's leading `.`; absent: `true`. Vitest and node:test record `true`. */
  readonly dot?: boolean;
  /** True when the runner configured patterns Squeal cannot evaluate identically. */
  readonly unsupported?: boolean;
}

/** The environment one project's exported keys were computed with. */
export interface ExportedEnvironment {
  readonly project: ProjectName;
  readonly hash: EnvironmentHash;
  readonly descriptor: EnvironmentDescriptor | null;
  /** D36: absent in an export of an older release, or when the runner recorded none. */
  readonly testPatterns?: ExportedTestPatterns;
}

/** One project's start-up paths (`observedStartup`). */
export interface ExportedStartup {
  readonly project: ProjectName;
  readonly paths: readonly RelativePath[];
}

/** The whole export file, before gzip. */
export interface ResultsBundle {
  readonly format: typeof RESULTS_FORMAT;
  readonly header: ExportHeader;
  readonly environments: readonly ExportedEnvironment[];
  readonly testFiles: readonly ExportedTestFile[];
  readonly observedStartup: readonly ExportedStartup[];
  readonly results: readonly ExportedResult[];
  /**
   * D36: per runner name, the root config's project-discovery globs,
   * relative to the repository root (`{ vitest: ["packages/*"] }`); an empty
   * list when the root configures none. Absent: not recorded.
   */
  readonly projectDiscovery?: Readonly<Record<string, readonly string[]>>;
  /**
   * D40: the checkout's git object ids, written by `ci export --carry` or
   * `--with-input-hashes`, so `ci select` can compare the export with a
   * later commit after its own commit is gone. Absent: not recorded.
   * Readers take it through `carryStateOf`, which ignores a malformed one.
   */
  readonly carryState?: CarryState;
}

/** The gzipped file of `bundle`. */
export function encodeBundle(bundle: ResultsBundle): Buffer {
  return gzipSync(JSON.stringify(bundle));
}

/** The bundle in `bytes`, or why it is not one this release reads. */
export function decodeBundle(bytes: Buffer): ResultsBundle | string {
  let value: unknown;
  try {
    value = JSON.parse(gunzipSync(bytes).toString("utf8"));
  } catch {
    return "not a gzipped JSON file";
  }
  return parseBundle(value);
}

/** `value` as a bundle, or why it is not one this release reads. */
export function parseBundle(value: unknown): ResultsBundle | string {
  if (!isObject(value)) return "not a Squeal results export";
  if (value.format !== RESULTS_FORMAT) {
    const format = typeof value.format === "string" ? value.format : "none";
    return `unknown format ${format}; this Squeal reads ${RESULTS_FORMAT}`;
  }
  if (!isHeader(value.header)) return "its header is malformed";
  const parts: readonly [string, (item: unknown) => boolean][] = [
    ["environments", isEnvironment],
    ["testFiles", isTestFile],
    ["observedStartup", isStartup],
    ["results", isResult],
  ];
  for (const [name, check] of parts) {
    const list = value[name];
    if (!Array.isArray(list) || !list.every(check)) return `its ${name} are malformed`;
  }
  if (value.projectDiscovery !== undefined && !isDiscovery(value.projectDiscovery)) {
    return "its projectDiscovery is malformed";
  }
  return value as unknown as ResultsBundle;
}

/** The hash of a list of paths as an import stores it for D5, order and duplicates aside. */
export function listHash(paths: readonly string[]): string {
  const sorted = [...new Set(paths)].sort(compare);
  return createHash("sha256").update(JSON.stringify(sorted)).digest("hex").slice(0, 32);
}

/** The prefix of a stored closure hash over the static list (018 D15); older rows hash the whole list. */
export const STATIC_LIST = "static:";

/**
 * The hash of a closure list less the observed paths it took, as an import
 * stores it for D5 and D15: the lists of two stores then compare equal when
 * only their observed sets differ.
 */
export function staticListHash(
  paths: readonly RelativePath[],
  observed: readonly RelativePath[] = [],
): string {
  const taken = new Set(observed);
  return `${STATIC_LIST}${listHash(paths.filter((p) => !taken.has(p)))}`;
}

/** The hash of a file's observed entries as an import stores it for D5. */
export function observedHash(observed: ObservedEntries): string {
  return listHash(OBSERVED_MAPS.flatMap((map) => (observed[map] ?? []).map((p) => `${map}:${p}`)));
}

/** A test file an export leaves out because one of its own entries is an absolute path. */
export interface AbsoluteFile {
  readonly testFile: { readonly project: ProjectName; readonly path: RelativePath };
  /** The first such path. */
  readonly path: string;
}

/**
 * Whether an export refuses to write `path`: a POSIX root, a backslash root
 * or a drive letter. A test can observe a Windows path on Linux (it sets
 * `process.platform`, issue #228); the export refuses it on every host.
 */
const isAbsolutePath = (path: string): boolean =>
  path.startsWith("/") || path.startsWith("\\") || /^[A-Za-z]:/.test(path);

/**
 * The first absolute path in one test file's own entries: its path, closure,
 * observed entries and its results' paths; `null` when it has none. The
 * export leaves such a file out and keeps the rest (issue #228).
 */
export function absolutePathOfFile(
  file: ExportedTestFile,
  results: readonly ExportedResult[],
): string | null {
  const paths = [
    file.path,
    ...(file.closure?.paths ?? []),
    ...Object.values(file.observed).flat(),
    ...results.flatMap((r) => [r.testPath, ...(r.location === null ? [] : [r.location.path])]),
  ];
  return paths.find(isAbsolutePath) ?? null;
}

/** The first path in `bundle` that is not relative to the worktree, or `null`. */
export function absolutePathIn(bundle: ResultsBundle): string | null {
  const paths = [
    ...bundle.testFiles.flatMap((f) => [
      f.path,
      ...(f.closure?.paths ?? []),
      ...Object.values(f.observed).flat(),
    ]),
    ...bundle.observedStartup.flatMap((s) => s.paths),
    ...bundle.results.flatMap((r) => [
      r.testPath,
      ...(r.location === null ? [] : [r.location.path]),
    ]),
    ...bundle.environments.flatMap((e) => (e.descriptor?.files ?? []).map(([path]) => path)),
  ];
  // D36: the builders leave out a glob with an absolute operand; this holds them to it, operand by operand.
  const globs = [
    ...bundle.environments.flatMap(({ testPatterns: t }) =>
      t === undefined ? [] : [t.cwd ?? "", ...t.include, ...(t.exclude ?? [])],
    ),
    ...Object.values(bundle.projectDiscovery ?? {}).flat(),
  ];
  // D40: `carryState` names paths too; `git ls-tree` gives relative ones, and this holds it to that.
  const carried = bundle.carryState;
  if (carried !== undefined) {
    paths.push(
      ...[carried.blobs, carried.trees, carried.triggers].flatMap((map) => Object.keys(map)),
    );
  }
  return paths.find(isAbsolutePath) ?? globs.find(holdsAbsoluteOperand) ?? null;
}

function isObject(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

const isStrings = (value: unknown): boolean =>
  Array.isArray(value) && value.every((v) => typeof v === "string");

function isEnvironment(value: unknown): boolean {
  return (
    isObject(value) &&
    typeof value.project === "string" &&
    typeof value.hash === "string" &&
    (value.descriptor === null || isObject(value.descriptor)) &&
    (value.testPatterns === undefined || isTestPatterns(value.testPatterns))
  );
}

function isTestPatterns(value: unknown): boolean {
  return (
    isObject(value) &&
    (value.cwd === undefined || typeof value.cwd === "string") &&
    isStrings(value.include) &&
    (value.exclude === undefined || isStrings(value.exclude)) &&
    (value.dot === undefined || typeof value.dot === "boolean") &&
    (value.unsupported === undefined || typeof value.unsupported === "boolean")
  );
}

function isDiscovery(value: unknown): boolean {
  return isObject(value) && Object.values(value).every(isStrings);
}

function isTestFile(value: unknown): boolean {
  if (!isObject(value) || !isObject(value.observed)) return false;
  const closure = value.closure;
  return (
    typeof value.project === "string" &&
    typeof value.path === "string" &&
    typeof value.key === "string" &&
    (closure === null ||
      (isObject(closure) &&
        isStrings(closure.paths) &&
        typeof closure.complete === "boolean" &&
        typeof closure.method === "string")) &&
    Object.entries(value.observed).every(
      ([map, paths]) => (OBSERVED_MAPS as readonly string[]).includes(map) && isStrings(paths),
    ) &&
    (value.keyParts === undefined ||
      (isObject(value.keyParts) &&
        typeof value.keyParts.dependencies === "string" &&
        typeof value.keyParts.runtime === "string"))
  );
}

function isStartup(value: unknown): boolean {
  return isObject(value) && typeof value.project === "string" && isStrings(value.paths);
}

function isResult(value: unknown): boolean {
  if (!isObject(value)) return false;
  const at = value.location;
  return (
    typeof value.project === "string" &&
    typeof value.testPath === "string" &&
    (value.kind === "test" || value.kind === "file" || value.kind === "setup") &&
    (typeof value.fullName === "string" || (value.fullName === null && value.kind !== "test")) &&
    (at === null ||
      (isObject(at) &&
        typeof at.path === "string" &&
        typeof at.line === "number" &&
        typeof at.column === "number")) &&
    typeof value.key === "string" &&
    (value.outcome === "pass" || value.outcome === "skip") &&
    typeof value.durationMs === "number"
  );
}
