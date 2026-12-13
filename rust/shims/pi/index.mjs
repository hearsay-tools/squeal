import { createClient } from "../client/index.mjs";
import { delivery } from "./delivery.mjs";

const readOnly = new Set(["read", "grep", "find", "ls"]);
const message = (content) => ({ customType: "squeal", content, display: true });
const entry = (content) => ({ type: "custom_message", ...message(content) });

// Pi throws on any use of an outgoing context after replacement or reload.
function identity(ctx) {
  try {
    return { session: ctx.sessionManager.getSessionId(), cwd: ctx.cwd };
  } catch {
    return null;
  }
}

/** Pi 1.0.4 extension factory. Supply trusted scratch bindings, never ambient discovery. */
export function squealExtension(resolve, { client = createClient } = {}) {
  return (pi) => {
    const instance = new AbortController();
    const sessions = new Map();

    pi.on("session_start", (event, ctx) => {
      const id = identity(ctx);
      if (!id || instance.signal.aborted || sessions.has(id.session)) return;
      const state = delivery(id.session, resolve, client, instance.signal);
      sessions.set(id.session, state);
      return state.ask(id.cwd, ["start", event.reason], ([, text]) => {
        if (text !== null) pi.sendMessage(message(text), { deliverAs: "nextTurn" });
      });
    });

    function on(name, handle) {
      pi.on(name, (event, ctx) => {
        const id = identity(ctx);
        const state = id && sessions.get(id.session);
        if (state) return handle(state, event, id.cwd, ctx);
      });
    }

    on("before_agent_start", async (state, event, cwd) => {
      state.primed = false;
      const insert = () => {
        if (state.primer == null || instance.signal.aborted) return;
        try {
          event.systemPromptOptions.sections.squeal = state.primer;
          state.primed = true;
        } catch {
          // Frozen options: a later registration must still include the primer.
        }
      };
      let received = false;
      const result = await state.ask(cwd, ["run"], ([, primer, news]) => {
        received = true;
        if (primer !== null) state.primer = primer.slice(0, 8000);
        insert();
        if (news !== null) return { message: message(news) };
      });
      if (!received) insert();
      return result;
    });

    on("tool_call", (state, { toolName, input }, cwd) => {
      if (!["edit", "write", "bash"].includes(toolName)) return;
      const command =
        toolName === "bash" && typeof input?.command === "string" ? input.command : null;
      return state.ask(cwd, ["before", toolName, command, cwd], ([, reason]) => {
        if (reason !== null) return { block: true, reason };
      });
    });

    on("turn_end", (state, { toolResults }, cwd) => {
      if (!toolResults.length) return;
      const edited = toolResults.some(({ toolName }) => !readOnly.has(toolName));
      return state.ask(cwd, ["boundary", edited, !!state.primed], ([, text]) => {
        if (text !== null) return { entries: [entry(text)] };
      });
    });
  };
}
