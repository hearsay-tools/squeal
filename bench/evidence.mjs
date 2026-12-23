// Read only disposable stores. No sqlite snapshot survives a poll or external wait.
import { createHash } from "node:crypto";
import { readdirSync, readFileSync, statSync } from "node:fs";
import { join, relative } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { constants, inflateRawSync } from "node:zlib";
export const stores = ["store", "code", "lint"];
const sha = (data) => createHash("sha256").update(data).digest("hex");
export const idOf = (root) => sha(root).slice(0, 16);
export function blob(bytes) {
  return createHash("sha1").update(`blob ${bytes.length}\0`).update(bytes).digest("hex");
}
export function read(dir, name, fn) {
  const db = new DatabaseSync(join(dir, `${name}.sqlite`), { readOnly: true });
  try {
    db.exec("PRAGMA busy_timeout=1000; BEGIN");
    return fn(db);
  } finally {
    db.close();
  }
}
export function integrity(db) {
  const checks = db
    .prepare("PRAGMA integrity_check")
    .all()
    .map((row) => row.integrity_check);
  const foreignKeys = db.prepare("PRAGMA foreign_key_check").all().length;
  return {
    integrity: checks,
    foreignKeys,
    ok: checks.length === 1 && checks[0] === "ok" && foreignKeys === 0,
  };
}
export function snapshot(dir) {
  return Object.fromEntries(
    stores.map((name) => {
      const file = join(dir, `${name}.sqlite`);
      const bytes = statSync(file, { throwIfNoEntry: false })?.size ?? null;
      const wal = statSync(`${file}-wal`, { throwIfNoEntry: false })?.size ?? null;
      const rows = bytes
        ? read(dir, name, (db) =>
            Object.fromEntries(
              db
                .prepare(
                  "SELECT name FROM sqlite_schema WHERE type='table' AND name NOT LIKE 'sqlite_%'",
                )
                .all()
                .map(({ name }) => [
                  name,
                  db.prepare(`SELECT count(*) n FROM "${name.replaceAll('"', '""')}"`).get().n,
                ]),
            ),
          )
        : null;
      return [name, { bytes, wal, rows }];
    }),
  );
}
export function visibility(dir, roots) {
  return read(dir, "store", (db) => {
    const query = db.prepare(`SELECT count(*) inventory, sum(EXISTS (
 SELECT 1 FROM checks c CROSS JOIN known_states s ON s.worktree_id=k.worktree_id AND s.check_id=c.id
 JOIN results r ON r.check_id=c.id AND r.key=k.key AND r.outcome=s.outcome
 WHERE c.project=k.project AND c.test_path=k.path AND c.kind='file' AND s.validity='current'
 AND s.outcome='pass' AND k.pending IS NULL)) current FROM test_file_keys k WHERE worktree_id=?`);
    return roots.map((root) => query.get(idOf(root)));
  });
}
const mayLoseCoverage = (cell) => cell.backend === "ts" && !!cell.used;
export function checkEvidence(e, cell, warm = false) {
  const n = cell.files,
    sources = n * (cell.functions ? 2 : 1) + 1,
    functions = n * (1 + (cell.functions ?? 0)) + 1;
  const expected = {
    files: n,
    current: n,
    checks: n * ((cell.cases ?? 6) + 1),
    sources,
    counts: sources,
    complexity: functions,
    crap: functions,
    uncovered: functions,
    manifests: n,
    statusRevision: e.revision,
  };
  if (cell.profile === "oxlint") expected.lint = sources;
  if (warm) Object.assign(expected, { inherited: n, executed: 0 });
  // Only a used-store TS leg may lose records (lost-coverage.mjs). A function whose record is
  // lost has no coverage check either; its result, key, count and complexity stay required.
  const lost = e.lostCoverage ?? 0;
  if (lost && mayLoseCoverage(cell)) {
    expected.manifests = n - lost;
    delete expected.crap;
    delete expected.uncovered;
  }
  const errors = Object.entries(expected)
    .filter(([k, v]) => e[k] !== v)
    .map(([k, v]) => `${k} ${e[k]} expected ${v}`);
  if (!Number.isSafeInteger(e.revision) || e.revision < 0) errors.push("missing revision");
  if (!(e.parts >= sources)) errors.push("missing coverage parts");
  if (lost && !mayLoseCoverage(cell)) errors.push(`lost ${lost} coverage records`);
  // The start-up proof of the same leg lost none.
  if (lost && lost !== cell.lostCoverage?.[e.id]?.length)
    errors.push(`lost ${lost} coverage records, not those the daemon named`);
  return errors;
}
export function evidence(dir, root, cell, statusRevision) {
  const wt = idOf(root);
  const tests = read(dir, "store", (db) => testProof(db, wt, root, cell));
  const sources = new Map(
    readdirSync(join(root, "src")).map((name) => [
      `src/${name}`,
      blob(readFileSync(join(root, "src", name))),
    ]),
  );
  const code = read(dir, "code", (db) =>
    codeProof(
      db,
      wt,
      sources,
      tests.keys,
      root,
      mayLoseCoverage(cell) ? cell.lostCoverage?.[wt] : undefined,
    ),
  );
  const lint =
    cell.profile === "oxlint"
      ? read(dir, "lint", (db) => lintProof(db, wt, sources, tests.revision))
      : null;
  const { keys, ...proof } = tests;
  return {
    ...proof,
    ...code,
    statusRevision,
    sources: sources.size,
    lint,
    keysHash: sha(JSON.stringify(keys)),
    id: wt,
  };
}
function testProof(db, wt, root, cell) {
  const reg = db.prepare("SELECT * FROM worktrees WHERE id=?").get(wt);
  if (reg?.root !== root || idOf(reg.common_dir) !== cell.clone)
    throw Error(`wrong clone/root ${wt}`);
  const revision = db
    .prepare("SELECT coalesce(max(number),0) n FROM revisions WHERE worktree_id=?")
    .get(wt).n;
  const rows = db
    .prepare(`SELECT k.path,k.project,k.key,k.revision,k.pending,count(*) checks,
 sum(c.kind='file') loads, min(r.worktree_id) producer,max(r.worktree_id) lastProducer,
 min(r.run_id) run,max(r.run_id) lastRun
 FROM test_file_keys k CROSS JOIN checks c ON c.test_path=k.path AND c.project=k.project
 JOIN known_states s ON s.worktree_id=k.worktree_id AND s.check_id=c.id
 JOIN results r ON r.key=k.key AND r.check_id=c.id
 JOIN runs u ON u.id=r.run_id AND u.worktree_id=r.worktree_id AND u.revision=r.revision
 WHERE k.worktree_id=? AND c.kind IN ('file','test') AND s.validity='current'
 AND r.outcome='pass' AND s.outcome=r.outcome AND u.ended_at IS NOT NULL
 AND s.observed_at=r.revision AND ((s.origin_kind='own' AND r.worktree_id=k.worktree_id AND r.revision=k.revision)
 OR (s.origin_kind='inherited' AND s.origin_worktree=r.worktree_id AND r.worktree_id<>k.worktree_id))
 GROUP BY k.path,k.project ORDER BY k.path`)
    .all(wt);
  const files = db.prepare("SELECT count(*) n FROM test_file_keys WHERE worktree_id=?").get(wt).n;
  const executed = db.prepare("SELECT count(*) n FROM runs WHERE worktree_id=?").get(wt).n;
  const valid = rows.filter(
    (r) =>
      r.key &&
      r.revision === revision &&
      r.pending === null &&
      r.loads === 1 &&
      r.checks === (cell.cases ?? 6) + 1 &&
      r.run === r.lastRun &&
      r.producer === r.lastProducer,
  );
  const paths = new Set(valid.map((r) => r.path));
  for (let i = 0; i < cell.files; i++)
    if (!paths.has(`test/m${i}.test.ts`))
      throw Error(`stale or missing result ${wt}/m${i} revision ${revision}`);
  if (cell.backend === "rust") verifyWitnesses(db, wt, valid);
  return {
    revision,
    files,
    executed,
    current: valid.length,
    checks: valid.reduce((sum, r) => sum + r.checks, 0),
    inherited: valid.filter((r) => r.producer !== wt).length,
    keys: valid.map((r) => [r.path, r.key]),
  };
}
// squeal-daemon/results/history.rs, SqlBudget::history. Derived validity is checked separately.
function hashRow(hash, row) {
  for (const [column, v] of Object.entries(row)) {
    if (v === null) {
      hash.update("N");
      continue;
    }
    const data = Buffer.alloc(8);
    if (typeof v === "string") {
      data.writeBigUInt64LE(BigInt(Buffer.byteLength(v)));
      hash.update("T").update(data).update(v);
    } else if (column === "duration_ms") {
      data.writeDoubleLE(v);
      hash.update("R").update(data);
    } else {
      data.writeBigInt64LE(BigInt(v));
      hash.update("I").update(data);
    }
  }
  return hash;
}
function verifyWitnesses(db, wt, rows) {
  const meta = db.prepare("SELECT value FROM meta WHERE key=?");
  const run = db.prepare(
    "SELECT id,worktree_id,revision,test_files,checkpoint_id,log_dir,started_at,ended_at,end_state FROM runs WHERE id=?",
  );
  const states =
    db.prepare(`SELECT s.check_id,c.kind,c.full_name,s.outcome,s.duration_ms,s.location_path,
 s.location_line,s.location_column,s.summary,s.fingerprint,s.observed_at,s.commit_sha,s.origin_kind,s.origin_worktree,s.origin_commit
 FROM checks c CROSS JOIN known_states s ON s.worktree_id=? AND s.check_id=c.id
 WHERE c.project=? AND c.test_path=? AND c.kind IN ('test','file') ORDER BY c.kind,c.full_name`);
  const runs = new Map();
  for (const r of rows) {
    const name = `dev.results.${JSON.stringify([wt, r.project, r.path])}`;
    const raw = meta.get(name)?.value ?? "";
    const body = raw.slice(65);
    if (!runs.has(r.run)) runs.set(r.run, hashRow(createHash("sha256"), run.get(r.run)).digest());
    const hash = createHash("sha256").update(runs.get(r.run)).update(name).update(body);
    for (const row of states.all(wt, r.project, r.path)) hashRow(hash, row);
    if (
      `${hash.digest("hex")}:${body}` !== raw ||
      JSON.parse(body).key !== r.key ||
      JSON.parse(body).run !== r.run
    )
      throw Error(`invalid witness ${name}`);
  }
}
function codeProof(db, wt, sources, keys, root, lost) {
  const files = db
    .prepare(`SELECT path,blob,functions,errors FROM files JOIN counts USING(blob,language,counter_version)
 WHERE worktree_id=? AND too_big=0 AND path LIKE 'src/%'`)
    .all(wt);
  const expected = new Set();
  const identity = (path, name, occurrence) => JSON.stringify([path, name, occurrence]);
  for (const f of files) {
    const functions = JSON.parse(f.functions);
    if (sources.get(f.path) !== f.blob || !functions.length || JSON.parse(f.errors).length)
      throw Error(`stale count ${f.path}`);
    for (const fn of functions) expected.add(identity(f.path, fn.qualifiedName, fn.occurrence));
  }
  const valid = db
    .prepare(`SELECT c.path,c.qualified_name,c.occurrence,s.blob,s.measure,s.outcome FROM states s JOIN checks c ON c.id=s.check_id
 WHERE worktree_id=? AND c.path LIKE 'src/%'`)
    .all(wt)
    .filter(
      (s) =>
        sources.get(s.path) === s.blob &&
        s.outcome === "pass" &&
        expected.has(identity(s.path, s.qualified_name, s.occurrence)),
    );
  return {
    counts: files.length,
    complexity: valid.filter((s) => s.measure === "complexity").length,
    crap: valid.filter((s) => s.measure === "crap").length,
    uncovered: valid.filter((s) => s.measure === "uncovered").length,
    ...coverage(db, keys, sources, root, lost),
  };
}
function coverage(db, keys, sources, root, lost = []) {
  const blobs = new Map(sources);
  for (const [path] of keys) blobs.set(path, blob(readFileSync(join(root, path))));
  // The used-store project's tests also load lib/: its records must name the bytes there now.
  for (const path of libPaths(root)) blobs.set(path, blob(readFileSync(join(root, path))));
  const manifest = db.prepare(
    "SELECT record FROM coverage WHERE provider_version=4 AND result_key=?",
  );
  const part = db.prepare("SELECT hash,part FROM coverage_parts WHERE id=?");
  const cached = new Map(),
    covered = new Set();
  const decoded = (id) => {
    if (!cached.has(id)) cached.set(id, decodePart(part.get(id), id));
    return cached.get(id);
  };
  // The test files the daemon named as lost: each must be missing, and no other.
  const named = new Set(lost);
  let parts = 0;
  for (const [path, key] of keys) {
    const row = manifest.get(key);
    if (!row) {
      if (!named.delete(path)) throw Error(`missing coverage ${path}`);
      continue;
    }
    const paths = recordSources(path, JSON.parse(inflateRawSync(row.record)), decoded, blobs);
    for (const source of paths) if (sources.has(source)) covered.add(source);
    parts += paths.length;
  }
  if (named.size) throw Error(`${named.size} records named as lost are there`);
  if (!lost.length && covered.size !== sources.size) throw Error("missing coverage sources");
  return {
    manifests: keys.length - lost.length,
    parts,
    ...(lost.length && { lostCoverage: lost.length }),
  };
}
/** The sources one test file's record names, each checked against the bytes there now. */
function recordSources(path, m, decoded, blobs) {
  if (m.v !== 1 || !m.parts?.length || m.parts.length % 2 || m.unreadAt.length)
    throw Error(`incomplete coverage ${path}`);
  let at = 0,
    id = 0;
  const paths = [];
  for (let i = 0; i < m.parts.length; i += 2) {
    at += m.parts[i];
    id += m.parts[i + 1];
    const source = decoded(id);
    if (
      source.path !== m.unread[at] ||
      !blobs.has(source.path) ||
      blobs.get(source.path) !== source.blob
    )
      throw Error(`stale coverage ${source.path}`);
    paths.push(source.path);
  }
  const own = path.replace("test/", "src/").replace(".test.ts", ".ts");
  if (!paths.includes(own) || !paths.includes("src/core.ts"))
    throw Error(`missing source in ${path}`);
  return paths;
}
function libPaths(root) {
  const lib = join(root, "lib");
  if (!statSync(lib, { throwIfNoEntry: false })) return [];
  return readdirSync(lib, { recursive: true, withFileTypes: true })
    .filter((entry) => entry.isFile())
    .map((entry) => relative(root, join(entry.parentPath, entry.name)));
}
function decodePart(row, id) {
  if (!row) throw Error(`missing coverage part ${id}`);
  const text = inflateRawSync(row.part, { finishFlush: constants.Z_SYNC_FLUSH }).toString();
  if (sha(`4\n${text}`) !== row.hash) throw Error(`invalid coverage hash ${id}`);
  return JSON.parse(text);
}
export function lintRows(db, wt) {
  return db
    .prepare(`SELECT c.path,s.judged_blob blob,s.judged_revision revision,r.outcome,r.findings FROM states s
 JOIN checks c ON c.id=s.check_id JOIN results r ON r.check_id=c.id AND r.key=s.judged_key
 WHERE s.worktree_id=? AND c.tool='oxlint' AND r.tool_version='1.90.0' AND s.stale=0
 AND s.outcome=r.outcome AND s.judged_outcome=r.outcome`)
    .all(wt);
}
function lintProof(db, wt, sources, revision) {
  return lintRows(db, wt).filter(
    (r) =>
      r.outcome === "pass" &&
      Number.isSafeInteger(r.revision) &&
      r.revision <= revision &&
      sources.get(r.path) === r.blob,
  ).length;
}
