// Row 032-1089, throwaway: a node:test file that rewrites a module it imports.
// node probe.mjs <builds> <variant> <versions in turn> <out>
import { spawnSync } from "node:child_process";
import { appendFileSync, existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { DatabaseSync } from "node:sqlite";
const [builds, variant, versions, out] = process.argv.slice(2);
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const WRITES = {
  none: "",
  same: "writeFileSync('left.mjs', 'export const n = 1;\\n');",
  other: "writeFileSync('left.mjs', `export const n = ${Math.random()};\\n`);",
  early: "writeFileSync('left.mjs', `export const n = ${Math.random()};\\n`); await new Promise((r) => setTimeout(r, 500));",
};
const busy = () => { const f = readFileSync("/proc/stat", "utf8").split("\n")[0].trim().split(/\s+/).slice(1).map(Number); return (f[0] + f[1] + f[2] + f[5] + f[6]) / 100; };
mkdirSync(out, { recursive: true });
for (const name of versions.split(",")) {
  const work = `/tmp/rp/${name}`, root = join(work, "repo"), plugin = join(builds, name, "plugin"), ran = join(work, "ran");
  const env = { HOME: join(work, "home"), PATH: `${dirname(process.execPath)}:/usr/local/bin:/usr/bin:/bin`, XDG_RUNTIME_DIR: join(work, "run"), XDG_CACHE_HOME: join(work, "cache"), TMPDIR: join(work, "tmp") };
  for (const d of [root, env.HOME, env.XDG_RUNTIME_DIR, env.XDG_CACHE_HOME, env.TMPDIR]) mkdirSync(d, { recursive: true });
  if (name !== "stable") env.SQUEAL_RUNNER_HOST = join(plugin, "dist/cli/squeal.mjs");
  const bin = name === "stable" ? join(plugin, "bin/squeal") : join(builds, name, "squeal");
  const run = (cmd, args) => { const r = spawnSync(cmd, args, { cwd: root, env, encoding: "utf8" }); return `${r.status} ${r.stdout}${r.stderr}`; };
  writeFileSync(join(root, "squeal.config.json"), JSON.stringify({ nodeTest: [{ name: "app", include: ["**/*.test.mjs"] }] }));
  writeFileSync(join(root, "package.json"), '{"name":"p","type":"module"}\n');
  writeFileSync(join(root, "left.mjs"), "export const n = 1;\n");
  writeFileSync(join(root, "calm.test.mjs"), "import test from 'node:test'; test('calm', () => {});\n");
  writeFileSync(join(root, "own.test.mjs"), `import test from 'node:test'; import { appendFileSync, writeFileSync } from 'node:fs'; import './left.mjs';\ntest('own', async () => { appendFileSync(${JSON.stringify(ran)}, '.'); ${WRITES[variant]} });\n`);
  run("git", ["init", "-q"]); run("git", ["add", "-A"]); run("git", ["-c", "user.name=p", "-c", "user.email=p@example.test", "commit", "-qm", "base"]);
  const count = () => (existsSync(ran) ? readFileSync(ran).length : 0);
  const said = [run(bin, ["start"])];
  const before = busy(), at = Date.now(), runs = [];
  said.push(run(bin, ["run", "--all", "--wait", "5000"]));
  while (Date.now() - at < 60_000) { await sleep(Math.max(0, 10_000 * (runs.length + 1) - (Date.now() - at))); runs.push(count()); }
  const cpu = +(busy() - before).toFixed(1);
  let revisions = null;
  try { revisions = new DatabaseSync(join(root, ".git/squeal/store.sqlite"), { readOnly: true }).prepare("SELECT max(number) n FROM revisions").get().n; } catch (e) { revisions = String(e); }
  const status = run(bin, ["status", "--full"]);
  run(bin, ["stop"]);
  const row = { variant, name, version: run(bin, ["--version"]).trim(), runsEach10s: runs, revisions, cpuSeconds: cpu, status: status.slice(0, 1200), said: said.map((s) => s.slice(0, 600)) };
  appendFileSync(join(out, "rows.jsonl"), `${JSON.stringify(row)}\n`);
  console.log(JSON.stringify(row, null, 1));
  await sleep(3000);
}
