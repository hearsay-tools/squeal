import { describe, expect, it } from "vitest";
import { MAIN_AGENT } from "../../src/core/types/delivery.js";
import { runAntigravityHook } from "../../src/harness/antigravity/hooks.js";
import { runHook } from "../../src/harness/claude-code/hooks.js";
import { bridgeDeps, register as ocRegister } from "../../src/harness/opencode/bridge.js";
import { after as ocAfter } from "../../src/harness/opencode/bridge-turn.js";
import { squealExtension } from "../../src/harness/pi/extension.js";
import { startRun } from "../../src/harness/pi/run.js";
import { startSession as piStartSession, toolBoundary } from "../../src/harness/pi/session.js";
import { result } from "../state/helpers.js";
import { antigravityRecorded, CONVERSATION } from "./antigravity/helpers.js";
import {
  ADDS,
  FILE,
  hookText,
  piDeps,
  recorded,
  SESSION,
  type SquealRepo,
  squealRepo,
} from "./helpers.js";
import { fakeWorker } from "./pi/fake-worker.js";
import { piContext, stubPi } from "./pi/stub-pi.js";

/*
 * Row 011-470 (P4 and P6):
 * - P4: Pi `startSession` with reason `reload` on an unregistered consumer registers
 *   with `atStart: false`; Antigravity's `sessionStart` sweeps the session's other
 *   consumers; Pi's `startRun` primer names the squeal skill.
 * - P6: a batch of only read-only tools is not an edit for Claude Code, OpenCode
 *   and Pi; one write tool in the batch is.
 */

const baseDeps = (daemon: "alive" | "unavailable" = "alive") => ({
  env: {},
  ensureDaemon: async () => daemon,
});

const OC_BUNDLE = new URL("file:///pkg/dist/hooks/after.mjs");
const ocDeps = (daemon: "alive" | "unavailable" = "alive") => ({
  ...bridgeDeps(OC_BUNDLE, { worktree: "/", pid: process.pid }),
  env: {},
  ensureDaemon: async () => daemon,
});

/** A repository whose test file imports `src/math.ts`, passing at revision 1. */
function repoWithClosure(): SquealRepo {
  const r = squealRepo();
  r.store.testFiles.put({
    testFile: FILE,
    closure: {
      testFile: FILE,
      paths: ["src/math.test.ts", "src/math.ts"],
      complete: false,
      method: "static imports plus declared inputs",
    },
    updatedAt: 1,
    updatedBy: r.worktreeId,
  });
  r.apply(r.pass());
  return r;
}

/** `ADDS` fails at a revision that changed only `README.md`. */
function failAfterReadme(r: SquealRepo): void {
  const { number } = r.store.revisions.append({
    worktreeId: r.worktreeId,
    createdAt: 1,
    head: null,
    dirty: true,
    trigger: "watch",
    changes: [{ path: "README.md", oldHash: null, newHash: "readme" }],
  });
  const failed = result(ADDS, "fail", { key: "k1", worktreeId: r.worktreeId, revision: number });
  r.store.results.putMany([failed]);
  r.sink.applyResults(r.worktreeId, number, [failed], { checkpointId: null });
}

describe("start sources and primers (P4)", () => {
  it("Pi startSession with reason reload on an unregistered consumer registers with atStart false", async () => {
    const r = repoWithClosure();
    r.apply(); // edit to src/math.ts before reload registers the expired consumer
    const header = await piStartSession(
      { sessionId: SESSION, cwd: r.root, reason: "reload" },
      piDeps(),
    );
    expect(header).toMatch(/^SQUEAL · registered at revision 2\n/);

    failAfterReadme(r);
    const text = await toolBoundary({ sessionId: SESSION, cwd: r.root }, piDeps());
    expect(text).toContain("FAIL  src/math.test.ts > math > adds");
    expect(text).not.toContain("none of");
  });

  it("Pi startSession with reason startup registers with atStart true, contrasting reload", async () => {
    const r = repoWithClosure();
    r.apply();
    await piStartSession({ sessionId: SESSION, cwd: r.root, reason: "startup" }, piDeps());

    failAfterReadme(r);
    const text = await toolBoundary({ sessionId: SESSION, cwd: r.root }, piDeps());
    expect(text).toContain("FAIL  src/math.test.ts > math > adds");
    expect(text).toContain("none of");
  });

  it("Antigravity sessionStart sweeps the session's other consumers and leaves other sessions", async () => {
    const r = squealRepo();
    const otherSameSession = {
      worktreeId: r.worktreeId,
      sessionId: CONVERSATION,
      agentId: "earlier-subagent",
    };
    const otherSession = {
      worktreeId: r.worktreeId,
      sessionId: "00000000-0000-4000-8000-000000000099",
      agentId: MAIN_AGENT,
    };
    r.store.consumers.register(otherSameSession, 1);
    r.store.consumers.register(otherSession, 1);
    expect(r.store.consumers.get(otherSameSession)).not.toBeNull();
    expect(r.store.consumers.get(otherSession)).not.toBeNull();

    await runAntigravityHook(
      "session-start",
      antigravityRecorded("session-start", r.root),
      baseDeps(),
    );

    expect(
      r.store.consumers.get({
        worktreeId: r.worktreeId,
        sessionId: CONVERSATION,
        agentId: MAIN_AGENT,
      }),
    ).not.toBeNull();
    expect(r.store.consumers.get(otherSameSession)).toBeNull();
    expect(r.store.consumers.get(otherSession)).not.toBeNull();
  });

  it("Pi startRun primer names the squeal skill", async () => {
    const r = squealRepo();
    r.apply(r.pass());
    await piStartSession({ sessionId: SESSION, cwd: r.root, reason: "startup" }, piDeps());

    const answer = await startRun({ sessionId: SESSION, cwd: r.root }, piDeps());
    expect(answer.primer).toContain("Read the squeal skill");
  });
});

const CLAUDE_READ_ONLY_TOOLS = [
  "Read",
  "Grep",
  "Glob",
  "LS",
  "NotebookRead",
  "WebFetch",
  "WebSearch",
  "TodoWrite",
  "BashOutput",
  "KillShell",
  "ExitPlanMode",
  "AskUserQuestion",
  "ListMcpResourcesTool",
  "ReadMcpResourceTool",
] as const;

const OPENCODE_READ_ONLY_TOOLS = [
  "read",
  "grep",
  "glob",
  "list",
  "webfetch",
  "websearch",
  "codesearch",
  "todoread",
  "todowrite",
  "skill",
  "question",
] as const;

const PI_READ_ONLY_TOOLS = ["read", "grep", "find", "ls"] as const;

describe("read-only tool batches (P6)", () => {
  it("Claude Code post-tool-batch treats a batch of only its read-only tools as not an edit, and one with a write tool as an edit", async () => {
    const r = squealRepo();
    r.daemon("stale");
    const unavailable = baseDeps("unavailable");
    await runHook("session-start", recorded("session-start", r.root), unavailable);

    const readOnlyOut = await runHook(
      "post-tool-batch",
      recorded("post-tool-batch", r.root, {
        tool_calls: CLAUDE_READ_ONLY_TOOLS.map((tool_name) => ({ tool_name })),
      }),
      unavailable,
    );
    expect(hookText(readOnlyOut)).toBe("");

    const withWriteOut = await runHook(
      "post-tool-batch",
      recorded("post-tool-batch", r.root, {
        tool_calls: [{ tool_name: "Read" }, { tool_name: "Edit" }],
      }),
      unavailable,
    );
    expect(hookText(withWriteOut)).toMatch(/SQUEAL · .*not validated/i);
  });

  it("OpenCode after treats each of its read-only tools as not an edit, and a write tool as an edit", async () => {
    const r = squealRepo();
    r.daemon("stale");
    const unavailable = ocDeps("unavailable");
    const about = { consumer: { sessionId: SESSION }, worktree: r.root, pid: process.pid };
    await ocRegister({ kind: "register", ...about }, unavailable);

    for (const tool of OPENCODE_READ_ONLY_TOOLS) {
      const answer = await ocAfter({ kind: "after", ...about, tool }, unavailable);
      expect(answer, `expected read-only tool "${tool}" to stay silent`).toEqual({ text: null });
    }

    const withWrite = await ocAfter({ kind: "after", ...about, tool: "edit" }, unavailable);
    expect(withWrite.text).toMatch(/SQUEAL · .*not validated/i);
  });

  it("Pi extension turn_end marks a batch of only read-only tools as edited: false, and one with a write tool as edited: true", async () => {
    const worker = fakeWorker({ answers: { start: "header", boundary: null } });
    const pi = stubPi();
    squealExtension(worker.start)(pi.api);
    const ctx = piContext(SESSION);

    await pi.start("startup", ctx);

    await pi.fire(
      "turn_end",
      { toolResults: PI_READ_ONLY_TOOLS.map((toolName) => ({ toolName })) },
      ctx,
    );
    await pi.fire("turn_end", { toolResults: [{ toolName: "read" }, { toolName: "edit" }] }, ctx);
    await pi.shutdown("quit", ctx);

    const boundaries = worker.seen.filter((req) => req.kind === "boundary");
    expect(boundaries).toHaveLength(2);
    expect(boundaries[0]).toMatchObject({ kind: "boundary", edited: false });
    expect(boundaries[1]).toMatchObject({ kind: "boundary", edited: true });
  });
});
