import { testFileId } from "../keys/reverse-index.js";
import type { CheckId } from "../types/check.js";
import type { EpochMs } from "../types/common.js";
import type { ImportCounts } from "../types/daemon-writes.js";
import type { CheckKey } from "../types/keys.js";
import { importMark } from "../types/state.js";
import type { Store } from "../types/store.js";
import type { ResultRecord } from "../types/store-records.js";
import { putEnvironments } from "./environments.js";
import { ensureImportTables } from "./imports.js";
import { connectionOf } from "./store.js";
import type { ExportedResult, ResultsBundle } from "./transfer-bundle.js";
import {
  type Rekeyed,
  type Rekeying,
  type RekeyOutcome,
  rekeyedOf,
  rekeyFiles,
} from "./transfer-rekey.js";
import { recordRekeys } from "./transfer-rekeys.js";
import {
  addClosures,
  addObserved,
  addStartup,
  groupBy,
  holdsKey,
  recordFiles,
} from "./transfer-rows.js";

/*
 * Spec 021 D3 (row 021-20): an import as slices, each one short write
 * transaction, so its driver leaves the store's write lock free between
 * them and tries a busy slice again on its own (`importSliced`), in place
 * of one transaction over the whole bundle.
 */

/** Results one slice adds at most; the results at one key stay in one slice. */
export const IMPORT_SLICE_RESULTS = 2_000;
/** Test files whose closure lists or import rows one slice adds at most. */
export const IMPORT_SLICE_FILES = 500;

/** How an import writes (018 D3, D11; 021 D3). */
export interface ImportOptions {
  readonly importId: string;
  readonly fileHash: string;
  /** The import's time: its record, its closure lists, its environments. */
  readonly now: EpochMs;
  /**
   * Each results slice's record time, read inside its transaction, so a
   * daemon's read of the keys recorded since its last one (`StoredKeys`)
   * finds a slice that committed late. Absent: `now`.
   */
  readonly clock?: () => EpochMs;
  readonly dryRun?: boolean;
  readonly rekeying?: Rekeying;
}

/** One write transaction of an import. */
export interface ImportSlice {
  /** What it adds, as a busy store's note names it. */
  readonly what: string;
  /** Runs its transaction; what it added counts once it committed. */
  run(): void;
}

export type ImportTally = { -readonly [K in keyof ImportCounts]: ImportCounts[K] };

export const emptyTally = (): ImportTally => ({
  results: 0,
  alreadyStored: 0,
  closures: 0,
  observed: 0,
  startup: 0,
  rekeyed: 0,
});

/**
 * Spec 018 D3 as slices (021 D3), in the order one transaction wrote them:
 * closure lists and observed entries where the store has none; the
 * re-keying (D11), read once they committed; each file's rows: the key its
 * results went at, the export's own, and this worktree's re-key or why it
 * refused one (row 018-79); the results,
 * the ones at one key in one slice, which tests whether the store holds
 * results there; last the environments and the import's own record. A
 * daemon reads an import as held by that record (`listImports`), so one
 * stopped between slices is imported again, and again adds only what is
 * missing. Each slice is yielded before it runs, and what follows is read
 * once it ran.
 */
export function* importSlices(
  store: Store,
  bundle: ResultsBundle,
  options: ImportOptions,
  tally: ImportTally,
): Generator<ImportSlice, void, undefined> {
  const conn = connectionOf(store);
  const write = (what: string, fn: () => void): ImportSlice => ({
    what,
    run: () => conn.transaction(fn),
  });
  for (const files of chunks(bundle.testFiles, IMPORT_SLICE_FILES)) {
    let added = 0;
    yield write("an import's closure lists", () => {
      added = addClosures(store, files, options.importId, options.now);
    });
    tally.closures += added;
  }
  for (const [project, files] of groupBy(bundle.testFiles, (f) => f.project)) {
    let added = 0;
    yield write("an import's observed entries", () => {
      added = addObserved(store, project, files);
    });
    tally.observed += added;
  }
  if (bundle.observedStartup.length > 0) {
    let added = 0;
    yield write("an import's start-up lists", () => {
      added = addStartup(store, bundle);
    });
    tally.startup += added;
  }
  // Reads the lists as the store holds them now, the import's own among them.
  const { rekeying } = options;
  const outcomes =
    rekeying === undefined
      ? new Map<string, RekeyOutcome>()
      : conn.read(() => rekeyFiles(store, bundle, rekeying));
  const rekeyed: ReadonlyMap<string, Rekeyed> = rekeyedOf(outcomes);
  // By file, the identity of the import its results go under (row 018-79 R3).
  const identities = new Map<string, string | null>();
  let markedInFlight = false;
  for (const files of chunks(bundle.testFiles, IMPORT_SLICE_FILES)) {
    yield write("an import's files", () => {
      ensureImportTables(conn);
      if (!markedInFlight) {
        // Row 018-85: mark the import active before restoring rows so a concurrent sliced prune
        // stops without altering `imports.imported_at` order. Cleared when the final slice lands.
        conn.run(
          "INSERT OR REPLACE INTO meta (key, value) VALUES (?, ?)",
          `importing:${options.importId}`,
          String(options.now),
        );
        markedInFlight = true;
      }
      const ids = recordFiles(store, bundle, files, options.importId, rekeyed);
      if (rekeying !== undefined) {
        recordRekeys(store, rekeying.worktreeId, options.importId, files, past(outcomes, ids));
      }
      for (const [id, identity] of ids) identities.set(id, identity);
    });
  }
  tally.rekeyed = [...rekeyed.keys()].filter((id) => identities.get(id) !== null).length;
  for (const group of resultSlices(bundle, rekeyed, identities, options.importId)) {
    let counts = { results: 0, alreadyStored: 0 };
    yield write("an import's results", () => {
      counts = addResults(store, bundle, group, options);
    });
    tally.results += counts.results;
    tally.alreadyStored += counts.alreadyStored;
  }
  yield write("an import's record", () => {
    putEnvironments(
      store,
      bundle.environments.flatMap(({ hash, descriptor }) =>
        descriptor === null ? [] : [{ hash, descriptor }],
      ),
      options.now,
    );
    ensureImportTables(conn);
    conn.run(
      `INSERT INTO imports (id, header, file_hash, imported_at) VALUES (?, ?, ?, ?)
       ON CONFLICT (id) DO NOTHING`,
      options.importId,
      JSON.stringify(bundle.header),
      options.fileHash,
      options.now,
    );
    // Row 018-79 R3: each further identity is an import a 0.1.753 reader lists.
    conn.run(
      `INSERT OR IGNORE INTO imports (id, header, file_hash, imported_at)
       SELECT id, ?, ?, ? FROM import_identities WHERE import_id = ?`,
      JSON.stringify(bundle.header),
      options.fileHash,
      options.now,
      options.importId,
    );
    conn.run("DELETE FROM meta WHERE key = ?", `importing:${options.importId}`);
  });
}

/**
 * `outcomes`, a re-key of a file past `IMPORT_IDENTITIES` (`ids` holds no
 * identity of it) refused for its list: it adds nothing, and runs here.
 */
function past(
  outcomes: ReadonlyMap<string, RekeyOutcome>,
  ids: ReadonlyMap<string, string | null>,
): ReadonlyMap<string, RekeyOutcome> {
  const out = new Map(outcomes);
  for (const [id, identity] of ids) {
    const outcome = outcomes.get(id);
    if (identity === null && outcome !== undefined && "key" in outcome) {
      out.set(id, { refused: "list", list: outcome.closure });
    }
  }
  return out;
}

/** A result with the key it goes at and the identity of the import it goes under. */
type Placed = readonly [ExportedResult, CheckKey, string];

/** A results slice. */
type ResultGroup = readonly Placed[];

/**
 * The results by key, keys whole, `IMPORT_SLICE_RESULTS` per slice where
 * keys allow; a file's under its identity (the import's own for a result
 * of no exported file), none of a file past `IMPORT_IDENTITIES`.
 */
function* resultSlices(
  bundle: ResultsBundle,
  rekeyed: ReadonlyMap<string, Rekeyed>,
  identities: ReadonlyMap<string, string | null>,
  importId: string,
): Generator<ResultGroup, void, undefined> {
  const keyed = bundle.results.flatMap((r): Placed[] => {
    const id = testFileId({ project: r.project, path: r.testPath });
    const identity = identities.get(id);
    return identity === null ? [] : [[r, rekeyed.get(id)?.key ?? r.key, identity ?? importId]];
  });
  let slice: Placed[] = [];
  for (const group of groupBy(keyed, ([, key]) => key).values()) {
    if (slice.length > 0 && slice.length + group.length > IMPORT_SLICE_RESULTS) {
      yield slice;
      slice = [];
    }
    slice.push(...group);
  }
  if (slice.length > 0) yield slice;
}

/** Each result of `group` with its import identity as its provenance, at a key the store holds none at. */
function addResults(
  store: Store,
  bundle: ResultsBundle,
  group: ResultGroup,
  options: ImportOptions,
): { results: number; alreadyStored: number } {
  const conn = connectionOf(store);
  const recordedAt = options.clock?.() ?? options.now;
  const held = new Map<CheckKey, boolean>();
  const records: ResultRecord[] = [];
  let alreadyStored = 0;
  for (const [r, key, identity] of group) {
    const stored = held.get(key) ?? holdsKey(conn, key);
    held.set(key, stored);
    if (stored) {
      alreadyStored++;
      continue;
    }
    const check: CheckId =
      r.kind === "test"
        ? { kind: "test", project: r.project, testPath: r.testPath, fullName: r.fullName ?? "" }
        : { kind: r.kind, project: r.project, testPath: r.testPath };
    records.push({
      check,
      key,
      outcome: r.outcome,
      durationMs: r.durationMs,
      location: r.location,
      fingerprint: null,
      summary: null,
      errors: [],
      provenance: {
        worktreeId: importMark(identity),
        revision: 0,
        commit: bundle.header.commit,
        dirty: bundle.header.dirty,
        runId: importMark(identity),
        recordedAt,
      },
    });
  }
  store.results.putMany(records);
  return { results: records.length, alreadyStored };
}

/** `items` in runs of `size`. */
function* chunks<T>(items: readonly T[], size: number): Generator<readonly T[], void, undefined> {
  for (let at = 0; at < items.length; at += size) yield items.slice(at, at + size);
}
