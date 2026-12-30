// 032-1170: which program is selected, and the installation that a hook or a
// command starts. It runs in a process of its own: a hook has two seconds, and
// Ctrl-C must not stop a switch half way. What it ends with is on disk, so the
// next hook can say it: nobody sees the output of a background process.
import { spawn, spawnSync } from "node:child_process";
import {
  accessSync,
  constants,
  lstatSync,
  mkdirSync,
  openSync,
  readFileSync,
  readlinkSync,
  renameSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { join } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { withoutOwnCompileCache } from "../core/env/compile-cache.js";
import { isNewer } from "./codex/adapter/layout.js";

declare const __SQUEAL_VERSION__: string;
export const version = __SQUEAL_VERSION__;
export const env = withoutOwnCompileCache(process.env);
const HOME = env.HOME || "/";
export const home =
  env.SQUEAL_NATIVE_HOME || join(env.XDG_DATA_HOME || join(HOME, ".local/share"), "squeal/native");
const state = join(env.XDG_STATE_HOME || join(HOME, ".local/state"), "squeal");
const installer = join(import.meta.dirname, "install.sh");
export const launcher = join(import.meta.dirname, "../bin/squeal-launcher");
export const exists = (name: string) => !!lstatSync(join(home, name), { throwIfNoEntry: false });

// The launcher checks the journal, pointer, parent directories and version.
// A broken selection must never look like an invitation to install over it.
export const selected = () => ["pending.json", "current", "previous.json"].some(exists);

// Set only by an explicit rollback. This lives outside every refreshable
// cache. A journal or a selected program always takes precedence over TS.
export function pin() {
  const path = join(home, "rollback-pin");
  return lstatSync(path, { throwIfNoEntry: false })?.isFile()
    ? readFileSync(path, "utf8")
    : undefined;
}

/** `update`: the user asks for it by name, which ends an earlier rollback. */
export function needsInstall(update = false) {
  // A switch at work or one that was cut off: the installer knows which, waits
  // for the first and repairs the second.
  if (exists("pending.json")) return true;
  if (!selected()) return update || pin() !== "0.1.812";
  if (
    !exists("previous.json") ||
    !lstatSync(join(home, "current"), { throwIfNoEntry: false })?.isSymbolicLink()
  )
    return false;
  const match = /^versions\/(\d+\.\d+\.\d+)(-.*)?$/.exec(readlinkSync(join(home, "current")));
  if (match && `versions/${pin()}` === match[0]) return false;
  const core = match?.[1];
  return !!core && (isNewer(version, core) || (version === core && !!match[2]));
}
/** An installed program that an update has not replaced yet. */
export const working = () =>
  exists("current") && exists("previous.json") && !exists("pending.json");

/** What the last installation ended with. A success leaves no record. */
interface Outcome {
  readonly version: string;
  readonly pid?: number;
  readonly at: number;
  readonly error?: string;
  /** The sessions whose prompt has carried `error`. */
  readonly told?: readonly string[];
}
const record = join(state, "install.json");
function outcome(): Outcome | undefined {
  try {
    const found = JSON.parse(readFileSync(record, "utf8"));
    return found?.version === version && typeof found.at === "number" ? found : undefined;
  } catch {
    // None, or one that a later attempt replaces.
  }
}
function save(next: Outcome) {
  const file = `${record}.${process.pid}`;
  writeFileSync(file, JSON.stringify(next), { mode: 0o600 });
  renameSync(file, record);
}
// Longer than a slow download and the wait for the tests that still run.
const LIMIT = 15 * 60_000;
function busy(last = outcome()) {
  if (!last?.pid || last.pid === process.pid || Date.now() - last.at > LIMIT) return false;
  try {
    process.kill(last.pid, 0);
    return true;
  } catch (error) {
    return (error as NodeJS.ErrnoException).code === "EPERM";
  }
}

/** Why the last installation did not finish; undefined when it did or still runs. */
export function failure() {
  const last = outcome();
  if (!last || busy(last)) return;
  return last.error ?? "it was cut off before it ended";
}
/** `failure`, once for each session: the attempt that its start announced has failed. */
export function untold(session: string) {
  const last = outcome();
  if (!last?.error || last.told?.includes(session)) return;
  try {
    save({ ...last, told: [...(last.told ?? []), session].slice(-64) });
  } catch {
    // It says so again at the next prompt.
  }
  return last.error;
}

interface Result {
  readonly installed: boolean;
  readonly output: string;
  readonly error?: string;
}
const parameters = (harness: string, update: boolean) => [
  "--input-type=module",
  "-e",
  "import(process.argv[1]).then((m) => m.install(process.argv[2], process.argv[3] === 'update'))",
  import.meta.url,
  harness,
  update ? "update" : "",
];

/** From a command, which waits. Ctrl-C ends the command, not the switch. */
export function installNow(update: boolean): Result {
  const options = {
    env,
    encoding: "utf8" as const,
    stdio: ["ignore", "pipe", "ignore"] as ["ignore", "pipe", "ignore"],
    detached: true,
  };
  const { stdout, error, status, signal } = spawnSync(
    process.execPath,
    parameters("", update),
    options,
  );
  try {
    return JSON.parse(stdout);
  } catch {
    const why = error?.message ?? `the installer ended with ${signal ?? status}`;
    return { installed: false, output: "", error: why };
  }
}

/** From a hook, which does not wait. Throws when nothing could be recorded. */
export function installLater(harness: string, payload: string, environment: NodeJS.ProcessEnv) {
  mkdirSync(state, { recursive: true });
  accessSync(state, constants.W_OK);
  // The download and the initial registration both outlive this hook. The
  // payload travels by pipe, not in argv, the environment or a file.
  const child = spawn(process.execPath, parameters(harness, false), {
    detached: true,
    env: environment,
    stdio: ["pipe", "ignore", "ignore"],
  });
  child.on("error", () => undefined);
  child.stdin.on("error", () => undefined);
  child.stdin.end(payload);
  child.unref();
}

function run(...args: string[]) {
  const result = spawnSync("/bin/sh", [installer, ...args], {
    env,
    encoding: "utf8",
    stdio: ["ignore", "pipe", "pipe"],
    maxBuffer: 32 << 20,
  });
  if (result.status === 0) return result.stdout;
  // Before its last words the installer lists what it is about to stop.
  const said = result.stderr?.trim() ?? "";
  const at = said.lastIndexOf("squeal install: ");
  const words = at < 0 ? said : said.slice(at + "squeal install: ".length);
  const ended = `the installer ended with ${result.signal ?? result.status}`;
  throw Error(result.error?.message ?? (words || ended));
}
const OTHER = /in progress|installation changed; retry/;

/** The process that `installNow` and `installLater` start. */
export async function install(harness: string, update: boolean) {
  const payload = harness ? readFileSync(0, "utf8") : "";
  const until = Date.now() + LIMIT;
  let installed = false;
  let output = "";
  let error: string | undefined;
  try {
    mkdirSync(state, { recursive: true });
    // Two sessions can start at once. The second finds the work done.
    while (busy() && Date.now() < until) await sleep(500);
    save({ version, pid: process.pid, at: Date.now() });
    for (;;) {
      try {
        // Repair alone first: what it finishes can be a rollback, and that
        // choice must hold.
        if (exists("pending.json")) output += run("--recover");
        if (needsInstall(update)) {
          output += run("--bootstrap", "--version", version);
          installed = true;
        }
        break;
      } catch (e) {
        // Another installer, started by hand or by `squeal update`.
        if (!OTHER.test((e as Error).message) || Date.now() >= until) throw e;
        await sleep(1000);
      }
    }
  } catch (e) {
    // One that was ended after its last step has installed all the same.
    if (needsInstall(update)) error = (e as Error).message;
  }
  try {
    if (error === undefined) rmSync(record, { force: true });
    else if (!busy()) save({ version, at: Date.now(), error });
  } catch {
    // An unwritable folder: the hook that starts the next attempt says so.
  }
  if (!harness) {
    const result: Result = { installed, output, ...(error === undefined ? {} : { error }) };
    process.stdout.write(JSON.stringify(result));
    return;
  }
  // Also after a failed update: the session belongs to the version it keeps.
  if (!working()) return;
  // There is no harness to receive output. Fail writes so this call cannot
  // acknowledge a report that the next hook should deliver.
  const closed = openSync("/dev/null", "r");
  spawnSync("/bin/sh", [launcher, "hook", harness, "session-start"], {
    env: { ...process.env, SQUEAL_BACKGROUND_REGISTRATION: "1" },
    input: payload,
    stdio: ["pipe", closed, closed],
  });
}
