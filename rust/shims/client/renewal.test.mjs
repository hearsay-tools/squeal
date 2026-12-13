import assert from "node:assert/strict";
import test from "node:test";
import { fixture, generation, options, report, wait } from "./fixture.mjs";
import { createClient } from "./index.mjs";

const next = `g${"4".repeat(32)}`;
const run = ["run", "primer", "header and news"];
const text = ["text", "header"];
const delta = ["delta", "header", 42.5, null];

test("only a validated direct renewal advances the local pin before the one-shot vote", async (t) => {
  const cases = [
    ["pi", ["run"], run],
    ["pi", ["boundary", false, true], text],
    ["opencode", ["prompt", true], delta],
    ["opencode", ["after", "edit", false], delta.slice(0, 3)],
  ];
  const { facts, requests } = await fixture(t, (socket, hook, reply) => {
    if (hook[4][0] === "verdict") return socket.end(reply(...hook[4]));
    socket.end(reply("renewed", generation, next, report, cases[Number(hook[2])][2]));
  });
  for (const [i, [harness, event, answer]] of cases.entries()) {
    const session = String(i);
    const client = createClient({ ...facts, session, harness });
    let local = generation;
    const result = await client.prepare(event, {
      ...options(),
      renew(prior, replacement) {
        assert.equal(prior, local);
        local = replacement;
        return true;
      },
    });
    assert.equal(result.kind, "answer");
    assert.equal(local, next);
    assert.equal(result.renewedFrom, generation);
    assert.equal(result.generation, next);
    assert.equal(result.registration, harness === "pi" ? "included" : null);
    assert.deepEqual(result.answer, answer);
    assert.deepEqual(await result.vote(true), { kind: "verdict", accepted: true });
    assert.equal((await result.vote(false)).kind, "miss");
    assert.deepEqual(requests.at(-1)[6][2], [
      1,
      harness,
      session,
      "main",
      ["verdict", report, true],
    ]);
  }
  assert.equal(requests.length, 2 * cases.length);
});

test("mismatched and deferred answers never reach the renewal callback", async (t) => {
  const renewed = (...args) => ["renewed", generation, next, report, ...args];
  const cases = [
    ["pi", ["run"], {}, ["answer", next, report, run, "included"]],
    ["pi", ["run"], {}, ["answer", next, report, run]],
    ["pi", ["run"], {}, ["renewed", next, generation, report, run]],
    ["pi", ["run"], {}, ["renewed", generation, generation, report, run]],
    ["pi", ["run"], {}, ["renewed", generation, report, report, run]],
    ["pi", ["run"], {}, ["renewed", generation, next, null, run]],
    ["pi", ["run"], {}, ["renewed", generation, next, run]],
    ["pi", ["run"], {}, renewed(run, "included")],
    ["pi", ["run"], {}, renewed(["run", "primer", null])],
    ["pi", ["run"], { generation: null }, renewed(run)],
    ["pi", ["run"], { handed: generation }, renewed(run)],
    ["pi", ["run"], {}, renewed(run), true],
    ["pi", ["start", "reload"], {}, renewed(text)],
    ["pi", ["wait", 1000], {}, renewed(text)],
    ["pi", ["boundary", true, false], {}, renewed(run)],
    ["pi", ["boundary", true, false], {}, renewed(["text", ""])],
    ["opencode", ["prompt", true], {}, renewed(text)],
    ["opencode", ["prompt", true], {}, renewed(["delta", "header", -1])],
    ["opencode", ["after", "edit", true], {}, renewed(["delta", null, 2])],
    ["opencode", ["stop", false, false], {}, renewed(["report", "wrong"])],
  ];
  const { facts, requests } = await fixture(t, (socket, hook, reply) => {
    const [, , , response, poll] = cases[Number(hook[2])];
    if (poll && hook[4][0] === "prepare") return socket.end(reply("pending", wait, 1));
    socket.end(reply(...response));
  });
  let calls = 0;
  for (const [i, [harness, event, opts]] of cases.entries()) {
    const client = createClient({ ...facts, harness, session: String(i) });
    const result = await client.prepare(event, { ...options(), ...opts, renew: () => ++calls > 0 });
    assert.deepEqual(result, { kind: "miss" }, `case ${i}`);
  }
  assert.equal(calls, 0);
  assert.equal(requests.length, cases.length + 1);
});

test("a replaced binding, even with the same g, cannot absorb a late renewal", async (t) => {
  const original = { generation };
  let current = original;
  const { facts, requests } = await fixture(t, (socket, _hook, reply) => {
    current = { generation };
    socket.end(reply("renewed", generation, next, report, run));
  });
  const client = createClient(facts);
  let attempts = 0;
  function renew(prior, replacement) {
    attempts++;
    if (current !== original || current.generation !== prior) return false;
    current.generation = replacement;
    return true;
  }
  const opts = { ...options(), renew };
  const pending = client.prepare(["run"], opts);
  opts.renew = () => true;
  assert.deepEqual(await pending, { kind: "miss" });
  assert.equal(attempts, 1);
  assert.equal(current.generation, generation);
  for (const guard of [undefined, () => 1, () => Promise.resolve(true)]) {
    const result = await client.prepare(["run"], { ...options(), renew: guard });
    assert.deepEqual(result, { kind: "miss" });
  }
  assert.equal(requests.length, 4);
});

test("first pin, lost renewal vote and handed retry stay distinct", async (t) => {
  const { facts, requests } = await fixture(t, (socket, hook, reply) => {
    const action = hook[4];
    if (action[0] === "verdict") return socket.end();
    if (action[1] === null)
      return socket.end(reply("answer", generation, null, ["run", null, null]));
    if (action[7] === next)
      return socket.end(reply("answer", next, null, ["run", null, null], "cleared"));
    socket.end(reply("renewed", generation, next, report, run));
  });
  const client = createClient(facts);
  let pin = null;
  let calls = 0;
  function renew(prior, replacement) {
    calls++;
    if (pin !== prior) return false;
    pin = replacement;
    return true;
  }
  const prepare = (handed) =>
    client.prepare(["run"], { ...options(), generation: pin, renew, handed });
  const first = await prepare(null);
  assert.equal(first.generation, generation);
  assert.equal(first.renewedFrom, undefined);
  assert.equal(calls, 0);
  pin = first.generation;
  const held = await prepare(null);
  assert.equal(pin, next);
  assert.equal((await held.vote(true)).kind, "miss");
  assert.equal((await held.vote(true)).kind, "miss");
  const cleared = await prepare(held.generation);
  assert.equal(cleared.registration, "cleared");
  assert.equal(calls, 1);
  assert.equal(requests.length, 4);
});
