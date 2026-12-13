import assert from "node:assert/strict";
import { test } from "node:test";
import { setImmediate } from "node:timers/promises";
import { answer, context, fixture, generation } from "./host.mjs";

const rpc = context("one", "rpc");
const waitMs = 3540000;
const waits = (calls) => calls.filter(({ event }) => event[0] === "wait");
const idle = async (pi, ctx = rpc) => {
  await pi.start(ctx);
  await pi.fire("agent_settled", {}, ctx);
  await setImmediate();
};

test("three re-arms, one second apart; never after expiry or cancelled pause", async (t) => {
  t.mock.timers.enable({ apis: ["setTimeout", "Date"] });
  for (const scenario of ["early", "expired", "cancel"]) {
    const pi = fixture(([tag]) => {
      if (tag === "wait" && scenario === "expired") t.mock.timers.tick(waitMs);
      return answer(["text", null]);
    });
    await idle(pi);
    assert.deepEqual(
      waits(pi.calls).map((c) => c.event),
      [["wait", waitMs]],
    );
    if (scenario === "cancel") await pi.fire("input", {}, rpc);
    for (let i = 0; i < 5; ++i) {
      t.mock.timers.tick(999);
      await setImmediate();
      assert.equal(waits(pi.calls).length, scenario === "early" ? Math.min(i + 1, 4) : 1);
      t.mock.timers.tick(1);
      await setImmediate();
    }
    assert.deepEqual(pi.messages, []);
  }
});

test("a miss rearms; wake hands followUp to the host before voting", async (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  const order = [];
  let first = true;
  const pi = fixture(
    ([tag]) => {
      if (tag !== "wait") return answer(["text", null]);
      if (first) {
        first = false;
        return { kind: "miss" };
      }
      return answer(["text", "wake"], null, (ok) => order.push(ok));
    },
    { send: () => order.push("send") },
  );
  await idle(pi, context("one", "tui"));
  t.mock.timers.tick(1000);
  await setImmediate();
  assert.deepEqual(order, ["send", true]);
  assert.deepEqual(pi.messages, [
    [
      { customType: "squeal", display: true, content: "wake" },
      { deliverAs: "followUp", triggerTurn: true },
    ],
  ]);
});

test("input, run and shutdown abort the wait before any new work, no stale wake or vote", async () => {
  for (const name of ["input", "before_agent_start", "session_shutdown"]) {
    const pending = Promise.withResolvers();
    const order = [];
    const pi = fixture(
      ([tag], { signal }) => {
        if (tag !== "wait") return answer(["text", null]);
        signal.addEventListener("abort", () => order.push("abort"));
        return pending.promise;
      },
      {
        resolve: ({ phase }) => {
          order.push(phase);
          return { root: "/fixture", clone: "scratch" };
        },
      },
    );
    await idle(pi);
    order.length = 0;
    await pi.fire(name, { reason: "quit" }, rpc);
    pending.resolve(answer(["text", "late"], null, (ok) => order.push(ok)));
    await setImmediate();
    assert.deepEqual(
      order,
      name === "input" ? ["abort"] : ["abort", name === "session_shutdown" ? "end" : "prepare"],
    );
    assert.deepEqual(pi.messages, []);
    if (name === "session_shutdown") {
      await pi.start(rpc);
      await pi.fire("agent_settled", {}, rpc);
      assert.deepEqual(pi.calls.at(-1).event, ["endSession"]);
      assert.equal(pi.calls.at(-1).opts.generation, generation);
    }
  }
});

test("a context invalidated during a wait cannot wake the replacement session", async () => {
  const wake = Promise.withResolvers();
  const votes = [];
  const ctx = context("one", "tui");
  const pi = fixture(([tag]) => (tag === "wait" ? wake.promise : answer(["text", null])));
  await idle(pi, ctx);
  ctx.sessionManager.getSessionId = () => "other";
  wake.resolve(answer(["text", "old session"], null, (ok) => votes.push(ok)));
  await setImmediate();
  assert.deepEqual(pi.messages, []);
  assert.deepEqual(votes, [false]);
});

test("input overtaking endTurn prevents arming; json and print never arm", async () => {
  for (const mode of ["rpc", "json", "print"]) {
    const ctx = context("s", mode);
    const pending = Promise.withResolvers();
    const pi = fixture(([tag]) => (tag === "endTurn" ? pending.promise : answer(["text", null])));
    await pi.start(ctx);
    const settling = pi.fire("agent_settled", {}, ctx);
    await setImmediate();
    if (mode === "rpc") await pi.fire("input", {}, ctx);
    pending.resolve(answer(["silent"]));
    await settling;
    await setImmediate();
    assert.deepEqual(waits(pi.calls), []);
  }
});
