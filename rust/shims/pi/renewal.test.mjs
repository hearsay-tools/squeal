import assert from "node:assert/strict";
import { test } from "node:test";
import { fixture, generation, report } from "../client/fixture.mjs";
import { context, host } from "./host.mjs";

const next = `g${"4".repeat(32)}`;
const later = `g${"5".repeat(32)}`;
const retry = `r${"6".repeat(32)}`;
const batch = { toolResults: [{ toolName: "write" }] };
const run = (pi, sections = {}, ctx) =>
  pi.fire("before_agent_start", { systemPromptOptions: { sections } }, ctx);

async function start(t, respond) {
  const actions = [];
  const { facts } = await fixture(t, (socket, [, , , , action], reply) => {
    actions.push(action);
    const send = (...fields) => socket.end(reply(...fields));
    if (action[0] === "open") return send("opened", generation);
    if (action[0] === "endSession") return send("ended", 1);
    if (action[6]?.[0] === "start") return send("miss");
    respond(action, send, socket);
  });
  const pi = host({ resolve: () => facts });
  await pi.start();
  return { pi, actions };
}

test("run renewal survives a lost vote; only observed clearance permits mixed boundary renewal", async (t) => {
  const responses = [
    ["renewed", generation, next, report, ["run", "primer", "header"]],
    // A handed Prepare cannot renew, even with a matching prior pin.
    ["renewed", next, later, retry, ["text", "duplicate"]],
    ["answer", next, null, ["text", "other news"], "cleared"],
    ["renewed", next, later, retry, ["text", "header\n\nnews"]],
    ["answer", later, null, ["text", null]],
  ];
  const { pi, actions } = await start(t, (action, send, socket) => {
    if (action[0] === "verdict") return action[1] === report ? socket.end() : send(...action);
    send(...responses.shift());
  });
  const sections = {};
  assert.equal((await run(pi, sections))?.message.content, "header");
  assert.equal(sections.squeal, "primer");
  const boundary = () => pi.fire("turn_end", batch);
  assert.equal(await boundary(), undefined);
  assert.equal((await boundary()).entries[0].content, "other news");
  assert.equal((await boundary()).entries[0].content, "header\n\nnews");
  assert.equal(await boundary(), undefined);
  await pi.fire("session_shutdown", { reason: "quit" });
  assert.deepEqual(
    actions.slice(2).map((a) => (a[0] === "prepare" ? [a[1], a[6], a[7]] : a)),
    [
      [generation, ["run"], undefined],
      ["verdict", report, true],
      [next, ["boundary", true, true], next],
      [next, ["boundary", true, true], next],
      [next, ["boundary", true, true], undefined],
      ["verdict", retry, true],
      [later, ["boundary", true, true], later],
      ["endSession", later],
    ],
  );
});

test("a replaced Pi context or superseding run cannot inherit a late renewal", {
  timeout: 5000,
}, async (t) => {
  for (const replace of [true, false]) {
    const held = Promise.withResolvers();
    let first = true;
    const { pi, actions } = await start(t, (_action, send) => {
      if (first) {
        first = false;
        held.resolve(send);
      } else send("answer", generation, null, ["run", null, "current"]);
    });
    const ctx = context();
    const pending = run(pi, {}, ctx);
    const release = await held.promise;
    if (replace) ctx.cwd = "/changed";
    const current = replace ? null : run(pi);
    release("renewed", generation, next, report, ["run", "stale", "late"]);
    assert.equal(await pending, undefined);
    assert.equal((await (current ?? run(pi))).message.content, "current");
    await pi.fire("session_shutdown", { reason: "quit" });
    assert.deepEqual(
      actions.slice(2).map((a) => a.slice(0, 2)),
      [
        ["prepare", generation],
        ["prepare", generation],
        ["endSession", generation],
      ],
    );
  }
});

test("accepted renewal returns before the stalled vote, but the next Prepare waits", {
  timeout: 5000,
}, async (t) => {
  const voting = Promise.withResolvers();
  const { pi, actions } = await start(t, (action, send) => {
    if (action[0] === "verdict") voting.resolve(() => send(...action));
    else if (action[6][0] === "run")
      send("renewed", generation, next, report, ["run", null, "header"]);
    else send("answer", next, null, ["text", "news"]);
  });
  assert.equal((await run(pi)).message.content, "header");
  const release = await voting.promise;
  const boundary = pi.fire("turn_end", batch);
  await new Promise((resolve) => setTimeout(resolve, 25));
  assert.deepEqual(actions.at(-1), ["verdict", report, true]);
  release();
  assert.equal((await boundary).entries[0].content, "news");
  assert.deepEqual(actions.at(-1).slice(6), [["boundary", true, false], next]);
});
