import { spawnSync } from "node:child_process";
import { mkdirSync, readdirSync } from "node:fs";
import { join } from "node:path";

const GIVE_UP_MS = 20_000;
const START_MS = 3_000;

/**
 * Waits for the store process of the TypeScript daemon at `root`, started by
 * `command`: a prefix, node and the CLI. Returns whether it serves.
 *
 * The daemon starts it with its first write. Before the next one the daemon
 * takes the store's lock for a moment, to see whether it is free. A store
 * process that comes just then ends, as beside another one. The daemon writes
 * by itself then, and an idle project has no later write that starts another.
 * No wait is long enough for that, so this starts it as the daemon does. Beside
 * one that serves it ends by itself.
 */
export function storeProcessServes(
  command: readonly string[],
  root: string,
  env: NodeJS.ProcessEnv,
): boolean {
  const serves = () =>
    readdirSync(env.XDG_RUNTIME_DIR as string).some((name) => name.startsWith("squeal-code-"));
  const store = [...command, "store-process", join(root, ".git"), "--store", "code"];
  // Not a child of the test, which would keep it as a zombie once it is stopped.
  const start = ["-c", '"$@" </dev/null >/dev/null 2>&1 &', "sh", ...store];
  const cwd = join(root, ".git/squeal");
  const until = Date.now() + GIVE_UP_MS;
  for (let next = Date.now() + START_MS; !serves(); ) {
    if (Date.now() >= until) return false;
    if (Date.now() >= next) {
      next = Date.now() + START_MS;
      mkdirSync(cwd, { recursive: true });
      spawnSync("sh", start, { cwd, env });
    }
    Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 50);
  }
  return true;
}
