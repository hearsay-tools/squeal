// 032-1170: the released 0.1 CLI imports a plugin's CLI, and the fixed
// Codex adapter imports its runtime. Neither can be taught a new command.
import { spawn, spawnSync } from "node:child_process";
import { lstatSync, readFileSync, readlinkSync } from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { withoutOwnCompileCache } from "../core/env/compile-cache.js";
import { isNewer } from "./codex/adapter/layout.js";
import { scheduleRuntimeUpdate } from "./codex/runtime-update/schedule.js";

declare const __SQUEAL_VERSION__: string;
const version = __SQUEAL_VERSION__;
const installer = join(import.meta.dirname, "install.sh");
const launcher = join(import.meta.dirname, "../bin/squeal-launcher");
const env = withoutOwnCompileCache(process.env);
const home =
  env.SQUEAL_NATIVE_HOME ||
  join(env.XDG_DATA_HOME || join(env.HOME || "/", ".local/share"), "squeal/native");
const exists = (name: string) => !!lstatSync(join(home, name), { throwIfNoEntry: false });
const install = [installer, "--bootstrap", "--version", version];
const supported =
  ["linux", "darwin"].includes(process.platform) && ["x64", "arm64"].includes(process.arch);
const unsupported = `Squeal ${version} has no package for ${process.platform}-${process.arch}. Keep Squeal 0.1.812.`;

// The launcher checks the journal, pointer, parent directories and version.
// A broken selection must never look like an invitation to install over it.
function selected() {
  return ["pending.json", "current", "previous.json"].some(exists);
}

// Set only by an explicit rollback. This lives outside every refreshable
// cache. A journal or a selected program always takes precedence over TS.
function pin() {
  const path = join(home, "rollback-pin");
  return lstatSync(path, { throwIfNoEntry: false })?.isFile()
    ? readFileSync(path, "utf8")
    : undefined;
}
function previous(harness?: string) {
  if (selected()) return;
  if (pin() === "0.1.812") {
    const root = join(home, "rollback/0.1.812");
    if (harness) return join(root, harness);
    const cli = ["claude-code", "codex", "pi", "opencode", "antigravity"]
      .map((name) => join(root, name))
      .find((dir) =>
        lstatSync(join(dir, "dist/cli/squeal.mjs"), { throwIfNoEntry: false })?.isFile(),
      );
    if (!cli) throw Error("Missing Squeal 0.1.812. Run squeal update.");
    return cli;
  }
  // The installer rejects these hosts before changing any files. An old
  // marketplace client may still refresh the cache independently. Leave
  // the existing sibling installation in use, never fetch a replacement.
  if (supported) return;
  const root = join(import.meta.dirname, "../../0.1.812");
  if (!lstatSync(root, { throwIfNoEntry: false })?.isDirectory()) return;
  for (const name of [".claude-plugin/plugin.json", "runtime.json"]) {
    const path = join(root, name);
    if (
      lstatSync(path, { throwIfNoEntry: false })?.isFile() &&
      JSON.parse(readFileSync(path, "utf8")).version === "0.1.812"
    )
      return root;
  }
}

function runNode(path: string, args: string[], environment: NodeJS.ProcessEnv) {
  const argv = ["--disable-warning=ExperimentalWarning", path, ...args];
  if (process.execve && process.platform !== "win32")
    process.execve(process.execPath, [process.execPath, ...argv], environment);
  process.exitCode =
    spawnSync(process.execPath, argv, { stdio: "inherit", env: environment }).status ?? 1;
}
function needsInstall() {
  if (!selected()) return true;
  if (
    exists("pending.json") ||
    !exists("previous.json") ||
    !lstatSync(join(home, "current"), { throwIfNoEntry: false })?.isSymbolicLink()
  )
    return false;
  const match = /^versions\/(\d+\.\d+\.\d+)(-.*)?$/.exec(readlinkSync(join(home, "current")));
  if (match && `versions/${pin()}` === match[0]) return false;
  const core = match?.[1];
  return !!core && (isNewer(version, core) || (version === core && !!match[2]));
}

export function cli(args: string[]) {
  const old = args[0] !== "update" && previous();
  if (!supported) console.error(unsupported);
  if (old) return runNode(join(old, "dist/cli/squeal.mjs"), args, env);
  if (!supported) {
    process.exitCode = 1;
    return;
  }
  if (needsInstall()) {
    const result = spawnSync("/bin/sh", install, {
      env,
      stdio: ["ignore", "pipe", "pipe"],
      encoding: "utf8",
    });
    if (result.status !== 0) {
      console.error(
        `Squeal ${version} install failed: ${result.error?.message ?? result.stderr.trim()}. Retry with squeal update.`,
      );
      process.exitCode = 1;
      return;
    }
    if (args.length === 1 && args[0] === "update") {
      process.stdout.write(result.stdout);
      return;
    }
  }
  if (!selected() || !process.execve) throw Error("Squeal is unavailable. Rerun install.sh.");
  process.execve("/bin/sh", ["sh", launcher, ...args], env);
}

function notice(harness: string, text: string) {
  const message = `SQUEAL · ${text}`;
  console.log(
    JSON.stringify(
      harness === "antigravity"
        ? { injectSteps: [{ systemMessage: { systemMessage: message } }] }
        : { hookSpecificOutput: { hookEventName: "SessionStart", additionalContext: message } },
    ),
  );
}

export function hook(harness: string, event: string, stdin?: string, environment = env) {
  const root = previous(harness);
  if (root) {
    if (!supported && event === "session-start") console.error(unsupported);
    const file = join(root, "dist", `${event}.mjs`);
    if (!lstatSync(file, { throwIfNoEntry: false })?.isFile()) {
      if (event === "session-start")
        notice(
          harness,
          "Rolled back to 0.1.812. No retained plugin for this tool. Not watching tests. Run squeal update.",
        );
      return;
    }
    return runNode(file, [], { ...environment, CLAUDE_PLUGIN_ROOT: root });
  }
  const args = ["hook", harness, event];
  if (selected() && (event !== "session-start" || !needsInstall())) {
    if (stdin === undefined && process.execve)
      process.execve("/bin/sh", ["sh", launcher, ...args], environment);
    process.exitCode =
      spawnSync("/bin/sh", [launcher, ...args], {
        env: environment,
        input: stdin,
        stdio: ["pipe", "inherit", "inherit"],
      }).status ?? 1;
    return;
  }
  if (event !== "session-start") return;
  const payload = stdin ?? readFileSync(0, "utf8");
  if (payload.includes('"SubagentStart"')) return;
  if (!supported) return notice(harness, unsupported);
  // The download and the initial registration both outlive this hook. The
  // payload travels by pipe, not in argv, the environment or a file.
  const child = spawn(
    process.execPath,
    [
      "--input-type=module",
      "-e",
      `import { openSync, readFileSync } from "node:fs";
       import { spawnSync } from "node:child_process";
       const [installer, version, launcher, harness] = process.argv.slice(1);
       const input = readFileSync(0);
       const result = spawnSync("/bin/sh", [installer, "--bootstrap", "--version", version], {stdio:"ignore"});
       if (result.status === 0) {
         // There is no harness to receive output. Fail writes so this call
         // cannot acknowledge a report that the next hook should deliver.
         const closed = openSync("/dev/null", "r");
         spawnSync("/bin/sh", [launcher, "hook", harness, "session-start"], {
           env: {...process.env, SQUEAL_BACKGROUND_REGISTRATION: "1"},
           input, stdio: ["pipe", closed, closed],
         });
       }`,
      installer,
      version,
      launcher,
      harness,
    ],
    { detached: true, env: environment, stdio: ["pipe", "ignore", "ignore"] },
  );
  child.on("error", () => undefined);
  child.stdin.on("error", () => undefined);
  child.stdin.end(payload);
  child.unref();
  if (selected())
    return notice(
      harness,
      `Updating to Squeal ${version} in the background. Restart open sessions if validation stops.`,
    );
  notice(
    harness,
    `Installing Squeal ${version} in the background. Not watching tests yet. If offline, reconnect and retry with squeal update or start a new session.`,
  );
}

export async function runRuntimeHook(name: string, stdin: string, runtime: NodeJS.ProcessEnv) {
  const root = previous("codex");
  if (root) {
    if (!supported && name === "session-start") console.error(unsupported);
    const file = join(root, "dist/runtime.mjs");
    if (!lstatSync(file, { throwIfNoEntry: false })?.isFile()) {
      if (name === "session-start")
        notice(
          "codex",
          "Rolled back to 0.1.812. No retained Codex runtime. Not watching tests. Run squeal update.",
        );
      return;
    }
    await (await import(pathToFileURL(file).href)).runRuntimeHook(name, stdin, {
      ...runtime,
      PLUGIN_ROOT: root,
    });
    return;
  }
  if (name === "session-start" && selected() && !needsInstall()) {
    // The Rust CLI implements codex-runtime update. As before, only check
    // when due, in a detached process. The fixed adapter owns session pins.
    try {
      scheduleRuntimeUpdate({ env: runtime });
    } catch {
      /* Retry at next SessionStart. */
    }
  }
  hook("codex", name, stdin, withoutOwnCompileCache(runtime));
}

// A direct Pi / OpenCode package import cannot prompt or block on a download.
// Normally install.sh registers the installed entry itself, not this alias.
export async function shim(name: "pi" | "opencode") {
  const current = exists("current") && readlinkSync(join(home, "current"));
  const match = /^versions\/(\d+\.\d+\.\d+)$/.exec(current || "");
  if (!match?.[1] || exists("pending.json") || !exists("previous.json"))
    throw Error(`Squeal is not watching tests. Run install.sh --${name} and restart ${name}.`);
  const dir = env.XDG_DATA_HOME || join(env.HOME || "/", ".local/share");
  const path = join(dir, "squeal", name, match[1], "entry.mjs");
  return (await import(pathToFileURL(path).href)).default;
}
