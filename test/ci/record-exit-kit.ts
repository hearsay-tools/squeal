import { spawn } from "node:child_process";
import { readdirSync, readFileSync, readlinkSync } from "node:fs";
import { createRequire } from "node:module";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { type Part, readPart } from "../../src/core/ci/parts.js";
import { nodeTestCommand, reporterPair, temp } from "../runners/node-test/ci-record-kit.js";

/*
 * Rows 018-67, 018-73 and 018-107 (review 0.1.803-r2 B6): `squeal ci
 * record` as a real process, run until it exits or is killed, with the
 * parts it wrote; `ciCommand`'s return alone would not show a process held
 * open.
 */

export const SLOW = { timeout: 120_000 } as const;
const TSX = pathToFileURL(createRequire(import.meta.url).resolve("tsx")).href;
export const STALL = pathToFileURL(resolve(import.meta.dirname, "stall-read.mjs")).href;
export const ENTRY = resolve(import.meta.dirname, "record-exit-entry.ts");
export const CLI = resolve(import.meta.dirname, "../../src/cli/index.ts");

export interface Ran {
  readonly code: number | null;
  readonly signal: NodeJS.Signals | null;
  readonly ms: number;
  readonly stderr: string;
  readonly parts: Part[];
}

/**
 * `script ci record --out <dir> -- <command>` in `root`, killed after
 * `killMs`; `started` sees the process once it runs.
 */
export function run(
  script: string,
  root: string,
  env: NodeJS.ProcessEnv,
  killMs: number,
  started: (child: ReturnType<typeof spawn>) => void = () => {},
): Promise<Ran> {
  const out = join(temp(), "parts");
  const command = nodeTestCommand(process.execPath, [...reporterPair(), "test/one.test.mjs"]);
  // The entry takes `ciCommand`'s arguments; the CLI takes the command's name first.
  const ci = script === ENTRY ? [] : ["ci"];
  const args = ["--import", TSX, script, ...ci, "record", "--out", out, "--", ...command];
  const begin = performance.now();
  const child = spawn(process.execPath, args, {
    cwd: root,
    env,
    stdio: ["ignore", "ignore", "pipe"],
  });
  let stderr = "";
  child.stderr.on("data", (chunk: Buffer) => {
    stderr += chunk.toString("utf8");
  });
  const kill = setTimeout(() => child.kill("SIGKILL"), killMs);
  started(child);
  return new Promise((done) => {
    child.once("exit", (code, signal) => {
      clearTimeout(kill);
      const ms = performance.now() - begin;
      const names = (() => {
        try {
          return readdirSync(out).sort();
        } catch {
          return [];
        }
      })();
      const parts = names.map((name) => {
        const part = readPart(join(out, name));
        if (typeof part === "string") throw new Error(part);
        return part;
      });
      done({ code, signal, ms, stderr, parts });
    });
  });
}

/** Whether `pid` still runs; a zombie, ended and not yet reaped, does not. */
export function running(pid: number): boolean {
  try {
    process.kill(pid, 0);
  } catch {
    return false;
  }
  try {
    return !/^\d+ \(.*\) Z/.test(readFileSync(`/proc/${pid}/stat`, "utf8"));
  } catch {
    return true;
  }
}

export async function until(check: () => boolean, ms: number): Promise<boolean> {
  for (const end = performance.now() + ms; performance.now() < end; ) {
    if (check()) return true;
    await new Promise((done) => setTimeout(done, 50));
  }
  return check();
}

/** The processes, other than this one, whose working directory is `root`; none on a system without `/proc`. */
export function inside(root: string): number[] {
  let pids: string[];
  try {
    pids = readdirSync("/proc").filter((name) => /^\d+$/.test(name));
  } catch {
    return [];
  }
  return pids.map(Number).filter((pid) => {
    if (pid === process.pid || !running(pid)) return false;
    try {
      return readlinkSync(`/proc/${pid}/cwd`) === root;
    } catch {
      return false;
    }
  });
}
