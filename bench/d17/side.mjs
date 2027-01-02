// A Squeal of bench/runners whose processes are counted (meter.mjs), and the hooks that the runner measurement lacks.
import { spawn } from "node:child_process";
import { join } from "node:path";
import { Side } from "../runners/side.mjs";

export class MeteredSide extends Side {
  constructor(name, install, work, meter) {
    super(name, install, work);
    this.meter = meter;
  }

  /** As in Side, but inside the cgroup. The time begins at the start of the process, not at the move of the harness. */
  run(command, args, { cwd, input = "", ms = 120_000 }) {
    if (this.halted) return Promise.reject(new Error("stopped"));
    return new Promise((done) => {
      const env = { ...this.env, CLAUDE_PROJECT_DIR: cwd };
      let began;
      const child = this.meter.inside(() => {
        began = performance.now();
        return spawn(command, args, { cwd, env, detached: true });
      });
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
        const took = Math.round((performance.now() - began) * 10) / 10;
        this.took = took;
        done({ code, out, text: (out + err).trim(), ms: took });
      });
      child.stdin.end(input);
    });
  }

  /** The text that the agent reads, whichever field of the reply holds it. */
  async hook(name, payload, cwd) {
    if (!this.sessions.has(cwd)) this.sessions.set(cwd, crypto.randomUUID());
    const session = this.sessions.get(cwd);
    const input = JSON.stringify({
      session_id: session,
      transcript_path: join(this.env.TMPDIR, `${session}.jsonl`),
      cwd,
      permission_mode: "default",
      ...payload,
    });
    const reply =
      this.name === "beta"
        ? await this.squeal(["hook", "claude-code", name], { cwd, input, ms: 30_000 })
        : await this.run(
            join(this.install, "hooks/run"),
            [
              ...(/tool/.test(name) ? ["--if-squeal"] : []),
              process.execPath,
              "--disable-warning=ExperimentalWarning",
              join(this.install, "dist", `${name}.mjs`),
            ],
            { cwd, input, ms: 30_000 },
          );
    this.hooks.push({ name, ms: reply.ms, code: reply.code });
    try {
      const said = JSON.parse(reply.out);
      return said.hookSpecificOutput?.additionalContext ?? said.reason ?? said.systemMessage ?? "";
    } catch {
      return reply.out;
    }
  }

  prompt(cwd) {
    const payload = { hook_event_name: "UserPromptSubmit", prompt: "go on" };
    return this.hook("user-prompt-submit", payload, cwd);
  }

  stop(cwd) {
    return this.hook("stop", { hook_event_name: "Stop", stop_hook_active: false }, cwd);
  }
}
