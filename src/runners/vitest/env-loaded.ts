import { AsyncLocalStorage } from "node:async_hooks";
import { createRequire, syncBuiltinESMExports } from "node:module";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { observeRecorder } from "../observe/runtime.js";

// Global setup runs inside the host, not in an observed Vitest worker. Only
// during execution, remove the proof of any file read here for the life of
// this instance. Never instrument an in-process adapter in somebody's CLI.
export type Loaded = Map<string, string | null>;
const running = new AsyncLocalStorage<Loaded>();
// Before the host loads the project's Vitest or any of its dependencies.
// A preload could have run even earlier.
export function observeSetup(since: number) {
  const recorder = observeRecorder();
  if (recorder) observeReads(recorder);
  let prior: Loaded | undefined;
  return () => {
    const previous = prior;
    prior = new Map(); // A failed start cannot certify the next one.
    return { since: recorder ? since : undefined, previous, loaded: prior };
  };
}

function observeReads(recorder: string) {
  const { wrapFs } = createRequire(import.meta.url)(join(recorder, "../fs.cjs"));
  wrapFs({
    scoped(path: unknown) {
      const files = running.getStore();
      if (!files?.size) return null;
      const file = path instanceof URL ? fileURLToPath(path) : resolve(String(path));
      return files.has(file) ? file : null;
    },
    record(kind: string, file: string) {
      if (kind === "f" || kind === "s") running.getStore()?.delete(file);
    },
  });
  syncBuiltinESMExports();
}

export function observingSetup<T>(files: Loaded, run: () => T): T {
  return running.run(files, run);
}
