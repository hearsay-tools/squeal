// node first-pass.mjs <stable|label> <install> <runner> <files> <all|start> <out.json>
// The first full pass of a project with an empty store: `run --all`, or the pass that `start` begins unasked
// (baseline.onStart is lookup-then-run-missing then; the default runs nothing). COVERAGE=on|off.
// CGROUP: a writable cgroup folder; processor time and peak memory of every process of Squeal come from it.
import { execFileSync, spawn, spawnSync } from "node:child_process";
import { cpSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from "node:fs";
import { cpus, homedir } from "node:os";
import { basename, join } from "node:path";
import { DatabaseSync } from "node:sqlite";

const [name, install, runner, count, way, out] = process.argv.slice(2);
process.env.ONSTART = way === "start" ? "lookup-then-run-missing" : "lookup-only";
const { project } = await import("./project.mjs");
const { now, Side, sleep } = await import("./side.mjs");
const files = Number(count), limit = Number(process.env.LIMIT ?? 900000);
const work = join(process.env.WORK ?? join(homedir(), "work"), `${runner}-${name}-${way}`), root = join(work, "one");
rmSync(work, { recursive: true, force: true });
mkdirSync(root, { recursive: true });
const side = new Side(name === "stable" ? "stable" : "beta", install, work), plan = project(runner, files, false);
const git = (...a) => execFileSync("git", a, { cwd: root, env: side.env, stdio: "pipe" });
plan.write(root);
git("init", "-qb", "main"); git("remote", "add", "origin", plan.origin); git("add", "-A"); git("commit", "-qm", "p");
if (runner === "pytest") {
  const uv = join(homedir(), ".local/bin/uv");
  execFileSync(uv, ["venv", "-q", "--python", "3.13", join(root, "py/.venv")]);
  execFileSync(uv, ["pip", "install", "-q", "--python", join(root, "py/.venv/bin/python"), "pytest==9.2.0"]);
}
if (runner === "jest" || runner === "vitest")
  cpSync(join(process.env.DEPS ?? join(homedir(), "deps"), `${runner}/node_modules`), join(root, "node_modules"), { recursive: true, verbatimSymlinks: true });

// Every command of this side starts in its own cgroup, so the daemon and its children are in it.
let cg = null;
if (process.env.CGROUP) {
  cg = join(process.env.CGROUP, `m${process.pid}`);
  mkdirSync(cg);
  const run = side.run.bind(side);
  side.run = (command, args, options) => run("/bin/sh", ["-c", `echo $$ > ${cg}/cgroup.procs && exec "$@"`, "sh", command, ...args], options);
}
const text = (p) => { try { return readFileSync(p, "utf8"); } catch { return ""; } };
const stat = (file, key) => Number(text(join(cg, file)).match(new RegExp(`^${key} (\\d+)`, "m"))?.[1] ?? 0);
function pids() {
  if (cg) return text(join(cg, "cgroup.procs")).trim().split("\n").filter(Boolean);
  return readdirSync("/proc").filter((p) => /^\d+$/.test(p) && text(`/proc/${p}/environ`).includes(work));
}
/** What a process is: its program and the script or word after it. */
function kind(pid) {
  const argv = text(`/proc/${pid}/cmdline`).split("\0").filter(Boolean);
  if (!argv.length) return null;
  const rest = argv.slice(1).filter((a) => !a.startsWith("-") && !/^\d+$/.test(a)).map((a) => basename(a)).filter((a) => /^[\w.@-]{2,40}$/.test(a) && !/^(m\d+|test_m\d+)\./.test(a));
  return [basename(argv[0]), ...rest.slice(0, 2)].join(" ").replace(/[0-9a-f]{8}-[0-9a-f-]{20,}/g, "ID");
}
const samples = [], cpuOf = new Map(), t0 = Date.now();
let sampling = true;
function sample() {
  const at = Date.now() - t0, kinds = {};
  for (const pid of pids()) {
    const k = kind(pid), s = text(`/proc/${pid}/stat`);
    if (!k || !s) continue;
    kinds[k] = (kinds[k] ?? 0) + 1;
    const f = s.slice(s.lastIndexOf(")") + 2).split(" ");
    cpuOf.set(`${pid} ${f[19]}`, [k, (Number(f[11]) + Number(f[12])) / 100]);
  }
  samples.push({ at, kinds, cpu: cg ? stat("cpu.stat", "usage_usec") / 1e6 : null, anon: cg ? stat("memory.stat", "anon") : null });
}
const sampler = (async () => { while (sampling) { sample(); await sleep(250); } })();

// PROFILE: 40 s of the daemon's stacks from the 20th second on, as folded lines with the thread's name; then the pass is cut.
async function profile() {
  await sleep(20000);
  const pid = pids().find((p) => kind(p) === "squeal .git" || /squeal/.test(text(`/proc/${p}/comm`)) && !/run/.test(kind(p) ?? ""));
  console.log("profile", pid, kind(pid), JSON.stringify(readdirSync(`/proc/${pid}/task`).map((t) => text(`/proc/${pid}/task/${t}/comm`).trim())));
  const at = () => Object.fromEntries(readdirSync(`/proc/${pid}/task`).map((t) => { const f = text(`/proc/${pid}/task/${t}/stat`); const g = f.slice(f.lastIndexOf(")") + 2).split(" "); return [`${t} ${text(`/proc/${pid}/task/${t}/comm`).trim()}`, (Number(g[11]) + Number(g[12])) / 100]; }));
  const a = at(), n = () => read("select count(*) n from runs where ended_at is not null")[0].n, before = n();
  const data = `${out}.perf`;
  await new Promise((done) => spawn("sudo", ["perf", "record", "-q", "-F", "299", "-g", "-o", data, "-p", pid, "--", "sleep", "40"], { stdio: "inherit" }).on("close", done));
  const b = at();
  console.log("runs in 40 s", n() - before, "threads", JSON.stringify(Object.entries(b).map(([k, v]) => [k, Math.round((v - (a[k] ?? 0)) * 10) / 10]).filter(([, v]) => v > 0.2).sort((x, y) => y[1] - x[1])));
  spawnSync("sh", ["-c", `sudo chown $(id -u) "$1"; perf script -i "$1" -F comm,tid,ip,sym --no-inline 2>/dev/null | node "$2" > "$1.folded"; rm -f "$1"`, "sh", data, new URL("fold.mjs", import.meta.url).pathname], { stdio: "inherit" });
  side.halt(); process.exit(0);
}
const rec = { side: name, runner, files, way, coverage: process.env.COVERAGE ?? "default", cores: cpus().length };
const store = join(root, ".git/squeal/store.sqlite");
const read = (sql) => { const d = new DatabaseSync(store, { readOnly: true }); try { return d.prepare(sql).all(); } finally { d.close(); } };
try {
  await side.start(root);
  if (process.env.PROFILE && files > 100) profile();
  rec.start = (await side.squeal(["start"], { cwd: root })).ms;
  const began = Date.now(), from = now(); rec.beganAt = began;
  if (way === "all") {
    const a = await side.squeal(["run", "--all", "--wait", String(limit)], { cwd: root, ms: limit + 30000 });
    rec.all = { ms: a.ms, code: a.code, text: a.text.slice(0, 300) };
  } else {
    // The runs table is read in this process: a status command each time would take processor time from the pass.
    let done = 0;
    while (now() - from < limit && done < files) {
      await sleep(250);
      try { done = new Set(read("select test_files from runs where ended_at is not null").flatMap((r) => JSON.parse(r.test_files))).size; } catch {}
    }
  }
  for (;;) {
    rec.counts = await side.counts(root);
    rec.ms = now() - from;
    if ((rec.counts?.passing === files && rec.counts.failing === 0) || rec.ms > limit) break;
    await sleep(500);
  }
  if (cg) {
    rec.cpu = stat("cpu.stat", "usage_usec") / 1e6;
    rec.peak = Number(text(join(cg, "memory.peak"))) / 2 ** 20;
    rec.pressure = text(join(cg, "cpu.pressure")).trim();
  }
  // Coverage is saved behind the results: go on until no record came for 5 s, and tell when the last one came.
  if (process.env.COVERAGE === "on") {
    const code = join(root, ".git/squeal/code.sqlite");
    const have = () => { try { const d = new DatabaseSync(code, { readOnly: true }); try { return d.prepare("select count(*) n from coverage").get().n; } finally { d.close(); } } catch { return 0; } };
    rec.covAtEnd = have(); let n = rec.covAtEnd, at = now();
    while (now() - at < 5000 && now() - from < limit) { await sleep(250); const m = have(); if (m !== n) { n = m; at = now(); } }
    rec.covered = n; rec.covMs = Math.max(rec.ms, at - from); rec.cpuAll = cg ? stat("cpu.stat", "usage_usec") / 1e6 : null;
  }
  const runs = read("select * from runs order by started_at").map((r) => ({ from: r.started_at - began, to: r.ended_at - began, state: r.end_state, files: JSON.parse(r.test_files ?? "[]").length, checkpoint: Boolean(r.checkpoint_id) }));
  rec.runs = runs;
} catch (e) { rec.error = String(e.stack).slice(0, 900); }
sampling = false; await sampler;
await side.squeal(["stop"], { cwd: root }).catch(() => {});
rec.samples = samples;
rec.cpuByKind = {};
for (const [k, s] of cpuOf.values()) rec.cpuByKind[k] = Math.round(((rec.cpuByKind[k] ?? 0) + s) * 100) / 100;
writeFileSync(out, JSON.stringify(rec));
const logs = out.replace(/\.json$/, "-logs");
mkdirSync(logs, { recursive: true });
spawnSync("sh", ["-c", `find "$1/.git/squeal" "$2/run" "$2/home" -name '*.log' -size -8M -not -path '*/runs/*' 2>/dev/null | head -20 | while read -r f; do cp "$f" "$3/$(echo "$f" | tr / _ | tail -c 80)"; done`, "sh", root, work, logs]);
if (existsSync(store) && statSync(store).size < 60e6) rec.storeMB = Math.round(statSync(store).size / 2 ** 20);
console.log(line(rec));

function line(r) {
  const busy = r.samples.filter((s) => Object.keys(s.kinds).length > 1);
  const peakAt = (re) => Math.max(0, ...r.samples.map((s) => Object.entries(s.kinds).reduce((n, [k, c]) => n + (re.test(k) ? c : 0), 0)));
  const runs = r.runs ?? [], sum = runs.reduce((n, x) => n + x.to - x.from, 0);
  const span = runs.length ? Math.max(...runs.map((x) => x.to)) - Math.min(...runs.map((x) => x.from)) : 0;
  return [r.side.padEnd(8), `${r.runner} cov ${r.coverage} ${r.way}`.padEnd(26), `s ${(r.ms / 1000).toFixed(1)}`, `cpu ${r.cpu?.toFixed(0) ?? "?"}`, `cores ${r.cpu ? ((r.cpu * 1000) / r.ms).toFixed(2) : "?"}`,
    `peakMB ${r.peak?.toFixed(0) ?? "?"}`, `anonMB ${(Math.max(...r.samples.map((s) => s.anon ?? 0)) / 2 ** 20).toFixed(0)}`, `runs ${runs.length}`, `files/run ${runs.length ? (runs.reduce((n, x) => n + x.files, 0) / runs.length).toFixed(1) : 0}`,
    `at once ${span ? (sum / span).toFixed(1) : 0}`, `first run ${runs[0]?.from}`, `last end ${Math.max(0, ...runs.map((x) => x.to))}`, `procs max ${peakAt(/./)}`, `samples ${busy.length}`, `passing ${r.counts?.passing}`, `cov ${r.covAtEnd} ${r.covered} last ${((r.covMs ?? 0) / 1000).toFixed(1)} cpuAll ${r.cpuAll?.toFixed(0)}`, r.error ?? "", r.all && r.all.code !== 0 ? r.all.text : ""].join(" | ");
}
process.exit(0);
