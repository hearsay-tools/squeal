// src/harness/native.ts
import { spawnSync as spawnSync2 } from "node:child_process";
import { lstatSync as lstatSync2, readFileSync as readFileSync3, readlinkSync as readlinkSync2 } from "node:fs";
import { join as join4 } from "node:path";
import { pathToFileURL } from "node:url";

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

// src/harness/codex/runtime-update/schedule.ts
import { spawn } from "node:child_process";
import { existsSync } from "node:fs";
import { join as join2 } from "node:path";

// src/harness/codex/runtime-update/paths.ts
import { statSync } from "node:fs";
import { join } from "node:path";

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

// src/harness/codex/adapter/manifest.ts
var PLUGIN_MANIFEST = ".codex-plugin/plugin.json";
var RUNTIME_ENTRY = "dist/runtime.mjs";
var RUNTIME_HOOKS = [
  "session-start",
  "user-prompt-submit",
  "pre-tool-use",
  "post-tool-use",
  "stop",
  "stop-slow",
  "subagent-start",
  "subagent-stop",
  "interrupt",
  "session-end"
];
var REQUIRED_ENTRIES = [
  PLUGIN_MANIFEST,
  RUNTIME_ENTRY,
  "dist/cli/squeal.mjs",
  ...RUNTIME_HOOKS.map((name) => `dist/${name}.mjs`),
  "skills/squeal/SKILL.md",
  "bin/squeal-launcher"
];

// src/harness/codex/adapter/selection.ts
import { DatabaseSync } from "node:sqlite";

// src/harness/codex/adapter/store.ts
var SEED = "seed";

// src/harness/codex/runtime-update/paths.ts
var updateStateFile = (data) => join(data, "runtime", "update.json");
function isAdapterRoot(root) {
  try {
    return statSync(join(root, "hooks", "hooks.json")).isFile() && statSync(join(root, SEED)).isDirectory();
  } catch {
    return false;
  }
}

// src/harness/codex/runtime-update/state.ts
import { readFileSync } from "node:fs";
var CHECK_INTERVAL_MS = 60 * 6e4;
var TRANSIENT_RETRY_MS = 5 * 6e4;
var FAILURE_RETRY_MS = 60 * 6e4;
function readUpdateState(data) {
  let value;
  try {
    value = JSON.parse(readFileSync(updateStateFile(data), "utf8"));
  } catch {
    return null;
  }
  if (typeof value !== "object" || value === null) return null;
  const state2 = value;
  return state2.schema === 1 && typeof state2.checkedAt === "string" && typeof state2.nextCheckAt === "string" && (state2.outcome === "updated" || state2.outcome === "current" || state2.outcome === "failed") ? value : null;
}
function isDue(state2, now) {
  if (state2 === null) return true;
  const next = Date.parse(state2.nextCheckAt);
  return Number.isNaN(next) || next <= now || next - now > CHECK_INTERVAL_MS;
}

// src/harness/codex/runtime-update/schedule.ts
var ADAPTER_ROOT_ENV = "SQUEAL_ADAPTER_ROOT";
var CLI = join2("dist", "cli", "squeal.mjs");
function scheduleRuntimeUpdate(options) {
  const { env: env2 } = options;
  const adapter = env2[ADAPTER_ROOT_ENV] ?? "";
  const runtime = env2.PLUGIN_ROOT ?? "";
  const data = env2.PLUGIN_DATA ?? "";
  if (adapter === "" || runtime === "" || data === "" || !isAdapterRoot(adapter)) return null;
  if (!isDue(readUpdateState(data), (options.now ?? Date.now)())) return null;
  const cli2 = join2(runtime, CLI);
  if (!existsSync(cli2)) return null;
  const args = [
    cli2,
    "codex-runtime",
    "update",
    "--plugin-root",
    adapter,
    "--data",
    data,
    "--background"
  ];
  (options.start ?? startDetached)(process.execPath, args, env2);
  return args;
}
function startDetached(file, args, env2) {
  const child = spawn(file, args, { cwd: env2.PLUGIN_DATA, detached: true, stdio: "ignore", env: env2 });
  child.on("error", () => void 0);
  child.unref();
}

// src/harness/native-install.ts
import { spawn as spawn2, spawnSync } from "node:child_process";
import {
  accessSync,
  constants,
  lstatSync,
  mkdirSync,
  openSync,
  readFileSync as readFileSync2,
  readlinkSync,
  renameSync,
  rmSync,
  writeFileSync
} from "node:fs";
import { join as join3 } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
var version = "0.2.0";
var env = withoutOwnCompileCache(process.env);
var HOME = env.HOME || "/";
var home = env.SQUEAL_NATIVE_HOME || join3(env.XDG_DATA_HOME || join3(HOME, ".local/share"), "squeal/native");
var state = join3(env.XDG_STATE_HOME || join3(HOME, ".local/state"), "squeal");
var installer = join3(import.meta.dirname, "install.sh");
var launcher = join3(import.meta.dirname, "../bin/squeal-launcher");
var exists = (name) => !!lstatSync(join3(home, name), { throwIfNoEntry: false });
var selected = () => ["pending.json", "current", "previous.json"].some(exists);
function pin() {
  const path = join3(home, "rollback-pin");
  return lstatSync(path, { throwIfNoEntry: false })?.isFile() ? readFileSync2(path, "utf8") : void 0;
}
function needsInstall(update = false) {
  if (exists("pending.json")) return true;
  if (!selected()) return update || pin() !== "0.1.812";
  if (!exists("previous.json") || !lstatSync(join3(home, "current"), { throwIfNoEntry: false })?.isSymbolicLink())
    return false;
  const match = /^versions\/(\d+\.\d+\.\d+)(-.*)?$/.exec(readlinkSync(join3(home, "current")));
  if (match && `versions/${pin()}` === match[0]) return false;
  const core = match?.[1];
  return !!core && (isNewer(version, core) || version === core && !!match[2]);
}
var working = () => exists("current") && exists("previous.json") && !exists("pending.json");
var record = join3(state, "install.json");
function outcome() {
  try {
    const found = JSON.parse(readFileSync2(record, "utf8"));
    return found?.version === version && typeof found.at === "number" ? found : void 0;
  } catch {
  }
}
function save(next) {
  const file = `${record}.${process.pid}`;
  writeFileSync(file, JSON.stringify(next), { mode: 384 });
  renameSync(file, record);
}
var LIMIT = 15 * 6e4;
function busy(last = outcome()) {
  if (!last?.pid || last.pid === process.pid || Date.now() - last.at > LIMIT) return false;
  try {
    process.kill(last.pid, 0);
    return true;
  } catch (error) {
    return error.code === "EPERM";
  }
}
function failure() {
  const last = outcome();
  if (!last || busy(last)) return;
  return last.error ?? "it was cut off before it ended";
}
function untold(session) {
  const last = outcome();
  if (!last?.error || last.told?.includes(session)) return;
  try {
    save({ ...last, told: [...last.told ?? [], session].slice(-64) });
  } catch {
  }
  return last.error;
}
var parameters = (harness, update) => [
  "--input-type=module",
  "-e",
  "import(process.argv[1]).then((m) => m.install(process.argv[2], process.argv[3] === 'update'))",
  import.meta.url,
  harness,
  update ? "update" : ""
];
function installNow(update) {
  const options = {
    env,
    encoding: "utf8",
    stdio: ["ignore", "pipe", "ignore"],
    detached: true
  };
  const { stdout, error, status, signal } = spawnSync(
    process.execPath,
    parameters("", update),
    options
  );
  try {
    return JSON.parse(stdout);
  } catch {
    const why = error?.message ?? `the installer ended with ${signal ?? status}`;
    return { installed: false, output: "", error: why };
  }
}
function installLater(harness, payload, environment) {
  mkdirSync(state, { recursive: true });
  accessSync(state, constants.W_OK);
  const child = spawn2(process.execPath, parameters(harness, false), {
    detached: true,
    env: environment,
    stdio: ["pipe", "ignore", "ignore"]
  });
  child.on("error", () => void 0);
  child.stdin.on("error", () => void 0);
  child.stdin.end(payload);
  child.unref();
}
function run(...args) {
  const result = spawnSync("/bin/sh", [installer, ...args], {
    env,
    encoding: "utf8",
    stdio: ["ignore", "pipe", "pipe"],
    maxBuffer: 32 << 20
  });
  if (result.status === 0) return result.stdout;
  const said = result.stderr?.trim() ?? "";
  const at = said.lastIndexOf("squeal install: ");
  const words = at < 0 ? said : said.slice(at + "squeal install: ".length);
  const ended = `the installer ended with ${result.signal ?? result.status}`;
  throw Error(result.error?.message ?? (words || ended));
}
var OTHER = /in progress|installation changed; retry/;
async function install(harness, update) {
  const payload = harness ? readFileSync2(0, "utf8") : "";
  const until = Date.now() + LIMIT;
  let installed = false;
  let output = "";
  let error;
  try {
    mkdirSync(state, { recursive: true });
    while (busy() && Date.now() < until) await sleep(500);
    save({ version, pid: process.pid, at: Date.now() });
    for (; ; ) {
      try {
        if (exists("pending.json")) output += run("--recover");
        if (needsInstall(update)) {
          output += run("--bootstrap", "--version", version);
          installed = true;
        }
        break;
      } catch (e) {
        if (!OTHER.test(e.message) || Date.now() >= until) throw e;
        await sleep(1e3);
      }
    }
  } catch (e) {
    if (needsInstall(update)) error = e.message;
  }
  try {
    if (error === void 0) rmSync(record, { force: true });
    else if (!busy()) save({ version, at: Date.now(), error });
  } catch {
  }
  if (!harness) {
    const result = { installed, output, ...error === void 0 ? {} : { error } };
    process.stdout.write(JSON.stringify(result));
    return;
  }
  if (!working()) return;
  const closed = openSync("/dev/null", "r");
  spawnSync("/bin/sh", [launcher, "hook", harness, "session-start"], {
    env: { ...process.env, SQUEAL_BACKGROUND_REGISTRATION: "1" },
    input: payload,
    stdio: ["pipe", closed, closed]
  });
}

// src/harness/native.ts
var supported = ["linux", "darwin"].includes(process.platform) && ["x64", "arm64"].includes(process.arch);
var unsupported = `Squeal ${version} has no package for ${process.platform}-${process.arch}. Keep Squeal 0.1.812.`;
function previous(harness) {
  if (selected()) return;
  if (pin() === "0.1.812") {
    const root2 = join4(home, "rollback/0.1.812");
    if (harness) return join4(root2, harness);
    const cli2 = ["claude-code", "codex", "pi", "opencode", "antigravity"].map((name) => join4(root2, name)).find(
      (dir) => lstatSync2(join4(dir, "dist/cli/squeal.mjs"), { throwIfNoEntry: false })?.isFile()
    );
    if (!cli2) throw Error("Missing Squeal 0.1.812. Run squeal update.");
    return cli2;
  }
  if (supported) return;
  const root = join4(import.meta.dirname, "../../0.1.812");
  if (!lstatSync2(root, { throwIfNoEntry: false })?.isDirectory()) return;
  for (const name of [".claude-plugin/plugin.json", "runtime.json"]) {
    const path = join4(root, name);
    if (lstatSync2(path, { throwIfNoEntry: false })?.isFile() && JSON.parse(readFileSync3(path, "utf8")).version === "0.1.812")
      return root;
  }
}
function runNode(path, args, environment) {
  const argv = ["--disable-warning=ExperimentalWarning", path, ...args];
  if (process.execve && process.platform !== "win32")
    process.execve(process.execPath, [process.execPath, ...argv], environment);
  process.exitCode = spawnSync2(process.execPath, argv, { stdio: "inherit", env: environment }).status ?? 1;
}
function cli(args) {
  const update = args[0] === "update";
  let old = !update && previous();
  if (!supported) console.error(unsupported);
  if (!old && !supported) {
    process.exitCode = 1;
    return;
  }
  if (!old && needsInstall(update)) {
    console.error(
      exists("pending.json") ? "Squeal: another switch of versions is not finished. Waiting for it, or repairing it if it was cut off." : `Squeal: installing ${version}. This takes a few seconds, and Ctrl-C does not stop it.`
    );
    const { installed, output, error } = installNow(update);
    if (error !== void 0) {
      const kept = !update && working();
      console.error(
        `Squeal ${version} install failed: ${error}
${kept ? "This command runs the version you have." : "Retry with squeal update."}`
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
    old = !update && previous();
  }
  if (old) return runNode(join4(old, "dist/cli/squeal.mjs"), args, env);
  if (!selected() || !process.execve) throw Error("Squeal is unavailable. Rerun install.sh.");
  process.execve("/bin/sh", ["sh", launcher, ...args], env);
}
function notice(harness, text, event = "SessionStart") {
  const message = `SQUEAL \xB7 ${text}`;
  console.log(
    JSON.stringify(
      harness === "antigravity" ? { injectSteps: [{ systemMessage: { systemMessage: message } }] } : { hookSpecificOutput: { hookEventName: event, additionalContext: message } }
    )
  );
}
function hook(harness, event, stdin, environment = env) {
  const root = previous(harness);
  if (root) {
    if (!supported && event === "session-start") console.error(unsupported);
    const file = join4(root, "dist", `${event}.mjs`);
    if (!lstatSync2(file, { throwIfNoEntry: false })?.isFile()) {
      if (event === "session-start")
        notice(
          harness,
          "Rolled back to 0.1.812. No retained plugin for this tool. Not watching tests. Run squeal update."
        );
      return;
    }
    return runNode(file, [], { ...environment, CLAUDE_PLUGIN_ROOT: root });
  }
  const args = ["hook", harness, event];
  if (selected() && (event !== "session-start" || !needsInstall())) {
    if (stdin === void 0 && process.execve)
      process.execve("/bin/sh", ["sh", launcher, ...args], environment);
    process.exitCode = spawnSync2("/bin/sh", [launcher, ...args], {
      env: environment,
      input: stdin,
      stdio: ["pipe", "inherit", "inherit"]
    }).status ?? 1;
    return;
  }
  const prompt = event === "user-prompt-submit" || event === "pre-invocation";
  if (event !== "session-start" && !prompt) return;
  const payload = stdin ?? readFileSync3(0, "utf8");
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
    return notice(harness, `${unfinished(error.message)} ${advice}`);
  }
  if (last !== void 0)
    return notice(harness, `${unfinished(last)} Trying again in the background. ${advice}`);
  if (kept)
    return notice(
      harness,
      `Updating to Squeal ${version} in the background. Restart open sessions if validation stops.`
    );
  notice(
    harness,
    interrupted ? "Finishing or repairing a switch of versions in the background. Not watching tests yet. If it fails, the next session says why." : `Installing Squeal ${version} in the background. Not watching tests yet. If it fails, your next prompt says why.`
  );
}
var advice = "To retry and see the result, run: squeal update";
var unfinished = (why) => working() ? `The update to Squeal ${version} failed, so the version you have goes on: ${why}` : `Not watching tests: Squeal ${version} is not installed. The last attempt failed: ${why}`;
function failedSince(harness, payload) {
  let session = "";
  try {
    const input = JSON.parse(payload);
    session = String(input.session_id ?? input.conversationId ?? "");
  } catch {
  }
  const why = untold(session);
  if (why !== void 0) notice(harness, `${unfinished(why)}
${advice}`, "UserPromptSubmit");
}
async function runRuntimeHook(name, stdin, runtime) {
  const root = previous("codex");
  if (root) {
    if (!supported && name === "session-start") console.error(unsupported);
    const file = join4(root, "dist/runtime.mjs");
    if (!lstatSync2(file, { throwIfNoEntry: false })?.isFile()) {
      if (name === "session-start")
        notice(
          "codex",
          "Rolled back to 0.1.812. No retained Codex runtime. Not watching tests. Run squeal update."
        );
      return;
    }
    await (await import(pathToFileURL(file).href)).runRuntimeHook(name, stdin, {
      ...runtime,
      PLUGIN_ROOT: root
    });
    return;
  }
  if (name === "session-start" && selected() && !needsInstall()) {
    try {
      scheduleRuntimeUpdate({ env: runtime });
    } catch {
    }
  }
  hook("codex", name, stdin, withoutOwnCompileCache(runtime));
}
async function shim(name) {
  const current = exists("current") && readlinkSync2(join4(home, "current"));
  const match = /^versions\/(\d+\.\d+\.\d+)$/.exec(current || "");
  if (!match?.[1] || exists("pending.json") || !exists("previous.json"))
    throw Error(`Squeal is not watching tests. Run install.sh --${name} and restart ${name}.`);
  const dir = env.XDG_DATA_HOME || join4(env.HOME || "/", ".local/share");
  const path = join4(dir, "squeal", name, match[1], "entry.mjs");
  return (await import(pathToFileURL(path).href)).default;
}
export {
  cli,
  hook,
  install,
  runRuntimeHook,
  shim
};
