import assert from "node:assert/strict";
import { test } from "node:test";
import { generation, report } from "../client/fixture.mjs";
import { barrier, instance, peer } from "./fixture.mjs";

const next = `g${"4".repeat(32)}`;
const later = `g${"5".repeat(32)}`;
const staleToken = `r${"7".repeat(32)}`;
const second = `r${"6".repeat(32)}`;
const renew = (call, prior = generation, pin = next, token = report) =>
  call.send("renewed", prior, pin, token, ["delta", "header\n\nnews", 50, "primer"]);

test("prompt and after renew in sequence, even across a lost verdict; dispose uses the last pin", async (t) => {
  const p = await peer(t, (call) => {
    if (call.event[0] === "prompt") renew(call);
    else if (call.event[0] === "after") renew(call, next, later, second);
    else if (call.event[0] === "verdict" && call.action[1] === report) call.socket.end();
    else return false;
    return true;
  });
  const h = await instance(p);
  await h.chat();
  assert.equal((await h.chat())[0]?.text, "header\n\nnews");
  const system = [];
  await h.hooks["experimental.chat.system.transform"]({}, { system });
  assert.deepEqual(system, ["primer"]);
  assert.equal(await h.after(), "ok\n\nheader\n\nnews");
  await h.hooks.dispose();
  assert.deepEqual(
    p.calls
      .slice(2)
      .map(({ action, event }) => (action[0] === "prepare" ? [action[1], event] : action)),
    [
      [generation, ["prompt", true]],
      ["verdict", report, true],
      [next, ["after", "write", false]],
      ["verdict", second, true],
      ["endConsumer", later],
    ],
  );
});

test("only one concurrent renewal wins; ordinary late answers cannot rewind during its receipt", async (t) => {
  const first = barrier();
  const other = barrier();
  const voting = barrier();
  let arrivals = 0;
  const p = await peer(t, (call) => {
    if (call.event[0] === "after") {
      if (++arrivals === 1) first.resolve(call);
      else if (arrivals === 2) other.resolve(call);
      else if (arrivals === 3) renew(call);
      else call.answer(["delta", "current", null], false, next);
    } else if (call.event[0] === "verdict" && call.action[1] === report) voting.resolve(call);
    else return false;
    return true;
  });
  const h = await instance(p);
  await h.chat();
  const stale = h.after();
  const prior = await first.read();
  const loser = h.after();
  const rejected = await other.read();
  const winner = h.after();
  const vote = await voting.read();
  assert.deepEqual(vote.action, ["verdict", report, true]);
  renew(rejected, generation, later, second);
  assert.equal(await loser, "ok");
  prior.send("answer", generation, staleToken, ["delta", "stale", null]);
  assert.equal(await stale, "ok");
  assert.equal(await h.after(), "ok\n\ncurrent");
  assert.equal(p.calls.at(-1).action[1], next);
  vote.send(...vote.action);
  assert.equal(await winner, "ok\n\nheader\n\nnews");
  await h.hooks.dispose();
  assert.deepEqual(
    p.events().filter(([tag]) => tag === "verdict"),
    [
      ["verdict", report, true],
      ["verdict", staleToken, false],
    ],
  );
  assert.deepEqual(p.events().at(-1), ["endConsumer", next]);
});

for (const reason of ["abort", "message", "replacement", "disposal during drain"]) {
  test(`no renewal after ${reason}`, async (t) => {
    const pending = barrier();
    const stopping = barrier();
    const p = await peer(t, (call) => {
      if (call.event[0] === "after") pending.resolve(call);
      else if (call.event[0] === "stop") stopping.resolve(call);
      else return false;
      return true;
    });
    const h = await instance(p);
    await h.chat();
    const tool = h.after();
    const delayed = await pending.read();
    let close;
    if (reason === "abort") await h.abort();
    else if (reason === "message") await h.chat();
    else if (reason === "replacement") {
      await h.event("deleted", "root", { info: { id: "root" } });
      await h.chat();
    } else {
      const idle = h.idle();
      const stop = await stopping.read();
      const draining = h.hooks.dispose();
      close = () => {
        stop.answer(["report", null]);
        return Promise.all([idle, draining]);
      };
    }
    renew(delayed);
    assert.equal(await tool, "ok");
    if (close) await close();
    else await h.hooks.dispose();
    assert.deepEqual(p.events().at(-1), ["endConsumer", generation]);
    assert.ok(!p.events().some(([tag]) => tag === "verdict"));
  });
}

test("a tool pin, even after renewal, grants no instance disposal authority", async (t) => {
  let n = 0;
  const p = await peer(t, (call) => {
    if (call.event[0] !== "after") return false;
    if (++n === 2) call.answer(["delta", "resolved", null]);
    else renew(call);
    return true;
  });
  const h = await instance(p);
  assert.equal(await h.after(), "ok");
  assert.equal(await h.after(), "ok\n\nresolved");
  assert.equal(await h.after(), "ok\n\nheader\n\nnews");
  await h.hooks.dispose();
  assert.deepEqual(
    p.calls.map(({ action }) => action[1]),
    [null, null, generation, report],
  );
});

test("a message that overtakes tool lookup also supersedes that boundary", async (t) => {
  const p = await peer(t, (call) => {
    if (call.event[0] !== "after") return false;
    renew(call);
    return true;
  });
  const h = await instance(p);
  await h.chat();
  const tool = h.after();
  await h.chat();
  assert.equal(await tool, "ok");
  await h.hooks.dispose();
  assert.deepEqual(p.events().at(-1), ["endConsumer", generation]);
  assert.ok(!p.events().some(([tag]) => tag === "verdict"));
});
