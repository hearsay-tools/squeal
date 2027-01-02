import { spawnSync } from "node:child_process";
import { createRequire } from "node:module";
import { fileURLToPath, pathToFileURL } from "node:url";
import { main } from "../../../src/cli/main.js";
import { type CliCase, LOCALE_VARIABLES, SESSION_VARIABLES } from "./cases.js";

/* Spec 032 D7: one case's two runs and the lines of what differs between them. */

export interface Ran {
  readonly stdout: Buffer;
  readonly stderr: Buffer;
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
  let err = "";
  const code = await main(c.argv, {
    stdout: (text) => {
      out += text;
    },
    stderr: (text) => {
      err += text;
    },
    cwd,
    env: caseEnv(c),
    now: () => c.nowMs,
  });
  return { stdout: Buffer.from(out), stderr: Buffer.from(err), code, error: null };
}

/** `bin` in a process of its own, the clock in `SQUEAL_TEST_NOW_MS`. */
export function runBinary(bin: string, c: CliCase, cwd: string, timeoutMs: number): Ran {
  const env = caseEnv(c);
  // The self-check wrapper must launch even when the case tests an empty PATH (managerPin).
  if (process.env.SQUEAL_BIN_KIND === "typescript" && bin === process.env.SQUEAL_BIN) {
    env.SQUEAL_TS_NODE = process.execPath;
  }
  const r = spawnSync(bin, c.argv, { cwd, env, timeout: timeoutMs });
  const error =
    r.error !== undefined ? r.error.message : r.signal !== null ? `killed by ${r.signal}` : null;
  return {
    stdout: r.stdout ?? Buffer.alloc(0),
    stderr: r.stderr ?? Buffer.alloc(0),
    code: r.status,
    error,
  };
}

/** One line per failed assertion, including stderr only where it is part of the contract. */
export function differences(expected: Ran, actual: Ran, compareStderr = false): string[] {
  const lines: string[] = [];
  if (expected.code !== actual.code) {
    lines.push(`exit code: expected ${expected.code}, got ${actual.code}`);
  }
  const [ours, theirs] = [withoutLoad(expected.stdout), withoutLoad(actual.stdout)];
  if (!ours.equals(theirs)) lines.push(byteDifference("stdout", ours, theirs));
  if (compareStderr && !expected.stderr.equals(actual.stderr))
    lines.push(byteDifference("stderr", expected.stderr, actual.stderr));
  return lines;
}

/**
 * The load of this computer now, in a status as JSON: the two sides run one after
 * the other, so it can move between them. A failure's own load, which is recorded
 * and stands deeper, stays.
 */
function withoutLoad(stdout: Buffer): Buffer {
  const text = stdout.toString("latin1");
  return Buffer.from(text.replace(/^( {4}"loadAverage": )\d+(\.\d+)?/gm, "$1now"), "latin1");
}

/** Where the bytes first differ, with the line each side holds there. */
function byteDifference(stream: string, expected: Buffer, actual: Buffer): string {
  let at = 0;
  while (at < expected.length && at < actual.length && expected[at] === actual[at]) at++;
  const lineAt = (bytes: Buffer) => {
    const start = at === 0 ? 0 : bytes.lastIndexOf(0x0a, at - 1) + 1;
    const end = bytes.indexOf(0x0a, at);
    return JSON.stringify(bytes.subarray(start, end === -1 ? bytes.length : end).toString("utf8"));
  };
  const line = expected.subarray(0, at).toString("utf8").split("\n").length;
  return `${stream}: differs at byte ${at} (line ${line}, ${expected.length} vs ${actual.length} bytes): expected ${lineAt(expected)}, got ${lineAt(actual)}`;
}
