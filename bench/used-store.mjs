#!/usr/bin/env node
// Gives a store that one worktree really filled the history of a long-used repository:
// many worktrees that ran before it, a week of older results, and CI imports.
// Run it only while no process has the store open.
//
// Usage: node used-store.mjs <store dir> <worktree root> [--scale full|small] [--seed 1] [--now <ms>]
//          [--no-odd-names]   leave out the file names of another system (ODD_NAMES)
//
// Never changed: the real worktree's own rows, and every row that decides a key or a
// selection for the checked-out code (test_files, observed.*, observedModules.*,
// observedDirect.*). Those are large because the project's tests really read that much
// (used-project.mjs). Every added row is under an invented worktree, key or import, and is
// older than every real one. The same seed, time and input store give the same rows.
import { statSync } from "node:fs";
import { join, resolve } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";
import { idOf } from "./evidence.mjs";
import { addImports, planImports } from "./used-imports.mjs";
import {
  addCode,
  addImportGraphs,
  addRuns,
  addWorktrees,
  bulk,
  HOUR,
  insertRows,
  sha,
} from "./used-rows.mjs";

const DAY = 24 * HOUR;
/**
 * `full` follows a real repository's store on 2026-12-23 (README, "The used-store cell").
 * `generations` is how many older keys each test file has, `imports` the CI exports read and
 * `identities` their further ids; an identity holds `identityFiles` of an import's files.
 */
export const SCALES = {
  full: {
    worktrees: 90,
    generations: 80,
    runs: 275,
    imports: 400,
    identities: 415,
    identityFiles: 0.08,
    parts: 72_000,
  },
  small: {
    worktrees: 3,
    generations: 4,
    runs: 8,
    imports: 6,
    identities: 3,
    identityFiles: 0.08,
    parts: 40,
  },
};
/** Share of the project's files the oldest worktree had. */
const OLDEST = 0.66;

/** The invented worktrees, oldest first; none of their folders exists. */
export function madeWorktrees({ worktrees, generations }, files) {
  return Array.from({ length: worktrees }, (_, n) => {
    const root = `/srv/example/worktrees/branch-${String(n).padStart(3, "0")}`;
    const age = worktrees === 1 ? 1 : n / (worktrees - 1);
    return {
      n,
      root,
      id: idOf(root),
      files: Math.max(1, Math.round(files * (OLDEST + (1 - OLDEST) * age))),
      generation: Math.floor((n * generations) / worktrees),
    };
  });
}

/** What both stores' history is made from: the made worktrees, keys, runs and imports. */
function plan(db, real, opts) {
  const { scale, seed, now } = opts;
  const at = (g) => Math.floor(now - 7 * DAY + 6 * HOUR + ((6.5 * DAY) / scale.generations) * g);
  const files = db
    .prepare(
      "SELECT project, path, key FROM test_file_keys WHERE worktree_id=? ORDER BY project, path",
    )
    .all(real)
    .map((f, i) => ({ ...f, i }));
  if (!files.length) throw Error("no test files in the store: run `squeal run --all` first");
  const worktrees = madeWorktrees(scale, files.length);
  const producer = (g) => worktrees[Math.floor((g * worktrees.length) / scale.generations)];
  const id = (...parts) => sha([seed, ...parts].join("\n"));
  const uuid = (...parts) =>
    id(...parts)
      .slice(0, 32)
      .replace(/^(.{8})(.{4})(.{4})(.{4})(.{12})$/, "$1-$2-$3-$4-$5");
  const runs = [];
  const keys = [];
  for (let g = 0; g < scale.generations; g++) {
    const each = Math.ceil(files.length / scale.runs);
    for (let from = 0, r = 0; from < files.length; from += each, r++) {
      const slice = files.slice(from, from + each);
      const run = {
        id: uuid("run", g, r),
        worktree_id: producer(g).id,
        revision: g + 1,
        test_files: JSON.stringify(slice.map(({ project, path }) => ({ project, path }))),
        checkpoint_id: null,
        log_dir: `${producer(g).root}/.squeal-runs/${g}-${r}`,
        started_at: at(g) + r * 1000,
        ended_at: at(g) + r * 1000 + 900,
        end_state: "completed",
      };
      runs.push(run);
      for (const f of slice)
        keys.push({
          g,
          i: f.i,
          key: id("key", g, f.i),
          run_id: run.id,
          worktree_id: run.worktree_id,
          at: run.ended_at,
          // About one test file in 300 failed at a key, as an agent's edits do.
          failure: (f.i * 7 + g * 13) % 300 === 0 ? id("failure", g, f.i) : null,
        });
    }
  }
  return { ...opts, at, files, worktrees, runs, keys, id, real };
}

function tempTables(db, p) {
  db.exec(`CREATE TEMP TABLE made_keys (g INTEGER, i INTEGER, key TEXT, run_id TEXT,
      worktree_id TEXT, at INTEGER, failure TEXT, PRIMARY KEY (g, i)) WITHOUT ROWID;
    CREATE TEMP TABLE made_files (i INTEGER PRIMARY KEY, project TEXT, path TEXT,
      closure TEXT, observed TEXT);
    CREATE TEMP TABLE made_worktrees (n INTEGER PRIMARY KEY, id TEXT, root TEXT, files INTEGER,
      generation INTEGER);`);
  insertRows(db, "made_keys", p.keys);
  insertRows(
    db,
    "made_files",
    p.files.map(({ i, project, path }) => ({
      i,
      project,
      path,
      closure: p.id("closure", i),
      observed: p.id("observed", i),
    })),
  );
  insertRows(db, "made_worktrees", p.worktrees);
  // The real worktree's newest result of each check: every made row copies one of these.
  db.exec(`CREATE TEMP TABLE base AS SELECT f.i, c.id check_id, c.kind, r.duration_ms,
      r.location_path, r.location_line, r.location_column,
      row_number() OVER (PARTITION BY f.i ORDER BY c.kind DESC, c.id) ord
    FROM made_files f JOIN test_file_keys k ON k.project=f.project AND k.path=f.path
    JOIN checks c ON c.project=f.project AND c.test_path=f.path
    JOIN results r ON r.check_id=c.id AND r.key=k.key
    WHERE k.worktree_id='${p.real}';
    CREATE INDEX temp.base_by_file ON base (i, ord);`);
}

/** Adds the history to `dir`'s closed store. Returns what it made and how long it took. */
export function useStore(
  dir,
  root,
  { scale = "full", seed = 1, now = Date.now(), oddNames = true } = {},
) {
  const t0 = performance.now();
  if (!SCALES[scale]) throw Error(`no scale ${scale}; scales: ${Object.keys(SCALES).join(", ")}`);
  const { db, close } = bulk(join(dir, "store.sqlite"), [
    "results",
    "known_states",
    "test_file_keys",
    "transitions",
    "runs",
  ]);
  const p = plan(db, idOf(root), { scale: SCALES[scale], seed, now });
  p.oddNames = oddNames;
  Object.assign(p, planImports(p));
  db.exec("BEGIN");
  tempTables(db, p);
  addRuns(db, p);
  addWorktrees(db, p);
  addImportGraphs(db, p);
  addImports(db, p);
  db.exec("COMMIT");
  close();
  addCode(join(dir, "code.sqlite"), p);
  const bytes = (name) => statSync(join(dir, `${name}.sqlite`)).size;
  return {
    scale,
    seed,
    now,
    oddNames,
    ms: Math.round(performance.now() - t0),
    store: bytes("store"),
    code: bytes("code"),
  };
}

/**
 * Marks the store as pruned just now. A daemon asks for a prune once an hour, so a store in
 * use always has a mark; an old one would make the first daemon delete the made worktrees'
 * rows, whose folders are gone, during the measurement.
 */
export function markPruned(dir, now = Date.now()) {
  const db = new DatabaseSync(join(dir, "store.sqlite"));
  try {
    db.prepare("INSERT OR REPLACE INTO meta (key, value) VALUES ('prune:last-at', ?)").run(
      String(now),
    );
    db.exec("PRAGMA wal_checkpoint(TRUNCATE)");
  } finally {
    db.close();
  }
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const { values: o, positionals } = parseArgs({
    allowPositionals: true,
    options: {
      scale: { type: "string", default: "full" },
      seed: { type: "string", default: "1" },
      now: { type: "string" },
      "no-odd-names": { type: "boolean", default: false },
    },
  });
  if (positionals.length !== 2) {
    console.error(
      "usage: used-store.mjs <store dir> <worktree root> [--scale full|small] [--seed 1] [--now <ms>] [--no-odd-names]",
    );
    process.exit(2);
  }
  const now = o.now ? Number(o.now) : Date.now();
  console.log(
    JSON.stringify(
      useStore(resolve(positionals[0]), positionals[1], {
        ...o,
        now,
        oddNames: !o["no-odd-names"],
      }),
    ),
  );
}
