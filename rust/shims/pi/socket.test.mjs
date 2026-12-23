import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { fixture, generation, report, wait } from "../client/fixture.mjs";
import { context, host } from "./host.mjs";

// Exercise the real baseline client. The daemon edge alone chooses the answers.
test("real socket: interleaved sessions, exact votes after host insert, no retry after lost verdict", {
  timeout: 5000,
}, async (t) => {
  const other = `g${"4".repeat(32)}`;
  const token = `r${"5".repeat(32)}`;
  const pending = [];
  const acknowledged = Promise.withResolvers();
  const order = [];
  const { facts, requests } = await fixture(t, (socket, [, , id, , action], reply) => {
    const pin = id === "a" ? generation : other;
    switch (action[0]) {
      case "open":
        return socket.end(reply("opened", pin));
      case "prepare": {
        pending.push(() =>
          socket.end(reply("answer", pin, id === "a" ? report : token, ["text", id])),
        );
        if (pending.length === 2) for (const release of pending.reverse()) release();
        return;
      }
      case "verdict":
        order.push(`vote ${id}`);
        if (order.length === 4) acknowledged.resolve();
        return id === "a" ? socket.end() : socket.end(reply(...action));
      case "endSession":
        return socket.end(reply("ended", 1));
      default:
        assert.fail("unexpected action");
    }
  });
  const pi = host({
    resolve: () => facts,
    send: ({ content }) => {
      order.push(`send ${content}`);
      if (content === "b") throw Error("not inserted");
    },
  });
  await Promise.all([pi.start(context("a"), "fork"), pi.start(context("b"), "new")]);
  await acknowledged.promise;
  await pi.fire("session_shutdown", { reason: "quit" }, context("a"));
  for (const [id, pin, r, reason, accepted] of [
    ["a", generation, report, "fork", true],
    ["b", other, token, "new", false],
  ]) {
    assert.deepEqual(
      order.filter((s) => s.endsWith(id)),
      [`send ${id}`, `vote ${id}`],
    );
    const calls = requests.filter((p) => p[6].at(-1)[2] === id);
    assert.deepEqual(
      calls.map((p) => p[0]),
      id === "a" ? [19, 9, 9, 10] : [19, 9, 9],
    );
    assert.equal(calls[0][5], calls[1][5]);
    const actions = calls.map((p) => p[6].at(-1)[4]);
    assert.deepEqual(actions[0], ["open", [42], ["start", reason]]);
    assert.deepEqual(actions[1], [
      "prepare",
      pin,
      calls[1][5] - 2000,
      [42],
      "squeal",
      null,
      ["start", reason],
    ]);
    assert.deepEqual(actions[2], ["verdict", r, accepted]);
    if (id === "a") assert.deepEqual(actions[3], ["endSession", pin]);
  }
});

test("real socket: disposing A cancels only A's pending wait while B can still wake", {
  timeout: 5000,
}, async (t) => {
  const parked = Promise.withResolvers();
  const cancelled = Promise.withResolvers();
  const voted = Promise.withResolvers();
  const { facts } = await fixture(t, (socket, [, , id, , action], reply) => {
    if (action[0] === "open") return socket.end(reply("opened", generation));
    if (action[0] === "cancel") {
      cancelled.resolve([id, action]);
      return socket.end(reply("cancelled", wait));
    }
    if (action[0] === "verdict") {
      voted.resolve([id, action]);
      return socket.end(reply(...action));
    }
    const event = action[6];
    if (event[0] === "endTurn") return socket.end(reply("answer", generation, null, ["silent"]));
    if (event[0] === "start") return socket.end(reply("answer", generation, null, ["text", null]));
    if (id === "a") {
      socket.end(reply("pending", wait, 1000));
      return socket.once("close", parked.resolve);
    }
    void cancelled.promise.then(() =>
      socket.end(reply("answer", generation, report, ["text", "B"])),
    );
  });
  const a = host({ resolve: () => facts });
  const b = host({ resolve: () => facts });
  const first = context("a", "rpc");
  const second = context("b", "rpc");
  await Promise.all([a.start(first), b.start(second)]);
  await Promise.all([a.fire("agent_settled", {}, first), b.fire("agent_settled", {}, second)]);
  await parked.promise;
  await a.fire("session_shutdown", { reason: "reload" }, first);
  assert.deepEqual(await cancelled.promise, ["a", ["cancel", wait]]);
  assert.deepEqual(await voted.promise, ["b", ["verdict", report, true]]);
  assert.deepEqual(a.messages, []);
  assert.equal(b.messages[0][0].content, "B");
});

test("idle wake, rearm pause and shutdown let Node exit", () => {
  for (const mode of ["waiting", "pause", "quit"]) {
    const child = spawnSync(
      process.execPath,
      [
        "--input-type=module",
        "--eval",
        `
      import { fixture, answer, context } from "./host.mjs";
      const pi=fixture(([tag])=>tag === "wait" && process.argv[1] !== "pause"
        ? new Promise(()=>{}) : answer(["text",null]));
      const ctx=context("s","rpc");
      await pi.start(ctx);
      await pi.fire("agent_settled",{},ctx);
      await new Promise(resolve=>setImmediate(resolve));
      if(process.argv[1] === "quit") await pi.fire("session_shutdown",{reason:"quit"},ctx);
      console.log(pi.calls.map(c=>c.event[0]).join(","));
    `,
        mode,
      ],
      {
        cwd: fileURLToPath(new URL(".", import.meta.url)),
        env: {},
        timeout: 3000,
        encoding: "utf8",
      },
    );
    assert.equal(child.status, 0, child.error?.message ?? child.stderr);
    assert.equal(
      child.stdout.trim(),
      `open,start,endTurn,wait${mode === "quit" ? ",endSession" : ""}`,
    );
  }
});
