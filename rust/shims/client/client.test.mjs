import assert from "node:assert/strict";
import test from "node:test";
import { fixture, generation, options, report } from "./fixture.mjs";
import { createClient } from "./index.mjs";

test("lost verdict reply: one timely vote on a new connection, never replayed", async (t) => {
  const { facts, requests } = await fixture(t, (socket, hook, reply) => {
    if (hook[4][0] === "prepare")
      socket.end(reply("answer", generation, report, ["report", "news\ud800"]));
    else socket.end();
  });
  const client = createClient(facts);
  const entry = options();
  const prepared = await client.prepare(["settle"], entry);
  assert.equal(prepared.kind, "answer");
  assert.deepEqual(prepared.answer, ["report", "news\ud800"]);
  assert.equal(requests.length, 1);
  facts.session = "changed";
  assert.equal((await prepared.vote(true)).kind, "miss");
  assert.equal((await prepared.vote(false)).kind, "miss");
  const packet = (action) => [
    9,
    1,
    "test",
    facts.clone,
    facts.server,
    entry.by,
    ["/fixture", facts.registration, [1, "pi", "s", "main", action]],
  ];
  assert.deepEqual(requests, [
    packet(["prepare", generation, entry.startedMs, [42], "squeal", null, ["settle"]]),
    packet(["verdict", report, true]),
  ]);
});
