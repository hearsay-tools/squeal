// Throwaway (032-1082): is an old pass still called current after a change that repoints an import?
// node check.mjs <case> <rounds> <beta dir> <stable dir> <template> <out>
import { spawnSync } from "node:child_process";
import { appendFileSync, existsSync, mkdirSync, readlinkSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { idOf, read } from "../../bench/evidence.mjs";

const [kind, rounds, beta, stable, template, out] = process.argv.slice(2);
mkdirSync(out, { recursive: true });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const T = (s) => `import { expect, it } from "vitest";\nimport { which } from "${s}";\nit("reads", () => expect(which).toBe("a"));\n`;
const W = (s) => `export const which = "${s}";\n`;
const put = (root, p, text) => { mkdirSync(dirname(join(root, p)), { recursive: true }); writeFileSync(join(root, p), text); };
const link = (root, to, at) => { mkdirSync(dirname(join(root, at)), { recursive: true }); rmSync(join(root, at), { force: true }); symlinkSync(to, join(root, at)); };
const lib = (name, file) => JSON.stringify({ name, version: "1.0.0", type: "module", exports: file });
const cases = {
  "source-link": {
    files: { "test/p.test.ts": T("../src/x"), "real/a.ts": W("a"), "real/b.ts": W("b") },
    before: (r) => link(r, "../real/a.ts", "src/x.ts"), change: (r) => link(r, "../real/b.ts", "src/x.ts"), named: "src/x.ts",
  },
  "folder-link": {
    files: { "test/p.test.ts": T("../src/x"), "one/x.ts": W("a"), "two/x.ts": W("b") },
    before: (r) => link(r, "one", "src"), change: (r) => link(r, "two", "src"), named: "src",
  },
  "workspace-link": {
    files: { "test/p.test.ts": T("lib"), "packages/lib/package.json": lib("lib", "./a.ts"), "packages/lib/a.ts": W("a"), "packages/new/package.json": lib("lib", "./a.ts"), "packages/new/a.ts": W("b") },
    before: (r) => link(r, "../packages/lib", "node_modules/lib"), change: (r) => link(r, "../packages/new", "node_modules/lib"),
  },
  "nearer-package": {
    files: { "test/p.test.ts": T("@s/lib"), "packages/lib/package.json": lib("@s/lib", "./a.ts"), "packages/lib/a.ts": W("a") },
    before: (r) => link(r, "../../packages/lib", "node_modules/@s/lib"),
    change: (r) => { put(r, "test/node_modules/@s/lib/package.json", lib("@s/lib", "./a.js")); put(r, "test/node_modules/@s/lib/a.js", W("b")); },
  },
  "public-file": {
    files: { "test/p.test.ts": T("../src/x"), "src/x.ts": 'export const which = await import("/logo.svg").then(() => "b", () => "a");\n' },
    before: () => {}, change: (r) => put(r, "public/logo.svg", "<svg/>\n"), named: "public/logo.svg",
  },
};
const c = cases[kind];
const base = { PATH: `${dirname(process.execPath)}:/usr/local/bin:/usr/bin:/bin`, GIT_NO_REPLACE_OBJECTS: "1" };
const run = (cmd, args, cwd, env, may) => {
  const r = spawnSync(cmd, args, { cwd, env, encoding: "utf8", timeout: 180000, maxBuffer: 1 << 28 });
  if (r.status !== 0 && !may) throw Error(`${cmd} ${args.join(" ")}: ${r.status} ${r.error ?? ""} ${r.stdout} ${r.stderr}`);
  return r;
};
const said = (r) => ({ code: r.status, text: `${r.stdout}${r.stderr}`.trim() });
/** What the store holds for the test file itself. */
const held = (root) => {
  try {
    return read(join(root, ".git/squeal"), "store", (db) => db.prepare("SELECT c.kind, s.outcome, s.validity FROM known_states s JOIN checks c ON c.id=s.check_id WHERE s.worktree_id=? AND c.test_path='test/p.test.ts'").all(idOf(root))).map((x) => `${x.kind}:${x.outcome}:${x.validity}`).sort().join(" ");
  } catch (e) { return `error ${e.message}`; }
};
const plain = (root, env) => run(join(root, "node_modules/.bin/vitest"), ["run"], root, env, true).status;

async function round(name, i, mode) {
  const work = `/tmp/lc/${kind}-${name}-${mode}-${i}`, root = join(work, "p");
  const env = { ...base, HOME: join(work, "home"), XDG_RUNTIME_DIR: join(work, "run"), XDG_CACHE_HOME: join(work, "cache"), TMPDIR: join(work, "tmp") };
  for (const d of [env.HOME, env.XDG_RUNTIME_DIR, env.XDG_CACHE_HOME, env.TMPDIR]) mkdirSync(d, { recursive: true });
  run("cp", ["-a", template, root], work, env);
  for (const [p, text] of Object.entries(c.files)) put(root, p, text);
  c.before(root);
  run("git", ["init", "-q", "-b", "main", "."], root, env);
  run("git", ["add", "-A"], root, env);
  run("git", ["-c", "user.name=p", "-c", "user.email=p@example.test", "commit", "-qm", "base"], root, env);
  const bin = join(name === "beta" ? beta : stable, "bin/squeal");
  const status = (...paths) => said(run(bin, ["status", "--wait", "60000", ...paths], root, env, true));
  const row = { kind, side: name, round: i, mode };
  row.plainBefore = plain(root, env);
  run(bin, ["start"], root, env);
  row.run = said(run(bin, ["run", "--all", "--wait", "120000"], root, env, true));
  row.heldBefore = held(root);
  // cold: the daemon is away while the change is made.
  if (mode === "cold") { run(bin, ["stop"], root, env, true); await sleep(500); }
  c.change(root);
  if (mode === "cold") run(bin, ["start"], root, env, true);
  row.first = status("test/p.test.ts");
  row.heldFirst = held(root);
  if (c.named) row.named = status(c.named);
  await sleep(12000);
  row.later = status("test/p.test.ts");
  row.heldLater = held(root);
  row.plainAfter = plain(root, env);
  // And after a run of everything that was asked for.
  row.again = said(run(bin, ["run", "--all", "--wait", "120000"], root, env, true));
  row.heldAgain = held(root);
  const old = (h) => /file:pass:current/.test(h);
  row.valid = row.plainBefore === 0 && row.plainAfter !== 0 && old(row.heldBefore);
  row.wrong = { first: old(row.heldFirst), later: old(row.heldLater), again: old(row.heldAgain) };
  run(bin, ["stop"], root, env, true);
  appendFileSync(join(out, "rows.jsonl"), JSON.stringify(row) + "\n");
  console.log(JSON.stringify(i === 0 ? row : { kind, side: name, round: i, mode, valid: row.valid, wrong: row.wrong, heldLater: row.heldLater }));
}
for (let i = 0; i < Number(rounds); i++)
  for (const mode of ["warm", "cold"])
    for (const name of i % 2 ? ["stable", "beta"] : ["beta", "stable"]) await round(name, i, mode);
