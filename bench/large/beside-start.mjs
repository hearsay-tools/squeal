// beside.mjs <rounds> <name=binary>...: files change while Squeal is stopped; the daemon's first
// `git ls-files` sleeps 3 s, and the commands run beside the hanging start.
import { spawn, spawnSync } from "node:child_process";
import { chmodSync, existsSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
const [rounds, ...bins] = process.argv.slice(2);
await Promise.all(bins.map(async (b) => {
  const [name, bin] = b.split("="), home = mkdtempSync("/tmp/bs-"), root = join(home, "repo");
  mkdirSync(root); chmodSync(home, 0o700); mkdirSync(join(home, "g"));
  const g = join(home, "g/git");
  writeFileSync(g, `#!/bin/sh\ncase " $* " in *" ls-files "*) if rm "$0.once" 2>/dev/null; then : >"$0.held"; /bin/sleep 3; fi;; esac\nexec /usr/bin/git "$@"\n`);
  chmodSync(g, 0o755);
  const env = { PATH: process.env.PATH, HOME: home, TMPDIR: home, XDG_RUNTIME_DIR: home, SQUEAL_RUNNER_HOST: process.env.SQUEAL_RUNNER_HOST };
  const slow = { ...env, PATH: `${home}/g:${env.PATH}` };
  const run = (c, ...a) => { const r = spawnSync(c, a, { cwd: root, env, encoding: "utf8" }); return { code: r.status, text: r.stdout + r.stderr }; };
  const put = (i, v) => writeFileSync(join(root, `s${i}.mjs`), `export default ${v};\n`);
  for (let i = 0; i < 30; i++) { put(i, 1); writeFileSync(join(root, `t${i}.test.mjs`), `import test from "node:test"; import v from "./s${i}.mjs"; test("t", () => { if (v < 0) throw Error("bad"); });\n`); }
  writeFileSync(join(root, "squeal.config.json"), '{"nodeTest":[{"name":"app","include":["*.test.mjs"]}],"coverage":{"enabled":false}}');
  run("git", "init", "-q"); run("git", "add", "."); run("git", "-c", "user.name=T", "-c", "user.email=t@example.org", "commit", "-qm", "x");
  run(bin, "start"); 
  const asks = { status: ["status"], file: ["status", "t0.test.mjs"], json: ["status", "--json"] }, wrong = { status: 0, file: 0, json: 0, start: 0 };
  let held = 0;
  for (let n = 1; n <= Number(rounds); n++) {
    for (let i = 0; i < 30; i++) put(i, n * 10);
    const ok = run(bin, "status", "--wait", "30000", "."); if (ok.code) console.log(name, "seed", ok.text);
    run(bin, "stop");
    for (let i = 0; i < 5; i++) put(i, -n);
    rmSync(g + ".held", { force: true }); writeFileSync(g + ".once", "");
    const start = spawn(bin, ["start"], { cwd: root, env: slow }); let text = ""; start.stdout.on("data", (d) => (text += d));
    const done = new Promise((r) => start.on("close", r)), end = Date.now() + 15000;
    while (!existsSync(g + ".held") && Date.now() < end) await new Promise((r) => setTimeout(r, 5));
    held += existsSync(g + ".held");
    for (const [k, a] of Object.entries(asks)) {
      const r = run(bin, ...a);
      const bad = k === "json" ? JSON.parse(r.text).testFileCounts?.current === 30 : k === "file" ? r.code === 0 : /Known failures: 0; all 30 test files current/.test(r.text) && r.code === 0;
      if (bad) wrong[k]++;
      if (n === 1) console.log(name, k, r.code, r.text.split("\n").slice(0, 3).join(" / ").slice(0, 260));
    }
    await done; if (/all 30 test files current/.test(text)) wrong.start++;
  }
  run(bin, "stop"); console.log("BESIDE", name, "rounds", rounds, "held", held, JSON.stringify(wrong));
}));
