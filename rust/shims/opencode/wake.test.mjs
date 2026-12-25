import assert from "node:assert/strict";
import { test } from "node:test";
import { setTimeout as sleep } from "node:timers/promises";
import { generation, report, wait } from "../client/fixture.mjs";
import { barrier, instance, peer } from "./fixture.mjs";

const successor = `g${"4".repeat(32)}`;

test("dispose during a poll cancels only this wait, independent peer still wakes and votes", async (t) => {
  const poll = barrier();
  const cancel = barrier();
  const ready = barrier();
  const wake = barrier();
  const p = await peer(t, (call) => {
    const { session, event, send, answer } = call;
    if (session === "a") {
      if (event[0] === "wait") send("pending", wait, 1);
      else if (event[0] === "poll") poll.resolve();
      else if (event[0] === "cancel") {
        cancel.resolve();
        return false;
      } else return false;
    } else {
      if (event[0] === "open") send("opened", successor);
      else if (event[0] === "register")
        answer(["register", true, "B", null, null], false, successor);
      else if (event[0] === "stop") answer(["report", null], false, successor);
      else if (event[0] === "wait") ready.resolve(call);
      else return false;
    }
    return true;
  });
  const a = await instance(p);
  const b = await instance(p, {
    promptAsync: (o) => {
      wake.resolve(o);
      return {};
    },
  });
  await Promise.all([a.chat("a"), b.chat("b")]);
  await Promise.all([a.idle("a"), b.idle("b")]);
  await poll.read();
  const held = await ready.read();
  await a.hooks.dispose();
  await cancel.read();
  assert.deepEqual(held.event, ["wait", 3540000]);
  assert.equal(held.action[1], successor);
  held.answer(["text", "awake"], true, successor);
  const { path, body } = await wake.read();
  assert.equal(path.id, "b");
  assert.deepEqual(body, { parts: [{ type: "text", text: "awake" }] });
  await b.hooks.dispose();
  const events = (id) => p.calls.filter((c) => c.session === id).map((c) => c.event);
  assert.deepEqual(
    events("a").slice(4).sort(),
    [
      ["poll", wait],
      ["cancel", wait],
      ["endConsumer", generation],
    ].sort(),
  );
  assert.deepEqual(events("b").slice(4), [
    ["verdict", report, true],
    ["endConsumer", successor],
  ]);
});

test("a message arriving during a wake verdict takes the accepted report instead of waking", async (t) => {
  const voting = barrier();
  const prompts = [];
  const p = await peer(t, (call) => {
    if (call.event[0] === "wait") call.answer(["text", "awake"], true);
    else if (call.event[0] === "verdict") voting.resolve(call.event);
    else return false;
    return true;
  });
  const h = await instance(p, { promptAsync: (o) => prompts.push(o) });
  await h.chat();
  await h.idle();
  assert.deepEqual(await voting.read(), ["verdict", report, true]);
  assert.equal((await h.chat())[0]?.text, "awake");
  assert.equal(await h.after(), "ok");
  await h.hooks.dispose();
  assert.deepEqual(prompts, []);
});

test("three re-arms only; another root cancels its own pause", async (t) => {
  const fourth = barrier();
  const other = barrier();
  let n = 0;
  const p = await peer(t, ({ session, event, socket }) => {
    if (event[0] !== "wait") return false;
    if (session === "other") {
      other.resolve();
      return false;
    }
    n++;
    if (n === 4) fourth.resolve();
    if (n !== 1) return false;
    socket.destroy();
    return true;
  });
  const h = await instance(p);
  await h.chat();
  await h.abort();
  await h.idle();
  await h.idle();
  await h.chat("other");
  await h.idle("other");
  await other.read();
  await sleep(20);
  await h.chat("other");
  await fourth.read();
  await sleep(1100);
  await h.hooks.dispose();
  const events = (id) => p.calls.filter((c) => c.session === id).map((c) => c.event);
  assert.deepEqual(events("root").slice(2, -1), [
    ["endTurn", false],
    ...Array(4).fill(["wait", 3540000]),
  ]);
  assert.equal(events("other").filter(([tag]) => tag === "wait").length, 1);
});

test("an end or a stop without an answer is sent as an end before the wait", async (t) => {
  for (const kind of ["abort", "stop", "message"]) {
    const waiting = barrier();
    const second = barrier();
    let ends = 0;
    const p = await peer(t, ({ event, socket }) => {
      if (event[0] === "wait") waiting.resolve();
      else if (event[0] === "endTurn" && ++ends === 2) second.resolve();
      if (event[0] !== "stop" && (event[0] !== "endTurn" || (ends > 1 && kind !== "message")))
        return false;
      socket.destroy();
      return true;
    });
    const h = await instance(p);
    await h.chat();
    if (kind !== "stop") await h.abort();
    await h.idle();
    if (kind === "message") {
      await second.read();
      await h.chat();
      await sleep(700);
    } else await waiting.read();
    await h.hooks.dispose();
    const end = ["endTurn", false];
    const wait = ["wait", 3540000];
    const expected = {
      abort: [end, end, wait],
      stop: [["stop", false, false], end, end, wait],
      message: [end, end, ["prompt", true]],
    }[kind];
    assert.deepEqual(p.events().slice(2, 2 + expected.length), expected);
    assert.equal(ends, 2);
  }
});

test("the wake after an empty wait gets one prompt; echo ends pending-only", async (t) => {
  const wake = barrier();
  let n = 0;
  const p = await peer(t, ({ event, answer }) => {
    if (event[0] !== "wait" || ++n !== 2) return false;
    answer(["text", "awake"]);
    return true;
  });
  const h = await instance(p, {
    promptAsync: ({ signal }) => {
      wake.resolve(signal);
      return {};
    },
  });
  await h.chat();
  await h.idle();
  const signal = await wake.read();
  assert.equal(signal.aborted, false);
  await h.chat("root", [{ id: "prt_x", type: "text", text: "awake" }]);
  await h.idle();
  await h.hooks.dispose();
  assert.ok(p.events().some(([tag, continued]) => tag === "endTurn" && continued));
});

test("message before wake acceptance: no verdict and no held text", async (t) => {
  const waiting = barrier();
  const p = await peer(t, (call) => {
    if (call.event[0] !== "wait") return false;
    waiting.resolve(call);
    return true;
  });
  const h = await instance(p);
  await h.chat();
  await h.idle();
  const late = await waiting.read();
  assert.deepEqual(await h.chat(), []);
  if (!late.socket.destroyed) late.answer(["text", "late"], true);
  assert.equal(await h.after(), "ok");
  await h.hooks.dispose();
  assert.ok(!p.events().some(([tag]) => tag === "verdict"));
});

for (const replacement of ["deleted", "generation", "instance"]) {
  test(`held wake never crosses ${replacement} replacement`, async (t) => {
    const voting = barrier();
    let replaced = false;
    const p = await peer(t, ({ event, answer, send }) => {
      if (event[0] === "wait") answer(["text", "old news"], true);
      else if (event[0] === "verdict") voting.resolve();
      else if (event[0] === "open" && replaced) send("opened", successor);
      else if (event[0] === "register" && replaced)
        answer(["register", true, "fresh", null, null], false, successor);
      else if (event[0] === "register" && replacement === "generation")
        answer(["register", false, null, null, null]);
      else return false;
      return true;
    });
    const old = await instance(p);
    await old.chat();
    await old.idle();
    await voting.read();
    replaced = true;
    if (replacement === "deleted") await old.event("deleted", "root", { info: { id: "root" } });
    const current = replacement === "instance" ? await instance(p) : old;
    const [part] = await current.chat();
    assert.equal(part.text, "fresh");
    if (replacement === "instance") {
      await old.hooks.dispose();
      assert.deepEqual(p.events().at(-1), ["endConsumer", generation]);
    }
    await current.hooks.dispose();
    assert.deepEqual(p.events().at(-1), ["endConsumer", successor]);
  });
}

test("wake echo arriving before the SDK refusal spends the text once", async (t) => {
  const echoed = barrier();
  const prompts = [];
  const p = await peer(t, (call) => {
    if (call.event[0] !== "wait") return false;
    call.answer(["text", "awake"], true);
    return true;
  });
  const h = await instance(p, {
    async promptAsync({ body }) {
      prompts.push(body);
      await h.chat("root", [{ ...body.parts[0], id: "prt_echo" }]);
      echoed.resolve();
      return { error: "late refusal" };
    },
  });
  await h.chat();
  await h.idle();
  await echoed.read();
  assert.equal(await h.after(), "ok");
  assert.equal(prompts.length, 1);
  await h.hooks.dispose();
});
