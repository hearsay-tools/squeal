import { createRequire as __squealCreateRequire } from "node:module";
const require = __squealCreateRequire(import.meta.url);

// src/harness/pi/entries/extension.ts
import { Worker } from "node:worker_threads";

// src/harness/pi/host.ts
import { appendFileSync } from "node:fs";
var MISSES_TO_DISCARD = 2;
function callTrace(path = process.env.SQUEAL_TEST_PI_CALLS) {
  if (!path) return () => {
  };
  return (line) => {
    try {
      appendFileSync(path, `${JSON.stringify(line)}
`);
    } catch {
    }
  };
}
var traced = (event, id, request) => ({
  event,
  id,
  kind: request.kind,
  ...request.kind === "toolCall" ? { toolName: request.toolName } : {}
});
function createDeliveryHost(start) {
  let worker = null;
  let stopped = false;
  let next = 1;
  let misses = 0;
  const pending = /* @__PURE__ */ new Map();
  const trace = callTrace();
  const settle = (id, answer) => {
    const call = pending.get(id);
    if (call === void 0) return;
    pending.delete(id);
    if (call.timer !== null) clearTimeout(call.timer);
    call.resolve(answer);
  };
  const drop = (id) => {
    const call = pending.get(id);
    settle(id, null);
    if (call !== void 0) giveVerdict(call.slot, id, "abandon");
  };
  const discard = (dead) => {
    if (worker !== dead) return;
    worker = null;
    misses = 0;
    for (const id of [...pending.keys()]) drop(id);
    dead.terminate().catch(() => {
    });
  };
  let slot = new Int32Array(verdictSlot());
  const current = () => {
    if (worker !== null) return worker;
    const verdicts = verdictSlot();
    const started = start(verdicts);
    const own = new Int32Array(verdicts);
    started.on("message", (message2) => {
      const received = worker === started && pending.has(message2.id);
      if (received) misses = 0;
      if (worker === started) settle(message2.id, message2.ok ? message2.answer : null);
      if (message2.ok && message2.held === true) {
        giveVerdict(own, message2.id, received ? "commit" : "abandon");
      }
    });
    started.on("error", () => discard(started));
    started.on("exit", () => discard(started));
    started.on("messageerror", () => {
    });
    started.unref();
    worker = started;
    slot = own;
    return started;
  };
  return {
    call(request, deadlineMs) {
      if (stopped) return Promise.resolve(null);
      return new Promise((resolve) => {
        let target;
        try {
          target = current();
        } catch {
          target = null;
        }
        if (target === null) return resolve(null);
        const id = next++;
        trace(traced("asked", id, request));
        const timer = setTimeout(() => {
          trace(traced("missed", id, request));
          drop(id);
          if (worker === target && ++misses >= MISSES_TO_DISCARD) discard(target);
        }, deadlineMs);
        pending.set(id, { resolve, timer, slot });
        try {
          target.postMessage({ id, request });
        } catch {
          drop(id);
        }
      });
    },
    wait(request) {
      let on;
      try {
        on = stopped ? null : current();
      } catch {
        on = null;
      }
      if (on === null) return { answer: Promise.resolve(null), cancel() {
      } };
      const id = next++;
      const answer = new Promise((resolve) => {
        pending.set(id, { resolve, timer: null, slot });
      });
      try {
        on.postMessage({ id, request });
      } catch {
        settle(id, null);
      }
      return {
        answer,
        cancel() {
          if (!pending.has(id)) return;
          drop(id);
          try {
            on.postMessage({ cancel: id });
          } catch {
          }
        }
      };
    },
    stop() {
      stopped = true;
      if (worker !== null) discard(worker);
    }
  };
}
var COMMIT = 1;
var ABANDON = 2;
function verdictSlot() {
  return new SharedArrayBuffer(Int32Array.BYTES_PER_ELEMENT);
}
var waiting = (id) => ((id - 1) % 536870911 + 1) * 4;
function giveVerdict(slot, id, verdict) {
  const tag = waiting(id);
  const value = tag | (verdict === "commit" ? COMMIT : ABANDON);
  if (Atomics.compareExchange(slot, 0, tag, value) === tag) Atomics.notify(slot, 0);
}

// src/harness/shared/traits.ts
function declareHarnessTraits(traits) {
  for (const tool of traits.editTools) {
    if (traits.readOnlyTools.has(tool)) {
      throw new Error(`Harness trait tool "${tool}" cannot be both an edit and read-only tool`);
    }
  }
  if (traits.waitingStop !== null) Object.freeze(traits.waitingStop);
  return Object.freeze(traits);
}

// src/harness/pi/traits.ts
var PI_EDIT_TOOLS = /* @__PURE__ */ new Set(["edit", "write"]);
var PI_READ_ONLY_TOOLS = /* @__PURE__ */ new Set(["read", "grep", "find", "ls"]);
var PI_TRAITS = declareHarnessTraits({
  waitingStop: null,
  registrationPrimer: false,
  skill: true,
  editTools: PI_EDIT_TOOLS,
  readOnlyTools: PI_READ_ONLY_TOOLS,
  shellTool: "bash",
  beforeTool: "edits-and-test-commands"
});

// src/harness/pi/extension.ts
var EVENT_DEADLINE_MS = 2e3;
var SHUTDOWN_DEADLINE_MS = 3e3;
var SETTLE_DEADLINE_MS = 2e3;
var END_TURN_DEADLINE_MS = EVENT_DEADLINE_MS;
var WAKE_REARMS = 3;
var REARM_DELAY_MS = 1e3;
var WAIT_BOUND_MS = 354e4;
var CUSTOM_TYPE = "squeal";
var PRIMER_SECTION = "squeal";
var PRIMER_SECTION_CAP_CHARS = 8e3;
var ASKED_TOOLS = /* @__PURE__ */ new Set([...PI_TRAITS.editTools, PI_TRAITS.shellTool]);
var WAKE_MODES = /* @__PURE__ */ new Set(["tui", "rpc"]);
function sessionOf(ctx) {
  try {
    return { sessionId: ctx.sessionManager.getSessionId(), cwd: ctx.cwd };
  } catch {
    return null;
  }
}
var message = (content) => ({
  customType: CUSTOM_TYPE,
  content,
  display: true
});
var entry = (content) => ({
  type: "custom_message",
  ...message(content)
});
function squealExtension(start, rearmDelayMs = REARM_DELAY_MS) {
  return (pi) => {
    let host = null;
    let shutDown = false;
    const started = /* @__PURE__ */ new Set();
    let continued = false;
    let ended = false;
    let lastPrimer = null;
    let primed = false;
    let waiting2 = null;
    const ask = async (ctx, request, deadlineMs) => {
      try {
        const session = sessionOf(ctx);
        if (shutDown || host === null || session === null) return null;
        const answer = await host.call({ ...request, ...session }, deadlineMs);
        return shutDown ? null : answer;
      } catch {
        return null;
      }
    };
    const cancelWait = () => {
      waiting2?.cancel();
      waiting2 = null;
    };
    const startRun = () => {
      cancelWait();
      continued = false;
      ended = false;
    };
    const armWait = (ctx, left = WAKE_REARMS) => {
      cancelWait();
      let mode;
      try {
        mode = ctx.mode;
      } catch {
        return;
      }
      const session = sessionOf(ctx);
      if (shutDown || host === null || session === null || !WAKE_MODES.has(mode)) return;
      const since = performance.now();
      const wait = host.wait({ kind: "wait", ...session });
      waiting2 = wait;
      void wait.answer.then((text) => {
        if (waiting2 !== wait) return;
        waiting2 = null;
        if (shutDown) return;
        if (text === null) {
          if (left > 0 && performance.now() - since < WAIT_BOUND_MS) pause(ctx, left - 1);
          return;
        }
        try {
          pi.sendMessage(message(text), { triggerTurn: true, deliverAs: "followUp" });
        } catch {
        }
      });
    };
    const pause = (ctx, left) => {
      const timer = setTimeout(() => {
        if (waiting2 !== paused) return;
        waiting2 = null;
        armWait(ctx, left);
      }, rearmDelayMs);
      timer.unref();
      const paused = { cancel: () => clearTimeout(timer) };
      waiting2 = paused;
    };
    pi.on("session_start", async (event, ctx) => {
      try {
        const session = sessionOf(ctx);
        if (shutDown || session === null || started.has(session.sessionId)) return;
        started.add(session.sessionId);
        host ??= createDeliveryHost(start);
        const text = await ask(ctx, { kind: "start", reason: event.reason }, EVENT_DEADLINE_MS);
        if (text === null) return;
        pi.sendMessage(message(text), { deliverAs: "nextTurn" });
      } catch {
      }
    });
    pi.on("input", () => {
      cancelWait();
      return void 0;
    });
    pi.on("before_agent_start", async (event, ctx) => {
      startRun();
      primed = false;
      const answer = await ask(ctx, { kind: "run" }, EVENT_DEADLINE_MS);
      try {
        lastPrimer = answer?.primer ?? lastPrimer;
        if (lastPrimer !== null && !shutDown) {
          event.systemPromptOptions.sections[PRIMER_SECTION] = lastPrimer.slice(
            0,
            PRIMER_SECTION_CAP_CHARS
          );
          primed = true;
        }
      } catch {
      }
      return answer?.news == null ? void 0 : { message: message(answer.news) };
    });
    pi.on("turn_end", async (event, ctx) => {
      const tools = event.toolResults.map((result) => result.toolName);
      if (tools.length === 0) return void 0;
      const edited = tools.some((name) => !PI_TRAITS.readOnlyTools.has(name));
      const request = {
        kind: "boundary",
        edited,
        ...primed ? { primed: true } : {}
      };
      const text = await ask(ctx, request, EVENT_DEADLINE_MS);
      return text === null ? void 0 : { entries: [entry(text)] };
    });
    pi.on("tool_call", async (event, ctx) => {
      if (!ASKED_TOOLS.has(event.toolName)) return void 0;
      const input = event.input;
      const command = event.toolName === "bash" && typeof input.command === "string" ? { command: input.command } : {};
      const reason = await ask(
        ctx,
        { kind: "toolCall", toolName: event.toolName, ...command },
        EVENT_DEADLINE_MS
      );
      return reason === null ? void 0 : { block: true, reason };
    });
    pi.on("agent_before_settle", async (event, ctx) => {
      if (continued || ended || event.outcome !== "completed") return void 0;
      const answer = await ask(ctx, { kind: "settle" }, SETTLE_DEADLINE_MS);
      if (answer === null) return void 0;
      if (answer.report === null) {
        ended = true;
        return void 0;
      }
      continued = true;
      return { entries: [entry(answer.report)], continue: true };
    });
    pi.on("agent_settled", async (_event, ctx) => {
      if (!ended) {
        ended = true;
        await ask(ctx, { kind: "endTurn" }, END_TURN_DEADLINE_MS);
      }
      armWait(ctx);
    });
    pi.on("session_shutdown", async (event, ctx) => {
      if (shutDown) return;
      shutDown = true;
      cancelWait();
      const running = host;
      host = null;
      if (running === null) return;
      try {
        const session = sessionOf(ctx);
        if (event.reason !== "reload" && session !== null) {
          await running.call({ kind: "shutdown", ...session }, SHUTDOWN_DEADLINE_MS);
        }
      } catch {
      } finally {
        running.stop();
      }
    });
  };
}

// src/harness/pi/entries/extension.ts
var extension_default = squealExtension(
  (verdicts) => new Worker(new URL("./worker.mjs", import.meta.url), {
    execArgv: ["--disable-warning=ExperimentalWarning"],
    // Row 011-288: where the host gives its verdict on a held answer.
    workerData: { verdicts }
  })
);
export {
  extension_default as default
};
