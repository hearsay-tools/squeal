// use.mjs <vitest|node> <beta checkout> <beta package folder> <beta version> <out folder>
// Stable as a user installs it, the beta over it, back, and the beta again, with the hook
// commands each version registered with Claude Code. Every wait has an end; a step that fails is noted.
import { spawn, spawnSync } from "node:child_process";
import { cpSync, existsSync, mkdirSync, readFileSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
const [kind, checkout, pkg, version, outDir] = process.argv.slice(2);
const FILES = 100, EDITS = 20, sleep = (ms) => new Promise((r) => setTimeout(r, ms));
mkdirSync(outDir, { recursive: true });
const base = join(realpathSync("/tmp"), `sq-${kind}`); rmSync(base, { recursive: true, force: true }); mkdirSync(`${base}/home`, { recursive: true });
const home = `${base}/home`, one = `${home}/work/one`, two = `${home}/work/two`, bin = `${home}/.local/bin`;
const env = { PATH: `${bin}:${process.env.PATH}`, HOME: home, LANG: "en_US.UTF-8", USER: process.env.USER, SHELL: "/bin/bash", ...(process.env.TMPDIR ? { TMPDIR: process.env.TMPDIR } : {}) };
const lines = [], data = { kind, version, platform: process.platform, phases: {} };
const say = (...a) => { const s = a.map((x) => (typeof x === "string" ? x : JSON.stringify(x))).join(" "); console.log(new Date().toISOString().slice(11, 19), s); lines.push(s); };
const save = () => writeFileSync(`${outDir}/${kind}.json`, JSON.stringify(data, null, 1));
const sh = (cmd, args, o = {}) => { const t = Date.now(), r = spawnSync(cmd, args, { cwd: o.cwd ?? one, env: { ...env, ...o.env }, encoding: "utf8", timeout: o.ms ?? 120000, input: o.input, maxBuffer: 1 << 28 }); return { code: r.status ?? r.signal ?? String(r.error), ms: Date.now() - t, out: (r.stdout ?? "") + (r.stderr ?? ""), stdout: r.stdout ?? "" }; };
const git = (cwd, ...a) => { const r = sh("git", ["-c", "user.name=t", "-c", "user.email=t@example.org", ...a], { cwd }); if (r.code) throw Error(`git ${a}: ${r.out}`); return r; };
const w = (p, t, d = one) => { mkdirSync(dirname(join(d, p)), { recursive: true }); writeFileSync(join(d, p), t); };
const src = (i, v) => `export const v = "${v}";\n`, q = (a, p) => { const s = [...a].sort((x, y) => x - y); return s.length ? s[Math.min(s.length - 1, Math.floor(s.length * p))] : null; };
const stat = (a) => ({ n: a.length, median: q(a, 0.5), max: q(a, 1) });

function project() {
  mkdirSync(one, { recursive: true });
  w(".gitignore", "node_modules\n"); w("src/shared.mjs", 'export const shared = "ok";\n');
  w("package.json", JSON.stringify({ name: "p", private: true, type: "module", ...(kind === "vitest" ? { devDependencies: { vitest: "5.0.3" } } : {}) }));
  for (let i = 0; i < FILES; i++) {
    w(`src/m${i}.mjs`, src(i, "ok"));
    w(`tests/t${i}.test.mjs`, `import { ${kind === "vitest" ? "test } from \"vitest\"" : "test } from \"node:test\""};\nimport { v } from "../src/m${i}.mjs";\nimport { shared } from "../src/shared.mjs";\ntest("case${i}x", () => { if (v !== "ok" || shared !== "ok") throw new Error("RED " + v + shared); });\n`);
  }
  w("squeal.config.json", JSON.stringify({ ...(kind === "node" ? { nodeTest: [{ name: "app", include: ["tests/*.test.mjs"] }] } : {}), baseline: { onStart: "lookup-then-run-missing" } }));
  if (kind === "vitest") { w("vitest.config.mjs", 'export default { test: { include: ["tests/*.test.mjs"] } };\n'); const r = sh("npm", ["install", "--no-audit", "--no-fund"], { ms: 300000 }); if (r.code) throw Error(r.out); }
  git(one, "init", "-q", "-b", "main"); git(one, "add", "."); git(one, "commit", "-qm", "one");
  git(one, "checkout", "-qb", "other"); for (let i = 40; i < 45; i++) w(`src/m${i}.mjs`, src(i, "bad")); w("src/shared.mjs", 'export const shared = "ok"; // other\n'); git(one, "commit", "-qam", "two"); git(one, "checkout", "-q", "main");
}
/** {file: pass|fail} from the runner itself. */
function direct(cwd) {
  if (kind === "vitest") { const f = `${base}/direct.json`; rmSync(f, { force: true }); sh("npx", ["--no-install", "vitest", "run", "--reporter=json", `--outputFile=${f}`], { cwd }); return Object.fromEntries(JSON.parse(readFileSync(f, "utf8")).testResults.map((r) => [`tests/${r.name.split("/tests/").pop()}`, r.status === "passed" ? "pass" : "fail"])); }
  const r = {}; for (let i = 0; i < FILES; i++) r[`tests/t${i}.test.mjs`] = null;
  const o = sh("node", ["--test", "--test-reporter=tap", "tests/*.test.mjs"], { cwd }).stdout; for (const m of o.matchAll(/^\s*(not ok|ok) \d+ - case(\d+)x/gm)) r[`tests/t${m[2]}.test.mjs`] = m[1] === "ok" ? "pass" : "fail"; return r;
}
const launcher = () => `${bin}/squeal`;
const sq = (cwd, ...a) => sh(launcher(), a, { cwd, ms: 90000 });
function told(cwd, wait) {
  const r = sq(cwd, "status", ...(wait ? ["--wait", String(wait)] : []), ".", "--json"); let j; try { j = JSON.parse(r.stdout.slice(r.stdout.indexOf("{"))); } catch { return { err: r.out.slice(0, 400), files: {} }; }
  const f = j.selection?.testFiles ?? []; return { n: f.length, files: Object.fromEntries(f.filter((x) => x.state === "current" && x.verdict).map((x) => [x.path, x.verdict])) };
}
async function settled(cwd, sec = 45) { const t = Date.now(); let r; do { r = told(cwd, 4000); if (r.n === FILES && Object.keys(r.files).length === FILES) return { ms: Date.now() - t, ...r }; await sleep(100); } while (Date.now() - t < sec * 1000); return { ms: null, ...r }; }
async function compare(p, name, cwd) { const s = await settled(cwd), d = direct(cwd); const wrong = Object.entries(s.files).filter(([k, v]) => d[k] && d[k] !== v).map(([k, v]) => `${k}: ${v}, runner ${d[k]}`); if (s.ms === null) { const x = sq(cwd, "status"); (p.unsettled ??= {})[name] = x.out.slice(0, 1500); say(" not settled:", x.out.slice(0, 600)); } p.compare[name] = { settledMs: s.ms, told: Object.keys(s.files).length, runner: Object.values(d).filter(Boolean).length, failing: Object.values(d).filter((x) => x === "fail").length, wrong, ...(s.err ? { err: s.err } : {}) }; say(" compare", name, p.compare[name]); }

/** The commands Claude Code would run for one event: enabled plugins and settings. */
function hooks(event) {
  const out = [], rd = (p) => { try { return JSON.parse(readFileSync(p, "utf8")); } catch { return {}; } };
  const settings = rd(`${home}/.claude/settings.json`), add = (h, root) => { for (const g of h?.[event] ?? []) for (const x of g.hooks) out.push({ ...x, root }); };
  add(settings.hooks);
  const inst = rd(`${home}/.claude/plugins/installed_plugins.json`).plugins ?? {};
  for (const [id, on] of Object.entries(settings.enabledPlugins ?? {})) if (on) { const root = (inst[id]?.[0] ?? {}).installPath; if (root) add(rd(`${root}/hooks/hooks.json`).hooks, root); }
  return out;
}
const waiting = [];
function fire(event, cwd, extra = {}, sid = "s1") {
  const input = JSON.stringify({ session_id: sid, transcript_path: "/dev/null", cwd, hook_event_name: event, permission_mode: "default", ...extra }), t0 = Date.now();
  const all = hooks(event).map((h) => new Promise((done) => {
    const sub = (s) => s.replaceAll("${CLAUDE_PLUGIN_ROOT}", h.root ?? "");
    const e = { ...env, CLAUDE_PROJECT_DIR: cwd, ...(h.root ? { CLAUDE_PLUGIN_ROOT: h.root, CLAUDE_PLUGIN_DATA: `${home}/.claude/plugins/data/squeal-hearsay` } : {}) };
    const p = h.args ? spawn(sub(h.command), h.args.map(sub), { cwd, env: e }) : spawn("/bin/sh", ["-c", sub(h.command)], { cwd, env: e });
    let so = "", se = ""; p.stdout.on("data", (d) => (so += d)); p.stderr.on("data", (d) => (se += d)); p.stdin.on("error", () => {}); p.stdin.end(input); p.on("error", (x) => done({ err: String(x), ms: 0, so: "", se: "" }));
    if (h.asyncRewake || h.async) { waiting.push(p); p.told = () => so + se; done(null); return; }
    const kill = setTimeout(() => { p.kill("SIGKILL"); done({ ms: Date.now() - t0, late: true, so, se }); }, (h.timeout ?? 60) * 1000);
    p.on("close", (code) => { clearTimeout(kill); done({ ms: Date.now() - t0, code, so, se }); });
  }));
  return Promise.all(all).then((r) => { r = r.filter(Boolean); const text = r.map((x) => { try { const j = JSON.parse(x.so); return [j.reason, j.systemMessage, j.hookSpecificOutput?.additionalContext, j.hookSpecificOutput?.permissionDecisionReason].filter(Boolean).join("\n"); } catch { return x.so; } }).filter(Boolean).join("\n"); return { n: all.length, ms: Math.max(0, ...r.map((x) => x.ms)), late: r.some((x) => x.late), code: r.map((x) => x.code), text, err: r.map((x) => x.se + (x.err ?? "")).join("").slice(0, 300) }; });
}
const tool = (cwd, f) => ({ tool_name: "Edit", tool_use_id: `u${Math.random()}`, tool_input: { file_path: join(cwd, f), old_string: "a", new_string: "b" } });
async function edit(p, cwd, i, value, want) {
  const f = `src/m${i}.mjs`, x = tool(cwd, f), before = await fire("PreToolUse", cwd, x); p.hook.PreToolUse.push(before.ms);
  w(f, src(i, value), cwd); const t = Date.now(); let r = await fire("PostToolUse", cwd, { ...x, tool_response: { filePath: x.tool_input.file_path } }); if (r.n) p.hook.PostToolUse.push(r.ms);
  const re = new RegExp(`${want}[^\\n]*(t${i}\\.test|case${i}x)|(t${i}\\.test|case${i}x)[^\\n]*\\n?[^\\n]*${want}`, "i");
  let text = before.text + r.text, late = before.late || r.late;
  while (Date.now() - t < 20000) { if (re.test(text)) return { ms: Date.now() - t, text, late }; r = await fire("PostToolBatch", cwd, { tool_calls: [{ ...x, tool_response: "ok" }] }); p.hook.PostToolBatch.push(r.ms); text += r.text; late ||= r.late; if (!re.test(text)) await sleep(100); }
  return { ms: null, text, late };
}
const procs = () => { const all = sh("ps", ["-axww", "-o", "pid=,ppid=,rss=,command="], { cwd: "/" }).out.split("\n").map((l) => /^\s*(\d+)\s+(\d+)\s+(\d+)\s+(.*)$/.exec(l)).filter(Boolean).map((m) => ({ pid: +m[1], ppid: +m[2], mb: Math.round(m[3] / 1024), cmd: m[4] })); const own = new Set(all.filter((p) => p.cmd.includes(home) && p.pid !== process.pid && !p.cmd.includes("use.mjs")).map((p) => p.pid)); for (let k = 0; k < 6; k++) for (const p of all) if (own.has(p.ppid)) own.add(p.pid); return all.filter((p) => own.has(p.pid) && !waiting.some((c) => c.pid === p.pid || c.pid === p.ppid)); };
const short = (p) => `${p.mb} MB ${p.cmd.replaceAll(home, "~").slice(0, 140)}`;

async function phase(name, full) {
  const p = (data.phases[name] = { hook: { SessionStart: [], UserPromptSubmit: [], PreToolUse: [], PostToolUse: [], PostToolBatch: [], Stop: [] }, compare: {}, notes: [], samples: {} }); const step = async (what, f) => { try { await f(); } catch (e) { p.notes.push(`${what}: ${String(e.stack ?? e).slice(0, 500)}`); say(" ERROR", what, String(e).slice(0, 300)); } save(); };
  say(`== ${kind} ${name}`); p.version = sq(one, "--version").out.trim(); p.registered = Object.fromEntries(["SessionStart", "PreToolUse", "PostToolUse", "PostToolBatch", "Stop"].map((e) => [e, hooks(e).length])); say(" version", p.version, "hooks", p.registered);
  await step("session start", async () => { const t = Date.now(), r = await fire("SessionStart", one, { source: "startup" }, "s1"); p.hook.SessionStart.push(r.ms); p.samples.start = r.text.slice(0, 700) || `(empty) ${r.err}`; const s = await settled(one); p.firstPassMs = s.ms === null ? null : Date.now() - t; if (s.ms === null) p.notes.push(`first pass not complete: ${Object.keys(s.files).length} of ${s.n} told ${s.err ?? ""}`); say(" start", r.ms, "ms; first pass", p.firstPassMs); });
  await step("compare", () => compare(p, "main", one));
  await step("prompt", async () => { const r = await fire("UserPromptSubmit", one, { prompt: "go" }); p.hook.UserPromptSubmit.push(r.ms); });
  await step("edits", async () => { p.red = []; p.green = []; p.untold = []; for (let i = 0; i < (full ? EDITS : 5); i++) { const r = await edit(p, one, i, "bad", "FAIL"); r.ms === null ? p.untold.push(`red ${i}: ${r.text.slice(-300)}`) : p.red.push(r.ms); p.samples.red ??= r.text.slice(0, 700); const g = await edit(p, one, i, "ok", "PASS"); g.ms === null ? p.untold.push(`green ${i}: ${g.text.slice(-300)}`) : p.green.push(g.ms); p.samples.green ??= g.text.slice(0, 500); } say(" red", stat(p.red), "green", stat(p.green), "untold", p.untold.length, p.untold[0] ?? ""); });
  await step("compare after edits", () => compare(p, "after the edits", one));
  await step("stop hook", async () => { w("src/m30.mjs", src(30, "bad")); const t = Date.now(), b = await fire("PostToolBatch", one, { tool_calls: [{ ...tool(one, "src/m30.mjs"), tool_response: "ok" }] }); const r = await fire("Stop", one, { stop_hook_active: false }); p.hook.Stop.push(r.ms); p.samples.stop = r.text.slice(0, 500); const at = (x) => /case30x|t30\.test/.test(x), later = () => waiting.some((c) => at(c.told())); while (!at(b.text + r.text) && !later() && Date.now() - t < 20000) await sleep(100); p.stopTold = at(b.text) ? "with the tool call" : at(r.text) ? "by the stop" : later() ? `by the call that wakes the agent, ${Date.now() - t} ms` : false; w("src/m30.mjs", src(30, "ok")); await settled(one); const c = await fire("Stop", one, { stop_hook_active: false }); p.hook.Stop.push(c.ms); say(" stop told", p.stopTold, r.ms, "ms"); });
  if (full) {
    await step("branch switch", async () => { git(one, "checkout", "-q", "other"); await compare(p, "branch other", one); git(one, "checkout", "-q", "main"); await compare(p, "back on main", one); });
    await step("second worktree", async () => { if (!existsSync(two)) { git(one, "worktree", "add", "-q", two, "--detach"); if (kind === "vitest") cpSync(`${one}/node_modules`, `${two}/node_modules`, { recursive: true, verbatimSymlinks: true }); } const r = await fire("SessionStart", two, { source: "startup" }, "s2"); p.hook.SessionStart.push(r.ms); await compare(p, "second worktree", two); const e = await edit(p, two, 50, "bad", "FAIL"); p.secondRedMs = e.ms; await compare(p, "second worktree, red", two); w("src/m50.mjs", src(50, "ok"), two); await compare(p, "main beside it", one); });
    await step("idle memory", async () => { await sleep(75000); const l = procs(); p.idle = { mb: l.reduce((n, x) => n + x.mb, 0), list: l.map(short) }; say(" idle", p.idle); });
  }
  await step("stop", async () => { for (const c of waiting.splice(0)) c.kill("SIGKILL"); const r = sq(one, "stop"); if (existsSync(two)) sq(two, "stop"); await sleep(4000); const l = procs(); p.stop = { code: r.code, ms: r.ms, out: r.out.slice(0, 300), left: l.map(short) }; say(" squeal stop", p.stop); for (const x of l) try { process.kill(x.pid, "SIGKILL"); } catch {} });
  for (const [k, v] of Object.entries(p.hook)) p.hook[k] = stat(v); save();
}
const act = (name, f) => { const r = f(); data[name] = { code: r.code, ms: r.ms, out: r.out.slice(-2500) }; say(`-- ${name}: exit ${r.code}, ${r.ms} ms\n${r.out.slice(-1500)}`); save(); return r; };

try {
  project(); const d = direct(one); say("runner alone:", Object.values(d).filter((x) => x === "pass").length, "pass");
  const install = `${base}/install-stable.sh`; sh("curl", ["-fsSL", "-o", install, "https://github.com/hearsay-tools/squeal/releases/download/squeal--v0.1.812/install.sh"], { cwd: base });
  act("install stable", () => sh("sh", [install], { cwd: home, ms: 300000 }));
  if (process.env.QUICK) {
    act("install beta", () => sh("sh", [`${checkout}/install.sh`, "--prerelease", "--version", version, "--yes"], { cwd: home, env: { SQUEAL_RELEASE_SOURCE: pkg }, ms: 300000 }));
    const t = Date.now(); await fire("SessionStart", one, { source: "startup" }); const s = await settled(one); say("first pass with an empty store", s.ms === null ? null : Date.now() - t, "told", Object.keys(s.files).length);
    git(one, "worktree", "add", "-q", two, "--detach"); await fire("SessionStart", two, { source: "startup" }, "s2"); const s2 = await settled(two); say("second worktree", s2.ms, "told", Object.keys(s2.files).length, s2.ms === null ? sq(two, "status").out.slice(0, 1500) : "");
    await sleep(30000);
    const cpu = () => procs().map((x) => [x.pid, sh("ps", ["-o", "time=", "-p", String(x.pid)], { cwd: "/" }).out.trim(), x.cmd.replaceAll(home, "~").slice(0, 90)]);
    say("CPU time before", cpu()); await sleep(60000); say("CPU time after 60 s of rest", cpu());
    throw Error("quick run ends here");
  }
  await phase("stable", true);
  const beta = `${checkout}/install.sh`, local = { SQUEAL_RELEASE_SOURCE: pkg };
  if (kind === "node") {
    act("stable: squeal update --prerelease, as released", () => sh(launcher(), ["update", "--prerelease"], { cwd: one }));
    act("install.sh --prerelease of beta.225, as released", () => { sh("curl", ["-fsSL", "-o", `${base}/i225.sh`, "https://raw.githubusercontent.com/hearsay-tools/squeal/squeal--v0.2.0-beta.225/install.sh"], { cwd: base }); return sh("sh", [`${base}/i225.sh`, "--prerelease", "--version", "0.2.0-beta.225", "--yes"], { cwd: home }); });
  }
  act("install beta", () => sh("sh", [beta, "--prerelease", "--version", version, "--yes"], { cwd: home, env: local, ms: 300000 }));
  await phase("beta", true);
  if (kind === "node") act("beta: squeal update --prerelease, as released", () => sh(launcher(), ["update", "--prerelease"], { cwd: one }));
  act("rollback", () => sh("sh", [beta, "--rollback", "--yes"], { cwd: home, env: local, ms: 300000 }));
  await phase("stable again", false);
  act("install beta again", () => sh("sh", [beta, "--prerelease", "--version", version, "--yes"], { cwd: home, env: local, ms: 300000 }));
  await phase("beta again", false);
} catch (e) { data.fatal = String(e.stack ?? e); say("FATAL", data.fatal); }
save(); writeFileSync(`${outDir}/${kind}.txt`, lines.join("\n")); for (const x of procs()) try { process.kill(x.pid, "SIGKILL"); } catch {}
spawnSync("sh", ["-c", `find '${home}/work' -name '*.log' -path '*squeal*' | head -20 | xargs tail -n 60 > '${outDir}/${kind}-daemon.log' 2>&1`]); process.exit(0);
