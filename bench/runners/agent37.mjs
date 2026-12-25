// `node agent37.mjs <stable|beta> <install> <pool> <out.json> [no-pytest]`: ten
// test files each of Vitest, node:test, Jest and pytest on one Agent37
// instance of its own. Runs on the host, but no test does: the pool is copied
// under a new name from the user's remote.json with planning and execution on
// the instance only. Prints no address, key or proxy value.
import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { homedir, tmpdir } from "node:os";
import { join } from "node:path";
import { put } from "./project.mjs";
import { now, Side, sleep } from "./side.mjs";

const [name, install, poolName, out, without] = process.argv.slice(2);
const pytest = without !== "no-pytest";
const work = mkdtempSync(join(tmpdir(), "bench37-"));
const root = join(work, "project");
const key = `bench-runners-${name}-${process.pid}`;
const pick = (names) =>
  Object.fromEntries(names.filter((n) => process.env[n]).map((n) => [n, process.env[n]]));
const xdg = Object.fromEntries(
  ["CONFIG", "STATE", "CACHE", "DATA"].map((n) => [`XDG_${n}_HOME`, join(work, n.toLowerCase())]),
);
const source = JSON.parse(readFileSync(join(homedir(), ".config/squeal/remote.json"), "utf8"));
const base = source.pools[poolName];
if (base?.provider !== "agent37") throw new Error("the named pool is no agent37 pool");
const environment = {
  ...xdg,
  npm_config_cache: join(work, "npm"),
  ...pick([base.providerConfig.proxyEnv, "SSL_CERT_FILE"].filter(Boolean)),
};
const side = new Side(name, install, work, environment);
const record = { side: name, runner: "agent37", pytest, files: pytest ? 40 : 30, steps: [] };
const seen = new Set();

function step(title, fields) {
  record.steps.push({ step: title, ...fields });
  writeFileSync(out, `${JSON.stringify(record, null, 1)}\n`);
  console.log(name, title, JSON.stringify(fields).slice(0, 300));
}

const esm = (o, v) => `export const V = ${v};\nexport const f = (x) => x + 1 + ${o};\n`;
const cjs = (o, v) => `exports.V = ${v};\nexports.f = (x) => x + 1 + ${o};\n`;
const py = (o, v) => `V = ${v}\n\n\ndef f(x):\n    return x + 1 + ${o}\n`;
const shared = {
  vitest: ["src/core.js", esm],
  "node-test": ["nt/core.mjs", esm],
  jest: ["jest/src/core.js", cjs],
  ...(pytest ? { pytest: ["py/app/core.py", py] } : {}),
};

// The instance runs this as the project's postinstall script; this host does not
// (`--ignore-scripts`). The environment is outside the project: a .venv inside it would differ on both sides.
const PYTHON = `V=/tmp/bench-runners-venv
PATH="$HOME/.local/bin:$PATH"
[ -x $V/bin/pytest ] && exit 0
command -v uv >/dev/null || curl -LsSf https://astral.sh/uv/install.sh | sh >/dev/null 2>&1
uv venv -q $V && uv pip install -q --python $V/bin/python pytest==9.0.2
exit 0
`;
const PYPROJECT = `[project]
name = "p"
version = "0"
[tool.pytest.ini_options]
pythonpath = ["."]
testpaths = ["tests"]
`;

function writeTests(i) {
  const js = `test("a", () => expect(f(${i})).toBe(${i + 1}));\n`;
  const vitest = `import { expect, test } from "vitest";\nimport { f } from "../src/core.js";\n`;
  const node = `import assert from "node:assert";\nimport test from "node:test";\nimport { f } from "./core.mjs";\n`;
  put(root, `test/v${i}.test.js`, `${vitest}${js}`);
  put(root, `nt/n${i}.test.mjs`, `${node}test("a", () => assert.equal(f(${i}), ${i + 1}));\n`);
  put(root, `jest/test/j${i}.test.js`, `const { f } = require("../src/core.js");\n${js}`);
  if (pytest) {
    const text = `from app.core import f\n\n\ndef test_a():\n    assert f(${i}) == ${i + 1}\n`;
    put(root, `py/tests/test_p${i}.py`, text);
  }
}

function writeProject() {
  const manifest = {
    name: "p",
    private: true,
    type: "module",
    scripts: { postinstall: "sh python.sh" },
    devDependencies: { vitest: "5.0.3", jest: "30.2.0" },
  };
  const config = {
    baseline: { onStart: "lookup-only" },
    nodeTest: [{ name: "nt", include: ["nt/*.test.mjs"] }],
    jest: [
      { name: "jest", cwd: "jest", config: "jest/jest.config.js", include: ["test/*.test.js"] },
    ],
  };
  if (pytest) {
    const python = "/tmp/bench-runners-venv";
    config.pytest = [{ name: "py", cwd: "py", python, include: ["tests/test_*.py"] }];
    put(root, "py/app/__init__.py", "");
    put(root, "py/pyproject.toml", PYPROJECT);
  }
  put(root, ".gitignore", "node_modules\n__pycache__\n.pytest_cache\n");
  put(root, "package.json", JSON.stringify(manifest));
  put(root, "python.sh", PYTHON);
  put(root, "vitest.config.js", 'export default { test: { include: ["test/**/*.test.js"] } };\n');
  put(root, "jest/package.json", '{"type":"commonjs"}');
  put(root, "jest/jest.config.js", 'module.exports = { testEnvironment: "node" };\n');
  put(root, "squeal.config.json", `${JSON.stringify(config, null, 2)}\n`);
  for (const [path, text] of Object.values(shared)) put(root, path, text(0, 0));
  for (let i = 0; i < 10; i++) writeTests(i);
}

const hide = (text) => text.replace(/[a-z0-9-]+\.agent37\.app/g, "<instance>").slice(0, 400);

/** Remembers instances of this run, so that the end can prove each one is gone. */
async function remote(from = side) {
  const { text } = await from.squeal(["status", "--full"], { cwd: root });
  for (const [, id] of text.matchAll(/agent37:[a-z]+:[a-z]+:([a-z0-9]+)/g)) seen.add(id);
  const line = text.split("\n").find((l) => /not listed|could not list|unreachable/.test(l)) ?? "";
  return hide(line);
}

async function prepare() {
  writeProject();
  const pool = { ...base, maxLeases: 1, keep: 0, planning: "remote", whenLost: "not-run" };
  const use = { stack: [key], whenFull: "not-run", start: "on-demand" };
  const settings = { pools: { [key]: pool }, repositories: { [root]: use } };
  put(join(work, "config/squeal"), "remote.json", JSON.stringify(settings));
  const proxies = Object.keys(process.env).filter((n) =>
    /^(https?_proxy|no_proxy|node_extra_ca_certs)$/i.test(n),
  );
  execFileSync("npm", ["install", "--no-audit", "--no-fund", "--ignore-scripts"], {
    cwd: root,
    env: { ...side.env, ...pick(proxies) },
    stdio: "pipe",
  });
  const git = (...args) => execFileSync("git", args, { cwd: root, env: side.env, stdio: "pipe" });
  git("init", "-qb", "main");
  git("add", "-A");
  git("commit", "-qm", "project");
}

async function firstPass() {
  const began = now();
  await side.start(root);
  await side.squeal(["start"], { cwd: root });
  // `run --all` can end early, so the counts decide. One that ends before the remote
  // started leaves it dormant, and is asked for again; its first answer is the verdict.
  const replies = [];
  const ask = async () => {
    while (now() - began < 170_000 && !(counts?.current > 0) && replies.at(-1)?.code !== 0) {
      const wait = Math.max(1000, 170_000 - Math.round(now() - began));
      const args = ["run", "--all", "--wait", String(wait)];
      replies.push(await side.squeal(args, { cwd: root, ms: wait + 10_000 }));
      await sleep(5000);
    }
  };
  let counts = null;
  let reason = "";
  const asked = ask();
  asked.catch(() => {}); // awaited below, unless the loop fails first
  while (now() - began < 180_000 && counts?.passing !== record.files) {
    await sleep(1500);
    counts = await side.counts(root);
    reason = await remote();
  }
  const ok = counts?.passing === record.files;
  step("first full pass", {
    ok,
    ms: ok ? now() - began : null,
    counts,
    reason: ok ? "" : reason,
  });
  await asked;
  const { code, ms, text } = replies[0];
  step("full run", { ok: code === 0, exit: code, ms, asked: replies.length, text: hide(text) });
  return ok;
}

async function main() {
  await prepare();
  if (!(await firstPass())) return;
  let version = 0;
  for (const round of [1, 2])
    for (const [kind, [path, text]] of Object.entries(shared))
      for (const broken of [true, false]) {
        const change = () => put(root, path, text(broken ? 1 : 0, ++version));
        const result = await side.edit(root, path, change, broken);
        step(`${kind} ${round}, ${broken ? "break" : "fix"}`, { kind, edit: true, ...result });
      }
  await remote();
}

/** Asks the provider through the pool's proxy; null when it gives no plain answer. */
function gone(id) {
  const proxy = process.env[base.providerConfig.proxyEnv];
  const args = ["-s", "-m", "20", "-o", "/dev/null", "-w", "%{http_code}"];
  if (proxy) args.push("-x", proxy);
  try {
    const url = `https://api.agent37.com/v1/instances/${id}`;
    return execFileSync("curl", [...args, url], { encoding: "utf8" }) === "404";
  } catch {
    return null;
  }
}

// A stopped run still gives its instance back: main ends at its next command, and
// a second signal does not end the cleanup.
for (const signal of ["SIGTERM", "SIGINT"]) process.on(signal, () => side.halt());
try {
  await main();
} catch (error) {
  step("error", { ok: false, text: String(error.message).slice(0, 400) });
}
const closing = new Side(name, install, work, environment);
await remote(closing);
await closing.squeal(["stop"], { cwd: root });
await closing.squeal(["pools", "prune"], { cwd: root });
let left = [...seen];
for (let i = 0; i < 12 && left.length > 0; i++) {
  left = left.filter((id) => gone(id) !== true);
  if (left.length > 0) await sleep(5000);
}
step("instances removed", { ok: left.length === 0, seen: seen.size, left });
record.finished = true;
writeFileSync(out, `${JSON.stringify(record, null, 1)}\n`);
// Its state is what finds an instance that is left, so keep it then.
if (left.length === 0) rmSync(work, { recursive: true, force: true });
else console.log(`kept ${work}: an instance may be left`);
process.exitCode = left.length === 0 ? 0 : 1;
