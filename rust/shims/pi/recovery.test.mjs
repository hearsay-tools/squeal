// 032-385: Pi resolves at every event. Only a proven unsent first send is
// resolved and sent again; a history binding keeps lifecycle and delivery
// without an engine and arms no speculative wait.
import assert from "node:assert/strict";
import { test } from "node:test";
import { fixture, frame, generation, report } from "../client/fixture.mjs";
import { context, host } from "./host.mjs";

const epoch = `h${"7".repeat(32)}`;
const batch = { toolResults: [{ toolName: "write" }] };

// `respond` sees [tag, pin, action]; the daemon may change its incarnation.
async function daemon(t, respond = () => false) {
  let server = "a".repeat(32);
  const seen = [];
  const { facts } = await fixture(
    t,
    (socket, hook, _reply, body) => {
      const action = hook[4];
      const params = body[5];
      const pin = params.length === 3 ? params[1] : null;
      const send = (...f) => socket.end(frame([1, server, true, { hook: [1, ...f] }]));
      const event = action[0] === "prepare" ? action.at(-1) : action;
      seen.push([event[0], pin, server]);
      if (respond({ event, action, pin, send, socket })) return;
      if (event[0] === "wait" && pin === epoch) {
        assert.deepEqual(event, ["wait", 3540000]);
        return send("answer", generation, null, ["text", null]); // answered at once
      }
      switch (event[0]) {
        case "open":
          return send("opened", generation);
        case "verdict":
          return send("verdict", action[1], action[2]);
        case "endSession":
          return send("ended", 1);
        case "start":
        case "boundary":
          return send("answer", generation, report, ["text", `${event[0]} on ${pin}`]);
        case "run":
          return send("answer", generation, null, ["run", null, null]);
        case "endTurn":
          return send("answer", generation, null, ["silent"]);
        case "wait":
          return; // parked until cancelled
        case "cancel":
          return send("cancelled", action[1]);
        default:
          throw new Error(`unexpected ${event[0]}`);
      }
    },
    (socket, hello) => socket.write(frame(hello.with(3, server))),
  );
  return {
    facts,
    seen,
    replace(next) {
      server = next;
    },
  };
}

function pi(binding) {
  const phases = [];
  const api = host({
    resolve: async ({ phase }) => {
      phases.push(phase);
      return binding(phase);
    },
  });
  return { ...api, phases };
}

test("a replaced incarnation between resolve and send: one more resolve, same event and generation", async (t) => {
  const d = await daemon(t);
  const fresh = "e".repeat(32);
  // Resolutions still naming the old incarnation, then the current one.
  const answers = [];
  const p = pi(() => ({ ...d.facts, server: answers.shift() ?? fresh }));
  const ctx = context("one");
  answers.push(d.facts.server, d.facts.server);
  await p.start(ctx);
  assert.equal(p.messages.length, 1);
  d.replace(fresh);
  answers.push(d.facts.server); // the first resolve in this event is stale
  const before = p.phases.length;
  const result = await p.fire("turn_end", batch, ctx);
  assert.equal(result.entries[0].content, `boundary on ${d.facts.registration}`);
  assert.deepEqual(p.phases.slice(before), ["prepare", "prepare"]);
  assert.deepEqual(
    d.seen.filter(([e]) => e === "boundary"),
    [["boundary", d.facts.registration, fresh]],
  );
});

test("a sent call that loses its reply is not resent and no vote replays", async (t) => {
  let drop = true;
  const d = await daemon(t, ({ event, socket }) => {
    if (event[0] !== "boundary" || !drop) return false;
    drop = false;
    socket.destroy();
    return true;
  });
  const p = pi(() => d.facts);
  const ctx = context("one");
  await p.start(ctx);
  const before = p.phases.length;
  assert.equal(await p.fire("turn_end", batch, ctx), undefined);
  assert.equal(p.phases.length - before, 1);
  assert.equal(d.seen.filter(([e]) => e === "boundary").length, 1);
  assert.ok((await p.fire("turn_end", batch, ctx)).entries[0].content.startsWith("boundary"));
});

test("history binding: open and delivery without an engine, one prompt wait, no re-arm; a start parks again", async (t) => {
  const d = await daemon(t);
  let history = true;
  const p = pi(() => (history ? { ...d.facts, registration: null, history: epoch } : d.facts));
  const ctx = context("one", "rpc");
  await p.start(ctx);
  assert.equal(p.messages[0][0].content, `start on ${epoch}`);
  await p.fire("agent_settled", {}, ctx);
  for (let i = 0; i < 100 && !d.seen.some(([e]) => e === "wait"); i++)
    await new Promise((r) => setTimeout(r, 10));
  const resolved = p.phases.length;
  await new Promise((r) => setTimeout(r, 1200)); // past the first re-arm pause
  assert.equal(p.phases.length, resolved, "no re-arm: no resolve");
  assert.equal(d.seen.filter(([e]) => e === "wait").length, 1, "no re-arm: no wait");
  history = false; // squeal start
  await p.fire("before_agent_start", { systemPromptOptions: { sections: {} } }, ctx);
  await p.fire("agent_settled", {}, ctx);
  for (let i = 0; i < 100 && d.seen.filter(([e]) => e === "wait").length < 2; i++)
    await new Promise((r) => setTimeout(r, 10));
  await p.fire("session_shutdown", { reason: "quit" }, ctx);
  assert.deepEqual(
    d.seen.filter(([e]) => e !== "cancel").map(([e, pin]) => [e, pin]),
    [
      ["open", epoch],
      ["start", epoch],
      ["verdict", epoch],
      ["endTurn", epoch],
      ["wait", epoch],
      ["run", d.facts.registration],
      ["endTurn", d.facts.registration],
      ["wait", d.facts.registration],
      ["endSession", null],
    ],
  );
  assert.equal(p.phases.at(-1), "end");
});

test("end on a replaced incarnation resolves for end once and ends by generation", async (t) => {
  const d = await daemon(t);
  let server = d.facts.server;
  const p = pi((phase) => {
    const facts = { ...d.facts, server };
    if (phase === "end") server = "e".repeat(32);
    return facts;
  });
  const ctx = context("one");
  await p.start(ctx);
  d.replace("e".repeat(32));
  await p.fire("session_shutdown", { reason: "quit" }, ctx);
  assert.deepEqual(p.phases.slice(-2), ["end", "end"]);
  assert.deepEqual(d.seen.at(-1), ["endSession", null, "e".repeat(32)]);
});
