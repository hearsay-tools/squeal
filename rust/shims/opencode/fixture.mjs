import { fixture, generation, report } from "../client/fixture.mjs";
import { squealPlugin } from "./index.mjs";

// A wire peer, never a fake of the client or callback implementation.
export async function peer(t, respond) {
  const calls = [];
  const { facts } = await fixture(t, (socket, [, , session, agent, action], reply, body) => {
    const event = action[0] === "prepare" ? action.at(-1) : action;
    const send = (...fields) => socket.end(reply(...fields));
    const answer = (value, held = false, pin = generation) =>
      send("answer", pin, held ? report : null, value);
    const call = { session, agent, action, event, by: body[4], send, answer, socket };
    calls.push(call);
    if (respond?.(call) === true) return;
    switch (event[0]) {
      case "open":
        return send("opened", generation);
      case "register":
        return answer(["register", true, "header", null, null]);
      case "prompt":
      case "after":
        return answer(["delta", null, null]);
      case "before":
        return answer(["reason", null]);
      case "stop":
        return answer(["report", null]);
      case "endTurn":
        return answer(["endTurn", true]);
      case "wait":
        return answer(["text", null]);
      case "verdict":
        return send("verdict", action[1], action[2]);
      case "cancel":
        return send("cancelled", action[1]);
      case "endConsumer":
      case "endSession":
        return send("ended", 1);
      default:
        throw new Error("unexpected call");
    }
  });
  return { facts, calls, events: () => calls.map((c) => c.event) };
}

export async function instance({ facts }, overrides = {}) {
  const session = {
    get: async ({ path: { id } }) => ({ data: { id } }),
    ...overrides,
  };
  const directory = "/fixture/sub";
  const server = squealPlugin({ binding: facts, directory, bin: "/pkg/bin", path: "/usr/bin" });
  const hooks = await server({ directory, worktree: facts.root, client: { session } });
  const event = (type, sessionID = "root", properties = {}) =>
    hooks.event({ event: { type: `session.${type}`, properties: { sessionID, ...properties } } });
  const chat = async (sessionID = "root", parts = [], id = "msg") => {
    await hooks["chat.message"]({ sessionID }, { message: { id, sessionID }, parts });
    return parts;
  };
  return {
    hooks,
    chat,
    session,
    event,
    idle: (id) => event("idle", id),
    abort: (id) => event("error", id, { error: { name: "MessageAbortedError" } }),
    after: async (sessionID = "root") => {
      const output = { output: "ok" };
      await hooks["tool.execute.after"]({ sessionID, tool: "write" }, output);
      return output.output;
    },
  };
}

export function barrier() {
  const { promise, resolve } = Promise.withResolvers();
  return {
    resolve,
    async read() {
      let timer;
      try {
        return await Promise.race([
          promise,
          new Promise((_, reject) => {
            timer = setTimeout(() => reject(new Error("expected interaction never reached")), 4000);
          }),
        ]);
      } finally {
        clearTimeout(timer);
      }
    },
  };
}
