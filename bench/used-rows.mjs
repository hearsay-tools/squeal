// The rows used-store.mjs adds to a closed store but for the imports (used-imports.mjs):
// runs, results, the made worktrees and what each holds, and the code store's share.
// `p` is used-store.mjs's plan; the temp tables it fills are read here.
import { createHash } from "node:crypto";
import { DatabaseSync } from "node:sqlite";
import { constants, deflateRawSync, inflateRawSync } from "node:zlib";
import { ODD_NAMES } from "./used-project.mjs";

export const HOUR = 3_600_000;
const inflate = (part) => inflateRawSync(part, { finishFlush: constants.Z_SYNC_FLUSH }).toString();
export const sha = (text) => createHash("sha256").update(text).digest("hex");

/** Opens one store for a bulk load: its indexes and triggers put aside. */
export function bulk(file, tables) {
  const db = new DatabaseSync(file);
  db.exec(`PRAGMA locking_mode=EXCLUSIVE; PRAGMA journal_mode=DELETE;
    PRAGMA synchronous=OFF; PRAGMA cache_size=-1500000; PRAGMA temp_store=MEMORY;`);
  const aside = db
    .prepare(
      `SELECT type, name, sql FROM sqlite_schema WHERE sql IS NOT NULL
       AND (type='trigger' OR (type='index' AND tbl_name IN (SELECT value FROM json_each(?))))`,
    )
    .all(JSON.stringify(tables));
  for (const { type, name } of aside) db.exec(`DROP ${type} "${name}"`);
  return {
    db,
    close() {
      for (const type of ["index", "trigger"])
        for (const entry of aside) if (entry.type === type) db.exec(entry.sql);
      // The mode the product opens it in. A bulk load that stopped half-way is thrown away.
      db.close();
      const wal = new DatabaseSync(file);
      wal.exec("PRAGMA journal_mode=WAL");
      wal.close();
    },
  };
}

export function insertRows(db, table, rows) {
  if (!rows.length) return;
  const columns = Object.keys(rows[0]);
  const insert = db.prepare(
    `INSERT INTO ${table} (${columns.join(",")}) VALUES (${columns.map(() => "?").join(",")})`,
  );
  for (const row of rows) insert.run(...columns.map((c) => row[c]));
}

export function addRuns(db, p) {
  insertRows(db, "runs", p.runs);
  insertRows(
    db,
    "failure_texts",
    p.keys
      .filter((k) => k.failure)
      .map((k) => ({
        id: k.failure,
        summary: "expected 1 to be 2",
        errors: JSON.stringify([
          { name: "AssertionError", message: "expected 1 to be 2", stack: null, location: null },
        ]),
      })),
  );
  const insert =
    db.prepare(`INSERT INTO results (check_id, key, outcome, duration_ms, location_path,
      location_line, location_column, fingerprint, failure_id, worktree_id, revision, commit_sha,
      dirty, run_id, recorded_at, last_used_at)
    SELECT b.check_id, k.key, iif(k.failure IS NOT NULL AND b.ord=1, 'fail', 'pass'), b.duration_ms,
      b.location_path, b.location_line, b.location_column, iif(b.ord=1, k.failure, NULL),
      iif(b.ord=1, k.failure, NULL), k.worktree_id, k.g + 1, substr(k.key, 1, 40), 1, k.run_id,
      k.at, k.at
    FROM temp.made_keys k JOIN temp.base b ON b.i=k.i WHERE k.g=? ORDER BY k.i, b.ord`);
  for (let g = 0; g < p.scale.generations; g++) insert.run(g);
}

export function addWorktrees(db, p) {
  const real = db.prepare("SELECT * FROM worktrees WHERE id=?").get(p.real);
  insertRows(
    db,
    "worktrees",
    p.worktrees.map((w) => ({
      id: w.id,
      root: w.root,
      common_dir: real.common_dir,
      is_main: 0,
      registered_at: p.at(w.generation) - HOUR,
    })),
  );
  // A state names the worktree that ran it, or the import it came from (`import:<id>`, no kind).
  const firstImport = p.imports.length ? p.imports.map((x) => x.id) : null;
  const states = db.prepare(`INSERT INTO known_states (worktree_id, check_id, outcome, validity,
      observed_at, commit_sha, origin_kind, origin_worktree, origin_commit, duration_ms,
      location_path, location_line, location_column, summary, fingerprint)
    SELECT w.id, b.check_id, iif(k.failure IS NOT NULL AND b.ord=1, 'fail', 'pass'), 'current',
      k.g + 1, substr(k.key, 1, 40),
      CASE WHEN k.i % 10 < 3 THEN NULL WHEN k.worktree_id=w.id THEN 'own' ELSE 'inherited' END,
      CASE WHEN k.i % 10 < 3 THEN 'import:' || ? WHEN k.worktree_id=w.id THEN NULL ELSE k.worktree_id END,
      NULL, b.duration_ms, b.location_path, b.location_line, b.location_column,
      iif(k.failure IS NOT NULL AND b.ord=1, 'expected 1 to be 2', NULL), iif(b.ord=1, k.failure, NULL)
    FROM temp.made_worktrees w JOIN temp.made_keys k ON k.g=w.generation AND k.i < w.files
    JOIN temp.base b ON b.i=k.i WHERE w.n=? ORDER BY k.i, b.ord`);
  for (const w of p.worktrees)
    states.run(firstImport[Math.floor((w.n * firstImport.length) / p.worktrees.length)], w.n);
  db.exec(`INSERT INTO state_born (worktree_id, check_id) SELECT s.worktree_id, s.check_id
      FROM temp.made_worktrees w JOIN known_states s ON s.worktree_id=w.id ORDER BY w.n, s.rowid;
    INSERT INTO test_file_keys (worktree_id, project, path, key, revision, pending)
      SELECT w.id, f.project, f.path, k.key, k.g + 1, NULL FROM temp.made_worktrees w
      JOIN temp.made_keys k ON k.g=w.generation AND k.i < w.files JOIN temp.made_files f ON f.i=k.i
      ORDER BY w.n, f.i;
    INSERT INTO transitions (worktree_id, check_id, kind, from_outcome, to_outcome,
        from_fingerprint, to_fingerprint, revision, at)
      SELECT w.id, b.check_id, 'pass-to-fail', 'pass', 'fail', NULL, k.failure, k.g + 1, k.at
      FROM temp.made_worktrees w JOIN temp.made_keys k ON k.g=w.generation AND k.i < w.files
      JOIN temp.base b ON b.i=k.i AND b.ord=1 WHERE k.failure IS NOT NULL ORDER BY w.n, k.i;`);
  addWorktreeRows(db, p);
}

/** What each worktree holds of its files and itself, copied from the real one. */
function addWorktreeRows(db, p) {
  const total = db.prepare("SELECT count(*) n FROM file_hashes WHERE worktree_id=?").get(p.real).n;
  const hashes = db.prepare(`INSERT INTO file_hashes SELECT ?, path, mtime_ms - ?, ctime_ms - ?,
      size, inode + ?, hash FROM file_hashes WHERE worktree_id=? ORDER BY path LIMIT ?`);
  const odd = db.prepare("INSERT OR IGNORE INTO file_hashes VALUES (?, ?, ?, ?, 0, ?, ?)");
  const revision = db.prepare(`INSERT INTO revisions (worktree_id, number, created_at, head, dirty,
      trigger, changes) VALUES (?, ?, ?, ?, 1, 'watch', ?)`);
  const meta = db.prepare(`INSERT OR IGNORE INTO meta (key, value)
      SELECT replace(key, ?, ?), value FROM meta WHERE instr(key, ?) > 0
      AND key NOT LIKE 'daemon-%' AND key NOT LIKE 'dev.%' AND key NOT LIKE 'registered%'
      AND key NOT LIKE 'states-marker.%'`);
  const marker = db.prepare("INSERT INTO meta (key, value) VALUES (?, ?)");
  const environments = db.prepare(`INSERT INTO worktree_environment_hashes
      SELECT ?, project, hash, ? FROM worktree_environment_hashes WHERE worktree_id=?`);
  for (const w of p.worktrees) {
    const age = p.now - p.at(w.generation);
    hashes.run(
      w.id,
      age,
      age,
      (w.n + 1) * 10_000_000,
      p.real,
      Math.round((total * w.files) / p.files.length),
    );
    // Only some worktrees ran the tests that ask for the odd names.
    if (p.oddNames && w.n % 3 === 0)
      for (const [k, name] of ODD_NAMES.entries())
        odd.run(w.id, name, p.now - age, p.now - age, w.n * 10 + k, p.id("odd", name).slice(0, 40));
    for (let number = 1; number <= w.generation + 1; number++) {
      const path = p.files[(number * 31 + w.n) % p.files.length].path;
      const change = {
        path,
        oldHash: p.id("old", w.n, number).slice(0, 40),
        newHash: p.id("new", w.n, number).slice(0, 40),
      };
      revision.run(
        w.id,
        number,
        p.at(w.generation) - (w.generation + 1 - number) * 60_000,
        p.id("head", w.n).slice(0, 40),
        JSON.stringify([change]),
      );
    }
    meta.run(p.real, w.id, p.real);
    marker.run(`states-marker.${w.id}`, p.id("marker", w.n).slice(0, 16));
    environments.run(w.id, p.now - age, p.real);
  }
}

/** The import graph each older key keeps until the prune drops the key. */
export function addImportGraphs(db, p) {
  const insert =
    db.prepare(`INSERT INTO test_file_imports (project, path, key, environment, imports, recorded_at)
    SELECT f.project, f.path, k.key, t.environment, t.imports, k.at FROM temp.made_files f
    JOIN test_file_imports t ON t.project=f.project AND t.path=f.path AND t.key=(
      SELECT n.key FROM test_file_imports n WHERE n.project=f.project AND n.path=f.path
      ORDER BY n.recorded_at DESC, n.key LIMIT 1)
    JOIN temp.made_keys k ON k.i=f.i WHERE f.i BETWEEN ? AND ?`);
  for (let i = 0; i < p.files.length; i += 100) insert.run(i, i + 99);
}

/** The code store's share: each worktree's files, states and marks, and each key's coverage. */
export function addCode(file, p) {
  const { db, close } = bulk(file, ["files", "states", "coverage", "coverage_parts"]);
  db.exec("BEGIN");
  const total = db.prepare("SELECT count(*) n FROM files WHERE worktree_id=?").get(p.real).n;
  const files = db.prepare(`INSERT INTO files SELECT ?, path, blob, language, counter_version, size,
      0, too_big FROM files WHERE worktree_id=? ORDER BY path LIMIT ?`);
  const states = db.prepare(`INSERT INTO states SELECT ?, s.check_id, s.measure, s.outcome, s.value,
      s.threshold, s.counted_at - ?, s.blob, s.changed_at - ?, NULL, NULL FROM states s
      JOIN checks c ON c.id=s.check_id JOIN files f ON f.worktree_id=? AND f.path=c.path
      WHERE s.worktree_id=? ORDER BY s.check_id, s.measure`);
  const meta = db.prepare(`INSERT INTO meta (key, value) SELECT replace(key, ?, ?), value FROM meta
      WHERE instr(key, ?) > 0 AND key NOT LIKE 'store-process:%'`);
  for (const w of p.worktrees) {
    const age = p.now - p.at(w.generation);
    files.run(w.id, p.real, Math.round((total * w.files) / p.files.length));
    states.run(w.id, age, age, w.id, p.real);
    meta.run(p.real, w.id, p.real);
  }
  addCoverage(db, p);
  db.exec("COMMIT");
  close();
}
function addCoverage(db, p) {
  const record = db.prepare("SELECT provider_version, record FROM coverage WHERE result_key=?");
  const copy = db.prepare(
    "INSERT INTO coverage (result_key, provider_version, record, recorded_at) VALUES (?, ?, ?, ?)",
  );
  const records = p.files.map((f) => record.get(f.key));
  for (const k of [...p.keys].sort((a, b) => (a.key < b.key ? -1 : 1))) {
    const r = records[k.i];
    if (r) copy.run(k.key, r.provider_version, r.record, k.at);
  }
  // Parts of sources as they were before: a real part under an older blob, with its own hash.
  const samples = db.prepare("SELECT part FROM coverage_parts ORDER BY id LIMIT 200").all();
  if (!samples.length) return;
  const texts = samples.map((s) => inflate(s.part));
  const part = db.prepare(
    "INSERT OR IGNORE INTO coverage_parts (hash, part, used_at) VALUES (?, ?, ?)",
  );
  for (let n = 0; n < p.scale.parts; n++) {
    const text = JSON.stringify({
      ...JSON.parse(texts[n % texts.length]),
      blob: p.id("blob", n).slice(0, 40),
    });
    part.run(sha(`4\n${text}`), deflateRawSync(text), p.at(n % p.scale.generations));
  }
}
