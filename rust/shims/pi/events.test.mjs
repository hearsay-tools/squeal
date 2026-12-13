import assert from "node:assert/strict";
import { test } from "node:test";
import { answer, fixture, generation } from "./host.mjs";

const message = (content) => ({ customType: "squeal", display: true, content });
const entry = (text) => ({ type: "custom_message", ...message(text) });
const batch = (...names) => ({ toolResults: names.map((toolName) => ({ toolName })) });

test("open once before start, queue header before voting, preserve mixed news and clear evidence", async () => {
  const order = [];
  const { start, fire, messages, calls } = fixture(
    ([tag]) => {
      if (tag === "start")
        return answer(["text", "header"], "included", (ok) => {
          order.push(["vote", ok]);
          return { kind: "miss" };
        });
      if (tag === "run") return answer(["run", "primer", "other news"], "cleared");
      return answer(["text", "delta"]);
    },
    { send: () => order.push("send") },
  );
  await Promise.all([start(), start()]);
  assert.deepEqual(order, ["send", ["vote", true]]);
  assert.deepEqual(messages, [[message("header"), { deliverAs: "nextTurn" }]]);
  const sections = {};
  assert.deepEqual(await fire("before_agent_start", { systemPromptOptions: { sections } }), {
    message: message("other news"),
  });
  assert.equal(sections.squeal, "primer");
  assert.deepEqual(await fire("turn_end", batch("read", "write", "grep")), {
    entries: [entry("delta")],
  });
  assert.equal(await fire("turn_end", batch()), undefined);
  assert.deepEqual(
    calls.map((c) => c.event),
    [["open", ["start", "startup"]], ["start", "startup"], ["run"], ["boundary", true, true]],
  );
  assert.deepEqual([calls[0].harness, calls[0].agent], ["pi", "main"]);
  assert.equal(calls[0].opts.by, calls[1].opts.by);
  assert.equal(calls[1].opts.by - calls[1].opts.startedMs, 2000);
  assert.equal(calls[1].opts.generation, generation);
  assert.deepEqual(
    calls.slice(1).map((c) => c.opts.handed),
    [null, generation, null],
  );
});

test("cap cached primer by UTF-16 units, signal actual insertion, ask only writers and bash", async () => {
  const primer = `${"x".repeat(7999)}📌`;
  const runs = [answer(["run", primer, null]), { kind: "miss" }, answer(["run", null, null])];
  const { start, fire, calls } = fixture(([tag, tool]) => {
    if (tag === "run") return runs.shift();
    if (tag === "before") return answer(["reason", tool === "write" ? "refused" : null]);
    return answer(["text", null]);
  });
  await start();
  for (const sections of [{}, {}, Object.freeze({})]) {
    assert.equal(
      await fire("before_agent_start", { systemPromptOptions: { sections } }),
      undefined,
    );
    if (!Object.isFrozen(sections)) assert.equal(sections.squeal, primer.slice(0, 8000));
    await fire("turn_end", batch("read", "grep", "find", "ls"));
  }
  await fire("turn_end", batch("custom"));
  for (const toolName of ["read", "custom", "edit", "write", "bash"]) {
    const result = await fire("tool_call", { toolName, input: { command: "cmd" } });
    assert.deepEqual(result, toolName === "write" ? { block: true, reason: "refused" } : undefined);
  }
  await fire("tool_call", { toolName: "bash", input: { command: 3 } });
  assert.deepEqual(
    calls.slice(2).map((c) => c.event),
    [
      ["run"],
      ["boundary", false, true],
      ["run"],
      ["boundary", false, true],
      ["run"],
      ["boundary", false, false],
      ["boundary", true, false],
      ["before", "edit", null, "/fixture/sub"],
      ["before", "write", null, "/fixture/sub"],
      ["before", "bash", "cmd", "/fixture/sub"],
      ["before", "bash", null, "/fixture/sub"],
    ],
  );
});

test("one continuation across steer, endTurn after continuation, abort and misses, not silent Stop", async () => {
  const replies = [answer(["report", "hold"]), answer(["report", null]), { kind: "miss" }];
  const { start, fire, calls } = fixture(([tag]) =>
    tag === "settle" ? replies.shift() : { kind: "miss" },
  );
  const settle = (outcome = "completed") => fire("agent_before_settle", { outcome });
  await start();
  await fire("before_agent_start");
  assert.deepEqual(await settle(), { continue: true, entries: [entry("hold")] });
  await fire("input");
  assert.equal(await settle(), undefined);
  await fire("agent_settled");
  for (const outcome of ["completed", "completed", "aborted", "error"]) {
    await fire("before_agent_start");
    assert.equal(await settle(outcome), undefined);
    await fire("agent_settled");
  }
  assert.deepEqual(
    calls.slice(2).map((c) => c.event),
    [
      ["run"],
      ["settle"],
      ["endTurn", false],
      ["run"],
      ["settle"],
      ["run"],
      ["settle"],
      ["endTurn", false],
      ["run"],
      ["endTurn", false],
      ["run"],
      ["endTurn", false],
    ],
  );
});
