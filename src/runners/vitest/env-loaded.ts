import { AsyncLocalStorage } from "node:async_hooks";
import childProcess, { type ChildProcess } from "node:child_process";
import { subscribe } from "node:diagnostics_channel";
import fs from "node:fs";
import { createRequire, registerHooks, syncBuiltinESMExports } from "node:module";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { observeRecorder } from "../observe/runtime.js";
import { ConfigRecorder } from "./config-reads.js";

// Global setup runs inside the host, not in an observed Vitest worker. Only
// during execution, remove the proof of any file read here for the life of
// this instance. Never instrument an in-process adapter in somebody's CLI.
export type Loaded = Map<string, string | null>;
const running = new AsyncLocalStorage<Loaded>();
/** Row 032-1360: of this process, for the start of an instance and for its global setup. Never both at once. */
const readers = { config: new ConfigRecorder(), setup: new ConfigRecorder() };
const reader = () => (readers.setup.active ? readers.setup : readers.config);
// Before the host loads the project's Vitest or any of its dependencies.
// A preload could have run even earlier.
export function observeSetup(since: number) {
  const recorder = observeRecorder();
  if (recorder) observeReads(recorder);
  let prior: Loaded | undefined;
  return () => {
    const previous = prior;
    prior = new Map(); // A failed start cannot certify the next one.
    return { since: recorder ? since : undefined, previous, loaded: prior, readers };
  };
}

/** The functions whose callback runs without the stack of its caller. */
const LATER = ["readdir", "opendir", "readFile", "open", "stat", "lstat", "access", "realpath"];

function observeReads(recorder: string) {
  const { wrapFs } = createRequire(import.meta.url)(join(recorder, "../fs.cjs"));
  const calls = { name: "", kind: "" };
  const marked = new AsyncLocalStorage<NonNullable<ReturnType<ConfigRecorder["caller"]>>>();
  wrapFs({
    calls,
    scoped(path: unknown) {
      const files = running.getStore();
      if (!files?.size && !reader().active) return null;
      const file = path instanceof URL ? fileURLToPath(path) : resolve(String(path));
      return files?.has(file) || reader().wants(file) ? file : null;
    },
    record(kind: string, file: string) {
      if (kind === "f" || kind === "s") running.getStore()?.delete(file);
      reader().record(kind, calls.name, file, marked.getStore());
    },
  });
  for (const name of LATER) {
    around(fs, name, (args, call) => {
      if (!reader().active || marked.getStore() || !reader().follows(args[0])) return call();
      const caller = reader().caller();
      return caller === null ? call() : marked.run(caller, call);
    });
  }
  around(fs.promises, "writeFile", ([file, text], call) => {
    if (typeof file === "string" && typeof text === "string") reader().copies(file, text);
    return call();
  });
  // Node reads it with no call of `fs`.
  around(process, "loadEnvFile", ([file = ".env"], call) => {
    try {
      const at = file instanceof URL ? fileURLToPath(file) : resolve(String(file));
      reader().record("f", "loadEnvFile", at);
    } catch {
      // Node says what is wrong with it.
    }
    return call();
  });
  observeChildren();
  registerHooks({
    resolve(specifier, context, next) {
      if (!reader().active) return next(specifier, context);
      const { parentURL } = context;
      const parent = parentURL?.startsWith("file:") ? fileURLToPath(parentURL) : null;
      try {
        const found = next(specifier, context);
        if (found.url.startsWith("file:")) reader().loads(fileURLToPath(found.url), parent);
        return found;
      } catch (error) {
        // A path that leads nowhere, which the configuration can have handled.
        if (parent !== null && /^(?:\.{0,2}\/|file:)/.test(specifier))
          reader().loads(fileURLToPath(new URL(specifier, parentURL)), parent);
        throw error;
      }
    },
  });
  syncBuiltinESMExports();
}

/** The processes of the configuration, those that it waits for in place and the others. */
function observeChildren() {
  const starts = () => reader().active && reader().caller() !== null;
  for (const name of ["spawnSync", "execFileSync", "execSync"]) {
    around(childProcess, name, (_, call) => {
      const ends = starts() ? reader().children.begins() : undefined;
      try {
        return call();
      } finally {
        ends?.();
      }
    });
  }
  subscribe("child_process", (message) => {
    if (starts()) reader().children.follow((message as { process: ChildProcess }).process);
  });
}

type Call = (...args: unknown[]) => unknown;

/** Puts `see` around a function, which keeps its own properties, as `util.promisify` needs them. */
function around(
  target: object,
  name: string,
  see: (args: unknown[], call: () => unknown) => unknown,
) {
  const original = Reflect.get(target, name) as Call | undefined;
  if (typeof original !== "function") return;
  const wrapped = function (this: unknown, ...args: unknown[]) {
    return see(args, () => original.apply(this, args));
  };
  Object.defineProperties(wrapped, Object.getOwnPropertyDescriptors(original));
  Reflect.set(target, name, wrapped);
}

export function observingSetup<T>(files: Loaded, run: () => T): T {
  return running.run(files, run);
}
