// One Squeal under test: the released TypeScript plugin or a Rust beta's
// archive, with its own HOME, runtime folder and temp folder.
import { spawn } from "node:child_process";
import { randomUUID } from "node:crypto";
import { mkdirSync } from "node:fs";
import { dirname, join } from "node:path";

export const sleep = (ms) => new Promise((done) => setTimeout(done, ms));
export const now = () => Math.round(performance.now());

export class Side {
  /** `name` is `stable` or `beta`; `install` holds bin/squeal; `extra` joins the environment. */
  constructor(name, install, work, extra = {}) {
    this.name = name;
    this.install = install;
    this.sessions = new Map();
    this.uses = 0;
    this.children = new Set();
    this.halted = false;
    /** Every hook call: its name, the phase set by the caller, its time in ms and its exit code. */
    this.hooks = [];
    this.phase = null;
    this.env = {
      GIT_NO_REPLACE_OBJECTS: "1",
      HOME: join(work, "home"),
      XDG_RUNTIME_DIR: join(work, "run"),
      TMPDIR: join(work, "tmp"),
      PATH: `${dirname(process.execPath)}:/usr/local/bin:/usr/bin:/bin`,
      LANG: "C.UTF-8",
      CLAUDE_PLUGIN_ROOT: install,
      GIT_AUTHOR_NAME: "bench",
      GIT_AUTHOR_EMAIL: "bench@example.invalid",
      GIT_COMMITTER_NAME: "bench",
      GIT_COMMITTER_EMAIL: "bench@example.invalid",
      ...extra,
    };
    for (const key of ["HOME", "XDG_RUNTIME_DIR", "TMPDIR"])
      mkdirSync(this.env[key], { recursive: true, mode: 0o700 });
  }

  /** Ends what runs, with every process it started, and refuses every later command, so its caller ends too. */
  halt() {
    this.halted = true;
    for (const child of this.children) this.end(child);
  }

  /** A child leads its own group, so nothing it started keeps its pipes open. */
  end(child) {
    try {
      process.kill(-child.pid, "SIGKILL");
    } catch {
      child.kill("SIGKILL");
    }
  }

  run(command, args, { cwd, input = "", ms = 120_000 }) {
    if (this.halted) return Promise.reject(new Error("stopped"));
    return new Promise((done) => {
      const began = now();
      const env = { ...this.env, CLAUDE_PROJECT_DIR: cwd };
      const child = spawn(command, args, { cwd, env, detached: true });
      this.children.add(child);
      let out = "";
      let err = "";
      const limit = setTimeout(() => this.end(child), ms);
      child.stdout.on("data", (chunk) => (out += chunk));
      child.stderr.on("data", (chunk) => (err += chunk));
      child.stdin.on("error", () => {});
      child.on("error", (error) => (err += String(error)));
      child.on("close", (code) => {
        clearTimeout(limit);
        this.children.delete(child);
        done({ code, out, text: (out + err).trim(), ms: now() - began });
      });
      child.stdin.end(input);
    });
  }

  squeal(args, options) {
    return this.run(join(this.install, "bin/squeal"), args, options);
  }

  async status(cwd, args = []) {
    const reply = await this.squeal(["status", ...args, "--json"], { cwd, ms: 240_000 });
    try {
      return { ...reply, json: JSON.parse(reply.out) };
    } catch {
      return { ...reply, json: null };
    }
  }

  /** Test files by state; `passing` are current files without a known failure. */
  async counts(cwd) {
    const { json } = await this.status(cwd);
    if (!json?.testFileCounts) return null;
    const failing = new Set(
      (json.knownFailures ?? []).map(({ check }) => `${check.project}:${check.testPath}`),
    ).size;
    const counts = json.testFileCounts;
    return { ...counts, failing, passing: Math.max(0, counts.current - failing) };
  }

  /** The text that a Claude Code hook gives the agent. */
  async hook(name, payload, cwd) {
    if (!this.sessions.has(cwd)) this.sessions.set(cwd, randomUUID());
    const session = this.sessions.get(cwd);
    const input = JSON.stringify({
      session_id: session,
      transcript_path: join(this.env.TMPDIR, `${session}.jsonl`),
      cwd,
      permission_mode: "default",
      ...payload,
    });
    const { phase } = this;
    const began = performance.now();
    const reply =
      this.name === "beta"
        ? await this.squeal(["hook", "claude-code", name], { cwd, input, ms: 30_000 })
        : await this.run(
            join(this.install, "hooks/run"),
            [
              "--if-squeal",
              process.execPath,
              "--disable-warning=ExperimentalWarning",
              join(this.install, "dist", `${name}.mjs`),
            ],
            { cwd, input, ms: 30_000 },
          );
    const ms = Math.round((performance.now() - began) * 10) / 10;
    this.hooks.push({ name, phase, ms, code: reply.code });
    try {
      return JSON.parse(reply.out).hookSpecificOutput?.additionalContext ?? "";
    } catch {
      return reply.out;
    }
  }

  start(cwd) {
    return this.hook("session-start", { hook_event_name: "SessionStart", source: "startup" }, cwd);
  }

  toolCall(tool, path, cwd) {
    const call = {
      tool_name: tool,
      tool_input: { file_path: join(cwd, path) },
      tool_use_id: `use-${this.uses++}`,
      tool_output: "ok",
      tool_output_error: false,
    };
    return this.hook(
      "post-tool-batch",
      { hook_event_name: "PostToolBatch", tool_calls: [call] },
      cwd,
    );
  }

  preTool(tool, path, cwd) {
    return this.hook(
      "pre-tool-use",
      {
        hook_event_name: "PreToolUse",
        tool_name: tool,
        tool_input: { file_path: join(cwd, path) },
        tool_use_id: `use-${this.uses++}`,
      },
      cwd,
    );
  }

  /**
   * One edit as an agent makes it: write, hook, wait for the result, then tool
   * calls until the result is told, and two more to see that it is told once.
   */
  async edit(cwd, path, write, breaks, waitMs = 120_000) {
    const said = (text) => (breaks ? /FAIL/ : /recovered|PASS/).test(text);
    write();
    const began = now();
    let told = said(await this.toolCall("Edit", path, cwd)) ? now() - began : null;
    const reply = await this.status(cwd, ["--wait", String(waitMs), path]);
    const resultMs = now() - began;
    for (let i = 0; told === null && i < 60; i++) {
      await sleep(500);
      if (said(await this.toolCall("Read", path, cwd))) told = now() - began;
    }
    let repeated = 0;
    for (let i = 0; i < 2; i++) if (said(await this.toolCall("Read", path, cwd))) repeated++;
    return {
      ok: reply.code === (breaks ? 1 : 0),
      exit: reply.code,
      ms: resultMs,
      outcome: reply.json?.wait?.outcome ?? reply.text.slice(0, 200),
      told,
      repeated,
    };
  }
}
