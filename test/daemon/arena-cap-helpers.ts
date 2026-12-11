import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";

/*
 * Spec 025 D26 (row 025-63) tests: what a process started by one of
 * Squeal's spawn seams holds of glibc's arena cap.
 */

/** What a started process held: its `process.env`, and what glibc read at its start. */
export interface Seen {
  /** `MALLOC_ARENA_MAX` in its `process.env`, `null` when unset. */
  readonly arena: string | null;
  /** `SQUEAL_ARENA_CAP` in its `process.env`, `null` when unset. */
  readonly mark: string | null;
  /** `MALLOC_ARENA_MAX` in the environment it was started with (`/proc/self/environ`), `null` when unset. */
  readonly started: string | null;
}

/** The JavaScript that writes the running process's `Seen` to `out`, as module statements. */
export function recordStatements(out: string): string {
  const path = JSON.stringify(out);
  return [
    `import { readFileSync as readSeen, renameSync as moveSeen, writeFileSync as writeSeen } from "node:fs";`,
    `let started = null;`,
    `try {`,
    `  const line = readSeen("/proc/self/environ", "utf8").split("\\0").find((l) => l.startsWith("MALLOC_ARENA_MAX="));`,
    `  started = line === undefined ? null : line.slice("MALLOC_ARENA_MAX=".length);`,
    `} catch {}`,
    `const seen = { arena: process.env.MALLOC_ARENA_MAX ?? null, mark: process.env.SQUEAL_ARENA_CAP ?? null, started };`,
    `writeSeen(${path} + ".tmp", JSON.stringify(seen));`,
    `moveSeen(${path} + ".tmp", ${path});`,
  ].join("\n");
}

/** A stand-in script in `dir` that records what its process holds, and how to read it. */
export function recorder(dir: string): { readonly script: string; read(): Promise<Seen> } {
  mkdirSync(dir, { recursive: true });
  const out = join(dir, "seen.json");
  const script = join(dir, "record.mjs");
  writeFileSync(script, `${recordStatements(out)}\n`);
  return { script, read: () => readSeen(out) };
}

/** The `Seen` at `out`, once its process wrote it. */
export async function readSeen(out: string, waitMs = 30_000): Promise<Seen> {
  for (let waited = 0; !existsSync(out) && waited < waitMs; waited += 20) await sleep(20);
  return JSON.parse(readFileSync(out, "utf8")) as Seen;
}

/** Sets (or, with `undefined`, removes) `vars` in `process.env`; the returned call restores them. */
export function setVars(vars: Readonly<Record<string, string | undefined>>): () => void {
  const before = Object.keys(vars).map((name) => [name, process.env[name]] as const);
  const apply = (name: string, value: string | undefined) => {
    if (value === undefined) Reflect.deleteProperty(process.env, name);
    else process.env[name] = value;
  };
  for (const [name, value] of Object.entries(vars)) apply(name, value);
  return () => {
    for (const [name, value] of before) apply(name, value);
  };
}

/** No arena count of the user's in `process.env`. */
export const NO_USER_ARENAS = {
  MALLOC_ARENA_MAX: undefined,
  SQUEAL_ARENA_CAP: undefined,
  GLIBC_TUNABLES: undefined,
} as const;

/** `process.env` as a daemon spawned with the cap holds it at its start. */
export const CAPPED = { ...NO_USER_ARENAS, MALLOC_ARENA_MAX: "2", SQUEAL_ARENA_CAP: "1" } as const;
