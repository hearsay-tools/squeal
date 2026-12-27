// TEMPORARY (032-1051): a linked install changes while the daemon runs, or while it is stopped.
// usage: linked-install.mjs <rounds> <name=binary or .mjs>...
// WRONG: a waited status told a pass over packages that fail, or a start did after the change.
import { spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
const [rounds, ...bins] = process.argv.slice(2);
const LINK = !process.env.PLAIN; // PLAIN=1: the same install inside the worktree, for comparison
const put = (path, text) => (mkdirSync(dirname(path), { recursive: true }), writeFileSync(path, text));
const pack = (at, v) => {
  put(join(at, "index.js"), `export default ${v};`);
  put(join(at, "package.json"), `{"name":"dep","version":"${v}.0.0","type":"module"}`);
};
const install = {
  npm(at, v) {
    pack(join(at, "dep"), v);
    put(join(at, ".package-lock.json"), `{"packages":{"node_modules/dep":{"version":"${v}.0.0"}}}`);
  },
  pnpm(at, v) {
    const real = `.pnpm/dep@${v}.0.0/node_modules/dep`;
    pack(join(at, real), v);
    rmSync(join(at, "dep"), { force: true });
    symlinkSync(real, join(at, "dep"));
    put(join(at, ".modules.yaml"), "layoutVersion: 5\nnodeLinker: isolated\n");
    put(
      join(at, ".pnpm/lock.yaml"),
      `lockfileVersion: '9.0'\nimporters:\n  .:\n    dependencies:\n      dep:\n        specifier: ${v}.0.0\n        version: ${v}.0.0\npackages:\n  dep@${v}.0.0:\n    resolution: {integrity: sha512-${v}}\nsnapshots:\n  dep@${v}.0.0: {}\n`,
    );
  },
};
let next = 0;
const good = () => ++next; // below 1000 the test passes
const bad = () => 1000 + ++next;
for (const kind of ["npm", "pnpm"])
  for (const bin of bins) {
    const [name, path] = bin.split("=");
    const home = mkdtempSync("/tmp/li-");
    const root = join(home, "repo");
    const at = LINK ? join(home, "shared") : join(root, "node_modules");
    const env = { PATH: process.env.PATH, HOME: home, TMPDIR: home, XDG_RUNTIME_DIR: home };
    if (process.env.SQUEAL_RUNNER_HOST) env.SQUEAL_RUNNER_HOST = process.env.SQUEAL_RUNNER_HOST;
    const run = (cmd, ...args) => {
      const r = spawnSync(cmd, args, { cwd: root, env, encoding: "utf8", timeout: 60000 });
      return { code: r.status, text: r.stdout + r.stderr };
    };
    const lead = path.endsWith(".mjs") ? [process.execPath, path] : [path];
    const squeal = (...args) => run(...lead, ...args);
    const passes = (r) => r.text.includes("Known failures: 0; all 1 test file current");
    install[kind](at, good());
    put(join(root, "squeal.config.json"), '{"nodeTest":[{"name":"app","include":["*.test.mjs"]}],"coverage":{"enabled":false}}');
    put(join(root, ".gitignore"), "node_modules\n");
    put(join(root, "a.test.mjs"), 'import test from "node:test"; import n from "dep"; test("a", () => { if (n > 1000) throw Error("bad"); });\n');
    if (LINK) symlinkSync(at, join(root, "node_modules"));
    run("chmod", "700", home);
    run("git", "init", "-q");
    run("git", "add", ".");
    run("git", "-c", "user.name=T", "-c", "user.email=t@example.org", "commit", "-qm", "x");
    squeal("start");
    const wait = () => squeal("status", "--wait", "30000", "a.test.mjs");
    const sum = { stopped: 0, startWrong: 0, statusWrong: 0, waitWrong: 0, noVerdict: 0, running: 0, runWaitWrong: 0, missedGood: 0, odd: 0 };
    const told = [];
    if (wait().code !== 0) console.log("ODD first", name, kind);
    for (let i = 0; i < Number(rounds); i++) {
      // While it is stopped.
      squeal("stop");
      install[kind](at, bad());
      const start = squeal("start");
      const status = squeal("status");
      const waited = wait();
      sum.stopped++;
      if (passes(start)) sum.startWrong++ || console.log(`TEXT ${name} ${kind} start\n${start.text}`);
      if (passes(status)) sum.statusWrong++;
      if (waited.code === 0) sum.waitWrong++ || console.log(`TEXT ${name} ${kind} wait\n${waited.text}`);
      if (waited.code !== 0 && waited.code !== 1) sum.odd++ || console.log(`TEXT ${name} ${kind} odd ${waited.code}\n${waited.text}`);
      if (/not current|starting|has not/.test(start.text)) sum.noVerdict++;
      install[kind](at, good());
      if (wait().code !== 0) sum.missedGood++;
      // While it runs: in odd rounds plain statuses until the pass is gone, else a waited one at once.
      install[kind](at, bad());
      const from = performance.now();
      if (i % 2) {
        while (passes(squeal("status")) && performance.now() - from < 40000);
        told.push(Math.round(performance.now() - from));
      }
      sum.running++;
      const live = wait();
      if (live.code === 0) sum.runWaitWrong++ || console.log(`TEXT ${name} ${kind} live wait\n${live.text}`);
      if (live.code !== 0 && live.code !== 1) sum.odd++ || console.log(`TEXT ${name} ${kind} live odd ${live.code}\n${live.text}`);
      install[kind](at, good());
      if (wait().code !== 0) sum.missedGood++;
    }
    squeal("stop");
    console.log(`LINKED ${LINK ? "link" : "plain"} ${kind} ${name} ${JSON.stringify(sum)} plain status told the old pass for ms: ${told}`);
  }
