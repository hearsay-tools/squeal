import assert from "node:assert/strict";
import { once } from "node:events";
import test from "node:test";
import { fixture, frame, generation, options, report, wait } from "./fixture.mjs";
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

test("open names its exact target (tag 19); end needs an exact generation (tag 10)", async (t) => {
  const { facts, requests } = await fixture(t, (socket, hook, reply) => {
    socket.end(hook[4][0] === "open" ? reply("opened", generation) : reply("ended", 0));
  });
  const binding = { ...facts, harness: "opencode", agent: "leaf" };
  const client = createClient(binding);
  const opts = options();
  // 032-384: an unpinned open could apply to a successor on the same server.
  const unpinned = createClient({ ...binding, registration: undefined });
  assert.equal((await unpinned.open(["register"], opts)).kind, "miss");
  assert.equal((await unpinned.prepare(["register"], opts)).kind, "miss");
  assert.deepEqual(await client.open(["register"], opts), { kind: "opened", generation });
  assert.equal((await client.end("endSession", opts)).kind, "miss");
  assert.equal((await client.end("endConsumer", { ...opts, generation: null })).kind, "miss");
  assert.deepEqual(await client.end("endConsumer", opts), { kind: "ended", count: 0 });
  const main = createClient({ ...binding, agent: "main" });
  assert.equal((await main.end("endSession", opts)).kind, "ended");
  const packet = (tag, agent, action, pin) => [
    tag,
    1,
    facts.version,
    facts.clone,
    facts.server,
    opts.by,
    pin === undefined
      ? [facts.root, [1, "opencode", "s", agent, action]]
      : [facts.root, pin, [1, "opencode", "s", agent, action]],
  ];
  assert.deepEqual(requests, [
    packet(19, "leaf", ["open", [42], ["register"]], facts.registration),
    packet(10, "leaf", ["endConsumer", generation]),
    packet(10, "main", ["endSession", generation]),
  ]);
});

test("miss, refusal and silent Stop are different; no vote on an unheld answer", async (t) => {
  const { facts } = await fixture(t, (socket, hook, reply) => {
    const [, , session] = hook;
    if (session === "miss") return socket.end(reply("miss"));
    if (session === "busy") return socket.end(frame([1, facts.server, false, 0]));
    socket.end(reply("answer", generation, null, ["report", null]));
  });
  const settle = (session) => createClient({ ...facts, session }).prepare(["settle"], options());
  assert.deepEqual(await settle("miss"), { kind: "miss" });
  assert.deepEqual(await settle("busy"), { kind: "refused", reason: "Busy" });
  assert.deepEqual(await settle("silent"), {
    kind: "answer",
    answer: ["report", null],
    registration: null,
    generation,
    vote: null,
  });
});

test("Pi and OpenCode keep the exact answer family, absent primer and fractional policy wait", async (t) => {
  const { facts } = await fixture(t, (socket, hook, reply) => {
    socket.end(reply("answer", null, null, cases[Number(hook[2])][2]));
  });
  const cases = [
    ["pi", ["start", "reload"], ["text", "📌"]],
    ["pi", ["run"], ["run", "primer", null]],
    ["pi", ["before", "bash", "cmd", "/here"], ["reason", null]],
    ["pi", ["boundary", true, false], ["text", null]],
    ["pi", ["endTurn", false], ["silent"]],
    ["opencode", ["register"], ["register", true, "header", "primer", 0.5]],
    ["opencode", ["prompt", true], ["delta", "hi", 0]],
    ["opencode", ["after", "ls", true], ["delta", null, 1.5, null]],
    ["opencode", ["before", "ls", null, "/here"], ["reason", "deny"]],
    ["opencode", ["stop", false, false], ["report", "report"]],
    ["opencode", ["endTurn", true], ["endTurn", false]],
    ["opencode", ["ping"], ["pong"]],
  ];
  for (const [i, [harness, event, answer]] of cases.entries()) {
    const client = createClient({ ...facts, session: String(i), harness });
    const result = await client.prepare(event, { ...options(), generation: null });
    assert.deepEqual(result, {
      kind: "answer",
      generation: null,
      vote: null,
      registration: null,
      answer,
    });
  }
});

test("interleaved consumers, reverse answers and competing votes stay bound to the exact report", async (t) => {
  const other = `r${"4".repeat(32)}`;
  const held = [];
  const { facts, requests } = await fixture(t, (socket, hook, reply) => {
    const [, , session, , action] = hook;
    if (action[0] === "verdict") return socket.end(reply(...action));
    held.push(() =>
      socket.end(reply("answer", generation, session === "A" ? report : other, ["text", session])),
    );
    if (held.length === 2) for (const send of held.reverse()) send();
  });
  const call = (session) =>
    createClient({ ...facts, session }).prepare(["boundary", true, true], options());
  const [a, b] = await Promise.all([call("A"), call("B")]);
  assert.deepEqual(
    [a.answer, b.answer],
    [
      ["text", "A"],
      ["text", "B"],
    ],
  );
  assert.deepEqual(await b.vote(false), { kind: "verdict", accepted: false });
  assert.deepEqual(await Promise.all([a.vote(true), a.vote(false)]), [
    { kind: "verdict", accepted: true },
    { kind: "miss" },
  ]);
  assert.deepEqual(
    requests.slice(2).map((p) => p[6][2]),
    [
      [1, "pi", "B", "main", ["verdict", other, false]],
      [1, "pi", "A", "main", ["verdict", report, true]],
    ],
  );
});

test("mismatched verdict echo is not confirmation (ID, vote, extra field or kind)", async (t) => {
  const { facts } = await fixture(t, (socket, hook, reply) => {
    if (hook[4][0] === "prepare")
      return socket.end(reply("answer", generation, report, ["text", "news"]));
    socket.end(reply(...bad.shift()));
  });
  const bad = [
    ["verdict", `r${"3".repeat(32)}`, true],
    ["verdict", report, false],
    ["verdict", report, true, 0],
    ["cancelled", wait],
  ];
  const client = createClient(facts);
  for (let i = 0; i < 4; i++) {
    const result = await client.prepare(["start", "new"], options());
    assert.equal((await result.vote(true)).kind, "miss");
  }
  assert.equal(bad.length, 0);
});

test("known wait cancellation aborts an in-flight poll, not the next consumer or a held vote", {
  timeout: 5000,
}, async (t) => {
  const abort = new AbortController();
  const cancelled = Promise.withResolvers();
  const polling = Promise.withResolvers();
  const latest = `w${"4".repeat(32)}`;
  const { facts, requests } = await fixture(t, (socket, hook, reply) => {
    const action = hook[4];
    if (hook[2] === "B") {
      if (action[0] === "prepare")
        return socket.end(reply("answer", generation, report, ["text", "B"]));
      return socket.end(reply(...action));
    }
    if (action[0] === "prepare") return socket.end(reply("pending", wait, 1));
    if (action[0] === "poll" && action[1] === wait) return socket.end(reply("pending", latest, 1));
    if (action[0] === "poll") return polling.resolve(socket);
    if (action[0] === "cancel") {
      socket.end(reply("cancelled", latest));
      cancelled.resolve();
    }
  });
  const waiting = createClient(facts).prepare(["wait", 3540000], {
    ...options(),
    signal: abort.signal,
    by: Date.now() + 3540000,
  });
  const closed = once(await polling.promise, "close");
  const b = await createClient({ ...facts, session: "B" }).prepare(["start", "resume"], options());
  abort.abort();
  assert.equal((await waiting).kind, "miss");
  await cancelled.promise;
  assert.equal((await b.vote(true)).kind, "verdict");
  await closed;
  const a = requests.filter((p) => p[6][2][2] === "s");
  assert.deepEqual(
    a.slice(1).map((p) => p[6][2][4]),
    [
      ["poll", wait],
      ["poll", latest],
      ["cancel", latest],
    ],
  );
  for (const p of a) assert.ok(p[5] <= Date.now() + 2000);
});

test("poll uses the original deadline, event family and registration; no retry on ambiguity", async (t) => {
  const { facts, requests } = await fixture(t, (socket, hook, reply) => {
    if (hook[4][0] === "prepare") return socket.end(reply("pending", wait, 1));
    if (hook[2] === "lost") return socket.end();
    socket.end(reply("answer", generation, null, [hook[2], "ready"]));
  });
  const opts = options();
  for (const session of ["text", "report", "lost"]) {
    const result = await createClient({ ...facts, session }).prepare(["wait", 5000], opts);
    assert.equal(result.kind, session === "text" ? "answer" : "miss");
  }
  assert.equal(requests.length, 6);
  for (const [i, packet] of requests.entries()) {
    assert.equal(packet[5], opts.by);
    assert.equal(packet[6][1], facts.registration);
    if (i % 2) assert.deepEqual(packet[6][2][4], ["poll", wait]);
  }
});

test("expiry and instance abort both prevent a late positive vote", {
  timeout: 5000,
}, async (t) => {
  const { facts, requests } = await fixture(t, (socket, _, reply) =>
    socket.end(reply("answer", generation, report, ["report", "news"])),
  );
  const client = createClient(facts);
  const controller = new AbortController();
  const aborted = await client.prepare(["settle"], { ...options(), signal: controller.signal });
  controller.abort();
  assert.equal((await aborted.vote(true)).kind, "miss");
  const by = Date.now() + 250;
  const expired = await client.prepare(["settle"], { ...options(), by });
  await new Promise((resolve) => setTimeout(resolve, Math.max(1, by - Date.now() + 10)));
  assert.equal((await expired.vote(true)).kind, "miss");
  assert.equal(requests.length, 2);
});

test("a pending delay beyond the original deadline cannot extend it or leave a known wait active", async (t) => {
  const { facts, requests } = await fixture(t, (socket, hook, reply) => {
    if (hook[4][0] === "prepare") return socket.end(reply("pending", wait, 1000));
    socket.end(reply("cancelled", wait));
  });
  const client = createClient(facts);
  const result = await client.prepare(["wait", 5000], { ...options(), by: Date.now() + 750 });
  assert.equal(result.kind, "miss");
  assert.deepEqual(
    requests.map((p) => p[6][2][4][0]),
    ["prepare", "cancel"],
  );
});
