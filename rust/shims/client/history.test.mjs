// 032-385: a history binding (registration null, history epoch) has its own
// private tags. It never falls back to an engine route or the reverse.
import assert from "node:assert/strict";
import test from "node:test";
import { fixture, generation, options, report, wait } from "./fixture.mjs";
import { createClient } from "./index.mjs";

const epoch = `h${"7".repeat(32)}`;

test("history pins: open on 19, prepare, poll and vote on 18, end on 10", async (t) => {
  let polled = false;
  const { facts, requests } = await fixture(t, (socket, hook, reply) => {
    const action = hook[4];
    if (action[0] === "open") return socket.end(reply("opened", generation));
    if (action[0] === "prepare" && !polled) {
      polled = true;
      return socket.end(reply("pending", wait, 1));
    }
    if (action[0] === "poll" || action[0] === "prepare")
      return socket.end(reply("answer", generation, report, ["report", "owed"]));
    if (action[0] === "verdict") return socket.end(reply("verdict", report, true));
    socket.end(reply("ended", 1));
  });
  const binding = { ...facts, registration: null, history: epoch };
  const client = createClient(binding);
  assert.equal(client.history, true);
  assert.equal(createClient(facts).history, false);
  const opts = options();
  assert.deepEqual(await client.open(["start", "resume"], opts), { kind: "opened", generation });
  const result = await client.prepare(["settle"], opts);
  assert.deepEqual(result.answer, ["report", "owed"]);
  assert.deepEqual(await result.vote(true), { kind: "verdict", accepted: true });
  assert.deepEqual(await client.end("endSession", opts), { kind: "ended", count: 1 });
  const pi = (action) => [1, "pi", "s", "main", action];
  assert.deepEqual(
    requests.map((r) => [r[0], r[6]]),
    [
      [19, [facts.root, epoch, pi(["open", [42], ["start", "resume"]])]],
      [
        18,
        [
          facts.root,
          epoch,
          pi(["prepare", generation, opts.startedMs, [42], "squeal", null, ["settle"]]),
        ],
      ],
      [18, [facts.root, epoch, pi(["poll", wait])]],
      [18, [facts.root, epoch, pi(["verdict", report, true])]],
      [10, [facts.root, pi(["endSession", generation])]],
    ],
  );
});

test("exactly one of registration and history; malformed epochs are refused locally", async (t) => {
  const { facts, requests } = await fixture(t, (socket) => socket.end());
  for (const change of [
    { history: epoch }, // both pins
    { registration: null, history: "7".repeat(32) },
    { registration: null, history: `h${"A".repeat(32)}` },
    { registration: null, history: `g${"7".repeat(32)}` },
  ]) {
    assert.throws(() => createClient({ ...facts, ...change }), TypeError, JSON.stringify(change));
  }
  // Neither pin: lifecycle only, so no open and no prepare leave the client.
  const none = createClient({ ...facts, registration: null });
  assert.equal((await none.open(["start", "startup"], options())).kind, "miss");
  assert.equal((await none.prepare(["settle"], options())).kind, "miss");
  assert.deepEqual(requests, []);
});
