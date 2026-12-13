import { vi } from "vitest";
import * as policy from "../../../src/core/daemon/policy.js";
import { PreparedReports } from "../../../src/core/delivery/prepared.js";
import { worktreeIdOfRealPath } from "../../../src/core/fs/git-layout.js";
import { type Consumer, MAIN_AGENT } from "../../../src/core/types/delivery.js";
import { DEFAULT_POLICY } from "../../../src/core/types/policy.js";
import { runAntigravityHook } from "../../../src/harness/antigravity/hooks.js";
import { ANTIGRAVITY_TRAITS } from "../../../src/harness/antigravity/traits.js";
import { runHook } from "../../../src/harness/claude-code/hooks.js";
import { CLAUDE_CODE_TRAITS } from "../../../src/harness/claude-code/traits.js";
import { runCodexHook } from "../../../src/harness/codex/hooks.js";
import { CODEX_TRAITS } from "../../../src/harness/codex/traits.js";
import * as before from "../../../src/harness/shared/before-tool.js";
import * as context from "../../../src/harness/shared/context.js";
import * as boundary from "../../../src/harness/shared/deliver.js";
import * as deny from "../../../src/harness/shared/deny.js";
import {
  HandOff,
  type OutputStream,
  writeThenCommit,
} from "../../../src/harness/shared/hand-off.js";
import type { AdapterHookDeps } from "../../../src/harness/shared/hook.js";
import * as prompt from "../../../src/harness/shared/prompt.js";
import * as session from "../../../src/harness/shared/session.js";
import * as stop from "../../../src/harness/shared/stop.js";
import * as slow from "../../../src/harness/shared/stop-slow.js";
import type { HarnessTraits } from "../../../src/harness/shared/traits.js";
import * as copies from "../../../src/harness/shared/version-copies.js";
import * as waiter from "../../../src/harness/shared/waiter.js";
import { cases, type Fixture } from "./cases.js";

const runtime = "0.1.811";

function traits(value: HarnessTraits) {
  return { ...value, editTools: [...value.editTools], readOnlyTools: [...value.readOnlyTools] };
}

function location(root: string) {
  return { root, commonDir: `${root}/.git` };
}

/** Synthetic location and store ports. Keep the adapters' sessionLocation, withContext,
 * mayEdit, beforeTool, skill-line construction and output functions in the path. */
function install(row: Fixture, handOff: HandOff, receipt: string[]) {
  const calls: object[] = [];
  const roots = new Map(Object.entries(row.roots ?? {}));
  const deps: AdapterHookDeps = {
    env: { ...row.env, ...(row.skill ? { PLUGIN_DATA: "/data with spaces" } : {}) },
    squealVersion: runtime,
    now: () => 123,
    handOff,
    command: row.command,
    ...(row.waiterTimeoutMs === undefined ? {} : { waiterTimeoutMs: row.waiterTimeoutMs }),
    sessionRoots: {
      get(key) {
        const root = roots.get(key);
        return root === undefined ? null : location(root);
      },
      set(key, { root }) {
        calls.push({ op: "setRoot", key, root });
        roots.set(key, root);
      },
      delete(key) {
        calls.push({ op: "forgetRoot", key });
        roots.delete(key);
      },
    },
  };
  vi.spyOn(context, "locate").mockImplementation((cwd) => {
    calls.push({ op: "locate", cwd });
    return cwd === "/repo" || cwd === "/other" ? location(cwd) : null;
  });
  vi.spyOn(context, "usesSqueal").mockReturnValue(true);
  vi.spyOn(copies, "keptSkill").mockReturnValue(row.skill ?? null);
  vi.spyOn(copies, "keptCli").mockReturnValue(null);
  const close = () => {
    if (row.held) receipt.push("close");
  };
  const sent = async () => {
    if (row.held) receipt.push("sent");
  };
  vi.spyOn(context, "openContext").mockImplementation((input, at) => {
    calls.push({ op: "open", input, root: at.root });
    // Only the ports used by deliver, beforeTool and endTurn. No store or daemon.
    return {
      ...at,
      consumer: {
        worktreeId: worktreeIdOfRealPath(at.root),
        sessionId: input.session_id,
        agentId: input.agent_id ?? MAIN_AGENT,
      },
      delivery: {
        endTurn: async (consumer: Consumer) => {
          calls.push({ op: "endTurn", consumer });
        },
      },
      prepared: new PreparedReports(),
      sent,
      close,
    } as unknown as context.HookContext;
  });

  function answer(ctx?: context.HookContext) {
    if (row.held) {
      const reports = ctx?.prepared ?? new PreparedReports();
      receipt.push("prepare");
      reports.add({
        open: true,
        commit: () => receipt.push("commit"),
        abandon: () => receipt.push("abandon"),
      });
      // For a real withContext, let it transfer or abandon the preparation itself.
      // Otherwise the scripted decision stands in for that whole shared operation.
      if (!ctx) handOff.take(reports, close, sent);
    }
    const reply = row.reply;
    if (reply && typeof reply === "object" && "fault" in reply) throw new Error("fixture fault");
    return reply;
  }
  function text(ctx?: context.HookContext) {
    const reply = answer(ctx);
    if (typeof reply === "object" && reply !== null) throw new Error("expected text");
    return reply;
  }
  vi.spyOn(session, "startSession").mockImplementation(async (input, at) => {
    calls.push({ op: "startSession", input, root: at.root });
    return text();
  });
  vi.spyOn(session, "endSession").mockImplementation(async (input, locations) => {
    calls.push({ op: "endSession", input, roots: locations.map((at) => at.root) });
  });
  vi.spyOn(prompt, "submitPrompt").mockImplementation(async (input, at, _, options) => {
    calls.push({ op: "submitPrompt", input, root: at.root, ...options });
    return text();
  });
  vi.spyOn(boundary, "deliver").mockImplementation(async (ctx, _, edited = true) => {
    calls.push({ op: "deliver", consumer: ctx.consumer, edited });
    return text(ctx);
  });
  vi.spyOn(stop, "stopFork").mockImplementation(async (input, at) => {
    calls.push({ op: "stopFork", input, root: at.root });
  });
  vi.spyOn(stop, "stopTurn").mockImplementation(async (input, at, { harness }) => {
    calls.push({ op: "stopTurn", input, root: at.root, waitingStop: harness.waitingStop });
    const reply = answer();
    if (typeof reply === "string") throw new Error("expected stop outcome");
    return reply;
  });
  vi.spyOn(slow, "stopSlow").mockImplementation(async (input, at, { harness }) => {
    calls.push({ op: "stopSlow", input, root: at.root, waitingStop: harness.waitingStop });
    return text();
  });
  vi.spyOn(waiter, "waitIdle").mockImplementation(async (input, at, _, timeoutMs) => {
    calls.push({ op: "waitIdle", input, root: at.root, timeoutMs });
    return text();
  });

  const realBeforeTool = before.beforeTool;
  vi.spyOn(before, "beforeTool").mockImplementation((input, at, deps, call) => {
    calls.push({ op: "beforeTool", input, root: at.root, call });
    return realBeforeTool(input, at, deps, call);
  });
  vi.spyOn(policy, "readPolicy").mockReturnValue(DEFAULT_POLICY);
  vi.spyOn(deny, "testCommandOf").mockImplementation((at, _, call) => {
    calls.push({ op: "testCommandOf", root: at.root, call });
    return call.command ? { runner: "vitest", filters: [] } : null;
  });
  vi.spyOn(deny, "denyOnRegression").mockImplementation(async (ctx, _, call) => {
    calls.push({ op: "denyOnRegression", consumer: ctx.consumer, call });
    return call.edit ? text(ctx) : null;
  });
  vi.spyOn(deny, "denyCurrentTestCommand").mockImplementation(async (ctx, command, now) => {
    calls.push({ op: "denyCurrentTestCommand", consumer: ctx.consumer, command, now });
    return text(ctx);
  });
  return { calls, deps };
}

function dispatch(row: Fixture, deps: AdapterHookDeps) {
  switch (row.harness) {
    case "claude-code":
      return runHook(row.entry, row.stdin, deps);
    case "codex":
      return runCodexHook(row.entry, row.stdin, deps);
    case "antigravity":
      return runAntigravityHook(row.entry, row.stdin, deps);
  }
}

async function replay(row: Fixture) {
  const handOff = new HandOff();
  const receipt: string[] = [];
  const streams = { stdout: "", stderr: "" };
  function output(name: keyof typeof streams): OutputStream {
    return {
      write(text, callback) {
        streams[name] += Buffer.from(text).toString("utf8");
        receipt.push(name);
        if (row.write === "stall") return false;
        queueMicrotask(() => {
          receipt.push(row.write === "error" ? "error" : "ok");
          callback(row.write === "error" ? new Error("write failed") : null);
        });
        return true;
      },
    };
  }
  try {
    const { calls, deps } = install(row, handOff, receipt);
    const result = await dispatch(row, deps);
    await writeThenCommit(
      handOff,
      [
        [output("stdout"), result.stdout],
        [output("stderr"), result.stderr],
      ],
      row.write === "stall" ? 1 : undefined,
    );
    const exit = "exitCode" in result ? result.exitCode : 0;
    return { ...row, calls, ...streams, exit, receipt };
  } finally {
    vi.restoreAllMocks();
  }
}

export async function generate() {
  const header = {
    contract: "hooks-shell",
    version: 1,
    runtime,
    traits: {
      "claude-code": traits(CLAUDE_CODE_TRAITS),
      codex: traits(CODEX_TRAITS),
      antigravity: traits(ANTIGRAVITY_TRAITS),
    },
  };
  const rows = [];
  for (const row of cases()) rows.push(await replay(row));
  const lines = [header, ...rows].map((record) => JSON.stringify(record));
  return { rows, jsonl: `${lines.join("\n")}\n` };
}
