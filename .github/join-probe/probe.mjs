// Row 032-1082, throwaway: when does a further worktree get its first result, and all of them?
// node probe.mjs <case> <joins> <beta dir> <stable dir> <template> <out>
import { spawn, spawnSync } from "node:child_process";
import { appendFileSync, cpSync, existsSync, mkdirSync, readFileSync, readdirSync, readlinkSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { visibility } from "../../bench/evidence.mjs";

const [kind, n, builds, part, template, out] = process.argv.slice(2);
const joins = Number(n);
const base = "/tmp/jp";
const MARKS = "/tmp/join-marks";
const now = () => performance.timeOrigin + performance.now();
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
rmSync(MARKS, { recursive: true, force: true });
for (const d of [out, MARKS, base]) mkdirSync(d, { recursive: true });
const FILES = Number(process.env.FILES);
const rows = [];
const say = (row) => { rows.push(row); appendFileSync(join(out, "rows.jsonl"), JSON.stringify(row) + "\n"); console.log(JSON.stringify(row)); };

function side(name, tag) {
  const work = join(base, `${name}-${tag}`);
  const dir = join(builds, name);
  const plugin = join(dir, "plugin");
  const env = { HOME: join(work, "home"), PATH: `${dirname(process.execPath)}:/usr/local/bin:/usr/bin:/bin`,
    XDG_RUNTIME_DIR: join(work, "run"), XDG_CACHE_HOME: join(work, "cache"), TMPDIR: join(work, "tmp"), GIT_NO_REPLACE_OBJECTS: "1" };
  for (const d of [env.HOME, env.XDG_RUNTIME_DIR, env.XDG_CACHE_HOME, env.TMPDIR]) mkdirSync(d, { recursive: true });
  if (name !== "stable") env.SQUEAL_RUNNER_HOST = join(plugin, "dist/cli/squeal.mjs");
  const bin = name !== "stable" ? join(dir, "squeal") : join(plugin, "bin/squeal");
  const roots = [join(work, "wt0")];
  run("cp", ["-a", template, roots[0]], work, env);
  const s = { name, work, env, bin, roots, store: join(roots[0], ".git/squeal") };
  return s;
}
function run(cmd, args, cwd, env, may = false) {
  const r = spawnSync(cmd, args, { cwd, env, encoding: "utf8", maxBuffer: 1 << 28 });
  if (r.status !== 0 && !may) throw Error(`${cmd} ${args.join(" ")}: ${r.status} ${r.error ?? ""} ${r.stdout?.slice(-1500)} ${r.stderr?.slice(-1500)}`);
  return r;
}
const go = (cmd, args, cwd, env) => new Promise((ok) => {
  const c = spawn(cmd, args, { cwd, env, stdio: ["ignore", "pipe", "pipe"] });
  let text = ""; c.stdout.on("data", (d) => (text += d)); c.stderr.on("data", (d) => (text += d));
  c.on("exit", (code) => ok({ code, text, at: now() }));
});
function addTree(s) {
  const i = s.roots.length, root = join(s.work, `wt${i}`);
  run("git", ["worktree", "add", "-q", "-b", `wt${i}`, root], s.roots[0], s.env);
  const how = process.env.MODULES ?? "link";
  // Every worktree has its own real install, from one pnpm store as users have it.
  if (how === "pnpm") run("pnpm", ["install", "--frozen-lockfile", "--prefer-offline"], root, { ...process.env, CI: "1" });
  else run("cp", [how === "link" ? "-al" : "-a", join(s.roots[0], "node_modules"), join(root, "node_modules")], s.work, s.env);
  s.roots.push(root);
  return root;
}
const stat = () => { const f = readFileSync("/proc/stat", "utf8").split("\n")[0].trim().split(/\s+/).slice(1).map(Number); return { idle: f[3] + f[4], steal: f[7], all: f.slice(0, 8).reduce((a, b) => a + b, 0) }; };
async function quiet() {
  for (let calm = 0, i = 0; calm < 3 && i < 120; i++) { const a = stat(); await sleep(1000); const b = stat(); calm = 1 - (b.idle - a.idle) / (b.all - a.all) < 0.08 ? calm + 1 : 0; }
}
/** Starts these worktrees one after the other, as the benchmark does, and watches the store. */
async function measure(s, roots, what, limit = 240000) {
  const t = roots.map(() => ({}));
  const load = stat();
  let more = true;
  const poll = (async () => {
    while (more) {
      const before = now();
      try {
        for (const [i, r] of visibility(s.store, roots).entries()) {
          if (r.inventory) t[i].keys ??= now();
          if (r.current) { t[i].first ??= now(); t[i].firstCount ??= r.current; }
          if (r.current === FILES) t[i].all ??= now();
          t[i].last = r.current;
        }
      } catch (e) { t.error = String(e); }
      if (t.every((x) => x.all) || before > (t.end ?? Infinity)) break;
      await sleep(100);
    }
  })();
  for (const [i, root] of roots.entries()) {
    t[i].spawn = now();
    const r = await go(s.bin, ["start"], root, s.env);
    t[i].started = r.at; t[i].code = r.code; if (r.code) t[i].text = r.text.slice(-800);
  }
  t.end = now() + limit;
  await poll; more = false;
  const end = stat();
  for (const [i, x] of t.entries()) {
    const d = (k) => (x[k] ? Math.round(x[k] - x.spawn) : null);
    say({ kind, side: s.name, what, wt: roots[i].split("/").pop(), root: roots[i], id: idOf(roots[i]), spawn: x.spawn, code: x.code, text: x.text,
      started: d("started"), keys: d("keys"), first: d("first"), firstCount: x.firstCount, all: d("all"), last: x.last, error: t.error,
      busy: +(1 - (end.idle - load.idle) / (end.all - load.all)).toFixed(2), steal: +((end.steal - load.steal) / (end.all - load.all)).toFixed(3) });
  }
}
import { idOf } from "../../bench/evidence.mjs";
const stop = (s, root) => run(s.bin, ["stop"], root, s.env, true);
async function ready(tag) {
  const both = ["beta", "stable"].map((x) => side(x, tag));
  for (const s of both) {
    run(s.bin, ["start"], s.roots[0], s.env);
    run(s.bin, ["run", "--all", "--wait", "600000"], s.roots[0], s.env);
  }
  await quiet();
  return both;
}
/** The daemon of this side: it starts with a cleared environment, so by its program. */
const daemons = (s) => { const own = join(builds, s.name) + "/"; return readdirSync("/proc").filter((p) => { try { return /^\d+$/.test(p) && readlinkSync(`/proc/${p}/exe`).startsWith(own); } catch { return false; } }); };
const daemonCpu = (s) => { const l = daemons(s); if (!l.length) throw Error(`no daemon of ${s.name}`); let ns = 0; for (const p of l) try { for (const t of readdirSync(`/proc/${p}/task`)) try { ns += Number(readFileSync(`/proc/${p}/task/${t}/schedstat`, "utf8").split(" ")[0]); } catch {} } catch {} return ns / 1e9; };
  const hook = (s, root, name, body) => {
    const plugin = join(builds, s.name, "plugin");
    const [cmd, ...args] = s.name === "stable" ? [join(plugin, "hooks/run"), ...(name === "session-start" ? [] : ["--if-squeal"]), process.execPath, "--disable-warning=ExperimentalWarning", join(plugin, "dist", `${name}.mjs`)] : [s.bin, "hook", "claude-code", name];
    const r = spawnSync(cmd, args, { cwd: root, env: { ...s.env, CLAUDE_PLUGIN_ROOT: plugin, CLAUDE_PROJECT_DIR: root }, encoding: "utf8", input: JSON.stringify({ cwd: root, permission_mode: "default", ...body }) });
    let text = r.stdout; try { const j = JSON.parse(text); text = j.hookSpecificOutput?.additionalContext ?? j.reason ?? text; } catch {}
    return { code: r.status, text: text.slice(0, 1500), err: r.stderr.slice(0, 300) };
  };
const order = (i, pair) => (i % 2 ? [...pair].reverse() : pair);
function busyWork(count) {
  const kids = [];
  let on = true;
  for (let k = 0; k < count; k++) {
    const dir = join(base, `other${k}`);
    if (!existsSync(dir)) run("cp", ["-a", template, dir], base, process.env);
    const again = () => { if (!on) return; const c = spawn(join(dir, "node_modules/.bin/vitest"), ["run"], { cwd: dir, stdio: "ignore", detached: true }); kids[k] = c; c.on("exit", again); };
    again();
  }
  return () => { on = false; for (const c of kids) try { process.kill(-c.pid, "SIGKILL"); } catch {} };
}
if (kind === "quiet" || kind === "busy") {
  const both = await ready("a");
  const end = kind === "busy" ? busyWork(2) : () => {};
  if (kind === "busy") await sleep(8000);
  for (let i = 0; i < joins; i++) for (const s of order(i, both)) {
    const root = addTree(s);
    if (kind === "quiet") await quiet();
    await measure(s, [root], `join ${i}`);
    stop(s, root);
  }
  end();
  for (const s of both) stop(s, s.roots[0]);
} else if (kind === "together") {
  // The benchmark's six worktrees: five joins at once, with a busy loop for each processor.
  const both = await ready("a");
  for (let i = 0; i < joins; i++) for (const s of order(i, both)) {
    const roots = [0, 1, 2, 3, 4].map(() => addTree(s));
    await quiet();
    const load = spawn(process.execPath, [new URL("../../bench/load.mjs", import.meta.url).pathname, "100"], { stdio: "ignore" });
    await sleep(3000);
    await measure(s, roots, `five at once ${i}`);
    load.kill("SIGTERM");
    for (const r of roots) stop(s, r);
  }
  for (const s of both) stop(s, s.roots[0]);
} else if (kind === "firstpass") {
  for (let i = 0; i < joins; i++) for (const name of order(i + Number(part), ["old", "new", "stable"])) {
    const s = side(name, `p${i}`);
    const root = addTree(s);
    await quiet();
    run(s.bin, ["start"], s.roots[0], s.env);
    const pass = go(s.bin, ["run", "--all", "--wait", "600000"], s.roots[0], s.env);
    // The first worktree has some results, and is far from done.
    for (;;) { try { if (visibility(s.store, [s.roots[0]])[0].current >= 60) break; } catch {} await sleep(200); }
    await measure(s, [root], `during the first pass ${i}`);
    await pass;
    for (const r of s.roots) stop(s, r);
  }
} else if (kind === "crowd") {
  // 30 joined worktrees. What do they cost while nothing is stored, while the first one goes on, and at rest?
  const TREES = 30;
  // Each process of this side by name; the daemon is the one that is no node. CPU in ns from schedstat.
  const cpu = (s) => { let hosts = 0; for (const p of readdirSync("/proc")) if (/^\d+$/.test(p)) try { if (readFileSync(`/proc/${p}/environ`, "utf8").includes(`HOME=${s.env.HOME}\0`) && readlinkSync(`/proc/${p}/exe`).split("/").pop().startsWith("node")) hosts++; } catch {}
    return { s: daemonCpu(s), rss: daemons(s).reduce((n, p) => n + Number(readFileSync(`/proc/${p}/stat`, "utf8").split(") ")[1].split(" ")[21]) * 4096, 0), others: hosts, names: daemons(s).length }; };
  for (const name of order(Number(part), ["old", "new"])) {
    const s = side(name, `c`);
    const roots = Array.from({ length: TREES }, () => addTree(s));
    const seen = () => visibility(s.store, roots);
    const files = run("git", ["ls-files"], s.roots[0], s.env).stdout.split("\n").filter((f) => /\.test\.[mc]?[jt]sx?$/.test(f));
    if (files.length !== FILES) throw Error(`${files.length} test files`);
    // The first worktree has other text in 300 of them, so 200 results count for the others.
    const other = files.slice(200).map((f) => join(s.roots[0], f));
    for (const f of other) appendFileSync(f, "\n// other\n");
    run(s.bin, ["start"], s.roots[0], s.env);
    await go(s.bin, ["run", "--all", "--wait", "600000"], s.roots[0], s.env);
    for (const r of roots) run(s.bin, ["start"], r, s.env);
    const end = now() + 180000;
    while (!seen().every((r) => r.current >= 200)) { if (now() > end) throw Error(`join: ${JSON.stringify(seen())}`); await sleep(500); }
    await sleep(5000);
    const span = async (what, work) => { const a = cpu(s), t = now(); const extra = await work(); const b = cpu(s);
      say({ kind, side: name, part, what, seconds: +((now() - t) / 1000).toFixed(1), daemonCpu: +(b.s - a.s).toFixed(4), names: b.names, share: +((b.s - a.s) / ((now() - t) / 1000)).toFixed(5), rss: b.rss, others: b.others, ...extra }); };
    await span("nothing stored", () => sleep(20000));
    await span("the first worktree stores 300 of a third content", async () => {
      for (const f of other) appendFileSync(f, "// third\n");
      const r = await go(s.bin, ["run", "--all", "--wait", "600000"], s.roots[0], s.env); await sleep(4000);
      return { code: r.code, current: seen().map((x) => x.current) };
    });
    await span("the first worktree runs the other 300", async () => {
      run("git", ["checkout", "-q", "--", "."], s.roots[0], s.env);
      const r = await go(s.bin, ["run", "--all", "--wait", "600000"], s.roots[0], s.env);
      const at = now(); let all = null;
      while (now() - at < 40000) { if (all === null && seen().every((x) => x.current === FILES)) all = Math.round(now() - r.at); await sleep(500); }
      return { code: r.code, allAfterRun: all, current: seen().map((x) => x.current) };
    });
    const rest = now();
    while (cpu(s).others > 12 && now() - rest < 200000) await sleep(2000);
    await span("at rest, nothing stored", () => sleep(60000));
    await span("at rest, the first one runs all again", async () => { const r = await go(s.bin, ["run", "--all", "--force", "--wait", "600000"], s.roots[0], s.env); await sleep(15000); return { code: r.code, tail: r.text.slice(-300) }; });
    for (const r of s.roots) stop(s, r);
  }
} else if (kind === "restart" || kind === "edit") {
  // Joined at 200 of 500; the first one stores the other 300. Then the daemon is killed before they are taken
  // over, or a joined worktree breaks 5 of these tests in that moment.
  const { DatabaseSync } = await import("node:sqlite");
  const pids = daemons;
  for (let i = 0; i < joins; i++) for (const name of order(i, ["old", "new"])) {
    const s = side(name, `${kind}${i}`);
    const roots = [0, 1, 2].map(() => addTree(s));
    const files = run("git", ["ls-files"], s.roots[0], s.env).stdout.split("\n").filter((f) => /\.test\.[mc]?[jt]sx?$/.test(f));
    for (const f of files.slice(200)) appendFileSync(join(s.roots[0], f), "\n// other\n");
    run(s.bin, ["start"], s.roots[0], s.env);
    await go(s.bin, ["run", "--all", "--wait", "600000"], s.roots[0], s.env);
    for (const r of roots) run(s.bin, ["start"], r, s.env);
    const seen = () => visibility(s.store, roots).map((x) => x.current);
    const until = async (f, ms) => { const end = now() + ms; while (now() < end) { try { if (f()) return true; } catch {} await sleep(50); } return false; };
    if (!(await until(() => seen().every((c) => c >= 200), 180000))) throw Error(`join ${seen()}`);
    await sleep(11000);
    run("git", ["checkout", "-q", "--", "."], s.roots[0], s.env);
    const pass = go(s.bin, ["run", "--all", "--wait", "600000"], s.roots[0], s.env);
    await until(() => visibility(s.store, [s.roots[0]])[0].current >= FILES - 5, 300000);
    const before = seen(), at = now();
    const broken = files.slice(-5);
    if (kind === "restart") {
      if (!pids(s).length) throw Error("no daemon to kill");
      for (const p of pids(s)) process.kill(Number(p), "SIGKILL");
      await pass;
      for (const r of [...roots, s.roots[0]]) run(s.bin, ["start"], r, s.env, true);
    } else for (const f of broken) appendFileSync(join(roots[0], f), "\nimport { it as now } from \"vitest\";\nnow(\"is broken here\", () => { throw Error(\"broken\"); });\n");
    const want = kind === "edit" ? [FILES - 5, FILES, FILES] : [FILES, FILES, FILES];
    // An old pass that counts for a broken test, at any time from two seconds after the edit on.
    let wrong = 0;
    const bad = () => { const db = new DatabaseSync(join(s.store, "store.sqlite"), { readOnly: true }); try { return db.prepare(`SELECT count(*) n FROM known_states s JOIN checks c ON c.id=s.check_id WHERE s.worktree_id=? AND s.validity='current' AND c.kind='file' AND c.test_path IN (${broken.map(() => "?")}) AND NOT EXISTS (SELECT 1 FROM known_states x JOIN checks d ON d.id=x.check_id WHERE x.worktree_id=s.worktree_id AND d.test_path=c.test_path AND x.outcome='fail')`).get(idOf(roots[0]), ...broken).n; } finally { db.close(); } };
    const all = await until(() => { if (kind === "edit" && now() - at > 2000) wrong = Math.max(wrong, bad()); return JSON.stringify(seen()) === JSON.stringify(want); }, 60000);
    await sleep(3000);
    const status = kind === "edit" ? run(s.bin, ["status", "--wait", "60000", ...broken], roots[0], s.env, true) : null;
    const db = new DatabaseSync(join(s.store, "store.sqlite"), { readOnly: true });
    const runs = roots.map((r) => db.prepare("SELECT count(*) n FROM runs WHERE worktree_id=?").get(idOf(r)).n); db.close();
    say({ kind, side: name, part, round: i, before, after: seen(), all: all ? Math.round(now() - at - 3000) : null, wrong, ends: kind === "edit" ? bad() : null, status: status?.status, runs });
    if (kind === "edit") await pass;
    for (const r of s.roots) stop(s, r);
  }
} else if (kind === "rest") {
  // Joined at 200 of 500 and gone to rest; then the first one stores the other 300. What does it say when asked?
  for (let i = 0; i < joins; i++) for (const name of order(i, ["old", "new", "stable"])) {
    const s = side(name, `rest${i}`);
    const roots = [0, 1].map(() => addTree(s));
    const files = run("git", ["ls-files"], s.roots[0], s.env).stdout.split("\n").filter((f) => /\.test\.[mc]?[jt]sx?$/.test(f));
    for (const f of files.slice(200)) appendFileSync(join(s.roots[0], f), "\n// other\n");
    run(s.bin, ["start"], s.roots[0], s.env);
    await go(s.bin, ["run", "--all", "--wait", "600000"], s.roots[0], s.env);
    for (const r of roots) run(s.bin, ["start"], r, s.env);
    const seen = () => visibility(s.store, roots).map((x) => x.current);
    for (const end = now() + 60000; now() < end && !seen().every((c) => c >= 200); ) await sleep(200);
    await sleep(140000);
    const atRest = seen();
    run("git", ["checkout", "-q", "--", "."], s.roots[0], s.env);
    const r = await go(s.bin, ["run", "--all", "--wait", "600000"], s.roots[0], s.env);
    await sleep(15000);
    const untouched = seen(), cpu0 = name === "stable" ? 0 : daemonCpu(s), t0 = now();
    await sleep(20000);
    const idle = name === "stable" ? null : +((daemonCpu(s) - cpu0) / ((now() - t0) / 1000)).toFixed(5);
    const asked = [];
    for (const k of [0, 1, 2]) { const t = now(); const st = run(s.bin, ["status"], roots[0], s.env, true); asked.push({ ms: Math.round(now() - t), code: st.status, text: st.stdout.slice(0, 700), stored: seen() }); await sleep(k ? 10000 : 2000); }
    const t = now(); const w = run(s.bin, ["status", "--wait", "60000", ...files.slice(-3)], roots[1], s.env, true);
    say({ kind, side: name, round: i, code: r.code, atRest, untouched, idle, asked, waited: { ms: Math.round(now() - t), code: w.status, text: w.stdout.slice(0, 700), stored: seen() } });
    for (const r of s.roots) stop(s, r);
  }
} else if (kind === "wake") {
  // Three worktrees at 200 of 500 are at rest while the first one stores the other 300. Each is then used in one way.
  const { DatabaseSync } = await import("node:sqlite");
  for (let i = 0; i < joins; i++) for (const name of order(i + Number(part), ["old", "new", "stable"])) {
    const s = side(name, `wake${i}`);
    const roots = [0, 1, 2].map(() => addTree(s));
    const files = run("git", ["ls-files"], s.roots[0], s.env).stdout.split("\n").filter((f) => /\.test\.[mc]?[jt]sx?$/.test(f));
    for (const f of files.slice(200)) appendFileSync(join(s.roots[0], f), "\n// other\n");
    run(s.bin, ["start"], s.roots[0], s.env);
    await go(s.bin, ["run", "--all", "--wait", "600000"], s.roots[0], s.env);
    for (const r of roots) run(s.bin, ["start"], r, s.env);
    const seen = () => visibility(s.store, roots).map((x) => x.current);
    for (const end = now() + 60000; now() < end && !seen().every((c) => c >= 200); ) await sleep(200);
    await sleep(140000);
    run("git", ["checkout", "-q", "--", "."], s.roots[0], s.env);
    await go(s.bin, ["run", "--all", "--wait", "600000"], s.roots[0], s.env);
    await sleep(15000);
    const untouched = seen();
    const tool = (r, id, k) => { const t = { tool_name: "Bash", tool_input: { command: "ls" }, tool_use_id: `t${k}` };
      return { pre: hook(s, r, "pre-tool-use", { session_id: id, hook_event_name: "PreToolUse", ...t }), batch: hook(s, r, "post-tool-batch", { session_id: id, hook_event_name: "PostToolBatch", tool_calls: [{ ...t, tool_output: "", tool_output_error: false }] }) }; };
    const start = (r, id) => hook(s, r, "session-start", { session_id: id, hook_event_name: "SessionStart", source: "startup" });
    const status = (r) => { const x = run(s.bin, ["status"], r, s.env, true); return { code: x.status, text: x.stdout.slice(0, 900) }; };
    const uses = [["session start", (r) => start(r, "w0")], ["status", status], ["tool call", (r) => tool(r, "w2", 1)]];
    for (const [k, [use, act]] of uses.entries()) {
      const count = () => seen()[k], t = now(), first = act(roots[k]), took = Math.round(now() - t);
      let all = null;
      while (now() - t < 45000) { if (count() === FILES) { all = Math.round(now() - t); break; } await sleep(50); }
      const db = new DatabaseSync(join(s.store, "store.sqlite"), { readOnly: true });
      const runs = db.prepare("SELECT count(*) n FROM runs WHERE worktree_id=?").get(idOf(roots[k])).n; db.close();
      say({ kind, side: name, part, round: i, use, untouched: untouched[k], took, first, all, stored: count(), runs, thenTool: tool(roots[k], `w${k}`, 2), thenStatus: status(roots[k]) });
    }
    for (const r of s.roots) stop(s, r);
  }
} else if (kind === "moved") {
  // B has taken over all 500, then the peer edits. What is B told, and does B run anything?
  const { DatabaseSync } = await import("node:sqlite");
  let turn = 0;
  const FORMS = [["stable", "after"], ["old", "after"], ["new", "after"], ["new", "before"]];
  const shift = [...FORMS.slice(Number(part)), ...FORMS.slice(0, Number(part))];
  for (const [name, when] of shift) for (const edit of ["all", "one"]) {
    const s = side(name, `${when}-${edit}`);
    const b = addTree(s);
    const tests = run("git", ["ls-files"], s.roots[0], s.env).stdout.split("\n").filter((f) => /\.test\.[mc]?[jt]sx?$/.test(f));
    const count = () => visibility(s.store, [b])[0].current;
    const sess = (id) => ({ session_id: `${id}` });
    run(s.bin, ["start"], s.roots[0], s.env);
    if (when === "before") {
      run(s.bin, ["start"], b, s.env);
      for (const end = now() + 60000; now() < end; await sleep(200)) if (visibility(s.store, [b])[0].inventory === FILES) break;
      await sleep(3000);
    }
    await go(s.bin, ["run", "--all", "--wait", "600000"], s.roots[0], s.env);
    if (when === "after") run(s.bin, ["start"], b, s.env);
    const full = await (async () => { for (const end = now() + 90000; now() < end; await sleep(200)) if (count() === FILES) return true; return false; })();
    await sleep(3000);
    const runs = () => { const db = new DatabaseSync(join(s.store, "store.sqlite"), { readOnly: true }); try { return db.prepare("SELECT count(*) n FROM runs WHERE worktree_id=?").get(idOf(b)).n; } finally { db.close(); } };
    const say2 = (at, fresh) => {
      const id = fresh ?? "first";
      const row = { kind, side: name, when, edit, part, at, runsBefore: runs(), stored: count() };
      if (fresh) row.start = hook(s, b, "session-start", { ...sess(id), hook_event_name: "SessionStart", source: "startup" });
      const tool = { tool_name: "Bash", tool_input: { command: "ls" }, tool_use_id: `t${++turn}` };
      row.pre = hook(s, b, "pre-tool-use", { ...sess(id), hook_event_name: "PreToolUse", ...tool });
      row.batch = hook(s, b, "post-tool-batch", { ...sess(id), hook_event_name: "PostToolBatch", tool_calls: [{ ...tool, tool_output: "", tool_output_error: false }] });
      const st = run(s.bin, ["status"], b, s.env, true); row.status = { code: st.status, text: st.stdout.slice(0, 1500) };
      row.peer = visibility(s.store, [s.roots[0]])[0].current; row.storedAfter = count(); row.runsAfter = runs();
      say(row);
    };
    say2("before the edit", "first");
    if (!full) say({ kind, side: name, when, edit, part, at: "B never had all" });
    appendFileSync(join(s.roots[0], edit === "all" ? "src/core.ts" : tests[0]), "\n// the peer edits\n");
    const t = now();
    const wait = async (ms) => { while (now() - t < ms) await sleep(50); };
    hook(s, s.roots[0], "session-start", { ...sess("peer"), hook_event_name: "SessionStart", source: "startup" });
    hook(s, s.roots[0], "post-tool-batch", { ...sess("peer"), hook_event_name: "PostToolBatch", tool_calls: [{ tool_name: "Edit", tool_input: { file_path: join(s.roots[0], edit === "all" ? "src/core.ts" : tests[0]), old_string: "x", new_string: "y" }, tool_use_id: `p${++turn}`, tool_output: "ok", tool_output_error: false }] });
    say2("at once", "second");
    await wait(20000); say2("20 s, no new session");
    await wait(60000); say2("60 s", "third");
    for (const end = now() + 60000; now() < end; await sleep(500)) if (visibility(s.store, [s.roots[0]])[0].current === FILES) break;
    await sleep(15000); say2("peer done and 15 s", "fourth");
    for (const r of s.roots) stop(s, r);
  }
} else if (kind === "passcrowd" || kind === "restcrowd") {
  // The first worktree's first pass, alone and with 29 others at the same content. Whole machine, and each side.
  const OTHERS = Number(process.env.OTHERS ?? 29);
  const TRACE = "/tmp/rest-trace";
  const traced = () => { try { return readFileSync(TRACE, "utf8").split("\n").filter(Boolean); } catch { return []; } };
  /** How often each reason, and in how many worktrees. */
  const reasons = (from) => { const m = {}; for (const l of traced().slice(from)) { const [, tree, why, more] = l.split("\t"); const key = why === "growth" || why === "batch" ? `${why}: ${more.slice(0, 140)}` : `${why}: ${more.slice(0, 400)}`; (m[key] ??= { n: 0, trees: new Set() }).n++; m[key].trees.add(tree); } return Object.entries(m).map(([why, x]) => ({ why, n: x.n, trees: x.trees.size })); };
  const sides = (process.env.SIDES ?? "old,new,stable").split(",").map((name) => { const s = side(name, "pc"); for (let i = 0; i < OTHERS; i++) addTree(s); return s; });
  const lines = () => readdirSync("/tmp/join-marks").reduce((n, f) => n + readFileSync(join("/tmp/join-marks", f), "utf8").length, 0);
  const cpu = (s) => (s.name === "stable" ? 0 : daemonCpu(s));
  const busy = () => { const f = readFileSync("/proc/stat", "utf8").split("\n")[0].trim().split(/\s+/).slice(1).map(Number); return (f[0] + f[1] + f[2] + f[5] + f[6]) / 100; };
  /** Later passes of the same worktree, with the others at rest again: an edit of every file's import, twice. */
  async function second(s, trees, runners) {
    for (const n of process.env.SECOND.split(",").map(Number)) {
      const t0 = now(); while (now() - t0 < 135000 || (runners() > 0 && now() - t0 < 240000)) await sleep(2000);
      await quiet();
      const rest = runners(), seen = traced().length, a = { t: now(), c: cpu(s), b: busy(), l: lines(s) };
      if (n === 3) writeFileSync(join(s.roots[0], "test/brand-new.test.ts"), `import { expect, it } from "vitest";\nimport { core } from "../src/core.js";\nit("new", () => expect(core(8)).toBe(1));\n`);
      else if (n === 4) writeFileSync(join(s.roots[0], "test/m3.test.ts"), `import { readFileSync } from "node:fs";\nimport { expect, it } from "vitest";\nit("reads", () => expect(readFileSync("package.json", "utf8")).toContain("name"));\n`);
      else { const file = join(s.roots[0], "src/core.ts"); writeFileSync(file, `${readFileSync(file, "utf8")}\nexport const extra${n} = ${n};\n`); }
      await sleep(1000);
      const r = await go(s.bin, ["run", "--all", "--wait", "600000"], s.roots[0], s.env);
      await sleep(15000);
      const f = (x) => +x.toFixed(2);
      say({ kind: "edit", modules: process.env.MODULES ?? "link", side: s.name, part, n, others: trees.length, runners: rest, code: r.code, took: f((now() - a.t) / 1000), daemon: f(cpu(s) - a.c), machine: f(busy() - a.b), listings: lines(s) - a.l, woke: reasons(seen) });
    }
  }
  let k = Number(part);
  for (let i = 0; i < joins; i++) for (const s of order(i + k, sides)) for (const others of order(i + k, [0, OTHERS])) {
    // Nothing is kept from the round before: this probe made the store and nobody else reads it.
    rmSync(s.store, { recursive: true, force: true });
    const trees = s.roots.slice(1, 1 + others);
    run(s.bin, ["start"], s.roots[0], s.env);
    for (const r of trees) run(s.bin, ["start"], r, s.env);
    const open = [s.roots[0], ...trees];
    for (const end = now() + 900000; ; await sleep(500)) { if (now() > end) throw Error("not listed"); try { if (visibility(s.store, open).every((r) => r.inventory === FILES)) break; } catch {} }
    const session = others ? hook(s, trees[0], "session-start", {session_id:"w2",hook_event_name:"SessionStart",source:"startup"}) : null;
    // At rest a worktree has no runner. That comes two minutes after its last use.
    const runners = () => readdirSync("/proc").filter((p) => { try { return /^\d+$/.test(p) && readFileSync(`/proc/${p}/environ`, "utf8").includes(`HOME=${s.env.HOME}\0`) && readlinkSync(`/proc/${p}/exe`).split("/").pop().startsWith("node"); } catch { return false; } }).length;
    const before = runners(), t0 = now();
    if (kind === "restcrowd") { while (now() - t0 < 130000 || (runners() > 0 && now() - t0 < 200000)) await sleep(2000); }
    const rested = { before, after: runners(), waited: Math.round((now() - t0) / 1000) };
    await quiet();
    const seen = traced().length;
    const a = { t: now(), c: cpu(s), b: busy(), l: lines(s) };
    const r = await go(s.bin, ["run", "--all", "--wait", "600000"], s.roots[0], s.env);
    const m = { t: now(), c: cpu(s), b: busy(), l: lines(s) };
    let all = null;
    while (now() - m.t < 15000) { if (all === null && trees.length && visibility(s.store, trees).every((x) => x.current === FILES)) all = Math.round(now() - m.t); await sleep(250); }
    const e = { t: now(), c: cpu(s), b: busy(), l: lines(s) };
    const f = (x) => +x.toFixed(2);
    say({ kind, side: s.name, part, round: i, others, rested, code: r.code, pass: f((m.t - a.t) / 1000), daemon: s.name === "stable" ? null : f(m.c - a.c), machine: f(m.b - a.b), listings: m.l - a.l,
      afterDaemon: s.name === "stable" ? null : f(e.c - m.c), afterMachine: f(e.b - m.b), afterListings: e.l - m.l, othersAll: all, current: visibility(s.store, trees).map((x) => x.current), woke: reasons(seen) });
    if (process.env.SECOND && others) await second(s, trees, runners);
    if (others) {
    const tool = (r, id, k) => { const t = { tool_name: "Bash", tool_input: { command: "ls" }, tool_use_id: `t${k}` };
      return { pre: hook(s, r, "pre-tool-use", { session_id: id, hook_event_name: "PreToolUse", ...t }), batch: hook(s, r, "post-tool-batch", { session_id: id, hook_event_name: "PostToolBatch", tool_calls: [{ ...t, tool_output: "", tool_output_error: false }] }) }; };
      const root = trees[0], count = () => visibility(s.store, [root])[0].current;
      const untouched = count(), t = now(), first = tool(root, "w2", 1), took = Math.round(now() - t);
      let all = null;
      while (now() - t < 45000) { if (count() === FILES) { all = Math.round(now() - t); break; } await sleep(50); }
      say({kind: "wake", side: s.name, part, round: i, others, use: "tool call", session, untouched, took, first, all, stored: count()});
    }
    for (const r of open) stop(s, r);
    await sleep(4000);
  }
} else throw Error(kind);
for (const f of ["rust.jsonl", "ts.jsonl"]) if (existsSync(join(MARKS, f))) cpSync(join(MARKS, f), join(out, f));
writeFileSync(join(out, "done"), String(rows.length));

if (existsSync("/tmp/rest-trace")) cpSync("/tmp/rest-trace", join(out, "rest-trace"));
