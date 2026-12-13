import assert from "node:assert/strict";
import test from "node:test";
import { fixture, generation, options, report, wait } from "./fixture.mjs";
import { createClient } from "./index.mjs";

const other = `g${"4".repeat(32)}`;

test("same mixed news and held report, three distinct Pi registration facts", async (t) => {
  const news = ["run", "primer", "header\n\nnews"];
  const evidence = [["included"], [], ["cleared"]];
  const { facts, requests } = await fixture(t, (socket, hook, reply) => {
    if (hook[4][0] === "verdict") return socket.end(reply(...hook[4]));
    socket.end(reply("answer", generation, report, news, ...evidence.shift()));
  });
  const client = createClient(facts);
  for (const registration of ["included", null, "cleared"]) {
    const handed = registration === "included" ? null : generation;
    const result = await client.prepare(["run"], { ...options(), handed });
    assert.equal(result.kind, "answer");
    assert.equal(result.registration, registration);
    assert.deepEqual(result.answer, news);
    const prepare = requests.at(-1)[6][2][4];
    assert.deepEqual(prepare.slice(6), handed ? [["run"], generation] : [["run"]]);
    assert.equal((await result.vote(true)).kind, "verdict");
  }
});

test("invalid handed pins never reach the socket", async (t) => {
  const { facts, requests } = await fixture(t, (socket) => socket.end());
  for (const [harness, pin, handed] of [
    ["opencode", generation, generation],
    ["pi", generation, report],
    ["pi", generation, other],
    ["pi", null, generation],
    ["pi", generation, false],
  ]) {
    const client = createClient({ ...facts, harness });
    const result = await client.prepare(["wait", 2000], { ...options(), generation: pin, handed });
    assert.equal(result.kind, "miss");
  }
  assert.equal(requests.length, 0);
});

test("Pi evidence after polling requires the original harness and generation", async (t) => {
  const handed = { handed: generation };
  const news = ["text", "news"];
  const cases = [
    ["pi", handed, [generation, report, news, "cleared"], "cleared"],
    ["pi", {}, [generation, report, news, "included"], "included"],
    ["pi", handed, [other, report, news, "cleared"]],
    ["pi", handed, [generation, report, news, "included"]],
    ["pi", {}, [generation, null, news, "included"]],
    ["pi", {}, [generation, report, ["text", null], "included"]],
    ["pi", {}, [generation, report, news, null]],
    ["pi", {}, [generation, report, news, "included", "extra"]],
    ["pi", {}, [generation, report, news, "other"]],
    ["pi", { generation: null }, [null, null, news, "cleared"]],
    ["opencode", {}, [generation, report, news, "cleared"]],
  ];
  const { facts } = await fixture(t, (socket, hook, reply) => {
    if (hook[4][0] === "prepare") return socket.end(reply("pending", wait, 1));
    socket.end(reply("answer", ...cases[Number(hook[2])][2]));
  });
  for (const [i, [harness, opts, , expected]] of cases.entries()) {
    const client = createClient({ ...facts, harness, session: String(i) });
    const result = await client.prepare(["wait", 2000], { ...options(), ...opts });
    if (expected) assert.equal(result.registration, expected);
    else assert.equal(result.kind, "miss");
  }
});
