import { randomBytes } from "node:crypto";
import {
  closeSync,
  linkSync,
  openSync,
  readFileSync,
  rmSync,
  statSync,
  unlinkSync,
  writeFileSync,
} from "node:fs";

/*
 * The lock files of a remote tree's directory, and which host processes
 * live there. Moved whole from `tree-host.ts` (review 0.1.721), so the
 * owner record (`tree-owner.ts`) takes turns with the lock the install has
 * used since review 0.1.617 B2. One host at a time holds a lock file; a
 * holder that died, or a lock left without an owner, is taken over.
 */

/** A lock without its owner this long is a host's that died publishing it: that takes no time. */
const UNOWNED_LOCK_MS = 10_000;
/** A takeover guard this old is a host's that died taking over: a takeover is a few file operations. */
const STALE_BREAK_MS = 10_000;
const LOCK_RETRY_MS = 100;
const NO_HARD_LINKS: ReadonlySet<string> = new Set(["EPERM", "ENOTSUP", "EOPNOTSUPP", "ENOSYS"]);

/**
 * Review 0.1.617 B2: `work` while this host holds the lock file `lock`.
 * The lock holds its owner, `<pid> <nonce>`, unique to this install; a
 * holder that died, or a lock left without an owner, is taken over. After
 * `work` the host removes the lock only while it holds its own owner.
 */
export async function locked<T>(lock: string, work: () => Promise<T>): Promise<T> {
  const owner = `${process.pid} ${randomBytes(8).toString("hex")}\n`;
  while (!acquire(lock, owner)) {
    if (takeOverStale(lock)) continue;
    await new Promise((resolve) => setTimeout(resolve, LOCK_RETRY_MS));
  }
  try {
    return await work();
  } finally {
    if (readOwner(lock) === owner) removeIfThere(lock);
  }
}

/** Creates `lock` holding `owner`, never empty where hard links work; false when it exists. */
function acquire(lock: string, owner: string): boolean {
  const published = `${lock}.${owner.trim().replace(" ", ".")}`;
  writeFileSync(published, owner, { mode: 0o600 });
  try {
    linkSync(published, lock);
    return true;
  } catch (error) {
    const code = (error as NodeJS.ErrnoException).code ?? "";
    if (code === "EEXIST") return false;
    if (!NO_HARD_LINKS.has(code)) throw error;
  } finally {
    removeIfThere(published);
  }
  // No hard links here: create, then write; `takeOverStale` waits out a lock without an owner.
  let fd: number;
  try {
    fd = openSync(lock, "wx", 0o600);
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code === "EEXIST") return false;
    throw error;
  }
  try {
    writeFileSync(fd, owner);
  } finally {
    closeSync(fd);
  }
  return true;
}

/**
 * Removes `lock` when its holder died, or it has had no owner for
 * `UNOWNED_LOCK_MS`; true when it is gone. One takeover at a time, and only
 * of the owner it read: a lock taken after that read is never removed.
 */
function takeOverStale(lock: string): boolean {
  const owner = readOwner(lock);
  if (owner === null) return true;
  if (!stale(lock, owner)) return false;
  const breaker = `${lock}.break`;
  try {
    closeSync(openSync(breaker, "wx", 0o600));
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code !== "EEXIST") throw error;
    if (ageMs(breaker) > STALE_BREAK_MS) removeIfThere(breaker);
    return false;
  }
  try {
    if (readOwner(lock) !== owner) return false;
    rmSync(lock, { recursive: true, force: true });
    return true;
  } finally {
    removeIfThere(breaker);
  }
}

/** The holder of `owner` died; a lock without an owner is busy until `UNOWNED_LOCK_MS`. */
function stale(lock: string, owner: string): boolean {
  const holder = /^(\d+) \S+\n$/.exec(owner)?.[1];
  if (holder !== undefined) return !hostRuns(`${holder}-`);
  return ageMs(lock) > UNOWNED_LOCK_MS;
}

/** The text of `lock`; `null` when it is gone, `""` when it cannot be read as a file. */
function readOwner(lock: string): string | null {
  try {
    return readFileSync(lock, "utf8");
  } catch (error) {
    return (error as NodeJS.ErrnoException).code === "ENOENT" ? null : "";
  }
}

/** Milliseconds since `path` changed; 0 when it is gone, so a missing file is never stale. */
function ageMs(path: string): number {
  try {
    return Date.now() - statSync(path).mtimeMs;
  } catch {
    return 0;
  }
}

function removeIfThere(path: string): void {
  try {
    unlinkSync(path);
  } catch {
    // Another host removed it first.
  }
}

/** Whether the run directory `name` is a live host's: one named by the process id of a running process. */
export function hostRuns(name: string): boolean {
  const pid = /^(\d+)-/.exec(name)?.[1];
  if (pid === undefined) return false;
  try {
    process.kill(Number(pid), 0);
    return true;
  } catch (error) {
    return (error as NodeJS.ErrnoException).code === "EPERM";
  }
}
