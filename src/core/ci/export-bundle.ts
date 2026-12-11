import { compare } from "../fs/compare.js";
import { observedModulesMetaKey } from "../keys/modules.js";
import { observedDirectMetaKey, observedMetaKey, readSharedEntries } from "../keys/observed.js";
import { observedStartupMetaKey } from "../keys/startup.js";
import { worktreeEnvironments } from "../store/environments.js";
import type { ExportHeader } from "../store/imports.js";
import { AbsolutePathError } from "../store/transfer.js";
import {
  type AbsoluteFile,
  absolutePathIn,
  absolutePathOfFile,
  type ExportedEnvironment,
  type ExportedResult,
  type ExportedStartup,
  type ExportedTestFile,
  OBSERVED_MAPS,
  type ObservedEntries,
  type ObservedMap,
  RESULTS_FORMAT,
  type ResultsBundle,
} from "../store/transfer-bundle.js";
import type { ProjectName, RelativePath, WorktreeId } from "../types/common.js";
import type { TestFileRef } from "../types/keys.js";
import type { Store } from "../types/store.js";
import type { ResultRecord } from "../types/store-records.js";
import { type ExportPatterns, NO_PATTERNS } from "./export-patterns.js";
import { ownMap, ownValue } from "./own-map.js";

/*
 * Spec 018 D2 as `squeal ci export` writes it (row 018-17): the bundle
 * `exportResults` reads from a daemon's store, here from the job's own keys
 * and the records the daemon's record path makes of the shards' results.
 * The rows are not stored first: only `store-results.ts` and `accept.ts`
 * write result rows (`test/keys/validity/reach.test.ts`). Environments and
 * observed entries are read from the job's store, where `WorktreeKeys`
 * wrote them, as `exportResults` reads a daemon's.
 */

const MAP_KEY: Readonly<Record<ObservedMap, (project: ProjectName) => string>> = {
  observed: observedMetaKey,
  observedDirect: observedDirectMetaKey,
  observedModules: observedModulesMetaKey,
};

/** One exported file without its observed entries, which the bundle reads, and its records. */
export interface KeyedFile {
  readonly file: Omit<ExportedTestFile, "observed">;
  /** `recordsForFile`'s rows of the file at `file.key`: passes and skips only. */
  readonly records: readonly ResultRecord[];
}

/**
 * The D2 bundle of `files`, sorted as a store lists them, less each file
 * whose own entries hold an absolute path, which `absolute` names (issue
 * #228). Throws `AbsolutePathError` before returning one that still holds
 * an absolute path, in a project's entries. Each environment carries its
 * project's test-file patterns from `patterns`, and the bundle its
 * project-discovery globs (spec 018 D36).
 */
export function bundleOf(
  store: Store,
  worktreeId: WorktreeId,
  header: ExportHeader,
  files: readonly KeyedFile[],
  patterns: ExportPatterns = NO_PATTERNS,
): {
  readonly bundle: ResultsBundle;
  readonly absolute: readonly AbsoluteFile[];
  readonly job: JobProjects;
} {
  const absolute: AbsoluteFile[] = [];
  const entries = entriesOnce(store);
  const sorted = [...files]
    .sort((a, b) => compare(a.file.project, b.file.project) || compare(a.file.path, b.file.path))
    .flatMap(({ file, records }) => {
      const testFile = { ...file, observed: observedOf(entries, file) };
      const results = [...records].sort(byCheck).map(exported);
      const path = absolutePathOfFile(testFile, results);
      if (path === null) return [{ testFile, results }];
      absolute.push({ testFile: { project: file.project, path: file.path }, path });
      return [];
    });
  const projects = new Set(sorted.map(({ testFile }) => testFile.project));
  const job = jobProjects(store, worktreeId, patterns);
  const bundle: ResultsBundle = {
    format: RESULTS_FORMAT,
    header,
    environments: job.environments.filter((e) => projects.has(e.project)),
    testFiles: sorted.map(({ testFile }) => testFile),
    observedStartup: [...projects].sort(compare).flatMap((project) => {
      const paths = startupOf(store, project);
      return paths === undefined ? [] : [{ project, paths }];
    }),
    results: sorted.flatMap(({ results }) => results),
    ...(patterns.projectDiscovery === undefined
      ? {}
      : { projectDiscovery: patterns.projectDiscovery }),
  };
  const refused = absolutePathIn(bundle);
  if (refused !== null) throw new AbsolutePathError(refused);
  return { bundle, absolute, job };
}

/**
 * Spec 018 D40: every project's environment the job computed, and its
 * start-up paths, whether or not a file of it is exported. A carry export
 * takes a project's from here when its own run exported no file of it.
 */
export interface JobProjects {
  readonly environments: readonly ExportedEnvironment[];
  readonly observedStartup: readonly ExportedStartup[];
}

function jobProjects(store: Store, worktreeId: WorktreeId, patterns: ExportPatterns): JobProjects {
  const environments = worktreeEnvironments(store, worktreeId).map(
    ({ project, hash, descriptor }): ExportedEnvironment => {
      const testPatterns = patterns.testPatterns.get(project);
      return { project, hash, descriptor, ...(testPatterns === undefined ? {} : { testPatterns }) };
    },
  );
  const observedStartup = environments.flatMap(({ project }) => {
    const paths = startupOf(store, project);
    return paths === undefined ? [] : [{ project, paths }];
  });
  return { environments, observedStartup };
}

function startupOf(store: Store, project: ProjectName): readonly RelativePath[] | undefined {
  return readSharedEntries(store, observedStartupMetaKey(project), "list")[""];
}

/** A project's entries of one observed map, by its `meta` key. */
type Entries = (key: string) => Record<string, readonly RelativePath[]>;

/**
 * `readSharedEntries` of `store`, each key read and parsed once (row
 * 018-71). Read per file, a project's maps were parsed once for each of
 * its files: in squawk's run of 2026-11-21, 1948 files took 37 s of the
 * export's 83 s. The store does not change while the bundle is built.
 */
function entriesOnce(store: Store): Entries {
  const read = new Map<string, Record<string, readonly RelativePath[]>>();
  return (key) => {
    let entries = read.get(key);
    if (entries === undefined) {
      entries = readSharedEntries(store, key);
      read.set(key, entries);
    }
    return entries;
  };
}

/** The file's entry in each observed map that has one. */
function observedOf(entries: Entries, testFile: TestFileRef): ObservedEntries {
  return ownMap(
    OBSERVED_MAPS.flatMap((map) => {
      const entry = ownValue(entries(MAP_KEY[map](testFile.project)), testFile.path);
      return entry === undefined ? [] : [[map, entry] as const];
    }),
  );
}

/** A store's order of one file's rows: by kind, then full name (`transfer-rows.ts`). */
function byCheck(a: ResultRecord, b: ResultRecord): number {
  const name = (r: ResultRecord) => (r.check.kind === "test" ? r.check.fullName : "");
  return compare(a.check.kind, b.check.kind) || compare(name(a), name(b));
}

function exported(record: ResultRecord): ExportedResult {
  const { check } = record;
  return {
    project: check.project,
    testPath: check.testPath,
    kind: check.kind,
    fullName: check.kind === "test" ? check.fullName : null,
    location: record.location,
    key: record.key,
    outcome: record.outcome === "skip" ? "skip" : "pass",
    durationMs: record.durationMs,
  };
}
