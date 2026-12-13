import { squealExtension } from "./index.mjs";

export const generation = `g${"1".repeat(32)}`;
export const answer = (value, registration = null, vote = null) => ({
  kind: "answer",
  generation,
  answer: value,
  registration,
  vote,
});
export const context = (id = "one", mode = "print") => ({
  sessionManager: { getSessionId: () => id },
  cwd: "/fixture/sub",
  mode,
});

// Only the two edges are doubles. Invoke the handlers as Pi does.
export function host({ resolve, client, send } = {}) {
  const handlers = {};
  const messages = [];
  squealExtension(resolve, { client })({
    on(name, handler) {
      handlers[name] = handler;
    },
    sendMessage(message, options) {
      send?.(message, options);
      messages.push([message, options]);
    },
  });
  const fire = (name, event = {}, ctx = context()) => handlers[name](event, ctx);
  return {
    fire,
    messages,
    start: (ctx, reason = "startup") => fire("session_start", { reason }, ctx),
  };
}

export function fixture(prepare, options = {}) {
  const calls = [];
  const api = host({
    resolve: () => ({ root: "/fixture", clone: "scratch" }),
    client: ({ session, harness, agent }) => ({
      async open(origin, opts) {
        calls.push({ session, harness, agent, event: ["open", origin], opts });
        return { kind: "opened", generation };
      },
      prepare(event, opts) {
        calls.push({ session, event, opts });
        return prepare(event, opts, session);
      },
      async end(target, opts) {
        calls.push({ session, event: [target], opts });
        return { kind: "ended", count: 1 };
      },
    }),
    ...options,
  });
  return { ...api, calls };
}
