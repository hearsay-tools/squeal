// Throwaway functional probe. Run only on a fresh boat.dev sandbox (see README).
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import {
  appendFileSync,
  closeSync,
  existsSync,
  lstatSync,
  mkdirSync,
  openSync,
  readdirSync,
  readFileSync,
  writeFileSync,
} from "node:fs";
import { join, resolve } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { ciImportCommands, squealCommand, timed } from "./bench/lib.mjs";

const [plugin, label] = process.argv.slice(2);
const cli = squealCommand(resolve(plugin), process.execPath);
const work = resolve(label);
const main = join(work, "wt0");
const up = join(work, "upstream");
const env = {
  ...process.env,
  HOME: join(work, "home"),
  XDG_RUNTIME_DIR: join(work, "run"),
  TMPDIR: join(work, "tmp"),
};
assert.equal(env.SQUEAL_TEST_SETTLED_MS, undefined);
delete env.CI;
mkdirSync(work);
for (const dir of [env.HOME, env.XDG_RUNTIME_DIR, env.TMPDIR]) mkdirSync(dir);
const run = (cwd, command, ...args) => execFileSync(command, args, { cwd, env, encoding: "utf8" });
const sq = (...args) => run(main, ...cli, ...args);
run(work, "cp", "-a", resolve("template"), main);
console.log(label, process.version, sq("--version"));

// Keep read-only descriptors to this run's append-only evidence across recorder cleanup.
const handles = new Map();
function capture() {
  for (const dir of readdirSync(env.TMPDIR).filter((d) => d.startsWith("squeal-ci-"))) {
    const path = join(env.TMPDIR, dir, "evidence");
    try {
      for (const name of readdirSync(path)) {
        if (name.endsWith(".ndjson") && !handles.has(name))
          handles.set(name, openSync(join(path, name), "r"));
      }
    } catch (e) {
      if (e.code !== "ENOENT") throw e; // Directory not yet created or already unlinked.
    }
  }
}

function inspect(parts) {
  const names = readdirSync(parts).filter((n) => n.endsWith(".json"));
  assert.equal(names.length, 1);
  const part = JSON.parse(readFileSync(join(parts, names[0])));
  assert.equal(part.header.commit, run(up, "git", "rev-parse", "HEAD").trim());
  assert.equal(part.testFiles.length, 500);
  assert.ok(Array.isArray(part.touched));
  assert.equal(handles.size, 501, "incomplete evidence capture");
  const ages = new Map(),
    changed = new Set(),
    written = new Set();
  for (const fd of handles.values()) {
    const text = readFileSync(fd, "utf8");
    closeSync(fd);
    appendFileSync(join(work, "reads.ndjson"), text);
    for (const line of text.trim().split("\n").filter(Boolean)) {
      const { e, w, t } = JSON.parse(line);
      for (const name of [...(w ?? []), ...(t ?? [])]) written.add(name);
      for (const [name, value] of Object.entries(e ?? {})) {
        if (!value?.startsWith("s:")) continue;
        const [signature, time] = value.slice(2).split("@");
        const [, , , mtime, ctime] = signature.split(":").map(Number);
        if (/^(test|src)\//.test(name)) {
          const st = lstatSync(join(up, name));
          if (signature !== [st.dev, st.ino, st.size, st.mtimeMs, st.ctimeMs].join(":"))
            changed.add(name);
        }
        ages.set(name, Math.min(ages.get(name) ?? Infinity, Number(time) - Math.max(mtime, ctime)));
      }
    }
  }
  const earlyPaths = [...ages.keys()].filter((p) => ages.get(p) <= 2000).sort();
  console.log(
    "tree",
    run(up, "git", "rev-parse", "HEAD^{tree}").trim(),
    "touched",
    part.touched.length,
  );
  assert.deepEqual(earlyPaths, [...part.touched].sort(), "check for causes besides age");
  assert.ok(part.touched.every((p) => !Object.hasOwn(part.evidence, p)));
  const groups = {};
  for (const [key, prefix] of Object.entries({
    test: "test/",
    modules: "src/m",
    core: "src/core.ts",
  })) {
    const paths = [...ages.keys()].filter((p) => p.startsWith(prefix));
    const early = paths.filter((p) => ages.get(p) <= 2000);
    const touched = part.touched.filter((p) => p.startsWith(prefix));
    groups[key] = {
      signed: paths.length,
      min: Math.min(...paths.map((p) => ages.get(p))),
      max: Math.max(...paths.map((p) => ages.get(p))),
      early: early.length,
      touched: touched.length,
      sameSet: JSON.stringify(early.sort()) === JSON.stringify(touched.sort()),
      evidence: paths.filter((p) => Object.hasOwn(part.evidence, p)).length,
    };
  }
  console.log({
    format: part.format,
    files: part.testFiles.length,
    handles: handles.size,
    stable: Object.keys(part.stable),
    otherTouched: part.touched.filter((p) => !/^(test|src)\//.test(p)),
    unstable: part.unstable.length,
    changed: changed.size,
    writes: [...written].filter((p) => /^(test|src)(\/|$)/.test(p)),
    groups,
  });
}

const parts = join(work, "parts");
const file = join(work, "export.json.gz");
const steps = (target) =>
  ciImportCommands(cli, { parts, file: target, vitest: join(up, "node_modules/.bin/vitest") });
async function step(name, cwd, target = file) {
  const r = await timed(...steps(target)[name], {
    cwd,
    env: name === "record" ? { ...env, CI: "true" } : env,
  });
  const log = r.stdout + r.stderr;
  const key = target === file ? name : "negative";
  writeFileSync(join(work, `${key}.log`), log);
  console.log(key, r.code, log.slice(-850));
  return r.code;
}

sq("start");
try {
  // bench/run-cell.mjs makeUpstream, without the benchmark's full local test run or sessions.
  run(main, "git", "worktree", "add", "-q", "-b", "upstream", up);
  for (let i = 3; i < 500; i += 4)
    appendFileSync(join(up, `src/m${i}.ts`), `// upstream change ${i}\n`);
  run(up, "git", "add", "-A");
  run(
    up,
    "git",
    "-c",
    "user.name=upstream",
    "-c",
    "user.email=upstream@example.invalid",
    "commit",
    "-qm",
    "upstream: 125 modules",
  );
  run(main, "cp", "-a", "node_modules", up);
  if (label.endsWith("settled")) await sleep(2200);
  const timer = setInterval(capture, 100);
  try {
    assert.equal(await step("record", up), 0);
  } finally {
    clearInterval(timer);
  }
  inspect(parts);
  const exported = await step("export", up);
  if (exported === 0) {
    assert.equal(await step("import", main), 0);
    run(main, "git", "merge", "--ff-only", "upstream");
    for (let i = 0; i < 15; i++) {
      await sleep(1000);
      const status = sq("status", "--full", "--json");
      writeFileSync(join(work, "status.json"), status);
      const { imports } = JSON.parse(status);
      if (imports?.[0]?.currentFiles === 500 || i === 14) {
        console.log("after fast-forward", JSON.stringify(imports)?.slice(0, 900));
        if (label.endsWith("settled")) {
          assert.equal(imports?.[0]?.currentFiles, 500);
          assert.equal(imports?.[0]?.currentResults, 3500);
        }
        break;
      }
    }
    // Same settled part, now a different shared input in the exporter checkout.
    appendFileSync(join(up, "src/core.ts"), "// not the recorded content\n");
    const bad = join(work, "negative.json.gz");
    assert.equal(await step("export", up, bad), 1);
    assert.equal(existsSync(bad), false);
    assert.match(readFileSync(join(work, "negative.log"), "utf8"), /for src\/core.ts/);
  } else {
    assert.equal(exported, 1);
    assert.match(readFileSync(join(work, "export.log"), "utf8"), /500 test files whose inputs/);
    assert.equal(existsSync(file), false);
    assert.ok(!label.endsWith("settled"));
  }
} finally {
  sq("stop");
}
