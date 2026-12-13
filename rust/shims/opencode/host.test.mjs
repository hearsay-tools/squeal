import assert from "node:assert/strict";
import { test } from "node:test";
import { fixture, generation, report } from "../client/fixture.mjs";
import { barrier, instance, peer } from "./fixture.mjs";
import { squealPlugin } from "./index.mjs";

test("two first messages share one child open, prepared header and timely vote", async (t) => {
  const { facts, requests } = await fixture(t, (socket, [, , , , action], reply) => {
    if (action[0] === "open") socket.end(reply("opened", generation));
    if (action[0] === "prepare")
      socket.end(reply("answer", generation, report, ["register", true, "header", "primer", 250]));
    if (action[0] === "verdict") socket.end(reply("verdict", report, true));
  });
  const parents = { leaf: "child", child: "root", root: null };
  const session = { get: async ({ path: { id } }) => ({ data: { id, parentID: parents[id] } }) };
  const hooks = await squealPlugin({ directory: "/fixture", bin: "/bin", binding: facts })({
    directory: "/fixture",
    worktree: "/fixture",
    client: { session },
  });
  const message = { id: "msg", sessionID: "leaf" };
  const first = { message, parts: [{ id: "prt_zz" }] };
  const next = { message, parts: [] };
  await Promise.all(
    [first, next].map((output) => hooks["chat.message"]({ sessionID: "leaf" }, output)),
  );
  assert.deepEqual(first.parts[1], {
    id: "prt_zzz",
    messageID: "msg",
    sessionID: "leaf",
    type: "text",
    text: "header",
    synthetic: true,
  });
  assert.deepEqual(next.parts, []);
  const calls = requests.map((r) => r.at(-1).at(-1));
  for (const call of calls) assert.deepEqual(call.slice(0, 4), [1, "opencode", "root", "leaf"]);
  assert.deepEqual(
    calls.map((call) => call[4][0]),
    ["open", "prepare", "verdict"],
  );
  assert.deepEqual(calls[0][4], ["open", [42], ["register"]]);
  assert.equal(calls[1][4][1], generation);
  assert.deepEqual(calls[1][4].at(-1), ["register"]);
  assert.deepEqual(calls[2][4], ["verdict", report, true]);
});

test("parent lookup fails closed, retries, permits eight hops, and preserves shell PATH", async (t) => {
  const p = await peer(t);
  let missing = true;
  const { hooks, chat } = await instance(p, {
    async get({ path: { id } }) {
      if (missing) throw new Error("offline");
      const parentID = id === "cycle" ? id : Number(id) ? String(Number(id) - 1) : undefined;
      return { data: { id, parentID } };
    },
  });
  const env = {};
  await hooks["shell.env"]({ sessionID: "8" }, { env });
  assert.deepEqual(env, { PATH: "/pkg/bin:/usr/bin" });
  missing = false;
  await chat("cycle");
  await chat("9");
  assert.deepEqual(p.events(), []);
  env.PATH = "/other";
  await hooks["shell.env"]({ sessionID: "8" }, { env });
  assert.deepEqual(env, {
    PATH: "/pkg/bin:/other",
    OPENCODE_SESSION_ID: "0",
    OPENCODE_AGENT_ID: "8",
  });
});

test("missing registration, late primer, invalid part, prompt refresh and tool denial", async (t) => {
  let fails = true;
  const p = await peer(t, ({ event, answer, socket }) => {
    if (event[0] === "register" && fails) {
      fails = false;
      answer(["register", false, null, null, null]);
    } else if (event[0] === "after") answer(["delta", "news", 0, "p".repeat(8001)]);
    else if (event[0] === "before" && event[1] === "bash") answer(["reason", "blocked"], true);
    else if (event[0] === "prompt") answer(["delta", "changed", null, "new"]);
    else if (event[0] === "verdict") socket.destroy();
    else return false;
    return true;
  });
  const { chat, hooks, after } = await instance(p);
  assert.deepEqual(await chat(), []);
  assert.equal(await after(), "ok\n\nnews");
  const system = [];
  await hooks["experimental.chat.system.transform"]({}, { system });
  assert.deepEqual(system, ["p".repeat(8000)]);
  assert.deepEqual(await chat("root", [{}]), [{}]);
  const [part] = await chat();
  assert.equal(part.text, "changed");
  assert.match(part.id, /^prt_[0-9a-f]{12}[0-9A-Za-z]{14}$/);
  await hooks["experimental.chat.system.transform"]({}, { system });
  assert.equal(system[1], "new");
  const before = (tool) =>
    hooks["tool.execute.before"](
      { sessionID: "root", tool },
      { args: { command: "check", workdir: "../other" } },
    );
  await before("read");
  await assert.rejects(before("bash"), /^Error: blocked$/);
  assert.deepEqual(p.events(), [
    ["open", [42], ["register"]],
    ["register"],
    ["after", "write", true],
    ["open", [42], ["register"]],
    ["register"],
    ["prompt", true],
    ["before", "read", null, "/fixture"],
    ["before", "bash", "check", "/fixture/other"],
    ["verdict", report, true],
  ]);
});

test("learns an unpinned generation, but never disposes someone else's registration", async (t) => {
  const p = await peer(t);
  const { hooks, after } = await instance(p);
  await after();
  await after();
  await hooks.dispose();
  assert.deepEqual(
    p.calls.map(({ action }) => action[1]),
    [null, generation],
  );
});

test("a delayed unpinned tool cannot overwrite a concurrent opening or dispose its predecessor", async (t) => {
  const delayed = barrier();
  const p = await peer(t, (call) => {
    if (call.event[0] !== "after") return false;
    delayed.resolve(call);
    return true;
  });
  const h = await instance(p);
  const tool = h.after();
  const previous = await delayed.read();
  await h.chat();
  previous.answer(["delta", "old", null], true, `g${"5".repeat(32)}`);
  assert.equal(await tool, "ok");
  await h.hooks.dispose();
  assert.deepEqual(p.events().slice(-2), [
    ["verdict", report, false],
    ["endConsumer", generation],
  ]);
});
