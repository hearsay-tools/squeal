import type { EnvironmentDescriptor } from "../keys/environment-descriptor.js";
import { observedModulesMetaKey } from "../keys/modules.js";
import { observedDirectMetaKey, observedMetaKey, readSharedEntries } from "../keys/observed.js";
import { testFileId } from "../keys/reverse-index.js";
import { importsWaiting } from "../scheduler/imports-waiting.js";
import {
  readEnvironment,
  type StoredEnvironment,
  worktreeEnvironments,
} from "../store/environments.js";
import {
  exportImports,
  type ImportFileRecord,
  type ImportRecord,
  importOfIdentity,
  type ListedImportFiles,
  listedImportFiles,
  newestImportWithListedFiles,
  sourceLabel,
} from "../store/imports.js";
import { type ImportCounts, importCountsOf } from "../store/status-reads.js";
import {
  listHash,
  OBSERVED_MAPS,
  type ObservedEntries,
  observedHash,
  STATIC_LIST,
  staticListHash,
} from "../store/transfer-bundle.js";
import { rekeyedHash } from "../store/transfer-rekey.js";
import { type ImportRekeyRecord, importRekeys } from "../store/transfer-rekeys.js";
import type { ProjectName, WorktreeId } from "../types/common.js";
import type { CheckKey, EnvironmentHash } from "../types/keys.js";
import { importIdOf, type KnownState } from "../types/state.js";
import type { ImportMissingInput, ImportNotCurrent, ImportStatus } from "../types/status.js";
import type { Store } from "../types/store.js";
import type { TestFileKeyRecord } from "../types/store-records.js";
import { blockingDifferences, type NodeGap, nodeGap } from "./import-environment.js";
import { missingInputs } from "./import-missing.js";

/*
 * Spec 018 D5: per import that has an exported file this worktree lists, how
 * many of those files are current here from it, and the rest by reason, in
 * this order: same key with another result kept, same key not adopted yet,
 * environment differs, closure list differs, observed set differs, content
 * differs (equal environment and lists: the file's bytes or a closure file's
 * differ), no local key yet. A file is current from an import only by the
 * known states the daemon adopted, never by an equal key alone (D5 as
 * amended, review wave-1-2 B1). The closure lists compare less the observed
 * paths they took, so a list that differs only by them reads "observed set
 * differs" (D15); a row stored before row 018-18 compares whole lists.
 *
 * Row 018-81: a file with no key here reads "no local key yet" before every
 * other unequal reason, whatever its re-key record or lists say, since no
 * list or environment can make it current until it has a key; the text
 * still names that reason last. Where this worktree's applied runtime files
 * name a runtime file missing for it (spec 026 D28.3), the import names
 * that path once (`noKeyInputs`).
 *
 * Review of 0.1.428, B1: while the running daemon's keys have not taken an
 * import's observed entries (`imports-waiting.ts`), a file of that import
 * that would read "content differs" reads "waiting for keys" instead: its
 * key is the one from before the import, and the next refinement moves it.
 *
 * Row 018-79 (D5, D11 as amended 2026-12-05): a file's key and inputs here
 * are this worktree's own re-key of it (`transfer-rekeys.ts`); else the
 * key the import stored at (`import_files`) when it is this worktree's key,
 * where another worktree's re-key put the results this one holds; else the
 * export's (`import_exported_files`; `import_files` for an import an
 * earlier release made, repair R1). An import's further identities
 * (repair R3, `transfer-identities.ts`) read as the import: their rows of a
 * file stand for it where they hold this worktree's key, and the states
 * their results gave count as its. A file whose re-key here was refused for its list, or whose
 * exported key was not proven, reads "closure list differs"; for the
 * environment, only when D10 finds the two different (a re-key refused for
 * it, or `rekeyedHash` without one), so an environment that differs only in
 * fields an imported pass may differ in never reads "environment differs".
 *
 * Row 018-83 (025 D11): one read looks for the import tables once and reads
 * each table's rows of the listed files for every import at once
 * (`listedImportFiles`); this worktree's environments, each stored
 * descriptor and each key's results are read once per read, whatever the
 * number of imports.
 */

const MAP_KEY = {
  observed: observedMetaKey,
  observedDirect: observedDirectMetaKey,
  observedModules: observedModulesMetaKey,
} as const;

type Reason = keyof ImportNotCurrent | "current";

/** What one exported file's comparison reads: this worktree's key row, states, environment and lists. */
interface Here {
  readonly keys: ReadonlyMap<string, TestFileKeyRecord>;
  /** Each test file's current test and file states, counted by the import each came from. */
  readonly current: ImportCounts;
  /** Whether the store holds a result import `importId` stored at `key`. */
  stored(importId: string, key: CheckKey): boolean;
  /** This worktree's environment of each project it keys. */
  readonly environments: ReadonlyMap<ProjectName, StoredEnvironment>;
  /** The descriptor stored under `hash` (`readEnvironment`). */
  environment(hash: EnvironmentHash): EnvironmentDescriptor | null;
  /** Row 018-79: this worktree's re-key of each import's file, by import and `testFileId`. */
  rekey(file: ImportFileRecord): ImportRekeyRecord | undefined;
  /** Whether D10 lets an imported pass at `environment` re-key to this worktree's for `project`. */
  rekeys(project: ProjectName, environment: EnvironmentHash): boolean;
  /** The imports whose observed entries the daemon's keys have not taken yet. */
  readonly waiting: ReadonlySet<string>;
  closure(file: ImportFileRecord): string | null;
  observed(file: ImportFileRecord): string;
  /** Row 018-81: the runtime files the applied record names missing for the file. */
  missing(file: ImportFileRecord): readonly ImportMissingInput[];
}

/**
 * Each import with a file `worktreeId` lists, newest first by import time
 * (`exportImports`); empty before the first import. Default status names the
 * first only (row 018-32).
 */
export function readImports(
  store: Store,
  worktreeId: WorktreeId,
  keys: readonly TestFileKeyRecord[],
  states: readonly KnownState[],
): ImportStatus[] {
  return readImportsOf(store, worktreeId, keys, () => importCountsOf(states));
}

/**
 * `readImports` with the current states counted by file and import
 * (`ImportCounts`), which `counts` reads only while the store holds an
 * import (spec 025 D11, row 025-11).
 *
 * Row 018-84: with `newest`, only the newest import with a test file here,
 * or none: the newest import's rows are read alone, and the older imports'
 * at once only when it has no file here, so the default text's line costs
 * at most two reads of the import tables, whatever their number.
 */
export function readImportsOf(
  store: Store,
  worktreeId: WorktreeId,
  keys: readonly TestFileKeyRecord[],
  counts: () => ImportCounts,
  newest = false,
): ImportStatus[] {
  const imports = exportImports(store);
  if (imports.length === 0) return [];
  const here = hereOf(store, worktreeId, keys, counts());
  const listed = (records: readonly ImportRecord[]) => {
    const rows = listedImportFiles(
      store,
      records.map((i) => i.id),
      keys.map((k) => k.testFile),
    );
    return records.flatMap((record) => statusOf(record, rows(record.id), here) ?? []);
  };
  if (!newest) return listed(imports);
  const [first, ...older] = imports as [ImportRecord, ...ImportRecord[]];
  const found = listed([first]);
  if (found.length > 0 || older.length === 0) return found;
  const matchId = newestImportWithListedFiles(
    store,
    older.map((i) => i.id),
    keys.map((k) => k.testFile),
  );
  if (matchId === null) return [];
  const matched = older.find((i) => i.id === matchId);
  return matched === undefined ? [] : listed([matched]);
}

/** D5's counts of one import from its rows of the listed files; none when it has no file here. */
function statusOf(record: ImportRecord, rows: ListedImportFiles, here: Here): ImportStatus | null {
  const exported = new Map(rows.exported.map((f) => [testFileId(f), f]));
  const further = byKey(rows.further);
  const files = rows.stored
    .filter((f) => here.keys.has(testFileId(f)))
    .map((f) => ownOf(f, further, exported.get(testFileId(f)), here));
  if (files.length === 0) return null;
  const notCurrent: Record<keyof ImportNotCurrent, number> = {
    sameKeyKept: 0,
    sameKeyNotAdopted: 0,
    environment: 0,
    closure: 0,
    observed: 0,
    content: 0,
    keysPending: 0,
    noKey: 0,
  };
  let currentFiles = 0;
  let currentResults = 0;
  const missing = new Map<string, ImportMissingInput>();
  for (const file of files) {
    const reason = reasonOf(file, here);
    if (reason === "current") currentFiles++;
    else notCurrent[reason]++;
    if (reason === "noKey") for (const m of here.missing(file)) missing.set(m.path, m);
    currentResults += here.current.fromImport(testFileId(file)).get(record.id) ?? 0;
  }
  return {
    importId: record.id,
    source: sourceLabel(record.header),
    commit: record.header.commit,
    importedAt: record.importedAt,
    currentResults,
    testFiles: files.length,
    currentFiles,
    notCurrent,
    ...(missing.size === 0
      ? {}
      : { noKeyInputs: [...missing.values()].sort((a, b) => (a.path < b.path ? -1 : 1)) }),
    ...(notCurrent.environment === 0 ? { environmentDifferences: [] } : environmentOf(here, files)),
  };
}

/** The id `ownOf` finds a further identity's row of a test file at a key by. */
const atKey = (file: { project: ProjectName; path: string }, key: CheckKey) =>
  `${testFileId(file)}\0${key}`;

/**
 * Row 018-83: an import's further identities' rows (`further`, lowest slot
 * first) by test file and key, the lowest slot's where two hold one.
 */
function byKey(further: readonly ImportFileRecord[]): ReadonlyMap<string, ImportFileRecord> {
  const out = new Map<string, ImportFileRecord>();
  for (const f of further) if (!out.has(atKey(f, f.key))) out.set(atKey(f, f.key), f);
  return out;
}

/**
 * `stored` (`import_files`) as this worktree reads it: its own re-key when
 * it made one; the row of `stored`'s import or of a further identity of it
 * (`further`, row 018-79 R3) that holds this worktree's key; else
 * `exported`, the export's row, which an earlier release's import lacks.
 */
function ownOf(
  stored: ImportFileRecord,
  further: ReadonlyMap<string, ImportFileRecord>,
  exported: ImportFileRecord | undefined,
  here: Here,
): ImportFileRecord {
  const own = here.rekey(stored);
  if (own?.key === null || own?.key === undefined) {
    const key = here.keys.get(testFileId(stored))?.key;
    if (exported === undefined || key === stored.key) return stored;
    const at = key === null || key === undefined ? undefined : further.get(atKey(stored, key));
    return at === undefined ? exported : { ...at, importId: stored.importId };
  }
  return {
    ...stored,
    key: own.key,
    environment: own.environment ?? stored.environment,
    closure: own.closure ?? stored.closure,
    observed: own.observed ?? stored.observed,
  };
}

function reasonOf(file: ImportFileRecord, here: Here): Reason {
  const key = here.keys.get(testFileId(file));
  if (key?.key === file.key) return adoption(file, here);
  // Row 018-81: with no key here nothing else can make it current, so the missing key is the reason.
  if (key?.key === null || key?.key === undefined) return "noKey";
  const refused = here.rekey(file)?.refused;
  if (refused === "environment") return "environment";
  if (refused === "list" || refused === "unproven") return "closure";
  const environment = here.environments.get(file.project)?.hash;
  if (environment !== undefined && environment !== file.environment) {
    if (!here.rekeys(file.project, file.environment)) return "environment";
  }
  const closure = here.closure(file);
  if (closure !== null && file.closure !== "" && closure !== file.closure) return "closure";
  if (here.observed(file) !== file.observed) return "observed";
  return here.waiting.has(file.importId) ? "keysPending" : "content";
}

/**
 * An equal key: current from the import when every current state of the
 * file's checks is the import's; another result kept when any is not, or
 * when the import stored nothing at the key (the store held results there);
 * else not adopted yet.
 */
function adoption(file: ImportFileRecord, here: Here): Reason {
  const id = testFileId(file);
  const current = here.current.current(id);
  if (current > 0) {
    const imported = here.current.fromImport(id).get(file.importId) ?? 0;
    return imported === current ? "current" : "sameKeyKept";
  }
  return here.stored(file.importId, file.key) ? "sameKeyNotAdopted" : "sameKeyKept";
}

function hereOf(
  store: Store,
  worktreeId: WorktreeId,
  keys: readonly TestFileKeyRecord[],
  current: ImportCounts,
): Here {
  const maps = new Map<string, Record<string, string[]>>();
  const entries = (map: keyof typeof MAP_KEY, project: ProjectName) => {
    const key = MAP_KEY[map](project);
    const read = maps.get(key) ?? readSharedEntries(store, key);
    maps.set(key, read);
    return read;
  };
  const local = worktreeEnvironments(store, worktreeId);
  const importOf = importOfIdentity(store);
  const rekeys = new Map(
    importRekeys(store, worktreeId).map((r) => [`${r.importId}\0${testFileId(r)}`, r]),
  );
  const missing = missingInputs(store, worktreeId);
  const descriptorOf = memoBy(String, (hash: EnvironmentHash) => readEnvironment(store, hash));
  const results = memoBy(String, (key: CheckKey) => store.results.byKey(key, 0));
  return {
    missing: (file) => missing.get(testFileId(file)) ?? [],
    keys: new Map(keys.map((k) => [testFileId(k.testFile), k])),
    current: folded(current, importOf),
    stored: memoBy(
      (importId, key) => `${importId}\0${key}`,
      (importId: string, key: CheckKey) =>
        results(key).some((r) => {
          const id = importIdOf(r.provenance.worktreeId);
          return id !== null && importOf(id) === importId;
        }),
    ),
    environments: new Map(local.map((e) => [e.project, e])),
    environment: descriptorOf,
    rekey: (file) => rekeys.get(`${file.importId}\0${testFileId(file)}`),
    rekeys: memoBy(
      (project, environment) => `${project}\0${environment}`,
      (project: ProjectName, environment: EnvironmentHash) => {
        const ours = local.find((e) => e.project === project) ?? null;
        const theirs = { hash: environment, descriptor: descriptorOf(environment) };
        return rekeyedHash(theirs, ours) !== null;
      },
    ),
    waiting: new Set(importsWaiting(store, worktreeId)),
    // Row 011-411 (gh-250): what this worktree holds for a file is the same for every
    // import, so each file's closure and observed hash is made once per read.
    closure: memoBy(
      (file) => `${file.closure.startsWith(STATIC_LIST) ? "static" : "list"}:${testFileId(file)}`,
      (file) => {
        const record = store.testFiles.get(file);
        if (record === null) return null;
        if (!file.closure.startsWith(STATIC_LIST)) return listHash(record.closure.paths);
        return staticListHash(record.closure.paths, entries("observed", file.project)[file.path]);
      },
    ),
    observed: memoBy(testFileId, (file: ImportFileRecord) => {
      const observed: { -readonly [M in keyof ObservedEntries]: ObservedEntries[M] } = {};
      for (const map of OBSERVED_MAPS) {
        const paths = entries(map, file.project)[file.path];
        if (paths !== undefined) observed[map] = paths;
      }
      return observedHash(observed);
    }),
  };
}

/** `counts` with each further identity's states counted as its import's (row 018-79 R3). */
function folded(counts: ImportCounts, importOf: (id: string) => string): ImportCounts {
  return {
    current: (id) => counts.current(id),
    fromImport: memoBy(
      (id: string) => id,
      (id: string) => {
        const out = new Map<string, number>();
        for (const [importId, n] of counts.fromImport(id)) {
          const of = importOf(importId);
          out.set(of, (out.get(of) ?? 0) + n);
        }
        return out;
      },
    ),
  };
}

/** `make`, made once per `idOf` of its arguments. */
function memoBy<A extends unknown[], T>(
  idOf: (...args: A) => string,
  make: (...args: A) => T,
): (...args: A) => T {
  const made = new Map<string, T>();
  return (...args) => {
    const id = idOf(...args);
    if (made.has(id)) return made.get(id) as T;
    const value = make(...args);
    made.set(id, value);
    return value;
  };
}

/**
 * D1's named differences of each project whose environment differs for a
 * file, less the fields D10 accepts for an imported pass (row 018-32), the
 * project named when the import's files here span more than one, and D19's
 * Node: the first differing Node, and whether Node is all that differs in
 * every such project. A project D10 finds equal names nothing. Only files
 * whose recorded environment is not this worktree's are compared: a file the
 * import re-keyed records this worktree's (D11), its others the export's.
 */
function environmentOf(
  here: Here,
  files: readonly ImportFileRecord[],
): Pick<ImportStatus, "environmentDifferences" | "node"> {
  const local = here.environments;
  const projects = new Set(files.map((f) => f.project)).size;
  const differing = new Map<ProjectName, readonly [EnvironmentHash, StoredEnvironment]>();
  for (const f of files) {
    const ours = local.get(f.project);
    if (ours !== undefined && ours.hash !== f.environment) {
      differing.set(f.project, [f.environment, ours]);
    }
  }
  const named: string[] = [];
  const gaps: NodeGap[] = [];
  for (const [project, [hash, ours]] of differing) {
    const theirs = here.environment(hash);
    const texts = blockingDifferences(theirs, ours.descriptor);
    if (texts.length === 0) continue;
    gaps.push(nodeGap(theirs, ours.descriptor));
    named.push(...(projects === 1 ? texts : texts.map((d) => `${project || "(default)"}: ${d}`)));
  }
  const versions = gaps.find((g) => g.versions !== null)?.versions;
  if (versions === undefined || versions === null) return { environmentDifferences: named };
  const [theirNode, ourNode] = versions;
  const only = gaps.every((g) => g.onlyNode);
  return { environmentDifferences: named, node: { exported: theirNode, here: ourNode, only } };
}
