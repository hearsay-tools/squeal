import assert from "node:assert/strict";
import { test } from "node:test";
import { generation } from "../client/fixture.mjs";
import { barrier, instance, peer } from "./fixture.mjs";

test("stalled lookup spends the event budget without opening, next message retries", async (t) => {
  const p = await peer(t);
  let lookup;
  const h = await instance(p, {
    get({ signal }) {
      lookup = signal;
      return new Promise(() => {});
    },
  });
  const at = performance.now();
  assert.deepEqual(await h.chat(), []);
  assert.ok(performance.now() - at < 2500);
  assert.equal(lookup.aborted, true);
  assert.deepEqual(p.events(), []);
  h.session.get = ({ path }) => ({ data: path });
  await h.chat();
  const [open, register] = p.calls;
  assert.equal(open.by, register.by);
  assert.equal(open.by - register.action[2], 2000);
});

test("Stop and continuation spend the refreshed 500 ms together; timeout aborts and holds", async (t) => {
  let signal;
  const p = await peer(t, ({ event, answer }) => {
    if (event[0] === "prompt") answer(["delta", null, 0]);
    else if (event[0] === "stop") setTimeout(() => answer(["report", "report"]), 120);
    else return false;
    return true;
  });
  const h = await instance(p, {
    promptAsync(o) {
      signal = o.signal;
      return new Promise(() => {});
    },
  });
  await h.chat();
  await h.chat();
  const at = performance.now();
  await h.idle();
  assert.ok(performance.now() - at < 950);
  const stop = p.calls.find((c) => c.event[0] === "stop");
  assert.equal(stop.by - stop.action[2], 500);
  assert.equal(signal.aborted, true);
  assert.equal((await h.chat())[0].text, "report");
  await h.hooks.dispose();
});

test("waiting to store on dispose reserves time for ending the consumer", async (t) => {
  let signal;
  const stopping = barrier();
  const p = await peer(t, (call) => {
    if (call.event[0] !== "stop") return false;
    stopping.resolve(call);
    return true;
  });
  const h = await instance(p, {
    messages(o) {
      signal = o.signal;
      return new Promise(() => {});
    },
  });
  await h.chat();
  const idle = h.idle();
  const call = await stopping.read();
  const at = Date.now();
  const ending = h.hooks.dispose();
  call.answer(["report", "news"]);
  await Promise.all([idle, ending]);
  assert.equal(signal.aborted, true);
  assert.deepEqual(p.events().at(-1), ["endConsumer", generation]);
  assert.ok(Date.now() - at < 3300);
});

test("dispose drains an in-flight opening, never displays the answer or ends a session", async (t) => {
  const opening = barrier();
  const p = await peer(t, (call) => {
    if (call.event[0] !== "open") return false;
    opening.resolve(call);
    return true;
  });
  const h = await instance(p);
  const message = h.chat();
  const pending = await opening.read();
  const ending = h.hooks.dispose();
  pending.send("opened", generation);
  await ending;
  assert.deepEqual(await message, []);
  assert.deepEqual(p.events().at(-1), ["endConsumer", generation]);
});

test("a wake gets its own two seconds even with zero Stop wait, then aborts and holds", async (t) => {
  const aborted = barrier();
  const p = await peer(t, ({ event, answer }) => {
    if (event[0] === "register") answer(["register", true, null, null, 0]);
    else if (event[0] === "wait") answer(["text", "awake"], true);
    else return false;
    return true;
  });
  const h = await instance(p, {
    promptAsync({ signal }) {
      const at = performance.now();
      signal.addEventListener("abort", () => aborted.resolve(performance.now() - at), {
        once: true,
      });
      return new Promise(() => {});
    },
  });
  await h.chat();
  await h.idle();
  const elapsed = await aborted.read();
  assert.ok(elapsed >= 1900 && elapsed < 2500);
  assert.equal((await h.chat())[0].text, "awake");
  await h.hooks.dispose();
});
