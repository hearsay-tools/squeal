// Use the Pi recorder with its default client. The callback result, synchronous
// sendMessage attempts and eventual socket replies are separate observations.
import { subscribe } from "node:diagnostics_channel";
import { readFileSync } from "node:fs";
import { pathToFileURL } from "node:url";
const { host } = await import(pathToFileURL(process.argv[1] + "/pi/host.mjs"));
const { facts, linked, scenario } = JSON.parse(readFileSync(0, "utf8"));
const { session, agent, harness, ...pins } = facts;
const ctx = { cwd: pins.root, sessionManager: { getSessionId: () => session }, mode: "rpc" };
const replies = [];
const phases = [];
const attempts = [];

// Passive tap, not a proxy. The real client still owns the greeting, every
// request, deadlines and votes. Keep the process alive for background replies.
let notify;
subscribe("net.client.socket", ({ socket }) => {
  let bytes = Buffer.alloc(0);
  socket.on("data", (chunk) => {
    bytes = Buffer.concat([bytes, chunk]);
    while (bytes.length >= 4 && bytes.length >= 4 + bytes.readUInt32BE()) {
      const end = 4 + bytes.readUInt32BE();
      const frame = JSON.parse(bytes.subarray(4, end));
      bytes = bytes.subarray(end);
      if (frame.length === 4) {
        replies.push(frame[2] ? frame[3].hook.slice(1) : ["refused", frame[3]]);
        notify?.();
      }
    }
  });
});
function received(kind) {
  return new Promise((resolve) => {
    const finish = () => {
      notify = undefined;
      clearTimeout(timer);
      resolve(); // Rust checks the exact replies, including missing acknowledgments.
    };
    const timer = setTimeout(finish, 5000);
    notify = () => {
      if (replies.at(-1)?.[0] === kind) finish();
    };
    notify();
  });
}

function install(reject = false) {
  return host({
    resolve({ session: id, cwd, phase, signal }) {
      if (signal.aborted || id !== session || (cwd !== pins.root && cwd !== linked)) return null;
      phases.push(cwd === linked ? `linked:${phase}` : phase);
      return pins; // This session retains its originally registered root.
    },
    send(message, options) {
      attempts.push([message, options]);
      if (reject) throw new Error("Pi refused message");
    },
  });
}
const pi = install(scenario === "reject");
const fire = (name, event = {}) => pi.fire(name, event, ctx);
const batch = () => fire("turn_end", { toolResults: [{ toolName: "write" }, { toolName: "read" }] });
const run = async () => {
  const sections = {};
  const output = await fire("before_agent_start", { systemPromptOptions: { sections } });
  return [sections, output];
};
const shutdown = (reason) => fire("session_shutdown", { reason });
const start = ["reject", "startup", "replace"].includes(scenario) ? "startup" : "reload";
const calls = [await pi.start(ctx, start)];
ctx.cwd = linked;
const accepted = [pi.messages];
switch (scenario) {
  case "reject":
    await received("verdict");
    break;
  case "renew":
  case "startup":
    calls.push(await run(), await batch(), await run(), await shutdown("reload"));
    break;
  case "replace": {
    await received("verdict");
    const next = install();
    calls.push(await next.start(ctx));
    accepted.push(next.messages);
    await received("verdict");
    calls.push(await shutdown("quit"), await batch());
    break;
  }
  case "end":
    calls.push(await shutdown("quit"), await batch());
    break;
}
const result = { calls, attempts, accepted, phases, replies };
process.stdout.write(JSON.stringify(result, (_, v) => v === undefined ? "void" : v));
