import { createHash } from "node:crypto";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { deflateRawSync } from "node:zlib";
import { expect, it } from "vitest";

const { evidence, checkEvidence, visibility, blob, idOf } = await import(
  "../../bench/evidence.mjs" as string
);
const schema = readFileSync(
  join(import.meta.dirname, "../contracts/store/schema.sql"),
  "utf8",
).split(/^-- database: .*$/m);
const test = "test/m0.test.ts";
function fixture(dir: string, root: string, wt: string) {
  const dbs = ["store", "code", "lint"].map((name, i) => {
    const db = new DatabaseSync(join(dir, `${name}.sqlite`));
    db.exec(schema[i + 1] ?? "");
    return db;
  });
  const [main, code, lint] = dbs;
  if (!main || !code || !lint) throw Error("missing schema");
  main
    .prepare("insert into worktrees(id,root,common_dir,is_main,registered_at) values(?,?,?,1,0)")
    .run(wt, root, dir);
  main.exec(`insert into test_file_keys values('${wt}','app','${test}','k',0,null);
    insert into runs values('r','${wt}',0,'[]',null,'log',1,2,'done');`);
  for (const [i, kind] of ["file", "test"].entries())
    main.exec(`
    insert into checks(id,kind,project,test_path,full_name,templated,first_seen_at) values(${i},'${kind}','app','${test}','case',0,1);
    insert into known_states(worktree_id, check_id, outcome, validity, observed_at,origin_kind) values('${wt}',${i},'pass','current',0,'own');
    insert into results(check_id,key,outcome,duration_ms,worktree_id,revision,dirty,run_id,recorded_at,last_used_at) values(${i},'k','pass',2,'${wt}',0,0,'r',2,2);
  `);
  const paths = ["src/core.ts", "src/m0.ts", test];
  for (const [i, path] of paths.entries()) {
    const content = Buffer.from(path);
    writeFileSync(join(root, path), content);
    const b = blob(content);
    code.exec(`insert into files values('${wt}','${path}','${b}','typescript',6,10,0,0);
      insert into counts values('${b}','typescript',6,'[{"qualifiedName":"f","occurrence":0}]','[]',1);
      insert into checks values(${i},'${path}','f',0);`);
    for (const measure of ["complexity", "crap", "uncovered"])
      code.exec(
        `insert into states values('${wt}',${i},'${measure}','pass',1,1,1,'${b}',1,null,null)`,
      );
    const source = JSON.stringify({ path, blob: b, lines: "AA==", covered: "AA==", functions: [] });
    code
      .prepare("insert into coverage_parts values(?,?,?,1)")
      .run(
        i + 1,
        createHash("sha256").update(`4\n${source}`).digest("hex"),
        deflateRawSync(source),
      );
    if (path !== test)
      lint.exec(`insert into checks values(${i},'${path}','oxlint');
      insert into states values('${wt}',${i},'pass','k','pass',null,'${b}',0,0,null,1);
      insert into results values(${i},'k','pass','[]',null,'1.90.0',1,1)`);
  }
  code
    .prepare("insert into coverage values('k',4,?,1)")
    .run(
      deflateRawSync(
        JSON.stringify({ v: 1, unread: paths, unreadAt: [], parts: [0, 1, 1, 1, 1, 1] }),
      ),
    );
  return { main, code, lint };
}
it("checks real D5 tables including test-file coverage parts, changed bytes and stale state", () => {
  const dir = mkdtempSync(join(tmpdir(), "bench-db-"));
  const root = join(dir, "root");
  for (const d of ["src", "test"]) mkdirSync(join(root, d), { recursive: true });
  const { main, code, lint } = fixture(dir, root, idOf(root));
  const cell = { files: 1, cases: 1, backend: "ts", clone: idOf(dir), profile: "oxlint" };
  const check = () => checkEvidence(evidence(dir, root, cell, 0), cell);
  try {
    expect(visibility(dir, [root])).toMatchObject([{ inventory: 1, current: 1 }]);
    expect(check()).toEqual([]);
    lint.exec("update states set stale=1");
    expect(check().join()).toContain("lint");
    code.exec("delete from coverage_parts where id=2");
    expect(check).toThrow(/missing coverage part/);
    main.exec("update known_states set validity='stale'");
    expect(check).toThrow(/stale/);
  } finally {
    for (const db of [main, code, lint]) db.close();
    rmSync(dir, { recursive: true, force: true });
  }
});

it("lets only a used-store TS leg miss exactly the records its daemon named", () => {
  const dir = mkdtempSync(join(tmpdir(), "bench-db-"));
  const root = join(dir, "root");
  for (const d of ["src", "test"]) mkdirSync(join(root, d), { recursive: true });
  const { main, code, lint } = fixture(dir, root, idOf(root));
  const wt = idOf(root);
  const base = {
    files: 1,
    cases: 1,
    backend: "ts",
    clone: idOf(dir),
    profile: "default",
    used: {},
  };
  const check = (over: object) => {
    const cell = { ...base, ...over };
    return checkEvidence(evidence(dir, root, cell, 0), cell);
  };
  const named = { lostCoverage: { [wt]: [test] } };
  try {
    expect(check({})).toEqual([]);
    // Named as lost, but there.
    expect(() => check(named)).toThrow("1 records named as lost are there");
    code.exec("delete from coverage; delete from states where measure<>'complexity'");
    // The fixture's one record is the only one, so the parts are gone with it.
    expect(evidence(dir, root, { ...base, ...named }, 0)).toMatchObject({
      manifests: 0,
      lostCoverage: 1,
    });
    expect(check(named)).toEqual(["missing coverage parts"]);
    expect(() => check({})).toThrow(`missing coverage ${test}`);
    expect(() => check({ lostCoverage: { [wt]: ["test/m1.test.ts"] } })).toThrow(
      "missing coverage",
    );
    expect(() => check({ ...named, used: undefined })).toThrow("missing coverage");
  } finally {
    for (const db of [main, code, lint]) db.close();
    rmSync(dir, { recursive: true, force: true });
  }
});

const { offlineImpact } = await import("../../bench/paired-cell.mjs" as string);
it.each(["ts", "rust"])(
  "times %s impact only on independent copies after shutdown",
  async (backend) => {
    const work = mkdtempSync(join(tmpdir(), "bench-closed-"));
    const root = join(work, "wt0");
    const common = join(root, ".git");
    const normal = join(common, "squeal");
    const dir = normal;
    for (const d of [dir, join(root, "src"), join(root, "test")]) mkdirSync(d, { recursive: true });
    const { main, code, lint } = fixture(dir, root, idOf(root));
    main.prepare("UPDATE worktrees SET common_dir=?").run(common);
    for (const db of [main, code, lint]) db.close();
    const cell = {
      closed: false,
      files: 1,
      cases: 1,
      clone: idOf(common),
      profile: "oxlint",
      phases: {},
      errors: [],
    };
    const o = { backend, "squeal-bin": "/release/squeal", plugin: "/plugin", out: work };
    const ctx = { cell, o, roots: [root], scope: { common }, dir, work, env: {} };
    const invoke = async (cmd: string, args: string[], opts: { cwd: string }) => {
      expect(cmd).toBe(backend === "ts" ? "/plugin/bin/squeal" : "/release/squeal");
      expect(args).toEqual(["impact", "--json"]);
      expect(opts.cwd).toBe(root);
      for (const name of ["store", "code", "lint"]) {
        const copy = join(normal, `${name}.sqlite`);
        const original = join(work, "closed", `${name}.sqlite`);
        const bytes = readFileSync(original);
        expect(readFileSync(copy).equals(bytes)).toBe(true);
        writeFileSync(copy, "changed");
        expect(readFileSync(original).equals(bytes)).toBe(true);
      }
      const report = {
        suite: { testFiles: 1 },
        files: [{}],
        testFiles: [{}],
        coverage: "on",
        coverageSource: "current",
      };
      return { code: 0, ms: 12, stdout: JSON.stringify(report) };
    };
    try {
      await expect(offlineImpact(ctx, [0], invoke)).rejects.toThrow(/not closed/);
      cell.closed = true;
      await offlineImpact(ctx, [0], invoke);
      expect(cell.phases).toMatchObject({ impact: { ms: 12, files: 1 } });
      expect(cell.errors).toEqual([]);
    } finally {
      rmSync(work, { recursive: true, force: true });
    }
  },
);
