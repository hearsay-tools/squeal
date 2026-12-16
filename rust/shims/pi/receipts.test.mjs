import assert from "node:assert/strict";
import { test } from "node:test";
import { setImmediate } from "node:timers/promises";
import { answer, context, fixture, generation } from "./host.mjs";

const prompt = (pi, ctx, sections = {}) =>
  pi.fire("before_agent_start", { systemPromptOptions: { sections } }, ctx);
const batch = { toolResults: [{ toolName: "read" }] };

test("a stalled clear gates this session only, keeps handed across mixed news, reload starts fresh", async (t) => {
  t.mock.timers.enable({ apis: ["setTimeout", "Date"] });
  const votes = [];
  const stalled = new Promise(() => {});
  const prepare = ([tag], { handed }, session) => {
    if (tag === "start" && session === "one")
      return answer(["text", "header"], "included", (ok) => {
        votes.push(ok);
        return stalled;
      });
    if (tag === "run")
      return answer(
        ["run", session, handed ? "news" : "header\n\nnews"],
        handed ? null : "included",
        () => {
          throw Error("lost");
        },
      );
    return answer(["text", null]);
  };
  const pi = fixture(prepare);
  const two = context("two");
  await Promise.all([pi.start(), pi.start(two)]);
  const first = {};
  const second = {};
  const delayed = prompt(pi, context(), first);
  const immediate = await prompt(pi, two, second);
  assert.equal(immediate.message.content, "header\n\nnews");
  assert.equal(second.squeal, "two");
  t.mock.timers.tick(999);
  await setImmediate();
  assert.deepEqual(first, {});
  t.mock.timers.tick(1);
  assert.equal((await delayed).message.content, "news");
  assert.equal(first.squeal, "one");
  await pi.fire("turn_end", batch);
  await pi.fire("turn_end", batch, two);
  assert.deepEqual(
    pi.calls.filter((c) => c.event[0] === "boundary").map((c) => c.opts.handed),
    [generation, generation],
  );
  assert.deepEqual(votes, [true]);
  const count = pi.calls.length;
  await pi.fire("session_shutdown", { reason: "reload" });
  await prompt(pi, two);
  assert.equal(pi.calls.length, count);
  const next = fixture(prepare);
  await next.start(two, "reload");
  assert.equal((await prompt(next, two)).message.content, "header\n\nnews");
});

test("failed host insert rejects; a receipt or matching text alone never marks a header", async () => {
  const votes = [];
  const record = (ok) => votes.push(ok);
  const pi = fixture(
    ([tag]) =>
      tag === "start"
        ? answer(["text", "header"], "included", record)
        : answer(["run", null, "header"], null, record),
    {
      send: () => {
        throw Error("host refused");
      },
    },
  );
  await pi.start();
  await prompt(pi);
  await prompt(pi);
  assert.deepEqual(
    pi.calls.slice(1).map((c) => c.opts.handed),
    [null, null, null],
  );
  assert.deepEqual(votes, [false, true, true]);
  assert.deepEqual(pi.messages, []);
});

test("a resolver consumes the same deadline as open and prepare; no late handoff", async (t) => {
  t.mock.timers.enable({ apis: ["setTimeout", "Date"] });
  const result = Promise.withResolvers();
  const votes = [];
  const phases = [];
  const pi = fixture(() => result.promise, {
    resolve: ({ phase, session, cwd, by }) => {
      phases.push({ phase, session, cwd, by });
      t.mock.timers.tick(700);
      return { root: "/fixture", clone: "test" };
    },
  });
  const start = pi.start();
  await setImmediate();
  assert.deepEqual(
    phases,
    ["open", "prepare"].map((phase) => ({ phase, session: "one", cwd: "/fixture/sub", by: 2000 })),
  );
  t.mock.timers.tick(600);
  await start;
  assert.equal(pi.calls.at(-1).opts.signal.aborted, true);
  result.resolve(answer(["text", "late"], "included", (ok) => votes.push(ok)));
  await setImmediate();
  assert.deepEqual(pi.messages, []);
  assert.deepEqual(votes, []);
});

test("stale context, resolver failure or changed root cannot retarget an event or session end", async () => {
  let root = "/fixture";
  const stale = {
    get cwd() {
      throw Error("stale");
    },
    sessionManager: context().sessionManager,
  };
  const pi = fixture(() => answer(["text", null]), { resolve: () => ({ root, clone: "scratch" }) });
  await pi.start(stale);
  await prompt(pi);
  assert.equal(pi.calls.length, 0);
  await pi.start();
  const moved = { ...context(), cwd: "/fixture/another" };
  await pi.fire("turn_end", batch, moved);
  root = "/other";
  await pi.fire("turn_end", batch, moved);
  await pi.fire("session_shutdown", { reason: "quit" }, moved);
  assert.equal(pi.calls.length, 3);
  const failed = fixture(() => {}, {
    resolve: () => {
      throw Error("unavailable");
    },
  });
  await failed.start();
  await failed.fire("session_shutdown", { reason: "quit" });
  assert.deepEqual(failed.calls, []);
});

test("unknown generation cannot end a session; a later validated answer supplies the first pin", async () => {
  for (const late of [false, true]) {
    const pi = fixture(() => answer(["run", null, "late"], "included", () => {}), {
      resolve: ({ phase }) => (phase === "open" ? null : { root: "/fixture", clone: "scratch" }),
    });
    await pi.start();
    if (late) await prompt(pi);
    await pi.fire("session_shutdown", { reason: "quit" });
    assert.deepEqual(
      pi.calls.map((c) => [c.event, c.opts.generation]),
      late
        ? [
            [["run"], null],
            [["endSession"], generation],
          ]
        : [],
    );
  }
});

test("shutdown aborts unaccepted callbacks and bounds independent cleanup to 3 s", async (t) => {
  t.mock.timers.enable({ apis: ["setTimeout", "Date"] });
  const stalled = Promise.withResolvers();
  const phases = [];
  const votes = [];
  const pi = fixture(([tag]) => (tag === "run" ? stalled.promise : answer(["text", null])), {
    resolve: ({ phase, by, signal }) => {
      phases.push({ phase, by, signal });
      if (phase === "end") return new Promise(() => {});
      return { root: "/fixture", clone: "scratch" };
    },
  });
  await pi.start();
  const run = prompt(pi);
  await setImmediate();
  const end = pi.fire("session_shutdown", { reason: "quit" });
  assert.equal(await run, undefined);
  stalled.resolve(answer(["run", "primer", "late"], "included", (ok) => votes.push(ok)));
  await setImmediate();
  assert.equal(phases.at(-2).signal.aborted, true);
  const last = phases.at(-1);
  assert.equal(last.phase, "end");
  assert.equal(last.by, 3000);
  t.mock.timers.tick(3000);
  await end;
  assert.equal(last.signal.aborted, true);
  assert.deepEqual(votes, []);
});

test("end waits for an accepted verdict without aborting it", async () => {
  const pending = Promise.withResolvers();
  const pi = fixture(() => answer(["text", "header"], "included", () => pending.promise));
  await pi.start();
  const end = pi.fire("session_shutdown", { reason: "quit" });
  await setImmediate();
  assert.equal(pi.calls[1].opts.signal.aborted, false);
  assert.equal(pi.calls.length, 2);
  pending.resolve({ kind: "verdict", accepted: true });
  await end;
  assert.deepEqual(pi.calls.at(-1).event, ["endSession"]);
});

test("no unsolicited answer can replace the handed pin", async () => {
  const renewed = `g${"2".repeat(32)}`;
  const pi = fixture(([tag]) => {
    if (tag === "start") return answer(["text", "header"], "included", () => {});
    if (tag === "run")
      return { ...answer(["run", null, "renewed"], "included", () => {}), generation: renewed };
    return { ...answer(["text", null]), generation: renewed };
  });
  await pi.start();
  assert.equal(await prompt(pi), undefined);
  await pi.fire("turn_end", batch);
  await pi.fire("session_shutdown", { reason: "quit" });
  assert.deepEqual(
    pi.calls.slice(1).map(({ opts }) => [opts.generation, opts.handed]),
    [
      [generation, null],
      [generation, generation],
      [generation, generation],
      [generation, undefined],
    ],
  );
});

test("a silent debt clear still votes; forget handed only after a durable read", async () => {
  const votes = [];
  const vote = (ok) => {
    votes.push(ok);
    return { kind: "verdict", accepted: ok };
  };
  const responses = [
    answer(["text", "header"], "included", vote),
    answer(["run", null, null], null, vote),
    answer(["text", null], "cleared"),
    answer(["text", null]),
  ];
  const pi = fixture(() => responses.shift());
  await pi.start();
  assert.equal(await prompt(pi), undefined);
  assert.equal(await pi.fire("turn_end", batch), undefined);
  assert.equal(await pi.fire("turn_end", batch), undefined);
  assert.deepEqual(votes, [true, true]);
  assert.equal(pi.messages.length, 1);
  assert.deepEqual(
    pi.calls.slice(1).map((c) => c.opts.handed),
    [null, generation, generation, null],
  );
});

test("an error reported after sendMessage returned cannot unhand a header", async () => {
  const votes = [];
  const errors = [];
  const pi = fixture(
    ([tag]) =>
      tag === "start"
        ? answer(["text", "header"], "included", (ok) => votes.push(ok))
        : answer(["run", null, null]),
    {
      send: () => {
        queueMicrotask(() => errors.push("send_message"));
      },
    },
  );
  await pi.start();
  await prompt(pi);
  assert.deepEqual(errors, ["send_message"]);
  assert.deepEqual(votes, [true]);
  assert.equal(pi.calls.at(-1).opts.handed, generation);
});
