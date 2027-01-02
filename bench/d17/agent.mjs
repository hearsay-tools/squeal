// An agent that works as Claude Code does at Squeal's hooks. One function for each step; each reads what the hooks
// say and keeps it in `messages` with its time. It runs every command that the plugin's hooks.json names for an
// event, with that command's own time limit, so no hook is forgotten.
import { randomUUID } from "node:crypto";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { put } from "../runners/project.mjs";
import { now, sleep } from "../runners/side.mjs";

const PLUGIN = join(import.meta.dirname, "../../plugins/claude-code/hooks/hooks.json");
/** A Stop that is held this often in one turn ends the run: then the agent would go round for ever. */
const MOST_HOLDS = 8;

/** What one hook's process says: text for the agent, and whether it holds the Stop. */
export function reading(out) {
  let said;
  try {
    said = JSON.parse(out);
  } catch {
    return { text: out.trim(), held: false };
  }
  const own = said.hookSpecificOutput ?? {};
  const held = said.decision === "block";
  const text = [held ? said.reason : "", own.permissionDecisionReason, own.additionalContext];
  return { text: text.filter(Boolean).join("\n"), held, user: said.systemMessage };
}

export class Agent {
  /** `side` is the Squeal under test; `cwd` the worktree that the agent works in. */
  constructor(side, cwd) {
    this.side = side;
    this.cwd = cwd;
    this.session = randomUUID();
    this.hooks = JSON.parse(readFileSync(PLUGIN, "utf8")).hooks;
    this.began = now();
    /** `{at, step, text}`: ms since the agent was made, and "wakes" as the step for a text that came by itself. */
    this.messages = [];
    this.asleep = null;
    this.uses = 0;
    this.holds = 0;
    // Without these two the waiter takes the agent for a script and never wakes it.
    Object.assign(side.env, { CLAUDE_CODE_SESSION_ATTENDED: "1", CLAUDE_CODE_ENTRYPOINT: "cli" });
  }

  read(step, text) {
    if (text) this.messages.push({ at: now() - this.began, step, text });
    return text;
  }

  /** All texts since `at`, in one. `at` is a time of `agent.time()`. */
  heard(at = 0) {
    const since = this.messages.filter((m) => m.at >= at);
    return since.map((m) => m.text).join("\n");
  }
  time() {
    return now() - this.began;
  }

  command(args, input, ms) {
    const { side, cwd } = this;
    const script = args.at(-1).split("/").at(-1);
    const event = script.replace(".mjs", "");
    const options = { cwd, input, ms };
    if (side.name === "beta") return side.squeal(["hook", "claude-code", event], options);
    const own = args.map((a) => a.replaceAll("${CLAUDE_PLUGIN_ROOT}", side.install));
    return side.run(join(side.install, "hooks/run"), own, options);
  }

  /** Runs all hooks of an event at once and waits for them, but not for one that only wakes an idle agent. */
  async event(name, payload, step) {
    const input = JSON.stringify({
      session_id: this.session,
      transcript_path: join(this.side.env.TMPDIR, `${this.session}.jsonl`),
      cwd: this.cwd,
      permission_mode: "default",
      hook_event_name: name,
      ...payload,
    });
    const calls = this.hooks[name].flatMap((group) => group.hooks);
    const waking = calls.filter((c) => c.asyncRewake);
    const replies = await Promise.all(
      calls
        .filter((c) => !c.asyncRewake)
        .map(async (c) => {
          const ms = c.timeout * 1000;
          const reply = await this.command(c.args, input, ms);
          // As in Claude Code: what a hook says after its time is lost.
          if (reply.ms >= ms) this.read(step, `[the hook was ended after ${c.timeout} s]`);
          return reply.ms >= ms ? { text: "", held: false } : reading(reply.out);
        }),
    );
    for (const c of waking)
      this.command(c.args, input, c.timeout * 1000).then(
        ({ code, text }) => code === 2 && this.wake(text),
        () => {},
      );
    const text = this.read(
      step,
      replies
        .map((r) => r.text)
        .filter(Boolean)
        .join("\n"),
    );
    return { text, held: replies.some((r) => r.held) };
  }

  wake(text) {
    this.read("wakes", text);
    this.asleep?.(text);
  }

  /** A session begins in this worktree. */
  async start() {
    return (await this.event("SessionStart", { source: "startup" }, "session start")).text;
  }

  async prompt(prompt = "go on") {
    this.holds = 0;
    return (await this.event("UserPromptSubmit", { prompt }, "prompt")).text;
  }

  /** One tool call with the hooks before and after it. `act` does its work, and the answer holds what `act` gave. */
  async tool(tool, input, act = () => undefined) {
    const use = { tool_name: tool, tool_input: input, tool_use_id: `use-${this.uses++}` };
    const before = await this.event("PreToolUse", use, `before ${tool}`);
    const did = await act();
    const call = { ...use, tool_output: did?.text ?? "ok", tool_output_error: false };
    const after = await this.event("PostToolBatch", { tool_calls: [call] }, `after ${tool}`);
    return { did, text: [before.text, after.text].filter(Boolean).join("\n") };
  }

  /** Writes a file as an edit. Returns what the agent reads after it. */
  async edit(path, content) {
    const input = { file_path: join(this.cwd, path) };
    return (await this.tool("Edit", input, () => put(this.cwd, path, content))).text;
  }

  /** Looks at a file: the small step in which an agent that works on is told. */
  async look(path = "package.json") {
    return (await this.tool("Read", { file_path: join(this.cwd, path) })).text;
  }

  /** Runs `squeal ...` as a command of the agent: its exit code, its text, its time. */
  async squeal(...args) {
    const ms = 660_000;
    const act = () => this.side.squeal(args.map(String), { cwd: this.cwd, ms });
    const { did } = await this.tool("Bash", { command: `squeal ${args.join(" ")}` }, act);
    this.read(`answer of ${args[0]}`, did.text);
    return did;
  }

  async commit(message = "work") {
    const git = (...args) => this.side.run("git", args, { cwd: this.cwd });
    return (
      await this.tool("Bash", { command: `git add -A && git commit -m "${message}"` }, async () => {
        await git("add", "-A");
        const reply = await git("commit", "-qm", message);
        if (reply.code !== 0) throw new Error(`no commit: ${reply.text}`);
        return reply;
      })
    ).text;
  }

  /** Works on for `ms`, one look every `every` ms, and ends early when `until(text)` is true. Returns that text. */
  async work(ms, { every = 1000, until = () => false, path } = {}) {
    const end = now() + ms;
    while (now() < end) {
      const from = this.time();
      await sleep(Math.min(every, end - now()));
      await this.look(path);
      const text = this.heard(from);
      if (text && until(text)) return text;
    }
    return null;
  }

  /** Ends the turn. A Stop that holds the agent makes it read, look at a file and stop again, as a real one does. */
  async stop() {
    const said = [];
    for (;;) {
      const { text, held } = await this.event("Stop", { stop_hook_active: this.holds > 0 }, "Stop");
      if (text) said.push(text);
      if (!held) return said;
      if (++this.holds > MOST_HOLDS)
        throw new Error(`Stop held the agent ${this.holds} times: ${text}`);
      await this.look();
    }
  }

  /** Does nothing for `ms` after a Stop. A message that wakes it makes it look and stop again. Returns those texts. */
  async rest(ms) {
    const end = now() + ms;
    const woken = [];
    while (now() < end) {
      const text = await new Promise((done) => {
        const timer = setTimeout(done, end - now(), null);
        this.asleep = (said) => {
          clearTimeout(timer);
          done(said);
        };
      });
      this.asleep = null;
      if (text === null) break;
      woken.push(text);
      this.holds = 0;
      await this.look();
      await this.stop();
    }
    return woken;
  }

  end() {
    return this.event("SessionEnd", { reason: "other" }, "session end");
  }
}
