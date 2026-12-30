// The real Squeal beside plain Vitest and a fresh store, on random projects with new files.
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { cpSync, existsSync, lstatSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join, posix } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { chance, content, EXTS, make, NAMES, pick, somePath } from "./gen.ts";

const cli = process.env.SQUEAL as string;
const end = Date.now() + Number(process.env.FUZZ_SECONDS) * 1000;
const home = realpathSync(mkdtempSync(join(process.env.RUNNER_TEMP as string, "e-")));
const env = { HOME: home, XDG_RUNTIME_DIR: home, TMPDIR: home, PATH: process.env.PATH, GIT_NO_REPLACE_OBJECTS: "1" };
const say = (o: unknown) => console.log(`E2E ${JSON.stringify(o)}`);
const run = (cwd: string, cmd: string, ...args: string[]) => spawnSync(cmd, args, { cwd, env, encoding: "utf8", timeout: 120_000 });
const git = (cwd: string, ...args: string[]) => { const p = run(cwd, "git", "-c", "user.name=T", "-c", "user.email=t@example.org", ...args); if (p.status !== 0) throw new Error(p.stderr); };
type Row = { path: string; key: string | null; paths: string; outcome: string };
/** Each test file at its key, and whether it failed. */
const states = (root: string): Row[] => {
  const p = run(root, cli, "run", "--all", "--wait", "90000");
  const db = new DatabaseSync(join(root, ".git/squeal/store.sqlite"), { readOnly: true });
  const id = createHash("sha256").update(root).digest("hex").slice(0, 16);
  const rows = db.prepare("SELECT k.path path, k.key key, t.closure_paths paths FROM test_file_keys k LEFT JOIN test_files t USING(project,path) WHERE k.worktree_id=? ORDER BY 1").all(id) as Row[];
  const failed = db.prepare("SELECT c.test_path path, s.outcome o, s.validity v FROM known_states s JOIN checks c ON s.check_id=c.id WHERE s.worktree_id=?").all(id) as { path: string; o: string; v: string }[];
  db.close();
  if (p.status !== 0 && p.status !== 1) say({ odd: p.status, out: p.stdout.slice(-300), err: p.stderr.slice(-300) });
  return rows.map((r) => { const of = failed.filter((f) => f.path === r.path); return { ...r, outcome: of.some((f) => f.v !== "current") ? "unknown" : of.some((f) => f.o === "fail") ? "fail" : of.length > 0 ? "pass" : "none" }; });
};
const plain = (root: string): Map<string, string> => {
  const out = join(home, "plain.json");
  rmSync(out, { force: true });
  run(root, "node", "node_modules/vitest/vitest.mjs", "run", "--reporter=json", `--outputFile=${out}`);
  const all = JSON.parse(readFileSync(out, "utf8")).testResults as { name: string; status: string }[];
  return new Map(all.map((r) => [posix.relative(root, r.name), r.status === "passed" ? "pass" : "fail"]));
};
const sum = { projects: 0, steps: 0, compared: 0, passes: 0, fails: 0, WRONG_PASS: 0, wrongFail: 0, unknown: 0, otherKeys: 0, missing: 0, edited: 0, keysCompared: 0, threw: 0 };
let shown = 0;
while (Date.now() < end) {
  const root = join(home, `p${sum.projects}`);
  mkdirSync(root);
  try {
    const put = make(root);
    put(".gitignore", "node_modules\n");
    put("package-lock.json", '{"lockfileVersion":3}');
    put("squeal.config.json", JSON.stringify({ coverage: { enabled: false }, lint: { enabled: false }, complexity: { enabled: false } }));
    git(root, "init", "-q"); git(root, "add", "."); git(root, "commit", "-qm", "x");
    let rows = states(root);
    sum.projects++;
    for (let step = 0; step < 6 && Date.now() < end; step++) {
      const added: string[] = [];
      for (let n = pick([1, 1, 2, 3]); n > 0; n--) {
        let p = somePath();
        const all = (JSON.parse(pick(rows)?.paths ?? "[]") as string[]).filter((x) => !/^(t|__snap)/.test(x) && !x.endsWith("package.json"));
        if (all.length > 0 && chance(0.7)) {
          const near = pick(all);
          p = chance(0.5) ? near : chance(0.6) ? near.replace(/(\.[a-z]+)?$/, pick(EXTS)) : `${near.replace(/\.[a-z]+$/, "")}/${pick(NAMES)}.ts`;
        }
        const at = join(root, p);
        try { if (lstatSync(at, { throwIfNoEntry: false }) === undefined) { mkdirSync(dirname(at), { recursive: true }); writeFileSync(at, content(p)); added.push(p); } } catch {}
      }
      if (added.length === 0) continue;
      sum.steps++;
      rows = states(root);
      // An edit shows whether the new file is in the lists: a test without it keeps its pass.
      const broken = added.filter((p) => /\.[cm]?[jt]sx?$/.test(p));
      if (broken.length > 0 && chance(0.7)) { const p = pick(broken); writeFileSync(join(root, p), `${readFileSync(join(root, p), "utf8")}\nthrow new Error("broken");\n`); rows = states(root); sum.edited++; }
      const right = plain(root);
      for (const r of rows) {
        sum.compared++;
        const is = right.get(r.path);
        if (r.outcome === "pass") sum.passes++;
        if (r.outcome === "fail") sum.fails++;
        if (r.outcome === "unknown" || r.outcome === "none") sum.unknown++;
        else if (is !== r.outcome) {
          if (r.outcome === "pass") sum.WRONG_PASS++; else sum.wrongFail++;
          if (shown++ < 5) say({ test: r.path, squeal: r.outcome, plain: is, added, source: readFileSync(join(root, r.path), "utf8").slice(0, 500) });
        }
      }
    }
    // The same files, a new store.
    const other = join(home, `p${sum.projects}-fresh`);
    run(root, cli, "stop");
    cpSync(root, other, { recursive: true, verbatimSymlinks: true, filter: (p) => !p.startsWith(join(root, ".git/squeal")) });
    const fresh = new Map(states(other).map((r) => [r.path, r]));
    for (const r of rows) {
      sum.keysCompared++;
      const f = fresh.get(r.path);
      const own = r.paths, new_ = f?.paths;
      if (own !== new_) {
        sum.otherKeys++;
        const lacks = (JSON.parse(new_ ?? "[]") as string[]).filter((x) => !(JSON.parse(own ?? "[]") as string[]).includes(x));
        if (lacks.length > 0) sum.missing++;
        if (lacks.length > 0 && shown++ < 5) { const [a, b] = [JSON.parse(own ?? "[]"), JSON.parse(new_ ?? "[]")] as string[][]; say({ test: r.path, only: a?.filter((x) => !b?.includes(x)).slice(0, 8), fresh: b?.filter((x) => !a?.includes(x)).slice(0, 8) }); }
      }
    }
    run(other, cli, "stop");
    rmSync(other, { recursive: true, force: true });
  } catch (e) { if (sum.threw++ < 3) say({ threw: String((e as Error).stack).slice(0, 600) }); }
  run(root, cli, "stop");
  rmSync(root, { recursive: true, force: true });
}
say(sum);
