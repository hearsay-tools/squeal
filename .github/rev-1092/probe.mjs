// Review of 032-1092, throwaway. node probe.mjs <kind> <rounds> <builds> <seed> <modules or -> <out>
import { spawn } from "node:child_process";
import { appendFileSync, mkdirSync, readFileSync, readdirSync, readlinkSync, writeFileSync, existsSync, unlinkSync } from "node:fs";
import { dirname, join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { createHash } from "node:crypto";

const [kind, n, builds, seedText, modules, out] = process.argv.slice(2);
const vitest = modules !== "-", ROUNDS = Number(n), SEED = Number(seedText);
mkdirSync(out, { recursive: true });
const now = () => performance.timeOrigin + performance.now();
const sleep = (ms) => new Promise((r) => setTimeout(r, Math.max(0, ms)));
const say = (row) => { appendFileSync(join(out, "rows.jsonl"), JSON.stringify(row) + "\n"); console.log(JSON.stringify(row)); };
let s0 = SEED * 7919 + 17;
const rnd = () => { s0 = (s0 * 1103515245 + 12345) % 2147483648; return s0 / 2147483648; };
const between = (a, b) => a + rnd() * (b - a);
const idOf = (root) => createHash("sha256").update(root).digest("hex").slice(0, 16);
const trace = () => { try { return readFileSync("/tmp/rv-trace", "utf8").split("\n").filter(Boolean).map((l) => { const [at, id, what] = l.split("\t"); return { at: Number(at), id, what }; }); } catch { return []; } };
const EXT = vitest ? "txt" : "mjs", val = (v) => (vitest ? v : `export default ${JSON.stringify(v)};`) + "\n";
const T1 = "t1.test.mjs", F = "f.test.mjs", OK = "ok.test.mjs";

const go = (cmd, args, cwd, env, input) => new Promise((ok) => {
  const c = spawn(cmd, args, { cwd, env, stdio: ["pipe", "pipe", "pipe"] });
  let text = "", err = ""; c.stdout.on("data", (d) => (text += d)); c.stderr.on("data", (d) => (err += d));
  const kill = setTimeout(() => c.kill("SIGKILL"), 120000);
  c.stdin.on("error", () => {}); c.stdin.end(input ?? "");
  c.on("close", (code) => { clearTimeout(kill); ok({ code, text, err, at: now() }); });
});
const sure = async (...a) => { const r = await go(...a); if (r.code !== 0) throw Error(`${a[0]} ${a[1].join(" ")}: ${r.code} ${r.text.slice(-600)} ${r.err.slice(-600)}`); return r; };

function test(flag, body) {
  const head = vitest ? `import { test } from "vitest";` : `import test from "node:test";`;
  return `${head}
import { existsSync, readFileSync } from "node:fs";
const on = () => existsSync(${JSON.stringify(flag)});
const read = async (name) => ${vitest ? `readFileSync(new URL("./" + name + ".txt", import.meta.url), "utf8").trim()` : `(await import("./" + name + ".mjs")).default`};
test("t", async () => { ${body} });
`;
}

/** wt0 learns, the others rest. In them, once the flag is there: t1 fails; f fails without it and, if `heals`, passes with it. */
async function clone(side, tag, count, heals) {
  const work = `/tmp/rv/${side}-${kind}${SEED}-${tag}`, plugin = join(builds, side, "plugin"), flag = join(work, "flag");
  const env = { HOME: join(work, "home"), PATH: `${dirname(process.execPath)}:/usr/local/bin:/usr/bin:/bin`, XDG_RUNTIME_DIR: join(work, "run"),
    XDG_CACHE_HOME: join(work, "cache"), TMPDIR: join(work, "tmp"), GIT_NO_REPLACE_OBJECTS: "1", SQUEAL_RUNNER_HOST: join(plugin, "dist/cli/squeal.mjs") };
  for (const d of [env.HOME, env.XDG_RUNTIME_DIR, env.XDG_CACHE_HOME, env.TMPDIR]) mkdirSync(d, { recursive: true, mode: 0o700 });
  const root = join(work, "wt0"); mkdirSync(root);
  const put = (at, name, text) => writeFileSync(join(at, name), text);
  const git = (at, ...a) => sure("git", ["-c", "user.name=p", "-c", "user.email=p@example.test", ...a], at, env);
  put(root, ".gitignore", "node_modules\n");
  put(root, "package.json", `{"type":"module"${vitest ? `,"devDependencies":{"vitest":"*"}` : ""}}`);
  if (vitest) put(root, "vitest.config.mjs", `export default { test: { include: ["*.test.mjs"] } };\n`);
  put(root, "squeal.config.json", JSON.stringify({ ...(vitest ? {} : { nodeTest: [{ name: "app", include: ["**/*.test.mjs"] }] }), coverage: { enabled: false }, runner: { hostIdleMinutes: 1 }, baseline: { onStart: "lookup-then-run-missing" } }));
  put(root, T1, test(flag, `if (on() && (await read("peer")) !== "good") throw Error("peer is bad");`));
  put(root, F, test(flag, `const own = await read("own"), second = on() ? await read("second") : ""; if (own !== "good" && second !== "heals") throw Error("own is bad");`));
  put(root, OK, test(flag, `if ((await read("own")).length < 1) throw Error("empty");`));
  for (const [k, v] of [["peer", "good"], ["own", "good"], ["second", "plain"]]) put(root, `${k}.${EXT}`, val(v));
  await git(root, "init", "-q", "-b", "main"); await git(root, "add", "-A"); await git(root, "commit", "-qm", "base");
  const roots = [root];
  for (let i = 1; i <= count; i++) {
    const r = join(work, `wt${i}`); await git(root, "worktree", "add", "-q", "-b", `w${i}`, r);
    put(r, `peer.${EXT}`, val("bad")); if (i % 2 === 0) put(r, `own.${EXT}`, val("bad")); if (heals) put(r, `second.${EXT}`, val("heals"));
    await git(r, "commit", "-qam", "own"); roots.push(r);
  }
  // As a symbolic link would be, but each worktree has its own.
  if (vitest) for (const r of roots) await sure("cp", ["-a", modules, join(r, "node_modules")], work, env);
  else for (const r of roots) mkdirSync(join(r, "node_modules"));
  const c = { side, tag, work, env, plugin, flag, roots, git, bin: join(builds, side, "squeal"), store: join(root, ".git/squeal/store.sqlite"), heals };
  c.cli = (r, ...a) => go(c.bin, a, r, env);
  c.hook = async (r, name, event, session, body = {}) => {
    const x = await go(c.bin, ["hook", process.env.HARNESS ?? "claude-code", name], r, { ...env, CLAUDE_PLUGIN_ROOT: plugin, CLAUDE_PROJECT_DIR: r, CLAUDE_CODE_SESSION_ATTENDED: process.env.ATTENDED ?? "0" }, JSON.stringify({ cwd: r, permission_mode: "default", session_id: session, hook_event_name: event, ...body }));
    let text = x.text; try { const j = JSON.parse(text); text = j.hookSpecificOutput?.additionalContext ?? j.reason ?? j.systemMessage ?? text; } catch {}
    return { code: x.code, text, err: x.err.slice(0, 300) };
  };
  let turn = 0;
  c.tool = async (r, session) => { const t = { tool_name: "Bash", tool_input: { command: "ls" }, tool_use_id: `t${++turn}` };
    const pre = await c.hook(r, "pre-tool-use", "PreToolUse", session, t);
    const post = await c.hook(r, "post-tool-batch", "PostToolBatch", session, { tool_calls: [{ ...t, tool_output: "", tool_output_error: false }] });
    return { code: post.code, text: pre.text + post.text, err: pre.err + post.err }; };
  c.start = (r, session) => c.hook(r, "session-start", "SessionStart", session, { source: "startup" });
  c.stop = (r, session) => c.hook(r, "stop", "Stop", session, { stop_hook_active: false });
  let db;
  c.read = (f) => { db ??= new DatabaseSync(c.store, { readOnly: true }); db.exec("PRAGMA busy_timeout=2000; BEGIN"); try { return f(db); } finally { db.exec("COMMIT"); } };
  /** In one snapshot: the growth stamp, and per worktree the key and the current result of each file. */
  c.look = () => c.read((d) => {
    const stamp = Number(d.prepare("SELECT value FROM meta WHERE key='dev.inventory.growth'").get()?.value ?? 0);
    const q = d.prepare(`SELECT k.path, k.key, (SELECT CASE WHEN sum(s.outcome='fail') THEN 'fail' ELSE min(s.outcome) END||':'||CASE WHEN count(DISTINCT s.validity)=1 THEN min(s.validity) ELSE group_concat(DISTINCT s.validity) END FROM checks c JOIN known_states s ON s.worktree_id=k.worktree_id AND s.check_id=c.id WHERE c.project=k.project AND c.test_path=k.path) state FROM test_file_keys k WHERE worktree_id=?`);
    return { stamp, trees: roots.map((r) => Object.fromEntries(q.all(idOf(r)).map((x) => [x.path, { key: x.key, state: x.state }]))) };
  });
  return c;
}
/** What each test really does in this worktree with the flag. */
const wants = (c, i, bad) => ({ [T1]: "fail", [F]: i % 2 === 0 && !(c.heals) ? "fail" : "pass", [OK]: "pass", ...bad });
async function truth(c, i) {
  const res = {};
  for (const f of [T1, F, OK]) { const r = vitest ? await go(process.execPath, [join(c.roots[i], "node_modules/vitest/vitest.mjs"), "run", f], c.roots[i], c.env) : await go(process.execPath, ["--test", f], c.roots[i], c.env); res[f] = r.code === 0 ? "pass" : "fail"; }
  return res;
}
const states = (tree) => Object.fromEntries([T1, F, OK].map((f) => [f, tree[f] ? `${tree[f].key ? "" : "nokey "}${tree[f].state}` : "none"]));
const right = (c, i, tree) => Object.entries(wants(c, i)).every(([f, o]) => tree[f]?.key && tree[f].state === `${o}:current`);
async function until(f, ms, step = 50) { const end = now() + ms; for (;;) { try { const x = f(); if (x) return x; } catch (e) { if (!/locked|busy|no such|unable to open/.test(String(e))) throw e; } if (now() > end) return null; await sleep(step); } }

/** Everything is listed and run; each resting worktree has a session that knows its failure. */
async function prepare(c) {
  for (const r of c.roots) await sure(c.bin, ["start"], r, c.env);
  await c.cli(c.roots[0], "run", "--all", "--wait", "60000");
  for (const r of c.roots.slice(1)) await c.cli(r, "run", "--all", "--wait", "60000");
  const before = await until(() => { const l = c.look(); return l.trees.every((t, i) => t[T1]?.state === "pass:current" && t[F]?.state === `${i % 2 === 0 && i ? "fail" : "pass"}:current`) && l; }, 60000);
  if (!before) throw Error(`not ready: ${JSON.stringify(c.look().trees.map(states))}`);
  c.told = {};
  for (const [i, r] of c.roots.entries()) if (i) c.told[i] = [await c.start(r, "s"), await c.tool(r, "s"), await c.stop(r, "s"), await c.stop(r, "s")].map((x) => x.text);
  if ((process.env.ONLY?.startsWith("childstop,") || process.env.ONLY?.startsWith("follow"))) {
    c.childStarts = await Promise.all(c.roots.slice(1).map(r => c.hook(r, "session-start", "SessionStart", "s", {source:"startup",agent_id:"child",agent_type:"researcher"})));
  }
  c.stamp = before.stamp;
}
const ids = (c) => c.roots.slice(1).map(idOf);
/** The last event of rest of each worktree says that it rests. */
const rested = (c) => { const t = trace(); return ids(c).every((id) => t.filter((e) => e.id === id && !e.what.startsWith("grow")).at(-1)?.what === "rest"); };
/** Watches from now: a pass of t1 (or of f where it fails) that counts after the learning is wrong. */
function watch(c) {
  const w = { wrong: [], samples: 0, grown: null, on: true, seen: {} };
  w.done = (async () => { while (w.on) { try { const l = c.look(); w.samples++;
    if (l.stamp > c.stamp && l.trees[1][T1]?.key !== undefined) { w.grown ??= now(); w.stamp = l.stamp;
      for (const [i, t] of l.trees.entries()) if (i) for (const [f, o] of Object.entries(wants(c, i))) {
        const st = t[f]; if (!st) continue; const label = `${st.key ? "key" : "nokey"} ${st.state}`; const seen = (w.seen[`${i} ${f}`] ??= []); if (seen.at(-1)?.[0] !== label) seen.push([label, Math.round(now() - w.grown)]);
        if (st.state === (o === "fail" ? "pass:current" : "fail:current") && c.learned(l, f)) w.wrong.push([i, f, label, Math.round(now() - w.grown)]); } }
  } catch (e) { w.error = String(e); } await sleep(15); } })();
  w.end = async () => { w.on = false; await w.done; };
  return w;
}
/** The new input of this file is in the shared list, so that a key which leaves it out is an old one. */
function learnedOf(c) { c.learned = (_, f) => { const name = f === T1 ? `peer.${EXT}` : `second.${EXT}`; return c.read((d) => d.prepare("SELECT value FROM meta WHERE key GLOB 'observed*'").all().some((r) => { try { const j = JSON.parse(r.value); const row = j[f] ?? {}; return JSON.stringify(row).includes(name) || (Array.isArray(j) && JSON.stringify(j).includes(name)); } catch { return r.value.includes(name); } })); }; }
async function learn(c, more = "") {
  writeFileSync(c.flag, "");
  for (const f of [T1, F]) appendFileSync(join(c.roots[0], f), `// ${more}${rnd()}\n`);
  return c.cli(c.roots[0], "run", "tests", T1, F, "--wait", "60000");
}
const events = (c, from) => c.roots.map((r, i) => trace().filter((e) => e.id === idOf(r) && e.at >= from).map((e) => `${e.what}@${Math.round(e.at - from)}`));
/** A text that calls the tests of a worktree good although t1 fails there. */
const lies = (text) => (/all 3 test files (are |matched )?/i.test(text) && !/FAIL[^\n]*t1\.test/.test(text) || /PASS\s+\S*t1\.test|no known failures/i.test(text) ? ["calls t1 good"] : []);
const close = async (c) => { for (const r of c.roots) await c.cli(r, "stop"); };

const USES = ["tool", "tools", "session", "stop", "status", "wait", "run"];
async function use(c, r, what) {
  const t = now(); let x;
  if (what === "tools") { const calls = []; for (let k = 0; k < 14; k++) { const y = await c.tool(r, "s"); calls.push([Math.round(now() - t), y.text.slice(0, 700)]); if (/FAIL[^\n]*t1\.test/.test(y.text)) break; await sleep(3000); } return { use: what, began: t, took: Math.round(now() - t), code: 0, calls, text: calls.map((y) => y[1]).join("\n--\n"), err: "" }; }
  if (what.startsWith("follow")) {
    const child = await c.hook(r, "stop", "SubagentStop", "s", {agent_id:"child",agent_type:"researcher",stop_hook_active:false});
    const gap = Number(process.env.GAP); await sleep(gap);
    const mt=now();
    const main=what === "followstop" ? await c.stop(r,"s") : await c.hook(r,"post-tool-batch","PostToolBatch","s",{tool_calls:[]});
    x={...main,child,gap,mainTook:Math.round(now()-mt)};
    return {use:what,began:t,took:Math.round(now()-t),...x};
  }
  else if (what === "childstop") x = await c.hook(r, "stop", "SubagentStop", "s", {agent_id:"child",agent_type:"researcher",stop_hook_active:false});
  else if (what === "before") x = await c.hook(r,"pre-tool-use","PreToolUse","s",{tool_name:"Bash",tool_input:{command:"ls"},tool_use_id:"direct1"});
  else if (what === "batch") x = await c.hook(r,"post-tool-batch","PostToolBatch","s",{tool_calls:[]});
  else if (what === "post") x = await c.hook(r,"post-tool-use","PostToolUse","s",{tool_name:"shell",tool_input:{command:"ls"},tool_use_id:"direct1"});
  else if (what === "tool") x = await c.tool(r, "s"); else if (what === "prompt") x = await c.hook(r, "user-prompt-submit", "UserPromptSubmit", "s", {prompt:"continue"}); else if (what === "session") x = await c.start(r, "new"); else if (what === "stop") x = await c.stop(r, "s");
  else if (what === "status") x = await c.cli(r, "status"); else if (what === "wait") x = await c.cli(r, "status", "--wait", "60000", T1, F); else x = await c.cli(r, "run", "tests", T1, F, "--wait", "60000");
  return { use: what, began: t, took: Math.round(now() - t), code: x.code, text: x.text.slice(0, 2500), err: x.err.slice(0, 300) };
}
async function roundA(side, tag, what, delay, heals) {
  const row = { kind, side, tag, runner: vitest ? "vitest" : "node", what, delay, heals };
  let c;
  try {
    c = await clone(side, tag, 2, heals); learnedOf(c); await prepare(c);
    if (!(await until(() => rested(c), 150000, 500))) throw Error("no rest");
    await c.tool(c.roots[0], "peer"); await sleep(1500);
    const from = now(), w = watch(c), pass = learn(c);
    if (!(await until(() => w.grown && trace().filter((e) => e.at >= from && ids(c).includes(e.id) && e.what.startsWith("grow quiet=true")).length >= (delay ? 2 : 0) , 60000, 5))) throw Error(`no learning: ${JSON.stringify(events(c, from))}`);
    if (delay) await sleep(delay);
    const atRest = c.look().trees.slice(1).map(states);
    const began = now(); let firstRight = {}; const track = until(() => { const l = c.look(); for (const i of [1, 2]) if (right(c, i, l.trees[i])) firstRight[i] ??= Math.round(now() - began); return firstRight[1] !== undefined && firstRight[2] !== undefined; }, 50000);
    const uses = await Promise.all([1, 2].map((i) => use(c, c.roots[i], what)));
    await track;
    const l0 = await until(() => { const l = c.look(); return [1, 2].every((i) => right(c, i, l.trees[i])) && l; }, 100);
    const rightAt = l0 ? Math.round(now() - uses[0].began) : null;
    const p = await pass;
    // Is all of it told, each once? The session of before goes on.
    const later = {};
    for (const i of [1, 2]) later[i] = [await c.tool(c.roots[i], "s"), await c.tool(c.roots[i], "s"), await c.stop(c.roots[i], "s"), await c.stop(c.roots[i], "s"), await c.cli(c.roots[i], "status", "--wait", "30000", T1, F)].map((x) => ({ code: x.code, text: x.text.slice(0, 2500) }));
    const end = c.look(); await w.end();
    const real = [await truth(c, 1), await truth(c, 2)];
    const agree = [1, 2].map((i) => Object.entries(real[i - 1]).every(([f, o]) => end.trees[i][f]?.state === `${o}:current`));
    say({ ...row, learnCode: p.code, atRest, growQuiet: events(c, from).slice(1).map((e) => e.some((x) => x.startsWith("grow quiet=true"))), rightAt, firstRight, wrong: w.wrong, seen: w.seen, samples: w.samples, error: w.error,
      uses: uses.map(({ began, ...u }) => ({ ...u, lies: lies(u.text) })), later, end: end.trees.slice(1).map(states), real, agree, before: c.told, childStarts:c.childStarts, events: events(c, from) });
  } catch (e) { say({ ...row, unfinished: String(e).slice(0, 1500) }); } finally { if (c) await close(c).catch(() => {}); }
}
const daemonOf = (c) => readdirSync("/proc").filter((p) => { try { return /^\d+$/.test(p) && readlinkSync(`/proc/${p}/exe`) === c.bin && readdirSync(`/proc/${p}/fd`).some((f) => { try { return readlinkSync(`/proc/${p}/fd/${f}`).startsWith(dirname(c.store)); } catch { return false; } }); } catch { return false; } });
async function roundB(side, tag, moment) {
  const count = moment === "kill" ? 2 : 6, row = { kind, side, tag, runner: vitest ? "vitest" : "node", moment };
  let c;
  try {
    c = await clone(side, tag, count, false); learnedOf(c); await prepare(c);
    const trees = c.roots.slice(1).map((r, k) => ({ r, i: k + 1, id: idOf(r) }));
    // How long from the command to the commit: the same kind of run, that learns nothing.
    const lead = async () => { for (const f of [T1, F]) appendFileSync(join(c.roots[0], f), `// lead ${rnd()}\n`); const t = now(); await c.cli(c.roots[0], "run", "tests", T1, F, "--wait", "60000"); return now() - t; };
    await lead(); const L = await lead();
    let from, w, pass, did = [];
    if (moment === "rest") {
      const touched = [];
      for (const t of trees) { touched.push(now()); await c.tool(t.r, "s"); await sleep(150); }
      const mid = (touched[0] + touched.at(-1)) / 2 + 60000 + 100;
      await sleep(mid - now() - 12000); await c.tool(c.roots[0], "peer");
      await sleep(mid + between(-500, 300) - L - now());
      from = now(); w = watch(c); pass = learn(c);
      await pass; await sleep(3000);
    } else {
      if (!(await until(() => rested(c), 150000, 500))) throw Error("no rest");
      await c.tool(c.roots[0], "peer"); await sleep(1500);
      from = now(); w = watch(c); pass = learn(c);
      if (moment === "wake") did = await Promise.all(trees.map(async (t) => { const off = between(-700, 700); const what = ["tool", "status", "edit", "session"][Math.floor(rnd() * 4)]; await sleep(from + L + off - now()); const at = now();
        if (what === "edit") writeFileSync(join(t.r, `peer.${EXT}`), val(`worse ${rnd()}`)); else { const u = await use(c, t.r, what); if (lies(u.text).length && w.grown && at > w.grown) t.lie = u.text; } return { what, at }; }));
      else { await sleep(from + L + between(-300, 1200) - now()); const pids = daemonOf(c); did = [{ what: `kill ${pids.length}`, at: now() }]; if (!pids.length) throw Error("no daemon to kill"); for (const p of pids) process.kill(Number(p), "SIGKILL");
        await pass; for (const r of c.roots) await c.cli(r, "start"); await c.cli(c.roots[0], "run", "tests", T1, F, "--force", "--wait", "60000"); }
      await pass; await sleep(1000);
    }
    if (!w.grown) await until(() => w.grown, 20000);
    const grown = w.grown, ev = trace().filter((e) => e.at >= from - 8000);
    const asked = now(), uses = await Promise.all(trees.map((t) => use(c, t.r, "wait")));
    const good = await until(() => { const l = c.look(); return trees.every((t) => right(c, t.i, l.trees[t.i])) && l; }, 60000);
    const rightAt = good ? Math.round(now() - asked) : null;
    const status = await Promise.all(trees.map((t) => c.cli(t.r, "status", "--wait", "30000", T1, F)));
    const end = c.look(); await w.end();
    const real = await truth(c, 1);
    say({ ...row, lead: Math.round(L), grown: !!grown, rightAt, wrong: w.wrong, samples: w.samples, error: w.error, real, wants1: wants(c, 1),
      did: did.map((d) => ({ what: d.what, off: grown ? Math.round(d.at - grown) : null })),
      trees: trees.map((t) => { const e = ev.filter((x) => x.id === t.id), g = e.find((x) => x.what.startsWith("grow")), r = e.filter((x) => x.what === "rest").at(-1); const u = uses[t.i - 1], s = status[t.i - 1];
        return { grow: g?.what ?? null, restOff: g && r ? r.at - g.at : null, restToCommit: grown && r ? Math.round(r.at - grown) : null, events: e.map((x) => `${x.what}@${Math.round(x.at - from)}`), lies: lies(u.text), lie: t.lie, code: s.code, status: s.text.slice(0, 600), end: states(end.trees[t.i]) }; }) });
  } catch (e) { say({ ...row, unfinished: String(e).slice(0, 1500) }); } finally { if (c) await close(c).catch(() => {}); }
}

async function roundFault(side, tag, mode) {
  const count=Number(process.env.COUNT ?? 5), indices=Array.from({length:count},(_,i)=>i+1);
  const row = {kind:"B", side, tag, runner: vitest ? "vitest" : "node", mode}; let c;
  try {
    c = await clone(side, tag, count, false); learnedOf(c); await prepare(c);
    if (mode === "two") for (const r of c.roots.slice(1)) await c.start(r, "s2");
    if (!(await until(() => rested(c), 150000, 500))) throw Error("no rest");
    await c.tool(c.roots[0], "peer"); await sleep(1500);
    const preFault = ["slow", "hang", "kill"].includes(mode) ? mode : ["edit","daemon"].includes(mode) ? "slow" : null;
    if(preFault) for(let i=1;i<=count;i++) writeFileSync(join(c.work,"fault-wt"+i),preFault);
    const from = now(), w = watch(c), pass = learn(c);
    await pass;
    if (!(await until(() => c.learned(null,T1) && trace().filter(e => e.at >= from && ids(c).includes(e.id) && e.what.startsWith("grow quiet=true")).length >= count, 60000, 5))) throw Error("not learned at rest");
    const marker = i => join(c.work, "fault-wt"+i);
    const fault = ["slow", "hang", "kill"].includes(mode) ? mode : ["edit","daemon"].includes(mode) ? "slow" : null;
    // Faults were installed before the peer learned anything.
    const calls = indices.map(async i => {
      const began = now();
      const first = c.stop(c.roots[i], "s").then(x=>({...x,took:Math.round(now()-began)}));
      const second = mode === "two" ? c.stop(c.roots[i], "s2").then(x=>({...x,took:Math.round(now()-began)})) : null;
      if (fault) {
        const entered = await until(() => existsSync(marker(i)+".entered"), 6000, 5);
        row.entered ??= {}; row.entered[i]=entered ? readFileSync(marker(i)+".entered","utf8").trim() : null;
        if (mode === "edit" && entered) writeFileSync(join(c.roots[i], `peer.${EXT}`), val("worse"));
        if (mode === "kill" && entered) unlinkSync(marker(i));
      }
      return {i,first:await first,second:second ? await second:null};
    });
    if (mode === "daemon") {
      await until(() => indices.every(i=>existsSync(marker(i)+".entered")),6000,5);
      row.killed = daemonOf(c);
      for (const pid of row.killed) process.kill(Number(pid), "SIGKILL");
    }
    row.first = await Promise.all(calls);
    await sleep(mode === "slow" || mode === "edit" ? 6500 : 2000);
    row.next = await Promise.all(indices.map(async i=>{const t=now();const x=await c.stop(c.roots[i],"s");return {i,...x,took:Math.round(now()-t)};}));
    if (fault) for (let i=1;i<=count;i++) if (existsSync(marker(i))) unlinkSync(marker(i));
    await pass;
    await sleep(30000);
    row.after30 = c.look().trees.slice(1).map(states); row.events = events(c,from);
    row.wrong=w.wrong;await w.end();
    const learnedAfter = await until(()=>{const l=c.look();return indices.every(i=>right(c,i,l.trees[i]));},20000);
    row.eventuallyRight=!!learnedAfter;
    row.finalHooks=await Promise.all(indices.map(async i=>{const t=now();const x=await c.stop(c.roots[i],"s");return {i,...x,took:Math.round(now()-t)};}));
    say(row);
  } catch(e) {say({...row,unfinished:String(e).slice(0,2000)});} finally {if(c) await close(c).catch(()=>{});}
}
const sides = SEED % 2 ? ["head", "base"] : ["base", "head"];
const jobs = [];
const only = process.env.ONLY?.split(",");
if (kind === "B") for (let round=0;round<ROUNDS;round++) for (const side of sides) jobs.push(() => roundFault(side, `b${jobs.length}`, process.env.MODE));
else if (only) for (const side of sides) jobs.push(() => roundA(side, `x${jobs.length}`, only[0], Number(only[1]), SEED % 2 === 1));
else if (kind === "A") { let k = 0; for (let r = 0; r < ROUNDS; r++) for (const what of USES) for (const delay of [0, 10000]) for (const side of sides) jobs.push(() => roundA(side, `a${k++}`, what, delay, (SEED + r + (delay ? 1 : 0)) % 2 === 1)); }
else for (let r = 0; r < ROUNDS; r++) for (const side of sides) jobs.push(() => roundB(side, `${kind}${r}`, kind));
const WIDE = Number(process.env.WIDE ?? 4);
await Promise.all(Array.from({ length: WIDE }, async (_, k) => { await sleep(k * 3000); for (let j; (j = jobs.shift()); ) await j(); }));
writeFileSync(join(out, "done"), "");
process.exit(0);
