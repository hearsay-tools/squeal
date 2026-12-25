// The shipping Pi and OpenCode shims in one host process, beside a real daemon.
// `git` on PATH is the only seam: it holds a numbered call of the daemon, so a
// run starts while the end-of-turn hook reads. argv: shims, harness, scenario.
import assert from "node:assert/strict";
import { execFile } from "node:child_process";
import { existsSync, writeFileSync } from "node:fs";
import { setTimeout as sleep } from "node:timers/promises";
import { pathToFileURL } from "node:url";
import { promisify } from "node:util";

const [shims, harness, scenario] = process.argv.slice(2);
const cwd = process.cwd();
const { SQUEAL_TEST_BIN: bin, SQUEAL_TEST_GIT: git, SQUEAL_TEST_DAEMON: daemon } = process.env;
const run = promisify(execFile);
const load = (name) => import(pathToFileURL(`${shims}/${name}/index.mjs`));
const NEWS = "intentional";
const x = `${cwd}/x.test.mjs`;

// As the entry that `squeal update` installs.
async function bind(phase, signal) {
  const args = ["hook", "bind", harness, "--phase", phase, cwd];
  const { stdout } = await run(bin, args, { timeout: 2000, signal, encoding: "utf8" });
  const facts = JSON.parse(stdout);
  return facts && { ...facts, process: [process.pid] };
}
async function until(what, done, ms = 20000) {
  for (const by = Date.now() + ms; !(await done()); await sleep(20))
    assert(Date.now() < by, `${harness}/${scenario}: ${what}; ${JSON.stringify(heard)}`);
}

// What each session's agent got: "wake" starts a turn, "turn" joins one.
const heard = [];
const say = (id, how, text) => text?.includes(NEWS) && heard.push([id, how]);
const hosts = {
  async pi() {
    const { squealExtension } = await load("pi");
    const on = {};
    let speaking;
    const sendMessage = ({ content }, { triggerTurn }) => {
      const id = speaking ?? /session (\w+)/.exec(content)?.[1] ?? "?";
      say(id, triggerTurn ? "wake" : "turn", content);
    };
    // One extension per session, as Pi loads it.
    const start = async (id) => {
      const handlers = {};
      on[id] = handlers;
      squealExtension(({ phase, signal }) => bind(phase, signal))({
        on: (name, f) => (handlers[name] = f),
        sendMessage: (message, options) => {
          speaking = id;
          sendMessage(message, options);
        },
      });
      await fire(id, "session_start", { reason: "startup" });
    };
    const ctx = (id) => ({ cwd, mode: "rpc", sessionManager: { getSessionId: () => id } });
    const fire = (id, name, event = {}) => on[id][name](event, ctx(id));
    return {
      start,
      async prompt(id) {
        await fire(id, "input");
        const options = { systemPromptOptions: { sections: {} } };
        say(id, "turn", (await fire(id, "before_agent_start", options))?.message?.content);
      },
      async tool(id) {
        const result = await fire(id, "turn_end", { toolResults: [{ toolName: "edit" }] });
        say(id, "turn", result?.entries?.[0]?.content);
      },
      // The person pressed Escape: no agent_before_settle.
      end: (id) => fire(id, "agent_settled"),
    };
  },
  async opencode() {
    const { squealPlugin } = await load("opencode");
    let n = 0;
    const client = {
      session: {
        get: async ({ path: { id } }) => ({ data: { id } }),
        promptAsync: async ({ path: { id }, body }) => {
          say(id, "wake", body.parts[0].text);
          // The message comes back as a prompt, and the agent stops again.
          setImmediate(async () => {
            await chat(id, body.parts);
            await event(id, "session.idle");
          });
          return {};
        },
      },
    };
    const options = { directory: cwd, worktree: cwd, bin: cwd, path: process.env.PATH };
    const hooks = await squealPlugin({
      ...options,
      binding: await bind("prepare"),
      resolve: ({ phase, signal }) => bind(phase, signal),
    })({ ...options, client });
    const event = (sessionID, type, more) =>
      hooks.event({ event: { type, properties: { sessionID, ...more } } });
    async function chat(sessionID, sent = []) {
      const parts = [...sent];
      const message = { id: `msg_${++n}`, sessionID };
      await hooks["chat.message"]({ sessionID }, { message, parts });
      for (const { text } of parts.slice(sent.length)) say(sessionID, "turn", text);
    }
    return {
      start: (id) => chat(id),
      prompt: (id) => chat(id),
      async tool(id) {
        const output = { output: "" };
        await hooks["tool.execute.after"]({ sessionID: id, tool: "edit" }, output);
        say(id, "turn", output.output);
      },
      async end(id) {
        await event(id, "session.error", { error: { name: "MessageAbortedError" } });
        await event(id, "session.idle");
      },
    };
  },
};

const gate = `import test from 'node:test';
import { existsSync, writeFileSync } from 'node:fs';
import { setTimeout } from 'node:timers/promises';
test('gated edit', async () => {
  writeFileSync('${git}.starts', '');
  while (!existsSync('${git}.fail')) await setTimeout(10);
  throw Error('${NEWS}');
});`;
const edit = async () => {
  writeFileSync(x, gate);
  await until("the run", () => existsSync(`${git}.starts`));
};
const fail = () => writeFileSync(`${git}.fail`, "");
const status = async () => {
  const out = await run(bin, ["status", "--json"], { encoding: "utf8" }).catch((e) => e);
  return JSON.parse(out.stdout);
};

const host = await hosts[harness]();
/** Ends each turn, with `during` between a read and its last comparison. */
async function overlapped(during) {
  writeFileSync(`${git}.armed`, "");
  const ended = Promise.all(ids.map((id) => host.end(id)));
  await until("the read", () => existsSync(`${git}.held`));
  await during();
  writeFileSync(`${git}.go`, "");
  await ended;
}
/** The end of the turn gets no answer: the daemon is frozen for longer. */
async function lost(meanwhile) {
  await edit();
  process.kill(Number(daemon), "SIGSTOP");
  try {
    await Promise.all(ids.map((id) => host.end(id)));
    await meanwhile?.();
  } finally {
    process.kill(Number(daemon), "SIGCONT");
  }
}
/** Each session hears the failure once, in this way and not again. */
async function once(how) {
  await until(how, () => ids.every((id) => heard.some(([to]) => to === id)));
  await sleep(2500);
  const told = ids.map((id) => [id, how]);
  assert.deepEqual(heard.toSorted(), told, `${harness}/${scenario}`);
}
/** Longer than any late end and the wait behind it. */
async function silent() {
  await sleep(6000);
  assert.deepEqual(heard, [], `${harness}/${scenario}`);
}
async function wakes() {
  fail();
  await once("wake");
}
/** The agent works again: no wake, and its next tool call tells. */
async function works() {
  fail();
  await silent();
  await host.tool("a");
  await once("turn");
}
const fix = () => writeFileSync(x, "import test from 'node:test'; test('gated edit',()=>{});");

const ids = scenario === "two" ? ["a", "b"] : ["a"];
for (const id of ids) await host.start(id);
await until("a listing", async () => {
  const { testFilesListed, testFileCounts } = await status();
  return testFilesListed && testFileCounts.unknown === 2;
});
for (const id of ids) await host.prompt(id);

const scenarios = {
  async during() {
    await overlapped(edit);
    await wakes();
  },
  async before() {
    await edit();
    await host.end("a");
    await wakes();
  },
  async after() {
    // The edit is on disk, and its run starts when it can.
    writeFileSync(x, gate);
    await host.end("a");
    await until("the run", () => existsSync(`${git}.starts`));
    await wakes();
  },
  async fixed() {
    await overlapped(edit);
    fix();
    await silent();
  },
  async prompt() {
    let prompted;
    await overlapped(async () => {
      await edit();
      prompted = host.prompt("a");
    });
    await prompted;
    await works();
  },
  async lost() {
    await lost();
    await wakes();
  },
  async "lost-fixed"() {
    await lost(fix);
    await silent();
  },
  async "lost-prompt"() {
    await lost(() => host.prompt("a"));
    await works();
  },
};
scenarios.two = scenarios.during;
await scenarios[scenario]();
process.exit(0);
