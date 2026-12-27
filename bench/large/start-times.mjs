// TEMPORARY (032-1054): `squeal start` and the status after it, stable and two binaries in turn.
// usage: start-times.mjs <files> <rounds> <stable squeal.mjs> <old binary> <new binary>
import { spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, symlinkSync, writeFileSync } from "node:fs";
import { join } from "node:path";
const [files, rounds, ...bins] = process.argv.slice(2);
const names = ["stable", "old", "new"];
const base = mkdtempSync("/tmp/st-");
const legs = names.map((name, i) => {
  const home = join(base, name);
  const root = join(home, "repo");
  mkdirSync(join(root, "src"), { recursive: true });
  const env = { PATH: process.env.PATH, HOME: home, TMPDIR: home, XDG_RUNTIME_DIR: home };
  const run = (cmd, ...args) => {
    const at = performance.now();
    const r = spawnSync(cmd, args, { cwd: root, env, encoding: "utf8" });
    return { ms: performance.now() - at, code: r.status, text: r.stdout + r.stderr };
  };
  for (let n = 0; n < Number(files); n++) {
    writeFileSync(join(root, `src/m${n}.mjs`), `export const v = ${n};\n`);
    writeFileSync(
      join(root, `src/m${n}.test.mjs`),
      `import test from "node:test"; import { v } from "./m${n}.mjs"; test("t${n}", () => { if (v !== ${n}) throw Error("v"); });\n`,
    );
  }
  writeFileSync(
    join(root, "squeal.config.json"),
    '{"nodeTest":[{"name":"app","include":["src/*.test.mjs"]}],"coverage":{"enabled":false}}',
  );
  // LINK=<folder>: node_modules is a link to it, as many worktrees have it.
  if (process.env.LINK) {
    symlinkSync(process.env.LINK, join(root, "node_modules"));
    writeFileSync(join(root, ".gitignore"), "node_modules\n");
  }
  run("chmod", "700", home);
  run("git", "init", "-q");
  run("git", "add", ".");
  run("git", "-c", "user.name=T", "-c", "user.email=t@example.org", "commit", "-qm", "x");
  const lead = bins[i].endsWith(".mjs") ? [process.execPath, bins[i]] : [bins[i]];
  const squeal = (...args) => run(...lead, ...args);
  squeal("start");
  squeal("run", "--all", "--wait", "120000");
  console.log(name, squeal("status", "--wait", "60000").text.split("\n")[1]);
  squeal("stop");
  return { name, squeal, start: [], status: [], path: [], odd: 0 };
});
for (let n = 0; n < Number(rounds); n++)
  for (const leg of [...legs.slice(n % 3), ...legs.slice(0, n % 3)]) {
    const s = leg.squeal("start");
    if (!s.text.includes(`all ${files} test files current`)) leg.odd++ || console.log(leg.name, s.text);
    leg.start.push(s.ms);
    const status = leg.squeal("status");
    const path = leg.squeal("status", "src/m0.test.mjs");
    leg.status.push(status.ms);
    leg.path.push(path.ms);
    if (n === 0) for (const r of [s, status, path]) console.log(`TEXT ${leg.name} exit ${r.code}\n${r.text}`);
    leg.squeal("stop");
  }
const q = (a, p) => a.toSorted((x, y) => x - y)[Math.floor((a.length - 1) * p)].toFixed(1);
for (const leg of legs)
  for (const what of ["start", "status", "path"])
    console.log(`TIMES files ${files} ${leg.name} ${what}: median ${q(leg[what], 0.5)} ms, p90 ${q(leg[what], 0.9)} ms, n ${rounds}; starts without "all current": ${leg.odd}`);
