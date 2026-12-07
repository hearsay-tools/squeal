import { spawn } from "node:child_process";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { afterEach, beforeEach, expect, test } from "vitest";
import { acquireExecPermit } from "../../src/core/capacity/exec-permit.js";
import { poolPermitFile } from "../../src/core/capacity/pool.js";
import { takePermit } from "../../src/core/slow/slot.js";

/*
 * Spec 030 D5.2 (row 030-01): "the OS releases the lock file automatically
 * on crash". A plain Node process takes a command's permit and is
 * SIGKILLed; its `pool.<i>.lock` is free at once, while its mark, fresh for
 * 30 s, still counts its assumed cores.
 */

const register = fileURLToPath(new URL("../store/child/register-ts.mjs", import.meta.url));
const permitModule = fileURLToPath(
  new URL("../../src/core/capacity/exec-permit.ts", import.meta.url),
);

const holderScript = `
const { acquireExecPermit } = await import(${JSON.stringify(permitModule)});
const [dir] = process.argv.slice(1);
const result = await acquireExecPermit({
  dir, token: "doomed", worktreeId: "wt", command: "sleep", hostSlots: 2, cores: null, waitMs: 5000,
});
console.log(result.kind === "granted" ? "took " + result.permit.permitIndex : "refused");
setInterval(() => {}, 1000);
`;

let root: string;
let dir: string;

beforeEach(() => {
  root = mkdtempSync(join(tmpdir(), "squeal-exec-crash-"));
  dir = join(root, "squeal-uid");
});

afterEach(() => {
  rmSync(root, { recursive: true, force: true });
});

test("a command holder killed with SIGKILL frees its permit lock", {
  timeout: 60_000,
}, async () => {
  const child = spawn(
    process.execPath,
    [
      "--disable-warning=ExperimentalWarning",
      "--import",
      register,
      "--input-type=module",
      "--eval",
      holderScript,
      dir,
    ],
    { stdio: ["ignore", "pipe", "pipe"] },
  );
  const closed = new Promise<void>((resolve) => child.on("close", () => resolve()));
  let stdout = "";
  let stderr = "";
  child.stdout.setEncoding("utf8").on("data", (chunk: string) => {
    stdout += chunk;
  });
  child.stderr.setEncoding("utf8").on("data", (chunk: string) => {
    stderr += chunk;
  });
  try {
    const deadline = Date.now() + 30_000;
    while (!/took|refused/.test(stdout)) {
      if (child.exitCode !== null) throw new Error(`holder exited: ${stderr}`);
      if (Date.now() > deadline) throw new Error(`holder took nothing within 30 s: ${stderr}`);
      await new Promise((resolve) => setTimeout(resolve, 10));
    }
    expect(stdout).toContain("took 0");
    const owner = { pid: process.pid, worktreeId: "survivor" };
    expect(takePermit(join(dir, poolPermitFile(0)), owner)).toBeNull();

    child.kill("SIGKILL");
    await closed;

    const db = takePermit(join(dir, poolPermitFile(0)), owner);
    expect(db).not.toBeNull();
    db?.close();
    // The dead holder's fresh mark counts 1 assumed core of 2: a new command still starts.
    const result = await acquireExecPermit({
      dir,
      token: "next",
      worktreeId: "wt",
      command: "sleep",
      hostSlots: 2,
      cores: null,
      waitMs: 0,
    });
    expect(result).toMatchObject({ kind: "granted", permit: { permitIndex: 0 } });
    if (result.kind === "granted") result.permit.release();
  } finally {
    if (child.exitCode === null && child.signalCode === null) child.kill("SIGKILL");
    await closed;
  }
});
