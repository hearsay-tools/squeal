// 032-385 driver prelude: the installed Pi and OpenCode entries in one host
// process, the shipping CLI for stop and start, observable effects only.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { setTimeout as sleep } from "node:timers/promises";
import { pathToFileURL } from "node:url";

const cwd = process.cwd();
const home = process.env.HOME;
const bin = process.env.SQUEAL_TEST_BIN;
const sq = (...args) => execFileSync(bin, args, { encoding: "utf8" });
function status() {
  try {
    return JSON.parse(sq("status", "--json"));
  } catch (e) {
    return JSON.parse(e.stdout);
  }
}
const daemon = () => status().daemon ?? {};

async function load(harness) {
  const dir = `${process.env.XDG_DATA_HOME}/squeal/${harness}/current`;
  const pkg = JSON.parse(readFileSync(`${dir}/package.json`, "utf8"));
  const entry = harness === "pi" ? pkg.pi.extensions[0] : pkg.exports["./server"];
  return (await import(pathToFileURL(`${dir}/${entry}`))).default;
}
const piEntry = await load("pi");
const ocEntry = await load("opencode");

// One Pi extension instance. `reject(text)` makes the host refuse that send.
function pi({ reject } = {}) {
  const handlers = {};
  const messages = [];
  piEntry({
    on: (name, f) => {
      handlers[name] = f;
    },
    sendMessage: (m) => {
      if (reject?.(m.content)) throw Error("host refused");
      messages.push(m.content);
    },
  });
  const ctx = (id) => ({ cwd, mode: "rpc", sessionManager: { getSessionId: () => id } });
  return {
    messages,
    start: (id, reason = "startup") => handlers.session_start({ reason }, ctx(id)),
    async prompt(id) {
      const r = await handlers.before_agent_start(
        { systemPromptOptions: { sections: {} } },
        ctx(id),
      );
      return r?.message?.content ?? null;
    },
    edit: (id) => handlers.tool_call({ toolName: "edit", input: {} }, ctx(id)),
    async batch(id) {
      const r = await handlers.turn_end({ toolResults: [{ toolName: "write" }] }, ctx(id));
      return r?.entries?.[0]?.content ?? null;
    },
    settled: (id) => handlers.agent_settled({}, ctx(id)),
    shutdown: (id) => handlers.session_shutdown({ reason: "quit" }, ctx(id)),
  };
}

// One OpenCode plugin instance (one `server` call).
async function opencode() {
  const session = {
    get: async ({ path: { id } }) => ({ data: { id } }),
    messages: async () => ({ data: [] }),
    promptAsync: async () => ({ data: {} }),
    prompt: async () => ({ data: {} }),
  };
  const hooks = await ocEntry.server({ directory: cwd, worktree: cwd, client: { session } });
  let n = 0;
  return {
    empty: Object.keys(hooks).length === 0,
    async chat(sessionID) {
      const parts = [];
      await hooks["chat.message"](
        { sessionID },
        { message: { id: `msg_${n++}`, sessionID }, parts },
      );
      return parts.map((p) => p.text).join("\n") || null;
    },
    async after(sessionID) {
      const o = { output: "ok" };
      await hooks["tool.execute.after"]({ sessionID, tool: "write" }, o);
      return o.output === "ok" ? null : o.output;
    },
    idle: (sessionID) =>
      hooks.event({ event: { type: "session.idle", properties: { sessionID } } }),
    dispose: () => hooks.dispose(),
  };
}

const HELD = /no edit or Git operation starts one/;
const ORDINARY = /stopped by request/;
const STARTING = /A daemon is starting/;
const FAILED = /intentional/;
const FAILING =
  "import test from 'node:test'; import {appendFileSync} from 'node:fs';" +
  "test('edit',()=>{appendFileSync(new URL('../xruns',import.meta.url),'1');" +
  "throw Error('intentional')});";
const xruns = () =>
  existsSync(`${home}/xruns`) ? readFileSync(`${home}/xruns`, "utf8").length : 0;
const write = (body) => writeFileSync(`${cwd}/x.test.mjs`, body);
const held = () => daemon().untilStart === true && daemon().state !== "alive";

async function until(what, check, ms = 60000) {
  const by = Date.now() + ms;
  for (;;) {
    const value = await check();
    if (value) return value;
    if (Date.now() > by) throw Error(`timed out: ${what}; status ${JSON.stringify(daemon())}`);
    await sleep(200);
  }
}

// Calls `step` until the failure is told, then three more; returns how often.
async function toldOnce(what, step) {
  let told = 0;
  await until(what, async () => FAILED.test((await step()) ?? "") && ++told);
  for (let i = 0; i < 3; i++) if (FAILED.test((await step()) ?? "")) told++;
  return told;
}

// No validation while stopped: no run of x, the hold intact.
async function quiet(what) {
  await sleep(3000);
  assert.equal(xruns(), 0, `${what}: x ran while stopped`);
}

void [assert, sleep, sq, pi, opencode, HELD, ORDINARY, STARTING, FAILING, write, held];
void [toldOnce, quiet, until];
