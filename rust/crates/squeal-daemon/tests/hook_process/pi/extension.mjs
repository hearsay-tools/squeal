// A real RPC new_session invalidates the first API. Keep the second context
// live and vary only the API used by sendMessage, not the result of the call.
import { appendFileSync } from "node:fs";

const { shims, facts, mode, baseUrl, log, release } = JSON.parse(process.env.PROBE);
const { squealExtension } = await import(`${shims}/pi/index.mjs`);
const { createClient } = await import(`${shims}/client/index.mjs`);
const record = (...row) => appendFileSync(log, `${JSON.stringify(row)}\n`);

function client(pins) {
  const socket = createClient(pins);
  return {
    ...socket,
    async prepare(event, options) {
      const [tag] = event;
      record("prepare", tag, options.handed, pins.session);
      if (tag === "wait") appendFileSync(release, "");
      const result = await socket.prepare(event, options);
      record("reply", tag, result.kind, result.generation, result.registration);
      const vote = result.vote;
      if (!vote) return result;
      return {
        ...result,
        async vote(ok) {
          const ack = await vote(ok);
          record("vote", tag, ok, ack.kind, ack.accepted);
          return ack;
        },
      };
    },
  };
}

export default function install(pi) {
  pi.registerProvider("scripted", {
    baseUrl,
    apiKey: "not-a-credential",
    api: "openai-completions",
    models: [
      {
        id: "scripted-1",
        name: "Scripted",
        reasoning: false,
        input: ["text"],
        cost: { input: 0, output: 0, cacheRead: 0, cacheWrite: 0 },
        contextWindow: 200000,
        maxTokens: 1024,
      },
    ],
  });
  const key = Symbol.for("probe.oldSend");
  if (!globalThis[key]) {
    globalThis[key] = pi.sendMessage;
    return;
  }
  squealExtension(() => facts, { client })({
    on: pi.on,
    sendMessage(message, options) {
      try {
        const send = mode === "stale" ? globalThis[key] : pi.sendMessage;
        // Inject inside AgentSession.sendCustomMessage, not before calling Pi.
        if (mode === "async")
          Object.defineProperty(message, "content", {
            get() {
              throw Error("probe content");
            },
          });
        send(message, options);
        record("returned", options.deliverAs);
      } catch (error) {
        record("throw", options.deliverAs, error.message);
        throw error;
      }
    },
  });
}
