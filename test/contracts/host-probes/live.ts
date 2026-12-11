import { type ChildProcess, spawn, spawnSync } from "node:child_process";
import { chmodSync, mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";

/*
 * Row 032-16: the live states both sides probe. Permits are held by a
 * process of their own (never this one, nor the Rust binary), as a daemon
 * holds them: `takePermit`'s SQL under `locking_mode = EXCLUSIVE`, kept
 * until the holder is stopped.
 */

/** The SQL `takePermit` commits: the holder row of `pid`, `worktreeId`, `since`. */
export function holderSql(pid: number, worktreeId: string, since: number): string {
  return [
    "CREATE TABLE IF NOT EXISTS holder (pid INTEGER NOT NULL, worktree_id TEXT NOT NULL, since INTEGER NOT NULL);",
    "DELETE FROM holder;",
    `INSERT INTO holder VALUES (${pid}, '${worktreeId}', ${since});`,
  ].join(" ");
}

/** `recordHolding`'s table, stamped `pid` and `since`, with `files` as its JSON text. */
export function holdingSql(pid: number, since: number, files: string): string {
  return [
    "CREATE TABLE holding (pid INTEGER NOT NULL, since INTEGER NOT NULL, files TEXT NOT NULL);",
    `INSERT INTO holding VALUES (${pid}, ${since}, '${files}');`,
  ].join(" ");
}

/** Writes `sql` into the database `path`, unlocked. */
export function writeDb(path: string, sql: string): void {
  const db = new DatabaseSync(path);
  try {
    db.exec(sql);
  } finally {
    db.close();
  }
}

const HOLD = `
const { DatabaseSync } = require("node:sqlite");
const db = new DatabaseSync(process.env.HOLD_PATH);
db.exec("PRAGMA busy_timeout = 0");
db.exec("PRAGMA locking_mode = EXCLUSIVE");
db.exec("BEGIN EXCLUSIVE");
db.exec(process.env.HOLD_SQL);
db.exec("COMMIT");
process.stdout.write("held\\n");
process.stdin.resume();
process.stdin.on("end", () => { db.close(); process.exit(0); });
`;

/** A process holding one permit; `stop` ends it, and the OS drops its lock. */
export interface Holder {
  readonly stop: () => Promise<void>;
}

/** Starts a process that holds `path`'s exclusive lock after committing `sql`. */
export async function hold(path: string, sql: string): Promise<Holder> {
  const child = spawn(process.execPath, ["-e", HOLD], {
    env: { ...process.env, HOLD_PATH: path, HOLD_SQL: sql },
    stdio: ["pipe", "pipe", "ignore"],
  });
  await new Promise<void>((resolve, reject) => {
    let out = "";
    child.stdout?.on("data", (chunk: Buffer) => {
      out += chunk.toString();
      if (out.includes("held\n")) resolve();
    });
    child.once("exit", (code) => reject(new Error(`holder of ${path} exited ${code}`)));
  });
  return { stop: () => stop(child) };
}

async function stop(child: ChildProcess): Promise<void> {
  if (child.exitCode !== null || child.signalCode !== null) return;
  const exited = new Promise<void>((resolve) => child.once("exit", () => resolve()));
  child.stdin?.end();
  await exited;
}

/** A fresh private directory (0700) under the system's temp dir. */
export function privateDir(label: string): string {
  const dir = realpathSync(mkdtempSync(join(tmpdir(), `squeal-host-${label}-`)));
  chmodSync(dir, 0o700);
  return dir;
}

/** `dir/name`, made private. */
export function privateSub(dir: string, name: string): string {
  const path = join(dir, name);
  mkdirSync(path, { recursive: true, mode: 0o700 });
  chmodSync(path, 0o700);
  return path;
}

/** Writes `text` to `path`. */
export function writeText(path: string, text: string): void {
  writeFileSync(path, text);
}

/** Removes `dir`, giving back the modes a case took away. */
export function removeDir(dir: string): void {
  spawnSync("chmod", ["-R", "u+rwx", dir]);
  rmSync(dir, { recursive: true, force: true });
}

/** Runs the Rust probe binary on `queries` in `env`; its answers, in order. */
export function runRust(
  bin: string,
  queries: readonly unknown[],
  env: NodeJS.ProcessEnv,
): unknown[] {
  const run = spawnSync(bin, [], {
    input: JSON.stringify(queries),
    env,
    encoding: "utf8",
    timeout: 30_000,
  });
  if (run.status !== 0) {
    throw new Error(`host-probes exited ${run.status} ${run.signal}: ${run.stderr}`);
  }
  return JSON.parse(run.stdout) as unknown[];
}
