import assert from "node:assert/strict";
import { test } from "node:test";
import { generation, report } from "../client/fixture.mjs";
import { barrier, instance, peer } from "./fixture.mjs";

const news = "SQUEAL · failure";
const echo = { id: "prt_1", type: "text", text: news };

async function stopping(t, host) {
  const stop = barrier();
  const p = await peer(t, (call) => {
    if (call.event[0] === "stop") stop.resolve(call);
    else if (call.event[0] === "after") call.answer(["delta", "next", null]);
    else return false;
    return true;
  });
  const h = await instance(p, host);
  await h.chat();
  const idling = h.idle();
  const { answer } = await stop.read();
  return {
    p,
    h,
    finish: () => {
      answer(["report", news], true);
      return idling;
    },
  };
}

test("child idle ends only its consumer, resumes with open; deletion ends the session once", async (t) => {
  const p = await peer(t);
  const h = await instance(p);
  await h.event("created", "child", { info: { id: "child", parentID: "root" } });
  await h.chat();
  await h.chat("child");
  await h.idle("child");
  await h.chat("child");
  await h.chat();
  await h.event("deleted", "root", { info: { id: "root" } });
  await h.hooks.dispose();
  assert.deepEqual(
    p.calls.map((c) => [c.agent, c.event[0]]),
    [
      ["main", "open"],
      ["main", "register"],
      ["child", "open"],
      ["child", "register"],
      ["child", "endConsumer"],
      ["child", "open"],
      ["child", "register"],
      ["main", "prompt"],
      ["main", "endSession"],
    ],
  );
});

for (const overtaking of ["message", "abort"]) {
  test(`${overtaking} overtakes Stop: no continuation, accepted news precedes the next root delta once`, async (t) => {
    const prompts = [];
    const { p, h, finish } = await stopping(t, { promptAsync: (o) => prompts.push(o) });
    if (overtaking === "message") await h.chat();
    else await h.abort();
    await finish();
    assert.deepEqual(prompts, []);
    assert.deepEqual(p.events().at(-1), ["verdict", report, true]);
    await h.event("created", "child", { info: { id: "child", parentID: "root" } });
    assert.equal(await h.after("child"), "ok\n\nnext");
    if (overtaking === "message") assert.equal(await h.after(), `ok\n\n${news}\n\nnext`);
    else assert.equal((await h.chat())[0].text, news);
    assert.equal(await h.after(), "ok\n\nnext");
    await h.hooks.dispose();
  });
}

test("refusal followed by a late echo removes held news; aborted continued turn ends once", async (t) => {
  const prompts = [];
  const { p, h, finish } = await stopping(t, {
    promptAsync: (o) => {
      prompts.push(o);
      return { error: "refused" };
    },
  });
  await finish();
  assert.deepEqual(prompts[0].body, { parts: [{ type: "text", text: news }] });
  assert.equal(prompts[0].signal.aborted, true);
  assert.deepEqual(await h.chat("root", [echo]), [echo]);
  await h.abort();
  await h.idle();
  await h.idle();
  await h.hooks.dispose();
  assert.deepEqual(
    p.events().filter(([tag]) => tag === "endTurn"),
    [["endTurn", true]],
  );
  assert.equal(p.events().filter(([tag]) => tag === "stop").length, 1);
});

test("dispose drains Stop, stores after the assistant reply, ignores synthetic re-entry, then ends one pin", async (t) => {
  const stored = [];
  const reads = [];
  const { p, h, finish } = await stopping(t, {
    messages(o) {
      reads.push(o);
      return { data: [{ info: { role: "assistant", parentID: "msg" } }] };
    },
    async prompt(o) {
      stored.push(o);
      await fresh.chat("root", o.body.parts);
      return {};
    },
  });
  const fresh = await instance(p);
  const disposed = h.hooks.dispose();
  await finish();
  await disposed;
  await h.hooks.dispose();
  await h.chat();
  assert.deepEqual(reads[0].query, { limit: 1 });
  assert.deepEqual(stored[0].body, {
    noReply: true,
    parts: [{ type: "text", text: news, synthetic: true }],
  });
  assert.deepEqual(p.events().slice(2), [
    ["stop", false, false],
    ["verdict", report, true],
    ["endConsumer", generation],
  ]);
});

for (const race of ["abort", "message", "newer", "failed"]) {
  test(`dispose refuses a stale store: ${race}`, async (t) => {
    const stored = [];
    const { p, h, finish } = await stopping(t, {
      messages() {
        if (race === "failed") throw new Error("offline");
        return { data: [{ info: { id: race === "newer" ? "next" : "msg" } }] };
      },
      prompt: (o) => stored.push(o),
    });
    const fresh = await instance(p, { get: async () => ({ error: "offline" }) });
    const disposed = h.hooks.dispose();
    if (race === "abort") await fresh.abort();
    if (race === "message") await fresh.chat();
    await finish();
    await disposed;
    assert.deepEqual(stored, []);
    assert.deepEqual(p.events().at(-1), ["endConsumer", generation]);
  });
}
