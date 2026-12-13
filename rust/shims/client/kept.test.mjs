import assert from "node:assert/strict";
import test from "node:test";
import { fixture, generation, options, report, wait } from "./fixture.mjs";
import { createClient } from "./index.mjs";

const reload = ["start", "reload"];
const other = `g${"4".repeat(32)}`;

test("kept is only a pinned Pi reload disposition, never an in-turn or end result", async (t) => {
  const replies = [
    [generation],
    [null],
    [report],
    [generation, true],
    [generation],
    [generation],
    [generation],
    [generation],
  ];
  const { facts } = await fixture(t, (socket, _, reply) =>
    socket.end(reply("kept", ...replies.shift())),
  );
  const pi = createClient(facts);
  assert.deepEqual(await pi.open(reload, options()), { kind: "kept", generation });
  for (const origin of [reload, reload, reload, ["start", "resume"], ["inTurn", false]]) {
    assert.equal((await pi.open(origin, options())).kind, "miss");
  }
  const oc = createClient({ ...facts, harness: "opencode" });
  assert.equal((await oc.open(["register"], options())).kind, "miss");
  assert.equal((await pi.end("endSession", options())).kind, "miss");
  assert.equal(replies.length, 0);
});

test("invalid keeps cannot become plain prepares, handed headers or cross-generation answers", async (t) => {
  const replies = [
    [other, null, ["text", null]],
    [generation, report, ["text", "header"], "included"],
  ];
  const { facts, requests } = await fixture(t, (socket, [, , , , action], reply) => {
    if (action[0] === "prepare") return socket.end(reply("pending", wait, 1));
    socket.end(reply("answer", ...replies.shift()));
  });
  for (const [harness, event, opts] of [
    ["opencode", ["register"], {}],
    ["pi", ["run"], {}],
    ["pi", ["start", "resume"], {}],
    ["pi", reload, { generation: null }],
    ["pi", reload, { kept: other }],
    ["pi", reload, { kept: true }],
    ["pi", reload, { handed: generation }],
  ]) {
    const client = createClient({ ...facts, harness });
    const result = await client.prepare(event, { ...options(), kept: generation, ...opts });
    assert.equal(result.kind, "miss");
  }
  assert.equal(requests.length, 0);
  for (let i = 0; i < 2; i++) {
    const result = await createClient(facts).prepare(reload, { ...options(), kept: generation });
    assert.equal(result.kind, "miss");
  }
  assert.equal(replies.length, 0);
});
