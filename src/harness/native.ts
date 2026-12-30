// 032-1170: the released 0.1 CLI imports a plugin's CLI, and the fixed
// Codex adapter imports its runtime. Neither can be taught a new command.
import { spawnSync } from "node:child_process";
import { lstatSync, readFileSync, readlinkSync } from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { withoutOwnCompileCache } from "../core/env/compile-cache.js";
import { scheduleRuntimeUpdate } from "./codex/runtime-update/schedule.js";
import {
  env,
  exists,
  failure,
  home,
  installLater,
  installNow,
  launcher,
  needsInstall,
  pin,
  selected,
  untold,
  version,
  working,
} from "./native-install.js";

/** The background process imports this bundle for it. */
export { install } from "./native-install.js";

const supported =
  ["linux", "darwin"].includes(process.platform) && ["x64", "arm64"].includes(process.arch);
const unsupported = `Squeal ${version} has no package for ${process.platform}-${process.arch}. Keep Squeal 0.1.812.`;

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

export function cli(args: string[]) {
  const update = args[0] === "update";
  let old = !update && previous();
  if (!supported) console.error(unsupported);
  if (!old && !supported) {
    process.exitCode = 1;
    return;
  }
  if (!old && needsInstall(update)) {
    // On stderr: the output of the command itself stays as it is.
    console.error(
      exists("pending.json")
        ? "Squeal: another switch of versions is not finished. Waiting for it, or repairing it if it was cut off."
        : `Squeal: installing ${version}. This takes a few seconds, and Ctrl-C does not stop it.`,
    );
    const { installed, output, error } = installNow(update);
    if (error !== undefined) {
      const kept = !update && working();
      console.error(
        `Squeal ${version} install failed: ${error}\n${kept ? "This command runs the version you have." : "Retry with squeal update."}`,
      );
      if (!kept) {
        process.exitCode = 1;
        return;
      }
    }
    if (installed && update && args.length === 1) {
      process.stdout.write(output);
      return;
    }
    // The repair may have finished a rollback.
    old = !update && previous();
  }
  if (old) return runNode(join(old, "dist/cli/squeal.mjs"), args, env);
  if (!selected() || !process.execve) throw Error("Squeal is unavailable. Rerun install.sh.");
  process.execve("/bin/sh", ["sh", launcher, ...args], env);
}

function notice(harness: string, text: string, event = "SessionStart") {
  const message = `SQUEAL · ${text}`;
  console.log(
    JSON.stringify(
      harness === "antigravity"
        ? { injectSteps: [{ systemMessage: { systemMessage: message } }] }
        : { hookSpecificOutput: { hookEventName: event, additionalContext: message } },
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
  const prompt = event === "user-prompt-submit" || event === "pre-invocation";
  if (event !== "session-start" && !prompt) return;
  const payload = stdin ?? readFileSync(0, "utf8");
  if (prompt) {
    if (supported) failedSince(harness, payload);
    return;
  }
  if (payload.includes('"SubagentStart"')) return;
  if (!supported) return notice(harness, unsupported);
  const last = failure();
  const interrupted = exists("pending.json");
  const kept = working();
  try {
    installLater(harness, payload, environment);
  } catch (error) {
    return notice(harness, `${unfinished((error as Error).message)} ${advice}`);
  }
  if (last !== undefined)
    return notice(harness, `${unfinished(last)} Trying again in the background. ${advice}`);
  if (kept)
    return notice(
      harness,
      `Updating to Squeal ${version} in the background. Restart open sessions if validation stops.`,
    );
  notice(
    harness,
    interrupted
      ? "Finishing or repairing a switch of versions in the background. Not watching tests yet. If it fails, the next session says why."
      : `Installing Squeal ${version} in the background. Not watching tests yet. If it fails, your next prompt says why.`,
  );
}

const advice = "To retry and see the result, run: squeal update";
const unfinished = (why: string) =>
  working()
    ? `The update to Squeal ${version} failed, so the version you have goes on: ${why}`
    : `Not watching tests: Squeal ${version} is not installed. The last attempt failed: ${why}`;

// The start of this session announced an installation. It is over, and failed.
function failedSince(harness: string, payload: string) {
  let session = "";
  try {
    const input = JSON.parse(payload);
    session = String(input.session_id ?? input.conversationId ?? "");
  } catch {
    // Then it counts as one session without a name.
  }
  const why = untold(session);
  if (why !== undefined) notice(harness, `${unfinished(why)}\n${advice}`, "UserPromptSubmit");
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
