// PROBE BRANCH ONLY (032-1425): how long the first answers take after a start, and how long import lists stay open.
// node cost.mjs <arm> <gen|self> <round>. $P/<arm> has the program; for self $D17_PROJECT and $D17_RESULTS.
import { execFileSync, spawnSync } from "node:child_process";
import { appendFileSync, cpSync, existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { setTimeout as wait } from "node:timers/promises";
const [arm, project, round] = process.argv.slice(2);
const { P, D17_PROJECT: source, D17_RESULTS: results } = process.env;
const dir = `${P}/w/${project}-${arm}-${round}`, home = `${dir}/h`, first = `${dir}/main`;
mkdirSync(home, { recursive: true, mode: 0o700 });
const env = { HOME: home, PATH: process.env.PATH, XDG_RUNTIME_DIR: home, TMPDIR: home, GIT_NO_REPLACE_OBJECTS: "1", NO_COLOR: "1" };
const stable = arm === "stable";
const quiet = { stdio: ["ignore", "ignore", "inherit"] };
const squeal = (args, cwd = first, timeout = 900_000) => {
  const from = performance.now();
  const [bin, before] = stable ? ["node", ["--disable-warning=ExperimentalWarning", `${P}/stable/dist/cli/squeal.mjs`]] : [`${P}/${arm}/squeal`, []];
  const r = spawnSync(bin, [...before, ...args], { cwd, env, encoding: "utf8", timeout, maxBuffer: 1 << 28 });
  return { code: r.status, text: (r.stdout + r.stderr).trim(), ms: Math.round(performance.now() - from) };
};
const git = (cwd, ...a) => execFileSync("git", ["-c", "user.name=T", "-c", "user.email=t@example.org", ...a], { cwd, ...quiet });
const packages = (cwd) => project === "self"
  ? execFileSync("pnpm", ["install", "--frozen-lockfile"], { cwd, stdio: "ignore" })
  : cwd === first ? execFileSync("pnpm", ["install"], { cwd, stdio: "ignore" }) : cpSync(`${first}/node_modules`, `${cwd}/node_modules`, { recursive: true, verbatimSymlinks: true });
const put = (path, text, cwd = first) => writeFileSync(`${cwd}/${path}`, text);
const logs = (at = `${first}/.git/squeal`) => readdirSync(at, { withFileTypes: true }).map((e) =>
  e.isDirectory() ? logs(`${at}/${e.name}`) : e.name.endsWith(".log") && e.name.startsWith("daemon") ? readFileSync(`${at}/${e.name}`, "utf8") : "").join("\n");
const said = () => logs().split("\n").sort().join("\n");
const TAKEN = /(\d+) taken over from other worktrees.*?made here in all(?:; (\d+) of those)?/g;
const confirmed = () => [...said().matchAll(/all confirmed here ([\d.]+) s after they were taken over: (\d+) the same, (\d+) not/g)];
const say = (o) => { const line = JSON.stringify({ arm, project, round, ...o }); console.log(line); appendFileSync(`${P}/rows.txt`, `${line}\n`); };
const claims = (t) => /no known failures?|each with a current|known failures 0/i.test(t);

let SRC, TEST, broken = 0;
const text = (n) => `export const version = ${n};\nexport const f = (x: number) => x + 1;\n`;
const testText = (n) => `import { expect, test } from "vitest";\nimport { f } from "../src/d17-probe.js";\n// ${n}\ntest("probe", () => expect(f(1)).toBe(2));\n`;
if (project === "self") {
  execFileSync("git", ["clone", "-q", source, first], quiet);
  git(first, "checkout", "-q", "-B", "one");
} else {
  mkdirSync(first);
  execFileSync("node", ["bench/gen-project.mjs", first, process.env.N ?? "1600", "--cases", "1"], quiet);
  git(first, "init", "-qb", "main");
}
SRC = "src/d17-probe.ts"; TEST = "test/d17-probe.test.ts";
put(SRC, text(0)); put(TEST, testText(0));
packages(first);
git(first, "add", "-A"); git(first, "commit", "-qm", "probe");
if (project === "self") { const r = squeal(["import", results]); say({ scene: "import", code: r.code, ms: r.ms, text: r.text.slice(-300) }); }
let r = squeal(["start"]);
if (project === "gen") { r = squeal(["run", "--all", "--wait", "900000"]); say({ scene: "first results", code: r.code, ms: r.ms, text: r.text.slice(-300) }); }

/** Until the daemon keeps still. The saved lists are what the next start takes. */
async function rest(cwd = first) {
  const from = performance.now();
  for (let calm = 0; calm < 3 && performance.now() - from < 120_000;) {
    const s = squeal(["status", "--json"], cwd);
    let j = null; try { j = JSON.parse(s.text); } catch {}
    const p = j?.testFilesByPhase ?? {};
    const n = (p.running ?? 0) + (p.queued ?? 0) + (j?.testFileCounts?.pending ?? 0) + (j?.unconfirmedImports ?? 0);
    calm = j?.testFileCounts && n === 0 ? calm + 1 : 0;
    await wait(1000);
  }
  await wait(1500);
}
const short = (t) => t.replaceAll(dir, "~").replaceAll("\n", " | ").slice(0, 900);
/** One question to a daemon that has just started. */
async function ask(scene, what, cwd = first) {
  const args = { named: ["status", "--wait", "120000", TEST], source: ["status", "--wait", "120000", SRC], all: ["status", "--wait", "120000"], plain: ["status"] }[what];
  const before = confirmed().length, old = [...said().matchAll(TAKEN)].length, from = performance.now();
  const started = squeal(["start"], cwd);
  const s = squeal(args, cwd);
  const at = Math.round(performance.now() - from);
  let open = null;
  if (!stable) for (let n = 0; n < 1200; n++) {
    const now = confirmed();
    const took = [...said().matchAll(TAKEN)].slice(old);
    // Each list that it took was made here by an earlier daemon: none is open.
    if (took.length && took.every(([, all, known]) => all === known)) { open = { sec: 0, same: 0, not: 0 }; break; }
    if (now.length > before) { const [, sec, same, not] = now.at(-1); open = { sec: +sec, same: +same, not: +not, seen: Math.round(performance.now() - from) }; break; }
    await wait(100);
  }
  // Lists that this start took over, and how many of them it counts as confirmed at once.
  const line = stable ? [] : [...said().matchAll(TAKEN)].slice(old).map(([, all, known]) => `${all - (known ?? 0)} open of ${all}`);
  say({ lists: line, scene, ask: what, start: started.ms, answer: s.ms, at, exit: s.code, claims: claims(s.text), open, text: short(s.text) });
  await rest(cwd);
}
await rest();
squeal(["stop"]); await wait(1500);
// The forms with a hold differ in the wait without a name only.
const holds = arm.endsWith("hold");
const few = (all) => all.filter((what) => !holds || what === "all");
for (const what of few(["named", "named", "source", "all", "plain", "source", "all"])) {
  await ask("restart", what);
  squeal(["stop"]); await wait(1500);
}
for (const what of few(["named", "all"])) {
  put(TEST, testText(++broken));
  await ask("edit while stopped", what);
  squeal(["stop"]); await wait(1500);
}
squeal(["start"]); await rest();
for (const what of few(["named", "all"])) {
  const cwd = `${dir}/${what}`;
  git(first, "worktree", "add", "-qb", what, cwd);
  packages(cwd);
  await ask("new worktree", what, cwd);
}
for (const [what, args] of [["named", ["--wait", "60000", TEST]], ["source", ["--wait", "60000", SRC]], ["all", ["--wait", "60000"]], ["plain", []]])
  for (let n = 0; n < 12; n++) { const s = squeal(["status", ...args]); say({ scene: "at rest", ask: what, answer: s.ms, exit: s.code }); }
for (const cwd of [`${dir}/all`, `${dir}/named`, first]) if (existsSync(cwd)) squeal(["stop"], cwd);
if (!stable) writeFileSync(`${P}/daemon-${project}-${arm}-${round}.log`, logs());
