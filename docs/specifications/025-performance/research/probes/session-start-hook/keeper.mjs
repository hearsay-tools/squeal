#!/usr/bin/env node
// An open, idle agent session on one worktree: runs the Claude Code plugin's
// SessionStart hook as bench/session.mjs does, then stays alive until killed.
// Squeal ties a session to the hook's harness process (the nearest ancestor
// that is no shell, src/harness/shared/harness-process.ts), here this process;
// a daemon stops 3 s after its last session's harness is gone
// (src/core/daemon/lifecycle.ts, "no session registered"), so without a
// keeper the daemon would stop when the scripted session exits.
//
// Usage: node keeper.mjs --root <worktree> --plugin <plugin dir> --out <file.json>
import { execFile } from "node:child_process";
import { randomUUID } from "node:crypto";
import { writeFileSync } from "node:fs";
import { delimiter, dirname, join } from "node:path";
import { parseArgs } from "node:util";

const { values: o } = parseArgs({
  options: { root: { type: "string" }, plugin: { type: "string" }, out: { type: "string" } },
});
const NODE = process.execPath;
const sessionId = randomUUID();
const env = {
  ...process.env,
  PATH: [dirname(NODE), process.env.PATH].filter(Boolean).join(delimiter),
  CLAUDE_PLUGIN_ROOT: o.plugin,
  CLAUDE_PROJECT_DIR: o.root,
};
const input = JSON.stringify({
  session_id: sessionId,
  transcript_path: `/tmp/${sessionId}.jsonl`,
  cwd: o.root,
  permission_mode: "default",
  hook_event_name: "SessionStart",
  source: "startup",
  model: "claude-sonnet-5-5",
});
const t0 = performance.now();
const child = execFile(
  join(o.plugin, "hooks/run"),
  [NODE, "--disable-warning=ExperimentalWarning", join(o.plugin, "dist", "session-start.mjs")],
  { env, cwd: o.root, timeout: 30_000, encoding: "utf8" },
  (error, stdout, stderr) => {
    writeFileSync(
      o.out,
      `${JSON.stringify({ sessionId, pid: process.pid, ms: performance.now() - t0, code: error ? (error.code ?? -1) : 0, stdout: stdout.slice(0, 2000), stderr: stderr.slice(0, 2000) }, null, 2)}\n`,
    );
  },
);
child.stdin.end(input);
setInterval(() => {}, 1 << 30);
process.on("SIGTERM", () => process.exit(0));
