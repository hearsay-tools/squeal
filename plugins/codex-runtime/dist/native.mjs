// src/harness/native.ts
import { spawn, spawnSync } from "node:child_process";
import { lstatSync, readFileSync, readlinkSync } from "node:fs";
import { join } from "node:path";

// src/core/env/compile-cache.ts
var COMPILE_CACHE = "NODE_COMPILE_CACHE";
var OWN_COMPILE_CACHE = "SQUEAL_OWN_COMPILE_CACHE";
function hasOwnCompileCache(env2) {
  return env2[OWN_COMPILE_CACHE] === "1";
}
function withoutOwnCompileCache(env2) {
  if (!hasOwnCompileCache(env2)) return env2;
  const { [COMPILE_CACHE]: _cache, [OWN_COMPILE_CACHE]: _own, ...rest } = env2;
  return rest;
}

// src/harness/codex/adapter/layout.ts
var VERSION = /^\d+\.\d+\.\d+$/;
function isNewer(version2, than) {
  const a = parts(version2);
  const b = parts(than);
  if (a === null || b === null) return false;
  for (let i = 0; i < a.length; i++) {
    if (a[i] !== b[i]) return (a[i] ?? 0) > (b[i] ?? 0);
  }
  return false;
}
function parts(version2) {
  return VERSION.test(version2) ? version2.split(".").map(Number) : null;
}

// src/harness/native.ts
var version = "0.2.0";
var installer = join(import.meta.dirname, "install.sh");
var launcher = join(import.meta.dirname, "../bin/squeal-launcher");
var env = withoutOwnCompileCache(process.env);
var home = env.SQUEAL_NATIVE_HOME || join(env.XDG_DATA_HOME || join(env.HOME || "/", ".local/share"), "squeal/native");
var exists = (name) => !!lstatSync(join(home, name), { throwIfNoEntry: false });
var install = [installer, "--bootstrap", "--version", version];
var supported = ["linux", "darwin"].includes(process.platform) && ["x64", "arm64"].includes(process.arch);
var unsupported = `Squeal ${version} has no package for ${process.platform}-${process.arch}. Keep Squeal 0.1.812.`;
function selected() {
  return ["pending.json", "current", "previous.json"].some(exists);
}
function needsInstall() {
  if (!selected()) return true;
  if (exists("pending.json") || !exists("previous.json") || !lstatSync(join(home, "current"), { throwIfNoEntry: false })?.isSymbolicLink())
    return false;
  const match = /^versions\/(\d+\.\d+\.\d+)(-.*)?$/.exec(readlinkSync(join(home, "current")));
  const core = match?.[1];
  return !!core && (isNewer(version, core) || version === core && !!match[2]);
}
function cli(args) {
  if (!supported) {
    console.error(unsupported);
    process.exitCode = 1;
    return;
  }
  if (needsInstall()) {
    const result = spawnSync("/bin/sh", install, {
      env,
      stdio: ["ignore", "pipe", "pipe"],
      encoding: "utf8"
    });
    if (result.status !== 0) {
      console.error(
        `Squeal ${version} install failed: ${result.error?.message ?? result.stderr.trim()}. Retry with squeal update.`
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
function notice(harness, text) {
  const message = `SQUEAL \xB7 ${text}`;
  console.log(
    JSON.stringify(
      harness === "antigravity" ? { injectSteps: [{ systemMessage: { systemMessage: message } }] } : { hookSpecificOutput: { hookEventName: "SessionStart", additionalContext: message } }
    )
  );
}
function hook(harness, event, stdin, environment = env) {
  const args = ["hook", harness, event];
  if (selected() && (event !== "session-start" || !needsInstall())) {
    if (stdin === void 0 && process.execve)
      process.execve("/bin/sh", ["sh", launcher, ...args], environment);
    process.exitCode = spawnSync("/bin/sh", [launcher, ...args], {
      env: environment,
      input: stdin,
      stdio: ["pipe", "inherit", "inherit"]
    }).status ?? 1;
    return;
  }
  if (event !== "session-start") return;
  const payload = stdin ?? readFileSync(0, "utf8");
  if (payload.includes('"SubagentStart"')) return;
  if (!supported) return notice(harness, unsupported);
  const child = spawn(
    "/bin/sh",
    [
      "-c",
      'sh "$1" --bootstrap --version "$2" && exec sh "$3" hook "$4" session-start',
      "squeal",
      installer,
      version,
      launcher,
      harness
    ],
    { detached: true, env: environment, stdio: ["pipe", "ignore", "ignore"] }
  );
  child.on("error", () => void 0);
  child.stdin.on("error", () => void 0);
  child.stdin.end(payload);
  child.unref();
  if (selected())
    return notice(
      harness,
      `Updating to Squeal ${version} in the background. Restart open sessions if validation stops.`
    );
  notice(
    harness,
    `Installing Squeal ${version} in the background. Not watching tests yet. If offline, reconnect and retry with squeal update or start a new session.`
  );
}
async function runRuntimeHook(name, stdin, runtime) {
  hook(
    "codex",
    name,
    stdin,
    withoutOwnCompileCache({ ...runtime, PLUGIN_ROOT: runtime.SQUEAL_ADAPTER_ROOT })
  );
}
export {
  cli,
  hook,
  runRuntimeHook
};
