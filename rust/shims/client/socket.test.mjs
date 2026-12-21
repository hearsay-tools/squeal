import assert from "node:assert/strict";
import { chmodSync, linkSync, unlinkSync } from "node:fs";
import test from "node:test";
import { fixture, frame, generation, options, report, wait } from "./fixture.mjs";
import { createClient } from "./index.mjs";

// Deliberately split the length and coalesce the last header bytes with
// payload. The last chunk cuts inside a multi-byte code point.
function split(socket, bytes) {
  socket.write(bytes.subarray(0, 2));
  setImmediate(() => {
    const cut = Math.max(bytes.indexOf("🙂") + 1, 7);
    socket.write(bytes.subarray(2, cut));
    setImmediate(() => socket.write(bytes.subarray(cut)));
  });
}

test("partial length, coalesced body, split UTF-8 and lone UTF-16 at the exact reply limit", async (t) => {
  const text = '🙂"\\[{,\ud800';
  const body = ["answer", generation, null, ["text", text]];
  const overhead = Buffer.byteLength(JSON.stringify({ hook: [1, ...body] }));
  const exact = text + "x".repeat(1024 * 1024 - overhead);
  const { facts } = await fixture(
    t,
    (socket, hook, reply) => {
      split(
        socket,
        reply("answer", generation, null, ["text", hook[2] === "s" ? exact : `${exact}x`]),
      );
    },
    (socket, hello) => split(socket, frame(hello)),
  );
  const start = (session) =>
    createClient({ ...facts, session }).prepare(["start", "new"], options());
  assert.deepEqual((await start("s")).answer, ["text", exact]);
  assert.equal((await start("over")).kind, "miss");
});

test("wrong endpoint layout, non-private socket or alias is rejected on every connection", async (t) => {
  let connections = 0;
  const { facts } = await fixture(
    t,
    (socket, _, reply) => socket.end(reply("answer", generation, report, ["text", "header"])),
    (socket, hello) => {
      connections++;
      socket.write(frame(hello));
    },
  );
  const client = createClient(facts);
  const result = await client.prepare(["start", "startup"], options());
  assert.equal(result.kind, "answer");
  chmodSync(facts.endpoint, 0o660);
  assert.equal((await result.vote(true)).kind, "miss");
  chmodSync(facts.endpoint, 0o600);
  const alias = `${facts.endpoint}.alias`;
  linkSync(facts.endpoint, alias);
  // Refused before any byte was written: proven unsent, never an answer.
  try {
    assert.equal((await client.prepare(["ping"], options())).kind, "unsent");
  } finally {
    unlinkSync(alias);
  }
  const wrong = createClient({
    ...facts,
    endpoint: facts.endpoint.replace("/squeal-", "/./squeal-"),
  });
  assert.equal((await wrong.prepare(["ping"], options())).kind, "unsent");
  assert.equal(connections, 1);
});

test("greeting must match version, clone, ready, protocol and pinned server before any bytes", async (t) => {
  const invalid = [
    (h) => frame([2, ...h.slice(1)]),
    (h) => frame(h.with(1, "old")),
    (h) => frame(h.with(2, "f".repeat(16))),
    (h) => frame(h.with(3, "c".repeat(32))),
    (h) => frame(h.with(4, "starting")),
    (h) => frame(h.with(4, "stopping")),
    (h) => frame([...h, null]),
    () => Buffer.from([0, 0, 2, 1]),
    (h, reply) => Buffer.concat([frame(h), reply("answer", generation, null, ["silent"])]),
  ];
  const { facts, requests } = await fixture(
    t,
    (socket) => socket.end(),
    (socket, hello, reply) => socket.write(invalid.shift()(hello, reply)),
  );
  const client = createClient(facts);
  const n = invalid.length;
  // No bytes left the client: unsent, which a host may resolve once more.
  const kinds = [];
  for (let i = 0; i < n; i++) kinds.push((await client.prepare(["ping"], options())).kind);
  assert.deepEqual(kinds, Array(n).fill("unsent"));
  assert.equal(invalid.length, 0);
  assert.deepEqual(requests, []);
});

test("replacement server cannot receive an old verdict", async (t) => {
  let binds = 0;
  const { facts, requests } = await fixture(
    t,
    (socket, _, reply) => socket.end(reply("answer", generation, report, ["text", "owed"])),
    (socket, hello) => socket.write(frame(binds++ ? hello.with(3, "f".repeat(32)) : hello)),
  );
  const client = createClient(facts);
  const result = await client.prepare(["start", "resume"], options());
  assert.equal((await result.vote(true)).kind, "miss");
  assert.equal(requests.length, 1);
  assert.equal(binds, 2);
});

test("EOF, bad lengths and noncanonical or malformed bytes cannot become an answer", async (t) => {
  const { facts, requests } = await fixture(t, (socket) => socket.end(bad.shift()));
  const good = frame([
    1,
    facts.server,
    true,
    { hook: [1, "answer", generation, null, ["text", "test"]] },
  ]);
  function raw(text) {
    const bytes = Buffer.from(text);
    const header = Buffer.alloc(4);
    header.writeUInt32BE(bytes.length);
    return Buffer.concat([header, bytes]);
  }
  const json = good.subarray(4).toString();
  const invalidUTF8 = Buffer.from(good);
  invalidUTF8[good.indexOf("test")] = 255;
  const bad = [
    undefined,
    good.subarray(0, 1),
    good.subarray(0, -1),
    Buffer.alloc(4),
    Buffer.from([0, 32, 0, 1]),
    invalidUTF8,
    raw("{"),
    raw(` ${json}`),
    raw(json.replace("{", '{"hook":[],')),
    raw(json.replace("[1,", "[1.0,")),
    raw(json.replace('"test"', `${"[".repeat(40)}0${"]".repeat(40)}`)),
    Buffer.concat([good, good]),
  ];
  const n = bad.length;
  const client = createClient(facts);
  for (let i = 0; i < n; i++)
    assert.equal((await client.prepare(["start", "new"], options())).kind, "miss");
  assert.equal(requests.length, n);
});

test("wrong envelope, generation, tokens, answer shapes and poll bounds fail closed", async (t) => {
  const { facts, requests } = await fixture(t, (socket) => socket.end(frame(bad.shift())));
  const data = { hook: [1, "answer", generation, null, ["report", null]] };
  const good = [1, facts.server, true, data];
  const bad = [
    good.with(0, 2),
    good.with(1, "e".repeat(32)),
    good.with(2, 1),
    [...good, null],
    good.with(3, { ...data, extra: false }),
    [1, facts.server, false, 7],
    ...[
      [2, "answer", generation, null, ["report", null]],
      [1, "opened", generation],
      [1, "pending", wait, 0],
      [1, "pending", wait, 1001],
      [1, "pending", report, 1],
      [1, "answer", null, report, ["report", "A"]],
      [1, "answer", null, null, ["report", null]],
      [1, "answer", `g${"4".repeat(32)}`, null, ["report", null]],
      [1, "answer", generation, wait, ["report", null]],
      [1, "answer", generation, report, ["text", null]],
      [1, "answer", generation, report, ["report", 1]],
      [1, "answer", generation, report, ["report", null, 0]],
    ].map((hook) => good.with(3, { hook })),
  ];
  const client = createClient(facts);
  const n = bad.length;
  for (let i = 0; i < n; i++)
    assert.equal((await client.prepare(["settle"], options())).kind, "miss");
  assert.equal(requests.length, n);
});

test("invalid host facts and too-large inner requests fail before connecting", async (t) => {
  const { facts, requests } = await fixture(t, (socket) => socket.end());
  for (const change of [
    { session: "a\nb" },
    { agent: "child" },
    { root: "relative" },
    { process: [0] },
    { process: [12, 12, "\ud800"] },
  ]) {
    assert.throws(() => createClient({ ...facts, ...change }), TypeError);
  }
  const client = createClient(facts);
  const opts = options();
  for (const event of [
    ["wait", 0],
    ["wait", 3540001],
    ["settle", true],
    ["stop", false, false],
    ["before", "edit", "not shell", "/"],
    ["before", "bash", "a".repeat(131073), "/"],
    ["before", "bash", "🙂".repeat(65536), "/"],
  ]) {
    assert.equal((await client.prepare(event, opts)).kind, "miss");
  }
  assert.equal((await client.prepare(["ping"], { ...opts, by: Date.now() + 130000 })).kind, "miss");
  assert.equal(
    (await client.prepare(["ping"], { ...opts, signal: AbortSignal.abort() })).kind,
    "miss",
  );
  assert.deepEqual(requests, []);
});

test("deadline covers a stalled greeting and a partial reply, without retry", {
  timeout: 5000,
}, async (t) => {
  let connections = 0;
  const { facts, requests } = await fixture(
    t,
    (socket, _, reply) =>
      socket.write(reply("answer", generation, null, ["silent"]).subarray(0, -1)),
    (socket, hello) => {
      if (connections++ > 0) socket.write(frame(hello));
    },
  );
  const client = createClient(facts);
  for (let i = 0; i < 2; i++)
    assert.equal(
      (await client.prepare(["ping"], { ...options(), by: Date.now() + 200 })).kind,
      "miss",
    );
  assert.equal(connections, 2);
  assert.equal(requests.length, 1);
});

test("exact 192 KiB inner request; reject one byte over before sending", async (t) => {
  const { facts, requests } = await fixture(t, (socket, _, reply) =>
    socket.end(reply("answer", generation, null, ["reason", null])),
  );
  const client = createClient(facts);
  const opts = options();
  const event = (s) => ["before", "bash", s, "/"];
  const payload = [
    1,
    "pi",
    "s",
    "main",
    ["prepare", generation, opts.startedMs, [42], "squeal", null, event("")],
  ];
  const bytes = 192 * 1024 - Buffer.byteLength(JSON.stringify(payload));
  const exact = "ü".repeat(Math.floor(bytes / 2)) + "x".repeat(bytes % 2);
  assert.equal((await client.prepare(event(exact), opts)).kind, "answer");
  assert.equal((await client.prepare(event(`${exact}x`), opts)).kind, "miss");
  assert.equal(requests.length, 1);
  assert.equal(Buffer.byteLength(JSON.stringify(requests[0][6][2])), 192 * 1024);
});

test("live Stats uses the ready incarnation, tag 7 and null parameters", async (t) => {
  const { liveEndpoint, stats } = await import("./socket.mjs");
  const { facts, requests } = await fixture(t, (socket, _, __, body) =>
    socket.end(frame([1, body[3], true, { server: body[3], writers: {} }])),
  );
  const { server, clone, runtime, version } = facts;
  assert.equal(liveEndpoint({ clone, runtime }), facts.endpoint);
  assert.deepEqual(await stats({ clone, runtime, version }), { server, writers: {} });
  const local = { clone, runtime: null, common: runtime, version, server };
  assert.equal(liveEndpoint(local), facts.endpoint);
  assert.deepEqual(await stats(local), { server, writers: {} });
  assert.deepEqual(requests[0], [7, 1, version, clone, server, requests[0][5], null]);
  for (const change of [{ server: "d".repeat(32) }, { version: "wrong" }]) {
    await assert.rejects(stats({ clone, runtime, version, ...change }));
  }
  assert.equal(requests.length, 2);
});
