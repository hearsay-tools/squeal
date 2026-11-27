import { execFileSync, spawn } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { REPO_ROOT } from "../../src/harness/build.js";
import { runtimeDir } from "./bundle-helpers.js";

/*
 * Task 001-93: PreToolUse runs on every tool, so in a repository without
 * Squeal its command exits from `sh` before Node starts. The test spawns the
 * file hooks.json names, as Claude Code does with `args` (exec form), with the
 * entry's own first argument and the Node command replaced by `echo ran`.
 * Fixtures live under /tmp, since the test temp dir can sit inside a checkout
 * of this repository, whose store would make every walk up find Squeal.
 */

interface HookCommand {
  readonly command: string;
  readonly args: readonly string[];
}
const PLUGIN = join(REPO_ROOT, "plugins/claude-code");
const hooksJson = JSON.parse(readFileSync(join(PLUGIN, "hooks/hooks.json"), "utf8")) as {
  hooks: Record<string, { hooks: HookCommand[] }[]>;
};
const commandOf = (event: string): HookCommand => {
  const hook = hooksJson.hooks[event]?.[0]?.hooks[0];
  if (hook === undefined) throw new Error(`no ${event} hook`);
  return hook;
};
const ROOT = `\${CLAUDE_PLUGIN_ROOT}`;
const run = commandOf("PreToolUse").command.replace(ROOT, PLUGIN);
const [flag] = commandOf("PreToolUse").args;

interface Run {
  readonly stdout: string;
  readonly stderr: string;
  readonly code: number | null;
}

/** A hook's own arguments and environment in place of `echo ran`. */
interface Call {
  readonly args: readonly string[];
  readonly env: Readonly<Record<string, string>>;
}

/** The fast path with `$CLAUDE_PROJECT_DIR` at `project`, run from `cwd`. */
function fastPath(project: string | undefined, cwd = runtimeDir(), call?: Call): Promise<Run> {
  return new Promise((resolve, reject) => {
    const env = {
      PATH: process.env.PATH ?? "",
      ...(project === undefined ? {} : { CLAUDE_PROJECT_DIR: project }),
      ...call?.env,
    };
    const child = spawn(run, call?.args ?? [flag ?? "", "echo", "ran"], { env, cwd });
    let stdout = "";
    let stderr = "";
    child.stdout.on("data", (b: Buffer) => (stdout += b.toString("utf8")));
    child.stderr.on("data", (b: Buffer) => (stderr += b.toString("utf8")));
    child.on("error", reject);
    child.on("close", (code) => resolve({ stdout, stderr, code }));
    // The fast path exits without reading stdin when Squeal is not in use.
    child.stdin.on("error", () => {});
    child.stdin.end('{"hook_event_name":"PreToolUse","tool_name":"Bash"}');
  });
}

const git = (cwd: string, ...args: string[]) =>
  execFileSync("git", ["-c", "user.name=t", "-c", "user.email=t@t", ...args], {
    cwd,
    stdio: "ignore",
  });

/** A main checkout with one commit and a linked worktree of it, both under /tmp. */
function repository() {
  const main = join(runtimeDir(), "main");
  mkdirSync(main);
  git(main, "init", "-q");
  git(main, "commit", "-q", "--allow-empty", "-m", "init");
  const linked = join(runtimeDir(), "linked");
  git(main, "worktree", "add", "-q", linked);
  return { main, linked, store: () => mkdirSync(join(main, ".git", "squeal")) };
}

const SILENT = { stdout: "", stderr: "", code: 0 };
const RAN = { stdout: "ran\n", stderr: "", code: 0 };

describe("the per-tool hooks' sh fast path (task 001-93)", () => {
  it("is the same file and flag for PreToolUse and PostToolBatch, and ends by running Node", () => {
    for (const event of ["PreToolUse", "PostToolBatch"]) {
      const { command, args } = commandOf(event);
      expect(command, event).toBe(`${ROOT}/hooks/run`);
      expect(args.slice(0, 3), event).toEqual([
        "--if-squeal",
        "node",
        "--disable-warning=ExperimentalWarning",
      ]);
    }
    expect(readFileSync(run, "utf8")).toMatch(/\nexec "\$@"\n$/);
  });

  it("execs its arguments, so the hook's process has the harness as its parent (012 CC1)", async () => {
    const r = repository();
    r.store();
    const ppid = ["-e", "process.stdout.write(String(process.ppid))"];
    for (const first of [[flag ?? ""], []]) {
      const out = await new Promise<string>((resolve, reject) => {
        const child = spawn(run, [...first, process.execPath, ...ppid], { cwd: r.main });
        let stdout = "";
        child.stdout.on("data", (b: Buffer) => (stdout += b.toString("utf8")));
        child.on("error", reject);
        child.on("close", () => resolve(stdout));
      });
      expect(out, first.join(" ")).toBe(String(process.pid));
    }
  });

  it("exits 0 silently in a repository with neither config nor store", async () => {
    const r = repository();
    expect(await fastPath(r.main)).toMatchObject(SILENT);
    expect(await fastPath(r.linked)).toMatchObject(SILENT);
    expect(await fastPath(join(r.linked, "nested", "dir"))).toMatchObject(SILENT);
    expect(await fastPath(undefined)).toMatchObject(SILENT);
  });

  it("runs the hook where the repository has a store: main checkout and linked worktree", async () => {
    const r = repository();
    r.store();
    expect(await fastPath(r.main)).toMatchObject(RAN);
    expect(await fastPath(r.linked)).toMatchObject(RAN);
    // A subdirectory as the project dir, and no project dir but the hook's cwd.
    mkdirSync(join(r.linked, "src"));
    expect(await fastPath(join(r.linked, "src"))).toMatchObject(RAN);
    expect(await fastPath(undefined, r.linked)).toMatchObject(RAN);
  });

  it("runs the hook where only squeal.config.json says Squeal is used", async () => {
    const r = repository();
    writeFileSync(join(r.linked, "squeal.config.json"), "{}\n");
    expect(await fastPath(r.linked)).toMatchObject(RAN);
    expect(await fastPath(r.main)).toMatchObject(SILENT);
    // Not a git worktree at all, as the brief's config-only case.
    const plain = runtimeDir();
    writeFileSync(join(plain, "squeal.config.json"), "{}\n");
    expect(await fastPath(plain)).toMatchObject(RAN);
  });

  it("follows a relative gitdir: and an absolute commondir", async () => {
    const root = runtimeDir();
    const common = join(runtimeDir(), "common");
    mkdirSync(join(common, "squeal"), { recursive: true });
    mkdirSync(join(root, "wt", "gitdir"), { recursive: true });
    writeFileSync(join(root, "wt", ".git"), "gitdir:   gitdir");
    writeFileSync(join(root, "wt", "gitdir", "commondir"), common);
    expect(await fastPath(join(root, "wt"))).toMatchObject(RAN);
  });

  it("is silent for a .git file whose gitdir is gone", async () => {
    const root = runtimeDir();
    writeFileSync(join(root, ".git"), "gitdir: /nonexistent/worktrees/wt\n");
    expect(await fastPath(root)).toMatchObject(SILENT);
  });

  it("starts no node or git process without Squeal, and starts node with it", async () => {
    // Row 011-441: counted work, not a wall-time p95. `node` and `git` on PATH
    // are shims that log their start; the hooks' real arguments run.
    const shims = runtimeDir();
    const log = join(shims, "starts");
    for (const name of ["node", "git"]) {
      writeFileSync(join(shims, name), `#!/bin/sh\necho ${name} >>"$STARTS"\n`, { mode: 0o755 });
    }
    const starts = () =>
      existsSync(log) ? readFileSync(log, "utf8").split("\n").filter(Boolean) : [];
    const env = { PATH: `${shims}:${process.env.PATH ?? ""}`, STARTS: log };
    const hook = (event: string, project: string) =>
      fastPath(project, undefined, {
        args: commandOf(event).args.map((a) => a.replace(ROOT, PLUGIN)),
        env,
      });
    const r = repository();
    const calls = ["PreToolUse", "PostToolBatch"].flatMap((event) =>
      [r.main, r.linked, join(r.linked, "nested")].map((project) => ({ event, project })),
    );
    for (const { event, project } of calls) {
      expect(await hook(event, project), `${event} ${project}`).toMatchObject(SILENT);
    }
    expect(starts()).toEqual([]);
    // The shims count: with a store, each call starts node once, and no git.
    r.store();
    for (const { event, project } of calls) await hook(event, project);
    expect(starts()).toEqual(calls.map(() => "node"));
  });
});
