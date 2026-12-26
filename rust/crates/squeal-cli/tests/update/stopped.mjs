// 032-385 driver prelude: the installed Pi and OpenCode entries in one host
// process, the shipping CLI for stop and start, observable effects only.
// Store reads are read-only checks of durable state, never a delivery path.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { existsSync, readdirSync, readFileSync, readlinkSync, writeFileSync } from "node:fs";
import { DatabaseSync } from "node:sqlite";
import { setTimeout as sleep } from "node:timers/promises";
import { pathToFileURL } from "node:url";

const cwd = process.cwd();
const home = process.env.HOME;
const bin = process.env.SQUEAL_TEST_BIN;
const sqAt = (dir, ...args) => execFileSync(bin, args, { cwd: dir, encoding: "utf8" });
const sq = (...args) => sqAt(cwd, ...args);
function statusAt(dir) {
  try {
    return JSON.parse(sqAt(dir, "status", "--json"));
  } catch (e) {
    return JSON.parse(e.stdout);
  }
}
const daemonAt = (dir) => statusAt(dir).daemon ?? {};
const daemon = () => daemonAt(cwd);

const data = (harness) => `${process.env.XDG_DATA_HOME}/squeal/${harness}/current`;
async function load(harness) {
  const pkg = JSON.parse(readFileSync(`${data(harness)}/package.json`, "utf8"));
  const entry = harness === "pi" ? pkg.pi.extensions[0] : pkg.exports["./server"];
  return (await import(pathToFileURL(`${data(harness)}/${entry}`))).default;
}
const piEntry = await load("pi");
const ocEntry = await load("opencode");
const { stats } = await import(pathToFileURL(`${data("pi")}/shims/client/socket.mjs`));

// One Pi extension instance. Every accepted delivery goes to `log`;
// `reject(text)` makes the host refuse that send.
function pi({ reject, log = [], dir = cwd } = {}) {
  const handlers = {};
  const messages = [];
  piEntry({
    on: (name, f) => {
      handlers[name] = f;
    },
    sendMessage: (m) => {
      if (reject?.(m.content)) throw Error("host refused");
      messages.push(m.content);
      log.push(m.content);
    },
  });
  const ctx = (id) => ({ cwd: dir, mode: "rpc", sessionManager: { getSessionId: () => id } });
  const keep = (text) => {
    if (text != null) log.push(text);
    return text ?? null;
  };
  return {
    log,
    messages,
    start: (id, reason = "startup") => handlers.session_start({ reason }, ctx(id)),
    async prompt(id) {
      const r = await handlers.before_agent_start(
        { systemPromptOptions: { sections: {} } },
        ctx(id),
      );
      return keep(r?.message?.content);
    },
    edit: (id) => handlers.tool_call({ toolName: "edit", input: {} }, ctx(id)),
    async batch(id) {
      const r = await handlers.turn_end({ toolResults: [{ toolName: "write" }] }, ctx(id));
      return keep(r?.entries?.[0]?.content);
    },
    settled: (id) => handlers.agent_settled({}, ctx(id)),
    shutdown: (id, reason = "quit") => handlers.session_shutdown({ reason }, ctx(id)),
  };
}

// One OpenCode plugin instance (one `server` call). Accepted chat parts,
// tool output and SDK prompts go to `log`; `refuse(body)` fails an SDK prompt.
async function opencode({ log = [], refuse, dir = cwd } = {}) {
  const texts = (body) => (body?.parts ?? []).map((p) => p.text);
  const send = async ({ body }) => {
    if (refuse?.(body)) return { error: { name: "refused" } };
    log.push(...texts(body));
    return { data: {} };
  };
  const session = {
    get: async ({ path: { id } }) => ({ data: { id } }),
    messages: async () => ({ data: [] }),
    promptAsync: send,
    prompt: send,
  };
  const hooks = await ocEntry.server({ directory: dir, worktree: dir, client: { session } });
  let n = 0;
  return {
    log,
    empty: Object.keys(hooks).length === 0,
    async chat(sessionID) {
      const parts = [];
      await hooks["chat.message"](
        { sessionID },
        { message: { id: `msg_${n++}`, sessionID }, parts },
      );
      log.push(...parts.map((p) => p.text));
      return parts.map((p) => p.text).join("\n") || null;
    },
    async after(sessionID) {
      const o = { output: "ok" };
      await hooks["tool.execute.after"]({ sessionID, tool: "write" }, o);
      if (o.output !== "ok") log.push(o.output);
      return o.output === "ok" ? null : o.output;
    },
    idle: (sessionID) =>
      hooks.event({ event: { type: "session.idle", properties: { sessionID } } }),
    deleted: (id) =>
      hooks.event({ event: { type: "session.deleted", properties: { info: { id } } } }),
    dispose: () => hooks.dispose(),
  };
}

const HELD = /no edit or Git operation starts one/;
const ORDINARY = /stopped by request/;
const STARTING = /A daemon is starting/;
const FAILED = /intentional/;
const failing = (marker) =>
  "import test from 'node:test'; import {appendFileSync} from 'node:fs';" +
  `test('edit',()=>{appendFileSync(new URL('../${marker}',import.meta.url),'1');` +
  "throw Error('intentional')});";
const FAILING = failing("xruns");
const counted = (marker) =>
  existsSync(`${home}/${marker}`) ? readFileSync(`${home}/${marker}`, "utf8").length : 0;
const xruns = () => counted("xruns");
const write = (body, dir = cwd) => writeFileSync(`${dir}/x.test.mjs`, body);
const heldAt = (dir) => daemonAt(dir).untilStart === true && daemonAt(dir).state !== "alive";
const held = () => heldAt(cwd);
const told = (log) => log.filter((t) => FAILED.test(t ?? "")).length;

async function until(what, check, ms = 60000) {
  const by = Date.now() + ms;
  for (;;) {
    const value = await check();
    if (value) return value;
    if (Date.now() > by) throw Error(`timed out: ${what}; status ${JSON.stringify(daemon())}`);
    await sleep(200);
  }
}

// Calls `step` until the host's log holds the failure, then three more;
// returns how often every accepted delivery of `host` told it, so a
// delivery by an earlier prompt or chat counts as well as by `step`.
async function toldOnce(what, host, step) {
  await until(what, async () => {
    await step();
    return told(host.log) > 0;
  });
  for (let i = 0; i < 3; i++) await step();
  return told(host.log);
}

// No validation while stopped: no run of x, the hold intact.
async function quiet(what) {
  await sleep(3000);
  assert.equal(xruns(), 0, `${what}: x ran while stopped`);
}

// Durable state, read-only.
const common = execFileSync("git", ["rev-parse", "--path-format=absolute", "--git-common-dir"], {
  encoding: "utf8",
}).trim();
function query(sql, ...args) {
  const db = new DatabaseSync(`${common}/squeal/store.sqlite`, { readOnly: true, timeout: 5000 });
  try {
    return db.prepare(sql).all(...args);
  } finally {
    db.close();
  }
}
const consumers = (session) =>
  query("SELECT worktree_id, agent_id, registered_at FROM consumers WHERE session_id = ?", session);
// Whether a SessionStart told this session a start (the starting grace).
function toldStart(session) {
  for (const { value } of query("SELECT value FROM meta WHERE key LIKE 'liveness-told:%'")) {
    const since = JSON.parse(value)[`${session}\nmain`]?.startingSince;
    if (since != null) return since;
  }
  return null;
}

// The clone's live incarnation or null. A failed read alone proves no exit:
// callers also require a different server afterwards.
const version = sq("--version").trim().split(/\s+/).at(-1);
function clone() {
  const dir = `${process.env.XDG_RUNTIME_DIR}/squeal`;
  const names = existsSync(dir) ? readdirSync(dir) : [];
  return names.map((n) => /^squeal-([0-9a-f]{16})\.sock$/.exec(n)?.[1]).find(Boolean) ?? null;
}
async function server() {
  const id = clone();
  if (!id) return null;
  try {
    return (await stats({ clone: id, runtime: process.env.XDG_RUNTIME_DIR, version })).server;
  } catch {
    return null;
  }
}
// The process holding the daemon's lifetime lock: the clone owner.
function owner() {
  const lock = `${common}/squeal/daemon-lifetime.lock`;
  for (const pid of readdirSync("/proc").filter((p) => /^\d+$/.test(p))) {
    try {
      for (const fd of readdirSync(`/proc/${pid}/fd`))
        if (readlinkSync(`/proc/${pid}/fd/${fd}`) === lock) return Number(pid);
    } catch {
      // Exited, or not ours to read.
    }
  }
  return null;
}

void [assert, sleep, sq, pi, opencode, HELD, ORDINARY, STARTING, FAILING, write, held, heldAt];
void [toldOnce, quiet, until, told, consumers, toldStart, server, owner, counted, failing];
