import { delimiter, isAbsolute, resolve } from "node:path";
import { ask, bindings, deadline, register, sessions, within } from "./session.mjs";
import { arrived, stored, turns } from "./turns.mjs";

const alphabet = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";

function partAfter(parts) {
  let last = "";
  for (const part of parts) {
    if (typeof part?.id !== "string" || !part.id.startsWith("prt")) return null;
    if (part.id > last) last = part.id;
  }
  const time = (BigInt(Date.now()) * 0x1000n + 0xfffn).toString(16).padStart(12, "0").slice(-12);
  const bytes = crypto.getRandomValues(new Uint8Array(14));
  const fresh = `prt_${time}${Array.from(bytes, (b) => alphabet[b % 62]).join("")}`;
  return fresh > last ? fresh : `${last}z`;
}

/** Private factory for the OpenCode server callback. `resolve` re-resolves
 * the binding at safe boundaries; without it `binding` is static. */
export function squealPlugin({
  directory,
  bin,
  binding,
  resolve: resolver,
  path,
  worktree = binding?.root,
  client,
}) {
  return async (input) => {
    if (
      (!binding && typeof resolver !== "function") ||
      input.directory !== directory ||
      input.worktree !== worktree ||
      typeof worktree !== "string" ||
      !isAbsolute(directory) ||
      !isAbsolute(worktree) ||
      !isAbsolute(bin)
    )
      return {};
    const owner = bindings(binding, resolver);
    const map = sessions(input.client.session, owner, client);
    const pending = new Set();
    const turn = turns(input.client.session);
    let disposed = false;
    let primer = null;
    let waitMs = null;

    // Start both clocks before lookup. Disposal closes renewal admission
    // immediately, even while we are still draining registrations and Stops.
    function boundary(id) {
      const epoch = turn.count(id);
      return { ...deadline(), current: () => !disposed && turn.count(id) === epoch };
    }

    function delta(result) {
      if (!result) return null;
      const [, text, wait, next] = result;
      primer = next ?? primer;
      waitMs = wait ?? waitMs;
      return text;
    }

    async function start(c, limit) {
      const result = await register(c, limit);
      if (!result) return null;
      const [, , header, next, wait] = result;
      primer = next ?? primer;
      waitMs = wait ?? waitMs;
      return header;
    }

    async function track(task) {
      pending.add(task);
      try {
        return await task;
      } finally {
        pending.delete(task);
      }
    }

    async function idle(id) {
      const limit = deadline(Math.min(waitMs ?? 1500, 1500) + 500);
      const arrivals = turn.count(id);
      const c = await map.identify(id, limit);
      if (!c) return;
      if (c.agent !== "main") await map.end(c, false, limit);
      else await turn.idle(c, limit, arrivals);
    }

    return {
      async event({ event }) {
        try {
          const { info, sessionID, error } = event.properties;
          const abort = event.type === "session.error" && error?.name === "MessageAbortedError";
          if (abort && sessionID !== undefined) arrived(sessionID);
          if (disposed) return;
          if (abort && sessionID !== undefined) turn.aborted(sessionID);
          if (event.type === "session.idle" && sessionID !== undefined)
            await track(idle(sessionID));
          if (event.type === "session.created" && info) map.saw(info);
          if (event.type === "session.deleted" && info) {
            map.saw(info);
            const limit = deadline();
            const c = await map.identify(info.id, limit);
            map.forget(info.id);
            turn.forget(info.id);
            if (c && !disposed) await map.end(c, c.agent === "main", limit);
          }
        } catch {
          // OpenCode hooks fail silent except for an explicit denial.
        }
      },

      async "chat.message"({ sessionID }, { message, parts }) {
        try {
          if (stored(parts)) return;
          arrived(sessionID);
          if (disposed) return;
          const limit = boundary(sessionID);
          const c = await map.identify(sessionID, limit);
          if (!c || disposed) return;
          if (c.agent === "main") turn.message(c.session, message.id, parts);
          // The stable boundary: what a stop, edit or start changed is seen
          // by this prompt, not one event later. No confirmed binding, no news.
          if (!(await owner.resolve("prepare", limit)) || disposed) return;
          let text;
          if (c.registered) {
            text = delta(await ask(c, ["prompt", true], limit));
          } else if (c.registering) {
            await within(limit, () => c.registering);
            return;
          } else {
            c.registering = start(c, limit);
            try {
              text = await track(c.registering);
            } finally {
              c.registering = null;
            }
          }
          if (disposed || c.retired) return;
          const id = partAfter(parts);
          if (id === null) return;
          text = turn.join(c, text);
          if (text !== null)
            parts.push({
              id,
              messageID: message.id,
              sessionID: message.sessionID,
              type: "text",
              text,
              synthetic: true,
            });
        } catch {
          // A missed hook or frozen output leaves the prompt unchanged.
        }
      },

      async "experimental.chat.system.transform"(_, output) {
        try {
          if (!disposed && primer !== null) output.system.push(primer.slice(0, 8000));
        } catch {
          // A frozen system prompt goes without the primer.
        }
      },

      async "tool.execute.before"({ sessionID, tool }, output) {
        let reason;
        try {
          if (disposed) return;
          const limit = deadline();
          const c = await map.identify(sessionID, limit);
          if (!c || disposed) return;
          const { command, workdir } = output.args ?? {};
          const bash = tool === "bash" && typeof command === "string";
          const cwd = bash
            ? resolve(directory, typeof workdir === "string" ? workdir : ".")
            : worktree;
          reason = (await ask(c, ["before", tool, bash ? command : null, cwd], limit))?.[1];
        } catch {
          return;
        }
        if (reason != null) throw new Error(reason);
      },

      async "tool.execute.after"({ sessionID, tool }, output) {
        try {
          if (disposed || typeof output.output !== "string") return;
          const limit = boundary(sessionID);
          const c = await map.identify(sessionID, limit);
          if (!c || disposed) return;
          const text = delta(await ask(c, ["after", tool, primer === null], limit));
          if (disposed || c.retired) return;
          const joined = turn.join(c, text);
          if (joined !== null) output.output += `\n\n${joined}`;
        } catch {
          // Never turn a missed boundary into a tool failure.
        }
      },

      async "shell.env"({ sessionID }, { env }) {
        try {
          if (disposed) return;
          const previous = env.PATH ?? path;
          env.PATH = previous ? `${bin}${delimiter}${previous}` : bin;
          if (sessionID === undefined) return;
          const c = await map.identify(sessionID, deadline());
          if (!c || disposed) return;
          env.OPENCODE_SESSION_ID = c.session;
          env.OPENCODE_AGENT_ID = c.agent;
        } catch {
          // PATH does not depend on session lookup.
        }
      },

      async dispose() {
        if (disposed) return;
        disposed = true;
        const limit = deadline(3000);
        const drain = { left: () => limit.left() - 500 };
        turn.stop(drain);
        await within(drain, () => Promise.allSettled([...pending]));
        await map.dispose(limit);
      },
    };
  };
}
