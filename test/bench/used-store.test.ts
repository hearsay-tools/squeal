import { createHash } from "node:crypto";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { deflateRawSync } from "node:zlib";
import { afterEach, expect, it } from "vitest";

const { useStore, markPruned, SCALES } = await import("../../bench/used-store.mjs" as string);
const { IMPORT_TABLES } = await import("../../bench/used-imports.mjs" as string);
const { ODD_NAMES, usedTest } = await import("../../bench/used-project.mjs" as string);
const { idOf } = await import("../../bench/evidence.mjs" as string);
const contract = readFileSync(join(import.meta.dirname, "../contracts/store/schema.sql"), "utf8");
const schema = contract.split(/^-- database: .*$/m);
const ROOT = "/work/leg/wt0";
const NOW = Date.UTC(2026, 11, 23);
const FILES = 4;
const dirs: string[] = [];
afterEach(() => {
  for (const dir of dirs.splice(0)) rmSync(dir, { recursive: true, force: true });
});

/** What one real run of a tiny project leaves: 4 test files of 2 cases in one worktree. */
function realStore() {
  const dir = mkdtempSync(join(tmpdir(), "bench-used-"));
  dirs.push(dir);
  const wt = idOf(ROOT);
  const main = new DatabaseSync(join(dir, "store.sqlite"));
  // A store that never read an import has no import tables yet.
  main.exec((schema[1] ?? "").replace(/CREATE TABLE import_?[a-z_]* \([^;]*;/g, ""));
  main.exec(`insert into worktrees(id,root,common_dir,is_main,registered_at)
      values('${wt}','${ROOT}','${ROOT}/.git',1,1);
    insert into environments values('env','{"keyFormat":"9"}',1);
    insert into worktree_environment_hashes values('${wt}','','env',1);
    insert into runs values('r','${wt}',0,'[]',null,'log',1,2,'completed');
    insert into meta values('observed.','["a.json"]'),
      ('runners:${wt}','["vitest"]'),('daemon-token:${wt}','t');`);
  const code = new DatabaseSync(join(dir, "code.sqlite"));
  code.exec(schema[2] ?? "");
  for (let i = 0; i < FILES; i++) {
    const path = `test/m${i}.test.ts`;
    main.exec(`insert into test_file_keys values('${wt}','','${path}','k${i}',0,null);
      insert into file_hashes values('${wt}','${path}',1.5,1.5,9,${i},'h${i}');
      insert into test_file_imports values('','${path}','k${i}','env',x'00',2);`);
    for (const [k, kind] of ["file", "test", "test"].entries()) {
      const id = i * 3 + k + 1;
      main.exec(`insert into checks(id,kind,project,test_path,full_name,templated,first_seen_at)
          values(${id},'${kind}','','${path}','case ${k}',0,1);
        insert into known_states(worktree_id,check_id,outcome,validity,observed_at,origin_kind)
          values('${wt}',${id},'pass','current',0,'own');
        insert into results(check_id,key,outcome,duration_ms,worktree_id,revision,dirty,run_id,
          recorded_at,last_used_at) values(${id},'k${i}','pass',2,'${wt}',0,0,'r',2,2);`);
    }
    const source = JSON.stringify({ path: `src/m${i}.ts`, blob: `b${i}`, functions: [] });
    code.exec(`insert into files values('${wt}','src/m${i}.ts','b${i}','typescript',6,10,0,0);
      insert into checks values(${i},'src/m${i}.ts','f',0);
      insert into states values('${wt}',${i},'crap','pass',1,1,1,'b${i}',1,null,null);`);
    code
      .prepare("insert into coverage_parts values(?,?,?,1)")
      .run(
        i + 1,
        createHash("sha256").update(`4\n${source}`).digest("hex"),
        deflateRawSync(source),
      );
    code.prepare("insert into coverage values(?,4,x'00',1)").run(`k${i}`);
  }
  // Last: a trigger gives the marker a random value on each change of a state.
  main.exec(`insert or replace into meta values('states-marker.${wt}','m')`);
  for (const db of [main, code]) {
    db.exec("PRAGMA journal_mode=WAL");
    db.close();
  }
  return { dir, wt };
}
function open<T>(dir: string, name: string, use: (db: DatabaseSync) => T): T {
  const db = new DatabaseSync(join(dir, `${name}.sqlite`), { readOnly: true });
  try {
    return use(db);
  } finally {
    db.close();
  }
}
/** Every row of a store and its schema, in a stable order. */
function dump(dir: string, name: string) {
  return open(dir, name, (db) => {
    const tables = db
      .prepare("SELECT name FROM sqlite_schema WHERE type='table' ORDER BY name")
      .all()
      .map((t) => String(t.name));
    const parts = tables.map((t) =>
      db
        .prepare(`SELECT * FROM "${t}"`)
        .all()
        .map((row) =>
          JSON.stringify(row, (_, v) =>
            v instanceof Uint8Array ? Buffer.from(v).toString("hex") : v,
          ),
        )
        .sort(),
    );
    const objects = db.prepare("SELECT type, name, sql FROM sqlite_schema ORDER BY 1, 2").all();
    return { tables: Object.fromEntries(tables.map((t, i) => [t, parts[i] ?? []])), objects };
  });
}
const counts = (dir: string, name: string) =>
  Object.fromEntries(
    Object.entries(dump(dir, name).tables).map(([table, rows]) => [table, rows.length]),
  );

it("makes the import tables as the product does", () => {
  const normal = (sql: string) => sql.replace(/\s+/g, " ").trim();
  for (const [name, sql] of Object.entries(IMPORT_TABLES)) {
    const product = new RegExp(`CREATE TABLE ${name} \\([^;]*;`).exec(contract)?.[0] ?? "";
    expect(normal(`${sql};`)).toBe(normal(product));
  }
});

it("adds worktrees, results and imports of the asked shape and keeps every constraint", () => {
  const { dir } = realStore();
  const { small } = SCALES;
  useStore(dir, ROOT, { scale: "small", now: NOW });
  const main = counts(dir, "store");
  const checks = FILES * 3;
  expect(main).toMatchObject({
    worktrees: 1 + small.worktrees,
    results: checks * (1 + small.generations),
    test_file_imports: FILES * (1 + small.generations),
    imports: small.imports + small.identities,
    import_identities: small.identities,
    import_exported_files: small.imports * 3,
    import_files: small.imports * 3 + small.identities,
  });
  // The oldest made worktree had two thirds of the files, the newest all of them.
  expect(main.known_states).toBe(checks + (3 + 3 + 4) * 3);
  expect(main.test_file_keys).toBe(FILES + 3 + 3 + 4);
  expect(main.import_rekeys).toBeGreaterThan(small.worktrees);
  expect(counts(dir, "code")).toMatchObject({
    coverage: FILES * (1 + small.generations),
    coverage_parts: FILES + small.parts,
  });
  for (const name of ["store", "code"])
    open(dir, name, (db) => {
      expect(db.prepare("PRAGMA integrity_check").all()).toEqual([{ integrity_check: "ok" }]);
      expect(db.prepare("PRAGMA foreign_key_check").all()).toEqual([]);
      expect(db.prepare("PRAGMA journal_mode").get()).toEqual({ journal_mode: "wal" });
    });
});

it("never changes a real row, an index or a trigger", () => {
  const { dir } = realStore();
  const before = { store: dump(dir, "store"), code: dump(dir, "code") };
  useStore(dir, ROOT, { scale: "small", now: NOW });
  for (const name of ["store", "code"] as const) {
    const after = dump(dir, name);
    for (const [table, rows] of Object.entries(before[name].tables)) {
      const now = new Set(after.tables[table]);
      // The counter behind state_born's ids moves with each added row.
      if (table !== "sqlite_sequence") expect(rows.filter((row) => !now.has(row))).toEqual([]);
    }
    const sql = new Set(after.objects.map((o) => JSON.stringify(o)));
    expect(before[name].objects.filter((o) => !sql.has(JSON.stringify(o)))).toEqual([]);
  }
});

it("makes the same rows from the same seed, time and store, and others from another seed", () => {
  const made = (seed: number) => {
    const { dir } = realStore();
    useStore(dir, ROOT, { scale: "small", seed, now: NOW });
    return ["store", "code"].flatMap((name) =>
      Object.entries(dump(dir, name).tables).map(([table, rows]) => [table, rows]),
    );
  };
  const first = made(1);
  const again = made(1);
  // By table, so a difference names one instead of printing a store.
  for (const [i, [table, rows]] of first.entries())
    expect(again[i]?.[1], String(table)).toEqual(rows);
  expect(made(2)).not.toEqual(first);
  // Three stores: 5.9 s on a slow CI machine.
}, 30_000);

it("records odd names and only invented worktrees whose folders are gone", () => {
  const { dir, wt } = realStore();
  useStore(dir, ROOT, { scale: "small", now: NOW });
  open(dir, "store", (db) => {
    const paths = db
      .prepare("SELECT DISTINCT path FROM file_hashes WHERE worktree_id<>?")
      .all(wt)
      .map((r) => r.path);
    expect(paths).toEqual(
      expect.arrayContaining(["C:\\Users\\someone\\x", "lib/nested/.git/HEAD"]),
    );
    const roots = db.prepare("SELECT id, root FROM worktrees WHERE id<>?").all(wt);
    for (const { id, root } of roots) {
      expect(root).toMatch(/^\/srv\/example\/worktrees\/branch-\d{3}$/);
      expect(id).toBe(idOf(root));
    }
    const copied = db.prepare("SELECT key FROM meta WHERE key LIKE 'daemon-token:%'").all();
    expect(copied).toEqual([{ key: `daemon-token:${wt}` }]);
  });
});

it("leaves the odd names out when asked, and nothing else", () => {
  const rows = (oddNames: boolean) => {
    const { dir } = realStore();
    useStore(dir, ROOT, { scale: "small", now: NOW, oddNames });
    return dump(dir, "store").tables;
  };
  const [odd, plain] = [rows(true), rows(false)];
  const names = [...ODD_NAMES].map((name: string) => JSON.stringify(name));
  const isOdd = (row: string) => names.some((name) => row.includes(name));
  expect(odd.file_hashes?.filter(isOdd)).toHaveLength(ODD_NAMES.length);
  for (const [table, all] of Object.entries(odd))
    expect(plain[table], table).toEqual(all.filter((row) => !isOdd(row)));
  expect(usedTest(3, 17, () => 0)).toContain("someone");
  expect(usedTest(3, 17, () => 0, false)).not.toMatch(/someone|existsSync|\.git/);
  expect(usedTest(4, 17, () => 0, false)).toBe(usedTest(4, 17, () => 0));
});

it("marks the store as pruned at the leg's start and refuses a store without a run", () => {
  const { dir } = realStore();
  markPruned(dir, NOW);
  open(dir, "store", (db) =>
    expect(db.prepare("SELECT value FROM meta WHERE key='prune:last-at'").get()).toEqual({
      value: String(NOW),
    }),
  );
  expect(() => useStore(dir, "/work/leg/other", { scale: "small", now: NOW })).toThrow(
    "no test files in the store",
  );
  expect(() => useStore(dir, ROOT, { scale: "huge" })).toThrow("no scale huge");
});
