import { createClient, sleep } from "../client/index.mjs";
import { delivery } from "./delivery.mjs";

const readOnly = new Set(["read", "grep", "find", "ls"]);
const message = (content) => ({ customType: "squeal", content, display: true });
const entry = (content) => ({ type: "custom_message", ...message(content) });

// Pi throws on any use of an outgoing context after replacement or reload.
function identity(ctx) {
  try {
    const session = ctx.sessionManager.getSessionId();
    const cwd = ctx.cwd;
    function current() {
      try {
        return ctx.sessionManager.getSessionId() === session && ctx.cwd === cwd;
      } catch {
        return false;
      }
    }
    return { session, cwd, current };
  } catch {
    return null;
  }
}

const WAIT_MS = 3540000;

function attended(ctx) {
  try {
    return ["rpc", "tui"].includes(ctx.mode);
  } catch {
    return false; // Pi can invalidate mode independently of cwd.
  }
}

function cancelWake(state) {
  state.wake?.abort();
  state.wake = null;
}

// The pauses before an end of turn without an answer is sent again (032-562).
// No wait can wake a session whose end was not recorded.
const AGAIN = [250, 500, 1000, 2000, 4000, 8000, 16000];

async function endAgain(state, id, { signal }) {
  for (const ms of state.opened() ? AGAIN : []) {
    await sleep(ms, { signal, background: true });
    if (signal.aborted || !id.current()) return;
    if (await state.ask(id, ["endTurn", false], () => true, signal)) return;
  }
}

function arm(pi, state, ctx, wake, retries = 3) {
  if (wake.signal.aborted) return;
  const id = identity(ctx);
  if (!id || id.session !== state.session || !attended(ctx)) return;
  const since = performance.now();
  const until = Date.now() + WAIT_MS;
  let received = false;
  const deliver = ([, text]) => {
    if (text === null) return;
    received = true;
    state.wake = null;
    pi.sendMessage(message(text), { triggerTurn: true, deliverAs: "followUp" });
  };
  void state.ask(id, ["wait", WAIT_MS], deliver, wake.signal).then(() => {
    // A history binding answers at once with its idle news or null: no re-arm.
    if (received || wake.signal.aborted || retries === 0 || state.historic()) return;
    if (performance.now() - since >= WAIT_MS || Date.now() >= until) return;
    const timer = setTimeout(() => arm(pi, state, ctx, wake, retries - 1), 1000);
    timer.unref();
    wake.signal.addEventListener("abort", () => clearTimeout(timer), { once: true });
  });
}

/** Pi 1.0.4 extension factory. Supply trusted scratch bindings, never ambient discovery. */
export function squealExtension(resolve, { client = createClient } = {}) {
  return (pi) => {
    const instance = new AbortController();
    const sessions = new Map();

    pi.on("session_start", (event, ctx) => {
      const id = identity(ctx);
      if (!id || instance.signal.aborted || sessions.has(id.session)) return;
      const state = {
        ...delivery(id.session, resolve, client, instance.signal),
        session: id.session,
        run: {},
      };
      sessions.set(id.session, state);
      return state.ask(id, ["start", event.reason], ([, text]) => {
        if (text !== null) pi.sendMessage(message(text), { deliverAs: "nextTurn" });
      });
    });

    function on(name, handle) {
      pi.on(name, (event, ctx) => {
        const id = identity(ctx);
        const state = id && sessions.get(id.session);
        if (state) return handle(state, event, id, ctx);
      });
    }

    on("input", cancelWake);

    on("before_agent_start", async (state, event, id) => {
      cancelWake(state);
      const run = {};
      state.run = run;
      const insert = () => {
        if (state.primer == null || instance.signal.aborted || !id.current()) return;
        try {
          event.systemPromptOptions.sections.squeal = state.primer;
          run.primed = true;
        } catch {
          // Frozen options: a later registration must still include the primer.
        }
      };
      let received = false;
      const result = await state.ask(id, ["run"], ([, primer, news]) => {
        received = true;
        if (primer !== null) state.primer = primer.slice(0, 8000);
        insert();
        if (news !== null) return { message: message(news) };
      });
      if (!received) insert();
      return result;
    });

    on("tool_call", (state, { toolName, input }, id) => {
      if (!["edit", "write", "bash"].includes(toolName)) return;
      const command =
        toolName === "bash" && typeof input?.command === "string" ? input.command : null;
      return state.ask(id, ["before", toolName, command, id.cwd], ([, reason]) => {
        if (reason !== null) return { block: true, reason };
      });
    });

    on("turn_end", (state, { toolResults }, id) => {
      if (!toolResults.length) return;
      const edited = toolResults.some(({ toolName }) => !readOnly.has(toolName));
      return state.ask(id, ["boundary", edited, !!state.run.primed], ([, text]) => {
        if (text !== null) return { entries: [entry(text)] };
      });
    });

    on("agent_before_settle", (state, event, id) => {
      const run = state.run;
      if (event.outcome !== "completed" || run.continued || run.ended || run.settling) return;
      run.settling = true;
      return state
        .ask(id, ["settle"], ([, report]) => {
          if (report === null) {
            run.ended = true;
            return;
          }
          run.continued = true;
          return { entries: [entry(report)], continue: true };
        })
        .finally(() => {
          run.settling = false;
        });
    });

    on("agent_settled", async (state, _event, id, ctx) => {
      cancelWake(state);
      // Input may overtake endTurn. Reserve the cancellation handle first.
      const wake = new AbortController();
      state.wake = wake;
      let ended = state.run.ended;
      if (!ended) {
        state.run.ended = true;
        ended = await state.ask(id, ["endTurn", false], () => true);
      }
      if (ended || !attended(ctx)) arm(pi, state, ctx, wake);
      else void endAgain(state, id, wake).then(() => arm(pi, state, ctx, wake));
    });

    pi.on("session_shutdown", (event, ctx) => {
      if (instance.signal.aborted) return;
      instance.abort();
      for (const state of sessions.values()) cancelWake(state);
      const id = identity(ctx);
      const outgoing = id && sessions.get(id.session);
      sessions.clear();
      if (outgoing && event.reason !== "reload") return outgoing.end(id.cwd);
    });
  };
}
