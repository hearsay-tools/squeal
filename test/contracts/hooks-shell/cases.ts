import type { AntigravityHookName } from "../../../src/harness/antigravity/hooks.js";
import type { HookName } from "../../../src/harness/claude-code/hooks.js";
import type { CodexHookName } from "../../../src/harness/codex/hooks.js";
import { primer } from "../../../src/harness/shared/primer.js";
import type { StopOutcome } from "../../../src/harness/shared/stop.js";

type Entry =
  | { harness: "claude-code"; entry: HookName }
  | { harness: "codex"; entry: CodexHookName }
  | { harness: "antigravity"; entry: AntigravityHookName };

type Options = {
  env?: Record<string, string>;
  roots?: Record<string, string>;
  skill?: string;
  waiterTimeoutMs?: number;
  held?: boolean;
  write?: "error" | "stall";
};

export type Fixture = Entry &
  Options & {
    name: string;
    stdin: string;
    command: string;
    reply: string | StopOutcome | { fault: true };
  };

const news = 'SQUEAL · PASS -> FAIL\n"żółć" 🐈\t\\\u0000';
const block = { block: "Required checks still pending." };
const deny = "PASS -> FAIL\nThe edit was not applied.";
const interactive = { CLAUDE_CODE_SESSION_ATTENDED: "1", CLAUDE_CODE_ENTRYPOINT: "cli" };
const command = "'/data with spaces/bin/squeal'";
const skill = "/data with spaces/versions/0.1.811/skills/squeal/SKILL.md";
const registration = `SQUEAL · registered\n\n${primer(command)}`;
const agent = { agent_id: "child" };
const fork = { ...agent, agent_type: "" };
const roots = { session: "/other", "session\0child": "/repo" };
const active = { stop_hook_active: true };
const bash = { tool_name: "Bash", tool_input: { command: "pnpm exec vitest run" } };

/** All inputs are synthetic. Pass invalid stdin through unchanged. */
export function cases(): Fixture[] {
  const rows: Fixture[] = [];
  function shell<H extends Entry["harness"]>(harness: H) {
    return (
      name: string,
      entry: Extract<Entry, { harness: H }>["entry"],
      event: string,
      fields: object | string,
      reply: Fixture["reply"] = null,
      options: Options = {},
    ) => {
      const base =
        harness === "antigravity"
          ? { conversationId: "session", hookEventName: event }
          : { session_id: "session", hook_event_name: event };
      const stdin =
        typeof fields === "string" ? fields : JSON.stringify({ ...base, cwd: "/repo", ...fields });
      rows.push({
        name: `${harness}/${name}`,
        harness,
        entry,
        stdin,
        reply,
        command: harness === "claude-code" ? "squeal" : command,
        ...options,
      } as Fixture);
    };
  }
  const c = shell("claude-code");
  const x = shell("codex");
  const a = shell("antigravity");
  for (const add of [c, x, a]) {
    add("malformed", "session-start", "", "{bad", news);
    add(
      "missing-id",
      "session-start",
      "SessionStart",
      { session_id: "", conversationId: "" },
      news,
    );
    add("outside", "session-start", "SessionStart", { cwd: "/outside" }, news);
    add("allow", "pre-tool-use", "PreToolUse", {});
    add("entry-not-event", "stop", "SessionStart", {}, { news });
    add("stop-silent", "stop", "Stop", {});
    add("stop-news", "stop", "Stop", {}, { news }, { held: true });
    add("stop-hold", "stop", "Stop", {}, block);
    add("slow-hold", "stop-slow", "Stop", {}, block.block);
    add("slow-silent", "stop-slow", "Stop", {});
  }
  for (const add of [c, x]) {
    add("resume", "session-start", "SessionStart", { source: "resume" }, news, { roots });
    add("clear", "session-start", "SessionStart", { source: "clear" }, news, { roots });
    add("bash", "pre-tool-use", "PreToolUse", bash, "Test already current.");
    add("continued-hold", "stop", "Stop", active, block);
    add("end", "session-end", "SessionEnd", {}, null, { env: { CLAUDE_PROJECT_DIR: "/other" } });
  }
  c("start", "session-start", "SessionStart", {}, `registered\n\n${primer()}`, { held: true });
  c("sub-start", "session-start", "SubagentStart", agent, news, { roots });
  c("sub-news", "stop", "SubagentStop", agent, { news }, { roots });
  c("sub-hold", "stop", "SubagentStop", agent, block, { roots });
  c("fork-start", "session-start", "SubagentStart", fork, news);
  c("fork-pre", "pre-tool-use", "PreToolUse", { ...fork, tool_name: "Edit" }, deny);
  c("fork-post", "post-tool-batch", "PostToolBatch", fork, news);
  c("fork-cleanup", "stop", "SubagentStop", fork, block, { roots });
  c("end-fallback", "session-end", "SessionEnd", { cwd: "/outside" }, null, {
    env: { CLAUDE_PROJECT_DIR: "/repo" },
  });
  c("prompt", "user-prompt-submit", "UserPromptSubmit", {}, news, { env: interactive });
  c("prompt-unattended", "user-prompt-submit", "UserPromptSubmit", {});
  for (const tool_name of ["Edit", "Write", "NotebookEdit"]) {
    c(tool_name, "pre-tool-use", "PreToolUse", { tool_name }, deny, { held: true });
  }
  for (const [kind, tool_calls] of Object.entries({
    empty: [],
    read: [{ tool_name: "Read" }, { tool_name: "Grep" }],
    mixed: [{ tool_name: "Read" }, { tool_name: "custom" }],
    malformed: [null],
  }))
    c(`batch-${kind}`, "post-tool-batch", "PostToolBatch", { tool_calls }, news);
  c("batch-missing", "post-tool-batch", "PostToolBatch", {});
  c("edit-allow", "pre-tool-use", "PreToolUse", { tool_name: "Edit" });
  c("continued-news", "stop", "Stop", active, { news });
  c("wake", "waiter", "Stop", {}, news, { env: interactive, held: true });
  c("wake-error", "waiter", "Stop", {}, news, { env: interactive, held: true, write: "error" });
  c("timeout", "waiter", "UserPromptSubmit", {}, null, { env: interactive, waiterTimeoutMs: 125 });
  c("wait-subagent", "waiter", "Stop", agent, news, { env: interactive });
  c("wait-sdk", "waiter", "SessionStart", {}, news, {
    env: { ...interactive, CLAUDE_CODE_ENTRYPOINT: "sdk-cli" },
  });
  c("uncapped", "stop", "Stop", {}, { news: "x".repeat(10_001) });

  x(
    "review",
    "pre-tool-use",
    "PreToolUse",
    { transcript_path: "other.jsonl", tool_name: "apply_patch" },
    deny,
  );
  x("fork", "session-start", "SessionStart", { source: "fork" }, registration, { skill });
  x("compact", "session-start", "SessionStart", { source: "compact" }, primer(command), {
    roots,
    skill,
  });
  x("prompt", "user-prompt-submit", "UserPromptSubmit", { turn_id: "turn" }, registration, {
    skill,
  });
  x(
    "patch",
    "pre-tool-use",
    "PreToolUse",
    { tool_name: "apply_patch", transcript_path: "rollout-session.jsonl" },
    deny,
    { held: true },
  );
  x("patch-allow", "pre-tool-use", "PreToolUse", { tool_name: "apply_patch" });
  x(
    "patch-cut",
    "pre-tool-use",
    "PreToolUse",
    { tool_name: "apply_patch" },
    `deny\n${"x".repeat(8000)}`,
  );
  x("edit-name", "pre-tool-use", "PreToolUse", { tool_name: "Edit" });
  x(
    "post",
    "post-tool-use",
    "PostToolUse",
    { ...agent, transcript_path: "other.jsonl", cwd: "/other" },
    news,
    { roots, held: true },
  );
  x("post-write-error", "post-tool-use", "PostToolUse", {}, news, { held: true, write: "error" });
  x("continued", "stop", "Stop", active);
  x("sub-missing", "subagent-start", "SubagentStart", {}, news);
  x("sub-start", "subagent-start", "SubagentStart", { ...agent, source: "clear" }, registration, {
    skill,
  });
  x("sub-hold", "subagent-stop", "SubagentStop", agent, block, { roots });
  x("sub-suppress", "subagent-stop", "SubagentStop", { ...agent, ...active }, { news }, { roots });
  x("interrupt", "interrupt", "Interrupt", {}, null, { roots });
  x("fault", "post-tool-use", "PostToolUse", {}, { fault: true }, { held: true });

  a(
    "workspace",
    "session-start",
    "SessionStart",
    { cwd: "", workspacePaths: [null, "", "/repo", "/other"] },
    registration,
    { skill },
  );
  a("resume", "pre-invocation", "PreInvocation", {}, registration, { skill });
  a("prompt", "pre-invocation", "PreInvocation", { invocationNum: 0 }, news, { roots });
  a("stalled-output", "pre-invocation", "PreInvocation", { invocationNum: 1 }, news, {
    held: true,
    write: "stall",
  });
  a("batch", "pre-invocation", "PreInvocation", { invocationNum: 1 }, news, { held: true });
  a(
    "command",
    "pre-tool-use",
    "PreToolUse",
    {
      toolCall: {
        name: "run_command",
        args: { CommandLine: bash.tool_input.command, Cwd: "/repo/sub" },
      },
    },
    "Test already current.",
  );
  for (const name of [
    "write_file",
    "edit_file",
    "write_to_file",
    "replace_file_content",
    "multi_replace_file_content",
  ]) {
    a(name, "pre-tool-use", "PreToolUse", { toolCall: { name } }, deny, { held: true });
  }
  a("write-allow", "pre-tool-use", "PreToolUse", { toolCall: { name: "write_file" } });
  a(
    "write-cut",
    "pre-tool-use",
    "PreToolUse",
    { toolCall: { name: "write_file" } },
    `deny\n${"x".repeat(10000)}`,
  );
  a("write-error", "pre-tool-use", "PreToolUse", { toolCall: { name: "write_file" } }, deny, {
    held: true,
    write: "error",
  });
  a("idle", "stop", "Stop", { fullyIdle: true, terminationReason: "NO_TOOL_CALL" }, { news });
  a("continued", "stop", "Stop", { executionNum: 1 });
  a("continued-hold", "stop", "Stop", { continuationActive: true }, block);
  for (const entry of ["stop", "stop-slow"] as const) {
    a(`${entry}-busy`, entry, "Stop", { fullyIdle: false });
    a(`${entry}-abort`, entry, "Stop", { terminationReason: "ABORTED" });
  }
  a(
    "debug",
    "pre-tool-use",
    "PreToolUse",
    { toolCall: { name: "edit_file" } },
    { fault: true },
    { env: { SQUEAL_HOOK_DEBUG: "1" } },
  );

  for (const [add, cap] of [
    [x, 8000],
    [a, 10000],
  ] as const) {
    add("exact-cap", "stop", "Stop", {}, { news: `${"x".repeat(cap - 2)}😀` });
    add("over-cap", "stop", "Stop", {}, { news: `😀${"x".repeat(cap - 1)}` });
    add(
      "split-cap",
      "stop",
      "Stop",
      {},
      { news: `${cap === 8000 ? "x" : ""}${"😀".repeat(cap / 2 + 1)}` },
    );
    add(
      "keep-tail",
      "session-start",
      "SessionStart",
      {},
      `first 🐈\n${"x".repeat(cap)}\n\n${primer(command)}`,
      { skill },
    );
  }
  return rows;
}
