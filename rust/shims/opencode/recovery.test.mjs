// 032-385: an OpenCode instance re-resolves its binding at safe boundaries.
// Wire-independent: the binding kind (engine or history) is opaque here, the
// synthetic daemon only changes its server pin or refuses a stale binding.
import assert from "node:assert/strict";
import { test } from "node:test";
import { fixture, frame, generation, report } from "../client/fixture.mjs";
import { squealPlugin } from "./index.mjs";

const other = `g${"4".repeat(32)}`;
const pins = (n) => n.repeat(32);

// One clone and endpoint. `replace` is a new daemon incarnation (server pin);
// `rebind` is a new binding on the same incarnation (stop, start, history).
async function daemon(t, respond) {
  let server = pins("a");
  const calls = [];
  const greet = (socket, hello) => socket.write(frame(hello.with(3, server)));
  const { facts } = await fixture(
    t,
    (socket, hook, _reply, body) => {
      const action = hook[4];
      const event = action[0] === "prepare" ? action.at(-1) : action;
      const reply = (...f) => socket.end(frame([1, server, true, { hook: [1, ...f] }]));
      const call = {
        server,
        pin: body[5].length === 3 ? body[5][1] : undefined,
        agent: hook[3],
        action,
        event,
        reply,
        answer: (value, held = false, pin = generation) =>
          reply("answer", pin, held ? report : null, value),
        refuse: (code) => socket.end(frame([1, server, false, code])),
        socket,
      };
      calls.push(call);
      if (respond?.(call) === true) return;
      switch (event[0]) {
        case "open":
          return reply("opened", generation);
        case "register":
          return call.answer(["register", true, "header", null, null]);
        case "prompt":
        case "after":
          return call.answer(["delta", null, null]);
        case "verdict":
          return reply("verdict", action[1], action[2]);
        case "stop":
          return call.answer(["report", null]);
        case "wait":
          return; // held open until the instance cancels it
        case "endConsumer":
        case "endSession":
          return reply("ended", 1);
        case "cancel":
          return reply("cancelled", action[1]);
        default:
          throw new Error(`unexpected ${event[0]}`);
      }
    },
    greet,
  );
  let binding = { ...facts };
  return {
    facts,
    calls,
    events: () => calls.map((c) => c.event[0]),
    binding: () => binding,
    replace(next, registration = binding.registration) {
      server = next;
      binding = { ...binding, server: next, registration };
    },
    rebind(registration) {
      binding = { ...binding, registration, history: undefined };
    },
    stopped(history) {
      binding = { ...binding, registration: null, history };
    },
  };
}

async function load(d, { binding = d.binding(), resolve, session } = {}) {
  const phases = [];
  const resolver =
    resolve ??
    (async ({ phase, by }) => {
      assert.ok(Number.isSafeInteger(by) && by > Date.now());
      phases.push(phase);
      return d.binding();
    });
  const directory = "/fixture";
  const hooks = await squealPlugin({
    directory,
    worktree: directory,
    bin: "/pkg/bin",
    path: "/usr/bin",
    binding,
    resolve: resolver,
  })({
    directory,
    worktree: directory,
    client: { session: session ?? { get: async ({ path: { id } }) => ({ data: { id } }) } },
  });
  const chat = async (sessionID = "root") => {
    const parts = [];
    await hooks["chat.message"]({ sessionID }, { message: { id: "msg", sessionID }, parts });
    return parts.map((p) => p.text);
  };
  const after = async (sessionID = "root") => {
    const output = { output: "ok" };
    await hooks["tool.execute.after"]({ sessionID, tool: "write" }, output);
    return output.output;
  };
  return { hooks, chat, after, phases };
}

test("a load without a binding is not a permanent empty plugin", async (t) => {
  const d = await daemon(t);
  let available = false;
  const phases = [];
  const h = await load(d, {
    binding: null,
    resolve: async ({ phase }) => {
      phases.push(phase);
      return available ? d.binding() : null;
    },
  });
  const env = {};
  await h.hooks["shell.env"]({ sessionID: "root" }, { env });
  assert.equal(env.PATH, "/pkg/bin:/usr/bin");
  assert.deepEqual(phases, [], "shell.env never resolves");
  assert.deepEqual(await h.chat(), []);
  available = true;
  assert.deepEqual(await h.chat(), ["header"]);
  assert.deepEqual(phases, ["prepare", "prepare"]);
  assert.deepEqual(d.events(), ["open", "register"]);
});

test("each message resolves first: a stop or start is seen by the first prompt, same generation", async (t) => {
  const d = await daemon(t, (call) => {
    if (call.event[0] !== "prompt") return false;
    call.answer(["delta", `on ${call.pin}`, null], true);
    return true;
  });
  const h = await load(d);
  assert.deepEqual(await h.chat(), ["header"]);
  d.rebind(pins("c")); // e.g. the owner now serves history, or a start registered
  assert.deepEqual(await h.chat(), [`on ${pins("c")}`]);
  assert.deepEqual(h.phases, ["prepare", "prepare"]);
  const prompts = d.calls.filter((c) => c.event[0] === "prompt");
  assert.deepEqual(
    prompts.map((c) => [c.pin, c.action[1]]),
    [[pins("c"), generation]],
  );
  assert.deepEqual(d.events(), ["open", "register", "prompt", "verdict"]);
});

test("a refused pin is not resent in that event; the next boundary resolves, no new open", async (t) => {
  let refuse = true;
  const d = await daemon(t, (call) => {
    if (call.event[0] !== "after" || !refuse) return false;
    refuse = false;
    call.refuse(3); // NotRegistered: the cached engine was retired
    return true;
  });
  const h = await load(d);
  assert.deepEqual(await h.chat(), ["header"]);
  const resolved = h.phases.length;
  d.rebind(pins("c"));
  assert.equal(await h.after(), "ok");
  assert.equal(h.phases.length, resolved, "no resolve or resend inside the refused event");
  assert.equal(await h.after(), "ok");
  assert.equal(h.phases.length, resolved + 1);
  const afters = d.calls.filter((c) => c.event[0] === "after");
  assert.deepEqual(
    afters.map((c) => [c.pin, c.action[1]]),
    [
      [pins("b"), generation],
      [pins("c"), generation],
    ],
  );
  assert.equal(d.events().filter((e) => e === "open").length, 1);
});

test("a replaced incarnation is a proven unsent call: one resolve, same event, same generation", async (t) => {
  const d = await daemon(t, (call) => {
    if (call.event[0] !== "after") return false;
    call.answer(["delta", `from ${call.server}`, null]);
    return true;
  });
  const h = await load(d);
  assert.deepEqual(await h.chat(), ["header"]);
  const resolved = h.phases.length;
  d.replace(pins("e"), pins("f"));
  assert.equal(await h.after(), `ok\n\nfrom ${pins("e")}`);
  assert.equal(h.phases.length, resolved + 1);
  const afters = d.calls.filter((c) => c.event[0] === "after");
  assert.deepEqual(
    afters.map((c) => [c.server, c.pin, c.action[1]]),
    [[pins("e"), pins("f"), generation]],
  );
});

test("a sent request that loses its reply is never resent, and no vote replays", async (t) => {
  let drop = true;
  const d = await daemon(t, (call) => {
    if (call.event[0] === "after" && drop) {
      drop = false;
      call.socket.destroy();
      return true;
    }
    return false;
  });
  const h = await load(d);
  await h.chat();
  const resolved = h.phases.length;
  assert.equal(await h.after(), "ok");
  assert.equal(h.phases.length, resolved);
  assert.equal(d.events().filter((e) => e === "after").length, 1);
  assert.equal(await h.after(), "ok");
  assert.equal(d.events().filter((e) => e === "after").length, 2);
});

test("a conflicting generation stays refused: no takeover, no reopen", async (t) => {
  const d = await daemon(t, (call) => {
    if (call.event[0] !== "prompt") return false;
    call.refuse(4); // Conflict: another instance owns this consumer now
    return true;
  });
  const h = await load(d);
  assert.deepEqual(await h.chat(), ["header"]);
  for (let i = 0; i < 3; i++) assert.deepEqual(await h.chat(), []);
  assert.deepEqual(
    d.calls.filter((c) => c.event[0] === "prompt").map((c) => c.action[1]),
    [generation, generation, generation],
  );
  assert.equal(d.events().filter((e) => e === "open").length, 1);
  await h.hooks.dispose();
  assert.deepEqual(d.events().at(-1), "endConsumer");
  assert.equal(d.calls.at(-1).action[1], generation);
});

test("resolving into another root or clone is ignored", async (t) => {
  const d = await daemon(t);
  const elsewhere = await daemon(t);
  let target = d;
  const h = await load(d, { resolve: async () => target.binding() });
  assert.deepEqual(await h.chat(), ["header"]);
  target = elsewhere;
  assert.deepEqual(await h.chat(), []);
  target = { binding: () => ({ ...d.binding(), root: "/other" }) };
  assert.deepEqual(await h.chat(), []);
  assert.deepEqual(elsewhere.events(), []);
  assert.deepEqual(d.events(), ["open", "register"]);
});

test("dispose and deletion after replacement end the opened generation, resolved for end", async (t) => {
  const d = await daemon(t);
  const h = await load(d);
  await h.hooks.event({
    event: { type: "session.created", properties: { info: { id: "child", parentID: "root" } } },
  });
  await h.chat();
  await h.chat("child");
  d.replace(pins("e"), pins("f"));
  const before = h.phases.length;
  await h.hooks.event({
    event: { type: "session.deleted", properties: { info: { id: "child", parentID: "root" } } },
  });
  await h.hooks.dispose();
  const ends = d.calls.filter((c) => c.event[0].startsWith("end"));
  assert.deepEqual(
    ends.map((c) => [c.server, c.agent, c.event[0], c.action[1]]),
    [
      [pins("e"), "child", "endConsumer", generation],
      [pins("e"), "main", "endConsumer", generation],
    ],
  );
  assert.ok(h.phases.slice(before).every((p) => p === "end"));
  assert.ok(h.phases.length > before);
});

test("deleting a session with no opened generation ends nothing", async (t) => {
  const d = await daemon(t, (call) => {
    if (call.event[0] !== "open") return false;
    call.refuse(1);
    return true;
  });
  const h = await load(d);
  assert.deepEqual(await h.chat(), []);
  await h.hooks.event({
    event: { type: "session.deleted", properties: { info: { id: "root" } } },
  });
  await h.hooks.dispose();
  assert.deepEqual(d.events(), ["open"]);
});

test("an unavailable resolve keeps the cached binding for non-message events", async (t) => {
  const d = await daemon(t);
  let available = true;
  const h = await load(d, { resolve: async () => (available ? d.binding() : null) });
  assert.deepEqual(await h.chat(), ["header"]);
  available = false;
  assert.equal(await h.after(), "ok");
  assert.deepEqual(d.events(), ["open", "register", "after"]);
  // A message must not deliver on a binding its owner could not confirm.
  assert.deepEqual(await h.chat(), []);
  assert.deepEqual(d.events(), ["open", "register", "after"]);
  void other;
});

test("history binding: pinned open, no engine, one prompt wait, no re-arm; a start parks again; end by generation", async (t) => {
  const epoch = `h${"7".repeat(32)}`;
  const d = await daemon(t, (call) => {
    if (call.event[0] === "wait" && call.pin === epoch) {
      assert.deepEqual(call.event, ["wait", 3540000]); // the original value
      call.answer(["text", null]); // the owner answers a history wait at once
      return true;
    }
    if (call.event[0] !== "register") return false;
    call.answer(["register", true, "stopped", null, null], true);
    return true;
  });
  d.stopped(epoch);
  const h = await load(d);
  const idle = () =>
    h.hooks.event({ event: { type: "session.idle", properties: { sessionID: "root" } } });
  assert.deepEqual(await h.chat(), ["stopped"]);
  await idle();
  await new Promise((r) => setTimeout(r, 1200)); // past the first re-arm pause
  assert.deepEqual(d.events(), ["open", "register", "verdict", "stop", "wait"]);
  d.rebind(pins("c")); // squeal start registered an engine
  assert.deepEqual(await h.chat(), []);
  await idle();
  for (let i = 0; i < 100 && d.events().filter((e) => e === "wait").length < 2; i++)
    await new Promise((r) => setTimeout(r, 10));
  await h.hooks.dispose();
  assert.deepEqual(
    d.calls.map((c) => [c.event[0], c.pin, c.action[1]?.[0] === "g" ? c.action[1] : null]),
    [
      ["open", epoch, null],
      ["register", epoch, generation],
      ["verdict", epoch, null],
      ["stop", epoch, generation],
      ["wait", epoch, generation],
      ["prompt", pins("c"), generation],
      ["stop", pins("c"), generation],
      ["wait", pins("c"), generation],
      ["cancel", pins("c"), null],
      ["endConsumer", undefined, generation],
    ].filter(([e]) => e !== "cancel" || d.events().includes("cancel")),
  );
});

// Stop news the SDK refused is the plugin's own held copy (as stable's
// `turns.ts` holds it): accepted from the daemon, so never asked again.
async function refusedAtIdle(t, resolve) {
  const d = await daemon(t, (call) => {
    if (call.event[0] !== "stop") return false;
    call.answer(["report", "held news"], true);
    return true;
  });
  const refused = [];
  const session = {
    get: async ({ path: { id } }) => ({ data: { id } }),
    messages: async () => ({ data: [] }),
    promptAsync: async ({ body }) => {
      refused.push(body.parts[0].text);
      return { error: { name: "refused" } };
    },
  };
  const h = await load(d, { session, ...(resolve ? { resolve: resolve(d) } : {}) });
  assert.deepEqual(await h.chat(), ["header"]);
  await h.hooks.event({ event: { type: "session.idle", properties: { sessionID: "root" } } });
  assert.deepEqual(refused, ["held news"]);
  const votes = d.calls.filter((c) => c.event[0] === "verdict").map((c) => c.action[2]);
  assert.deepEqual(votes, [true], "the plugin took the report before the SDK refused");
  return { d, h };
}

test("held stop news survives a re-resolution on the next chat, same generation, told once", async (t) => {
  const { d, h } = await refusedAtIdle(t);
  d.rebind(pins("c")); // the next chat resolves a new binding for the same consumer
  assert.deepEqual(await h.chat(), ["held news"]);
  const prompt = d.calls.find((c) => c.event[0] === "prompt");
  assert.deepEqual([prompt.pin, prompt.action[1]], [pins("c"), generation]);
  assert.deepEqual(await h.chat(), [], "told once");
  assert.equal(d.events().filter((e) => e === "stop").length, 1, "never asked again");
});

// Control (parent, 2026-12-21): an unresolved chat cannot tell a true
// unavailability from another root or clone, and confirms no generation, so
// it neither delivers nor consumes the held item. The next confirmed
// same-generation boundary delivers it once, with no vote or resend.
test("an unresolved chat keeps the held item; the next confirmed boundary tells it once", async (t) => {
  let available = true;
  const { d, h } = await refusedAtIdle(t, (d) => async () => (available ? d.binding() : null));
  const settled = d.events().length;
  available = false;
  assert.deepEqual(await h.chat(), [], "nothing told on an unconfirmed binding");
  assert.deepEqual(d.events().slice(settled), [], "no daemon call on an unconfirmed binding");
  available = true;
  assert.deepEqual(await h.chat(), ["held news"], "told at the confirmed boundary");
  const prompt = d.calls.find((c) => c.event[0] === "prompt");
  assert.deepEqual([prompt.pin, prompt.action[1]], [d.binding().registration, generation]);
  assert.deepEqual(await h.chat(), [], "told once");
  const events = d.events();
  assert.equal(events.filter((e) => e === "stop").length, 1, "the stop is never resent");
  const votes = d.calls.filter((c) => c.event[0] === "verdict").map((c) => c.action[1]);
  assert.equal(new Set(votes).size, votes.length, "no report is voted twice");
});
