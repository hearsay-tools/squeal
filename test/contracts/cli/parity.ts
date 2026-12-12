import { spawnSync } from "node:child_process";
import { createRequire } from "node:module";
import { fileURLToPath, pathToFileURL } from "node:url";
import { main } from "../../../src/cli/main.js";
import { type CliCase, LOCALE_VARIABLES, SESSION_VARIABLES } from "./cases.js";

/* Spec 032 D7: one case's two runs and the lines of what differs between them. */

export interface Ran {
  readonly stdout: Buffer;
  readonly code: number | null;
  /** Why the run gave no exit code: a spawn error or a signal. */
  readonly error: string | null;
}

/**
 * The environment of both runs: this process's without `SQUEAL_BIN` and the
 * harness variables (`SESSION_VARIABLES`), with the case's own and its clock.
 * A case with `locale` sets exactly its locale variables (`LOCALE_VARIABLES`).
 */
export function caseEnv(c: CliCase): NodeJS.ProcessEnv {
  const { SQUEAL_BIN: _bin, SQUEAL_BIN_KIND: _kind, ...env } = process.env;
  for (const name of SESSION_VARIABLES) delete env[name];
  if (c.locale !== undefined) for (const name of LOCALE_VARIABLES) delete env[name];
  return { ...env, ...c.env, ...c.locale, SQUEAL_TEST_NOW_MS: String(c.nowMs) };
}

/** TypeScript's run: in process, or in a process of its own for a case with `locale` or `ownProcess`. */
export function runTypeScript(c: CliCase, cwd: string, timeoutMs: number): Promise<Ran> | Ran {
  return c.locale === undefined && c.ownProcess !== true
    ? runInProcess(c, cwd)
    : runTypeScriptProcess(c, cwd, timeoutMs);
}

/** tsx's loader by URL: the case's directory has no `node_modules`. */
const TSX = pathToFileURL(createRequire(import.meta.url).resolve("tsx")).href;
const TS_MAIN = fileURLToPath(new URL("./ts-main.ts", import.meta.url));

/** TypeScript's `main()` in a Node process of its own (`ts-main.ts`), with the case's environment. */
export function runTypeScriptProcess(c: CliCase, cwd: string, timeoutMs: number): Ran {
  return runBinary(
    process.execPath,
    { ...c, argv: ["--import", TSX, TS_MAIN, ...c.argv] },
    cwd,
    timeoutMs,
  );
}

/** TypeScript's `main()` in process, the clock passed as `now`. */
export async function runInProcess(c: CliCase, cwd: string): Promise<Ran> {
  let out = "";
  const code = await main(c.argv, {
    stdout: (text) => {
      out += text;
    },
    stderr: () => {},
    cwd,
    env: caseEnv(c),
    now: () => c.nowMs,
  });
  return { stdout: Buffer.from(out, "utf8"), code, error: null };
}

/** `bin` in a process of its own, the clock in `SQUEAL_TEST_NOW_MS`. */
export function runBinary(bin: string, c: CliCase, cwd: string, timeoutMs: number): Ran {
  const r = spawnSync(bin, c.argv, { cwd, env: caseEnv(c), timeout: timeoutMs });
  const error =
    r.error !== undefined ? r.error.message : r.signal !== null ? `killed by ${r.signal}` : null;
  return { stdout: r.stdout ?? Buffer.alloc(0), code: r.status, error };
}

/** The failed assertions, one line each: `exit code ...`, `stdout ...`. */
export function differences(expected: Ran, actual: Ran): string[] {
  const lines: string[] = [];
  if (expected.code !== actual.code) {
    lines.push(`exit code: expected ${expected.code}, got ${actual.code}`);
  }
  if (!expected.stdout.equals(actual.stdout))
    lines.push(stdoutLine(expected.stdout, actual.stdout));
  return lines;
}

/** Where the bytes first differ, with the line each side holds there. */
function stdoutLine(expected: Buffer, actual: Buffer): string {
  let at = 0;
  while (at < expected.length && at < actual.length && expected[at] === actual[at]) at++;
  const lineAt = (bytes: Buffer) => {
    const start = at === 0 ? 0 : bytes.lastIndexOf(0x0a, at - 1) + 1;
    const end = bytes.indexOf(0x0a, at);
    return JSON.stringify(bytes.subarray(start, end === -1 ? bytes.length : end).toString("utf8"));
  };
  const line = expected.subarray(0, at).toString("utf8").split("\n").length;
  return `stdout: differs at byte ${at} (line ${line}, ${expected.length} vs ${actual.length} bytes): expected ${lineAt(expected)}, got ${lineAt(actual)}`;
}
