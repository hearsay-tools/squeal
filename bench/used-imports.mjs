// The CI imports used-store.mjs gives a store: each export read, the further ids of its
// second environments, and each made worktree's own keys of the newest ones.
import { insertRows, sha } from "./used-rows.mjs";

/** Share of the project's files an import holds. */
const IMPORTED = 0.82;
/** Imports each worktree keeps its own keys of (transfer-rekeys.ts, REKEYED_IMPORTS). */
const REKEYED = 4;

/** The import tables, which only a first import makes (store/imports.ts, transfer-*.ts). */
export const IMPORT_TABLES = {
  imports: `CREATE TABLE imports (
  id TEXT PRIMARY KEY,
  header TEXT NOT NULL,
  file_hash TEXT NOT NULL,
  imported_at INTEGER NOT NULL
) STRICT, WITHOUT ROWID`,
  ...Object.fromEntries(
    ["import_files", "import_exported_files"].map((name) => [
      name,
      `CREATE TABLE ${name} (
  import_id TEXT NOT NULL,
  project TEXT NOT NULL,
  path TEXT NOT NULL,
  key TEXT NOT NULL,
  environment TEXT NOT NULL,
  closure TEXT NOT NULL,
  observed TEXT NOT NULL,
  PRIMARY KEY (import_id, project, path)
) STRICT, WITHOUT ROWID`,
    ]),
  ),
  import_identities: `CREATE TABLE import_identities (
  id TEXT PRIMARY KEY,
  import_id TEXT NOT NULL,
  slot INTEGER NOT NULL,
  UNIQUE (import_id, slot)
) STRICT, WITHOUT ROWID`,
  import_rekeys: `CREATE TABLE import_rekeys (
  worktree_id TEXT NOT NULL,
  import_id TEXT NOT NULL,
  project TEXT NOT NULL,
  path TEXT NOT NULL,
  list TEXT NOT NULL,
  key TEXT,
  environment TEXT,
  closure TEXT,
  observed TEXT,
  refused TEXT,
  PRIMARY KEY (worktree_id, import_id, project, path)
) STRICT, WITHOUT ROWID`,
};

/** The imports, sorted by id so the WITHOUT ROWID tables load in order. */
export function planImports(p) {
  const imports = Array.from({ length: p.scale.imports }, (_, n) => {
    const generation = Math.floor((n * p.scale.generations) / p.scale.imports);
    return {
      n,
      generation,
      id: p.id("import", n).slice(0, 16),
      imported_at: p.at(generation) + 60_000 + n,
      commit: p.id("commit", n).slice(0, 40),
    };
  });
  const identities = Array.from({ length: p.scale.identities }, (_, k) => {
    const owner = imports[k % imports.length];
    const slot = Math.floor(k / imports.length) + 1;
    return {
      id: sha(`${owner.id}\nidentity ${slot}`).slice(0, 16),
      import_id: owner.id,
      slot,
      owner,
    };
  });
  return { imports, identities };
}
const byId = (a, b) => (a.id < b.id ? -1 : 1);

export function addImports(db, p) {
  const have = new Set(
    db
      .prepare("SELECT name FROM sqlite_schema WHERE type='table'")
      .all()
      .map((t) => t.name),
  );
  for (const [name, sql] of Object.entries(IMPORT_TABLES)) if (!have.has(name)) db.exec(sql);
  const environment = db.prepare("SELECT * FROM environments LIMIT 1").get();
  const descriptor = { ...JSON.parse(environment.descriptor), ci: true };
  const ciEnvironment = p.id("ci environment");
  insertRows(db, "environments", [
    { hash: ciEnvironment, descriptor: JSON.stringify(descriptor), recorded_at: p.at(0) },
  ]);
  const row = (x, id) => ({
    id,
    header: JSON.stringify({
      squealVersion: "0.1.700",
      keyFormat: descriptor.keyFormat,
      commit: x.commit,
      dirty: false,
      createdAt: x.imported_at - 60_000,
      source: {
        kind: "github",
        repository: "example-org/example-app",
        runId: String(9_000_000_000 + x.n),
        ref: "refs/heads/main",
        event: "push",
        sha: x.commit,
      },
    }),
    file_hash: p.id("export", x.n),
    imported_at: x.imported_at,
  });
  insertRows(
    db,
    "imports",
    [...p.imports.map((x) => row(x, x.id)), ...p.identities.map((d) => row(d.owner, d.id))].sort(
      byId,
    ),
  );
  insertRows(
    db,
    "import_identities",
    p.identities.map(({ id, import_id, slot }) => ({ id, import_id, slot })),
  );
  const files = Math.max(1, Math.round(p.files.length * IMPORTED));
  const insert = (table) =>
    db.prepare(`INSERT INTO ${table} (import_id, project, path, key, environment, closure, observed)
      SELECT ?, f.project, f.path, k.key, '${ciEnvironment}', f.closure, f.observed
      FROM temp.made_files f JOIN temp.made_keys k ON k.g=? AND k.i=f.i WHERE f.i < ? ORDER BY f.project, f.path`);
  const own = insert("import_files");
  const exported = insert("import_exported_files");
  // An identity holds the files that came out at another key here: the next generation's.
  const some = Math.max(1, Math.round(p.files.length * p.scale.identityFiles));
  for (const x of [...p.imports, ...p.identities].sort(byId)) {
    if (x.owner) own.run(x.id, (x.owner.generation + 1) % p.scale.generations, some);
    else own.run(x.id, x.generation, files);
  }
  for (const x of [...p.imports].sort(byId)) exported.run(x.id, x.generation, files);
  addRekeys(db, p, files, ciEnvironment);
}

/** Each worktree's own keys of the last imports it read; one file in 50 was refused. */
function addRekeys(db, p, files, environment) {
  const insert = db.prepare(`INSERT INTO import_rekeys (worktree_id, import_id, project, path, list,
      key, environment, closure, observed, refused)
    SELECT ?, ?, f.project, f.path, f.observed, iif(f.i % 50=0, NULL, k.key),
      iif(f.i % 50=0, NULL, '${environment}'), iif(f.i % 50=0, NULL, f.closure),
      iif(f.i % 50=0, NULL, f.observed), iif(f.i % 50=0, 'list', NULL)
    FROM temp.made_files f JOIN temp.made_keys k ON k.g=? AND k.i=f.i WHERE f.i < ? ORDER BY f.project, f.path`);
  for (const w of [...p.worktrees].sort(byId)) {
    const newest = p.imports.filter((x) => x.generation <= w.generation).slice(-REKEYED);
    for (const x of newest.sort(byId))
      insert.run(w.id, x.id, x.generation, Math.min(files, w.files));
  }
}
