// src/harness/native.ts
import { spawn as spawn2, spawnSync } from "node:child_process";
import { lstatSync, readFileSync as readFileSync2, readlinkSync } from "node:fs";
import { join as join3 } from "node:path";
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

// src/harness/codex/runtime-update/schedule.ts
import { spawn } from "node:child_process";
import { existsSync } from "node:fs";
import { join as join2 } from "node:path";

// src/harness/codex/runtime-update/paths.ts
import { statSync } from "node:fs";
import { join } from "node:path";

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
  const state = value;
  return state.schema === 1 && typeof state.checkedAt === "string" && typeof state.nextCheckAt === "string" && (state.outcome === "updated" || state.outcome === "current" || state.outcome === "failed") ? value : null;
}
function isDue(state, now) {
  if (state === null) return true;
  const next = Date.parse(state.nextCheckAt);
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

// src/harness/native.ts
var version = "0.2.0";
var installer = join3(import.meta.dirname, "install.sh");
var launcher = join3(import.meta.dirname, "../bin/squeal-launcher");
var env = withoutOwnCompileCache(process.env);
var home = env.SQUEAL_NATIVE_HOME || join3(env.XDG_DATA_HOME || join3(env.HOME || "/", ".local/share"), "squeal/native");
var exists = (name) => !!lstatSync(join3(home, name), { throwIfNoEntry: false });
var install = [installer, "--bootstrap", "--version", version];
var supported = ["linux", "darwin"].includes(process.platform) && ["x64", "arm64"].includes(process.arch);
var unsupported = `Squeal ${version} has no package for ${process.platform}-${process.arch}. Keep Squeal 0.1.812.`;
function selected() {
  return ["pending.json", "current", "previous.json"].some(exists);
}
function pin() {
  const path = join3(home, "rollback-pin");
  return lstatSync(path, { throwIfNoEntry: false })?.isFile() ? readFileSync2(path, "utf8") : void 0;
}
function previous(harness) {
  if (selected()) return;
  if (pin() === "0.1.812") {
    const root2 = join3(home, "rollback/0.1.812");
    if (harness) return join3(root2, harness);
    const cli2 = ["claude-code", "codex", "pi", "opencode", "antigravity"].map((name) => join3(root2, name)).find(
      (dir) => lstatSync(join3(dir, "dist/cli/squeal.mjs"), { throwIfNoEntry: false })?.isFile()
    );
    if (!cli2) throw Error("Missing Squeal 0.1.812. Run squeal update.");
    return cli2;
  }
  if (supported) return;
  const root = join3(import.meta.dirname, "../../0.1.812");
  if (!lstatSync(root, { throwIfNoEntry: false })?.isDirectory()) return;
  for (const name of [".claude-plugin/plugin.json", "runtime.json"]) {
    const path = join3(root, name);
    if (lstatSync(path, { throwIfNoEntry: false })?.isFile() && JSON.parse(readFileSync2(path, "utf8")).version === "0.1.812")
      return root;
  }
}
function runNode(path, args, environment) {
  const argv = ["--disable-warning=ExperimentalWarning", path, ...args];
  if (process.execve && process.platform !== "win32")
    process.execve(process.execPath, [process.execPath, ...argv], environment);
  process.exitCode = spawnSync(process.execPath, argv, { stdio: "inherit", env: environment }).status ?? 1;
}
function needsInstall() {
  if (!selected()) return true;
  if (exists("pending.json") || !exists("previous.json") || !lstatSync(join3(home, "current"), { throwIfNoEntry: false })?.isSymbolicLink())
    return false;
  const match = /^versions\/(\d+\.\d+\.\d+)(-.*)?$/.exec(readlinkSync(join3(home, "current")));
  if (match && `versions/${pin()}` === match[0]) return false;
  const core = match?.[1];
  return !!core && (isNewer(version, core) || version === core && !!match[2]);
}
function cli(args) {
  const old = args[0] !== "update" && previous();
  if (!supported) console.error(unsupported);
  if (old) return runNode(join3(old, "dist/cli/squeal.mjs"), args, env);
  if (!supported) {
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
  const root = previous(harness);
  if (root) {
    if (!supported && event === "session-start") console.error(unsupported);
    const file = join3(root, "dist", `${event}.mjs`);
    if (!lstatSync(file, { throwIfNoEntry: false })?.isFile()) {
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
    process.exitCode = spawnSync("/bin/sh", [launcher, ...args], {
      env: environment,
      input: stdin,
      stdio: ["pipe", "inherit", "inherit"]
    }).status ?? 1;
    return;
  }
  if (event !== "session-start") return;
  const payload = stdin ?? readFileSync2(0, "utf8");
  if (payload.includes('"SubagentStart"')) return;
  if (!supported) return notice(harness, unsupported);
  const child = spawn2(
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
  const root = previous("codex");
  if (root) {
    if (!supported && name === "session-start") console.error(unsupported);
    const file = join3(root, "dist/runtime.mjs");
    if (!lstatSync(file, { throwIfNoEntry: false })?.isFile()) {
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
  const current = exists("current") && readlinkSync(join3(home, "current"));
  const match = /^versions\/(\d+\.\d+\.\d+)$/.exec(current || "");
  if (!match?.[1] || exists("pending.json") || !exists("previous.json"))
    throw Error(`Squeal is not watching tests. Run install.sh --${name} and restart ${name}.`);
  const dir = env.XDG_DATA_HOME || join3(env.HOME || "/", ".local/share");
  const path = join3(dir, "squeal", name, match[1], "entry.mjs");
  return (await import(pathToFileURL(path).href)).default;
}
export {
  cli,
  hook,
  runRuntimeHook,
  shim
};
