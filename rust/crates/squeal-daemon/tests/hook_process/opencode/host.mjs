import assert from "node:assert/strict";
import { once } from "node:events";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { setTimeout as delay } from "node:timers/promises";
import { pathToFileURL } from "node:url";

const { squealPlugin } = await import(pathToFileURL(`${process.argv[1]}/opencode/index.mjs`));
const { binding, cwd, home, scenario, primer, gates } = JSON.parse(readFileSync(0, "utf8"));
const { connection, heldResponse, reply } = await import(pathToFileURL(gates));
const header =
  "SQUEAL · registered at revision 0\nKnown failures: 0; all 1 test file is current (run on the files as they are now).";
const failure = `SQUEAL · 1 check changed (1 test) at revision 1
Revision 1 (changed helper.mjs). No dependencies are installed in this worktree; failures that cannot find a package are expected until an install.

FAIL  [app] x.test.mjs > linked
      PASS -> FAIL, seen by Squeal's run at revision 1
      fixed diagnostic
      at x.test.mjs:26:33
      its imports include files changed here since this session started: helper.mjs

Full output: squeal why '[app] x.test.mjs > linked'`;
const recovery = `SQUEAL · 1 check changed (1 test) at revision 2
Revision 2 (changed helper.mjs).

PASS  [app] x.test.mjs > linked
      FAIL -> PASS
      at x.test.mjs:9:1`;

async function cut(name) {
  writeFileSync(`${home}/${name}`, "");
  const end = Date.now() + 12000;
  while (!existsSync(`${home}/${name}.done`)) {
    assert(Date.now() < end, name);
    await delay(5);
  }
}

async function sdk(promptAsync) {
  const directory = binding.root;
  const worktree = binding.root;
  const calls = [];
  const lookups = [];
  const session = {
    get: async ({ path }) => {
      lookups.push(path.id);
      return { data: { id: path.id } };
    },
    promptAsync: async (request) => {
      calls.push(request.body);
      return promptAsync?.(request);
    },
  };
  const hooks = await squealPlugin({ directory, worktree, binding, bin: "/pkg/bin", path: "/sdk" })(
    { directory, worktree, client: { session } },
  );
  let seq = 0;
  async function message(sessionID = "chat", text = "hello") {
    const id = `m${++seq}`;
    // Force the sort-last fallback so the complete injected part is deterministic.
    const original = { id: "prt_zz", type: "text", text };
    const parts = [{ ...original }];
    await hooks["chat.message"]({ sessionID }, { message: { id, sessionID }, parts });
    assert.deepEqual(parts[0], original);
    if (parts.length === 1) return null;
    assert.equal(parts.length, 2);
    const added = parts[1].text;
    assert.equal(typeof added, "string");
    assert.deepEqual(parts[1], {
      id: "prt_zzz",
      messageID: id,
      sessionID,
      type: "text",
      text: added,
      synthetic: true,
    });
    return added;
  }
  async function after(sessionID = "chat") {
    const output = { output: "done" };
    await hooks["tool.execute.after"]({ sessionID, tool: "read" }, output);
    return output.output;
  }
  const event = (type, properties) => hooks.event({ event: { type, properties } });
  return { hooks, message, after, event, lookups, calls };
}

async function messages() {
  assert.equal(process.cwd(), cwd);
  assert.notEqual(cwd, binding.root);
  const { hooks, message, after, event, lookups, calls } = await sdk();
  await event("session.created", { info: { id: "leaf", parentID: "chat" } });
  assert.equal(await message("leaf"), header);
  assert.equal(await message(), header);
  assert.deepEqual(lookups, ["chat"]);
  // 032-900: "leaf" edits, and "reads" changes nothing.
  await event("session.created", { info: { id: "reads", parentID: "chat" } });
  assert.equal(await message("reads"), header);
  const edit = { sessionID: "leaf", tool: "edit" };
  await hooks["tool.execute.before"](edit, { args: { filePath: "helper.mjs" } });
  const system = [];
  await hooks["experimental.chat.system.transform"]({}, { system });
  assert.deepEqual(system, [primer]);
  const env = {};
  await hooks["shell.env"]({ sessionID: "leaf" }, { env });
  assert.deepEqual(env, {
    PATH: "/pkg/bin:/sdk",
    OPENCODE_SESSION_ID: "chat",
    OPENCODE_AGENT_ID: "leaf",
  });
  assert.equal(await message(), null);
  const before = (workdir) =>
    hooks["tool.execute.before"](
      { sessionID: "chat", tool: "bash" },
      { args: { command: "node --test x.test.mjs", workdir } },
    );
  await before(cwd);
  await assert.rejects(before("."), {
    message: `The command did not run. Squeal holds current results at revision 0 for the 1 test file it runs (x.test.mjs): 2 checks passed, no known failures, none inherited.
Squeal does not cover typecheck, build, or test suites it is not configured for. Run the command again to run it anyway; it will not be stopped again this session.`,
  });
  await before(".");
  await before(".");
  await cut("registered");
  assert.equal(await after("reads"), "done");
  assert.equal(await message("reads"), null);
  assert.equal(await after("leaf"), `done\n\n${failure}`);
  assert.equal(await message(), failure);
  assert.equal(await after(), "done");
  assert.equal(await message("leaf"), null);
  await cut("failed");
  assert.equal(await message("leaf"), recovery);
  assert.equal(await after(), `done\n\n${recovery}`);
  assert.equal(await message(), null);
  assert.equal(await after("leaf"), "done");
  await cut("recovered");
  await event("session.idle", { sessionID: "leaf" });
  await cut("childIdle");
  await event("session.deleted", { info: { id: "chat" } });
  assert.deepEqual(calls, []);
}

async function replace() {
  const old = await sdk();
  const next = await sdk();
  const vote = Promise.withResolvers();
  // Open, Prepare, then pause before the client's positive verdict can
  // leave. No more than 2 s including the barriers for this whole call.
  connection(3, (socket) => socket.once("connect", () => vote.resolve(socket.pause())));
  const verdict = reply(3);
  const first = old.message();
  const pending = await vote.promise;
  assert.equal(pending.bytesWritten, 0);
  await cut("held");

  // Another instance opens, but loses the prepared response before the
  // shim can accept it. Wait for actual reply bytes, not a deadline.
  const lost = heldResponse(2);
  const second = next.message();
  const socket = await lost;
  assert(socket.readableLength > 0);
  socket.destroy();
  assert.equal(await second, null);
  await cut("replaced");
  pending.resume();
  // The old instance already accepted its text. A lost/refused verdict
  // does not retract the part, nor does the part prove a durable clear.
  assert.equal(await first, header);
  assert(pending.bytesWritten > 0);
  assert.deepEqual(await verdict, [1, binding.server, false, 4]); // Conflict
  const stale = reply();
  await old.hooks.dispose();
  assert.deepEqual(await stale, [1, binding.server, false, 4]);
  await cut("late");
  const renewed = reply();
  assert.equal(await next.after(), `done\n\n${header}`);
  assert.equal((await renewed)[3].hook[1], "renewed");
  await cut("renewed");
  assert.equal(await next.after(), "done");
  assert.equal(await next.after(), "done");
  await next.hooks.dispose();
}

// Pause this prompt before sending it. The shim aborts the same waiter
// at message entry, so the real cancellation can win before the reset.
async function resume(message, wait, stage) {
  const [, kind, token] = (await wait)[3].hook;
  assert.equal(kind, "pending");
  const prompt = Promise.withResolvers();
  connection(1, (socket) => socket.once("connect", () => prompt.resolve(socket.pause())));
  const cancel = reply(2);
  const answer = reply();
  const resumed = message();
  const held = await prompt.promise;
  assert.deepEqual((await cancel)[3].hook, [1, "cancelled", token]);
  await cut(stage);
  held.resume();
  const text = await resumed;
  const frame = await answer;
  assert.equal(frame[2], true);
  assert.equal(frame[3].hook[4][1], null);
  return text;
}

async function wake() {
  const requested = Promise.withResolvers();
  const refusal = Promise.withResolvers();
  let rearmed;
  const { hooks, calls, event, message, after } = await sdk((request) => {
    if (calls.length === 2) rearmed = reply();
    requested.resolve(request);
    return refusal.promise;
  });
  assert.equal(await message(), header);
  assert.equal(await message(), null);
  await cut("active");
  const idle = () => event("session.idle", { sessionID: "chat" });
  await event("session.error", { sessionID: "chat", error: { name: "MessageAbortedError" } });
  const end = reply();
  await idle();
  assert.deepEqual((await end)[3].hook[4], ["endTurn", true]);
  const request = await requested.promise;
  assert.deepEqual(request.path, { id: "chat" });
  assert.deepEqual(calls, [{ parts: [{ type: "text", text: failure }] }]);
  await cut("accepted");
  assert.equal(await message("chat", failure), null);
  assert(!request.signal.aborted);
  const rejected = once(request.signal, "abort");
  refusal.resolve({ error: "SDK rejected after echo" });
  await rejected;
  assert.equal(await after(), "done");
  // An echoed continuation ends without a second Stop.
  const continued = reply();
  const wait = reply(2);
  await idle();
  assert.deepEqual((await continued)[3].hook[4], ["endTurn", true]);
  assert.equal(await resume(message, wait, "parked"), null);
  await cut("resumed");
  // Ordinary Stop, no echo. The SDK rejects this request too. Only the
  // local copy can now reach the prompt; the daemon has already been paid.
  const stop = reply();
  const vote = reply(2);
  await idle();
  assert.equal(calls.length, 2);
  const frame = await stop;
  assert.equal(frame[2], true);
  const report = `${recovery}\nKnown failures: 0; all 1 test file is current (run on the files as they are now).`;
  assert.deepEqual(frame[3].hook[4], ["report", report]);
  const ack = await vote;
  assert.deepEqual(ack[3].hook, [1, "verdict", frame[3].hook[3], true]);
  assert.deepEqual(calls[1], { parts: [{ type: "text", text: report }] });
  assert.equal(await resume(message, rearmed, "refused"), report);
  assert.equal(await message(), null);
  assert.equal(await after(), "done");
  assert.equal(calls.length, 2);
  const disposed = reply();
  await hooks.dispose();
  assert.deepEqual(await disposed, [1, binding.server, true, { hook: [1, "ended", 1] }]);
}

async function overtake() {
  const { hooks, calls, event, message, after } = await sdk();
  assert.equal(await message(), header);
  assert.equal(await message(), null);
  await cut("active");
  await event("session.error", { sessionID: "chat", error: { name: "MessageAbortedError" } });
  // EndTurn, Wait, Verdict. The SDK message either beats acceptance or
  // aborts the ACK read after the writer already spent the wake.
  const blocked = heldResponse(scenario === "ack" ? 3 : 2);
  await event("session.idle", { sessionID: "chat" });
  const pending = await blocked;
  assert(pending.readableLength > 0);
  await cut("blocked");
  const prompt = reply();
  assert.equal(await message(), failure);
  const [, kind, , report, delta] = (await prompt)[3].hook;
  assert.equal(kind, "answer");
  assert.equal(report === null, scenario === "ack");
  assert.equal(delta[1], scenario === "ack" ? null : failure);
  assert(pending.destroyed);
  await cut("heard");
  assert.equal(await after(), "done");
  assert.equal(await message(), null);
  assert.deepEqual(calls, []);
  await hooks.dispose();
}

let fuse;
const timeout = new Promise((_, reject) => {
  fuse = setTimeout(() => reject(Error("SDK timeout")), 25000);
});
try {
  const run = { messages, replace, wake, answer: overtake, ack: overtake }[scenario];
  await Promise.race([run(), timeout]);
  process.stdout.write(JSON.stringify("done"));
} catch (error) {
  process.stdout.write(JSON.stringify(error.stack));
} finally {
  clearTimeout(fuse);
}
