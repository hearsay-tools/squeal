import assert from "node:assert/strict";
import test from "node:test";
import { fixture, generation, report } from "../client/fixture.mjs";
import { createClient } from "../client/index.mjs";
import { context, host } from "./host.mjs";

test("same reload and pin: only the committed keep skips a header, neither keep nor rejection implies handed", async (t) => {
  const { facts, requests } = await fixture(t, (socket, [, , id, , action], reply) => {
    const send = (...fields) => socket.end(reply(...fields));
    if (action[0] === "open") return send(id, generation);
    if (action[0] === "verdict") return send(...action);
    if (action[6][0] === "run") return send("answer", generation, null, ["run", null, null]);
    if (id === "kept") return send("answer", generation, null, ["text", null]);
    return send("answer", generation, report, ["text", "header"], "included");
  });
  const attempted = [];
  const pi = host({
    resolve: () => facts,
    send: ({ content }) => {
      attempted.push(content);
      throw Error("insertion failed");
    },
  });
  for (const id of ["opened", "kept"]) {
    const ctx = context(id);
    await pi.start(ctx, "reload");
    await pi.fire("before_agent_start", { systemPromptOptions: { sections: {} } }, ctx);
    const calls = requests
      .map((r) => r[6].at(-1))
      .filter((h) => h[2] === id)
      .map((h) => h[4]);
    assert.deepEqual(calls[0], ["open", [42], ["start", "reload"]]);
    const keep = id === "kept";
    assert.equal(calls[1][1], generation);
    assert.deepEqual(calls[1].slice(6), [["start", "reload"], ...(keep ? ["kept"] : [])]);
    if (!keep) assert.deepEqual(calls[2], ["verdict", report, false]);
    assert.equal(calls.length, keep ? 3 : 4);
    assert.equal(calls.at(-1)[1], generation);
    assert.deepEqual(calls.at(-1).slice(6), [["run"]]);
  }
  assert.deepEqual(attempted, ["header"]);
});

test("lost reload reply and a moved owner never replay or pair", async (t) => {
  const phases = [];
  const clients = [];
  const { facts, requests } = await fixture(t, (socket, [, , id], reply) => {
    socket.end(id === "lost" ? undefined : reply("kept", generation));
  });
  const pi = host({
    client(pins) {
      clients.push(pins.server);
      return createClient(pins);
    },
    resolve: ({ session, phase }) => {
      phases.push([session, phase]);
      return phase === "open" ? facts : { ...facts, server: "d".repeat(32) };
    },
  });
  for (const id of ["lost", "moved"]) await pi.start(context(id), "reload");
  assert.deepEqual(phases, [
    ["lost", "open"],
    ["moved", "open"],
    ["moved", "prepare"],
  ]);
  assert.deepEqual(clients, [facts.server, facts.server]);
  assert.equal(requests.length, 2);
  assert.deepEqual(pi.messages, []);
});
