import { createHash } from "node:crypto";
import { readdirSync, readFileSync, renameSync, rmSync, statSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { SLOT_WAITER_FRESH_MS } from "../slow/slot-files.js";
import type { AbsolutePath, WorktreeId } from "../types/common.js";
import type { Demand } from "./share.js";

/**
 * A daemon's mark in the pool's directory: its backlog demand and what it
 * holds. `want` 0 is no backlog demand: a mark an edit's tier writes for its
 * CPU alone (row 011-98), left out of the fair shares.
 */
export interface PoolMark extends Demand {
  /** The workers its backlog tiers run with now: its permits. */
  readonly grant: number;
  /**
   * The cores its process tree used in its last refresh window, and until
   * its first one the workers its tiers run (011 C10 Size, row 011-98).
   * Absent where the daemon cannot read its tree, or from an older release:
   * its grant counts in its place.
   */
  readonly cores?: number;
  /**
   * The permits its background tiers hold, of `grant` (spec 021 D18, row
   * 021-18): the pool's floor serves a waiter only while no daemon's is
   * above 0. Absent from an older release: its grant counts in its place.
   */
  readonly background?: number;
  /** Present on an external command's mark only (spec 030 D5, D6): `kind: "exec"` on the wire. */
  readonly exec?: ExecMarkInfo;
}

/**
 * What a `squeal exec` or `squeal hold` command's mark adds for `squeal ps`
 * (spec 030 D6). An older daemon reads the mark's demand and cores and
 * ignores these fields.
 */
export interface ExecMarkInfo {
  /** The process that holds the permit: the CLI wrapper, its command's parent. */
  readonly pid: number;
  /** The `pool.<i>.lock` it holds; `null` while it waits. */
  readonly permitIndex: number | null;
  /** The worktree the command was started in. */
  readonly worktreeId: WorktreeId;
  /** The command as the user typed it. */
  readonly command: string;
}

const MARK_PREFIX = "pool.mark.";
const EXEC_MARK_PREFIX = `${MARK_PREFIX}exec.`;

function hash16(text: string): string {
  return createHash("sha256").update(text).digest("hex").slice(0, 16);
}

function markPath(dir: AbsolutePath, id: string): AbsolutePath {
  return join(dir, `${MARK_PREFIX}${hash16(id)}`);
}

/**
 * An external command's mark file, `pool.mark.exec.<sha256(token)[:16]>`
 * (spec 030 D5): its own file, so it never overwrites its worktree
 * daemon's `pool.mark.<sha256(worktreeId)[:16]>`.
 */
function execMarkPath(dir: AbsolutePath, token: string): AbsolutePath {
  return join(dir, `${EXEC_MARK_PREFIX}${hash16(token)}`);
}

/** The `id` an external command's mark states: never a worktree id, so no daemon skips it as its own. */
export function execMarkId(token: string): string {
  return `exec.${hash16(token)}`;
}

/**
 * Writes or refreshes `mark`. Written beside and renamed over the old one,
 * so a reader never sees half of it.
 */
export function writeMark(dir: AbsolutePath, mark: PoolMark): void {
  writeMarkAt(markPath(dir, mark.id), mark);
}

/** Writes or refreshes an external command's mark, in its own file (spec 030 D5). */
export function writeExecMark(dir: AbsolutePath, token: string, mark: PoolMark): void {
  writeMarkAt(execMarkPath(dir, token), mark);
}

export function clearExecMark(dir: AbsolutePath, token: string): void {
  rmSync(execMarkPath(dir, token), { force: true });
}

function writeMarkAt(path: AbsolutePath, mark: PoolMark): void {
  const body = {
    v: 1,
    id: mark.id,
    want: mark.want,
    grant: mark.grant,
    since: mark.since,
    project: mark.project ?? null,
    ...(mark.slow === true ? { slow: true } : {}),
    ...(mark.least !== undefined && mark.least > 1 ? { least: mark.least } : {}),
    ...(mark.cores === undefined ? {} : { cores: Math.round(mark.cores * 100) / 100 }),
    ...(mark.background === undefined ? {} : { background: mark.background }),
    ...(mark.exec === undefined ? {} : { kind: "exec", ...mark.exec }),
  };
  writeFileSync(`${path}.tmp`, `${JSON.stringify(body)}\n`, { mode: 0o600 });
  renameSync(`${path}.tmp`, path);
}

export function clearMark(dir: AbsolutePath, worktreeId: WorktreeId): void {
  rmSync(markPath(dir, worktreeId), { force: true });
}

/**
 * The other daemons' marks younger than `SLOT_WAITER_FRESH_MS`. A holder
 * refreshes its mark while its tier runs, so every live holder's mark is
 * fresh; a dead holder's goes stale within 30 s, while its permits returned
 * when it died. A mark that cannot be read or parsed is skipped. External
 * commands' marks are read too (spec 030 D5); `ownId` is the reader's mark
 * id, a worktree id or an `execMarkId`, whose mark is left out.
 */
export function readMarks(dir: AbsolutePath, ownId: string, now: number): PoolMark[] {
  const own = markPath(dir, ownId);
  let names: string[];
  try {
    names = readdirSync(dir);
  } catch {
    return [];
  }
  const marks: PoolMark[] = [];
  for (const name of names) {
    const path = join(dir, name);
    if (!name.startsWith(MARK_PREFIX) || name.endsWith(".tmp") || path === own) continue;
    try {
      const stat = statSync(path, { throwIfNoEntry: false });
      if (stat === undefined || now - stat.mtimeMs >= SLOT_WAITER_FRESH_MS) continue;
      const mark = parseMark(readFileSync(path, "utf8"));
      if (mark !== null && mark.id !== ownId) marks.push(mark);
    } catch {
      // Removed or rewritten while read: the daemon is between tiers.
    }
  }
  return marks;
}

function parseMark(text: string): PoolMark | null {
  const raw: unknown = JSON.parse(text);
  if (typeof raw !== "object" || raw === null) return null;
  const record = raw as Record<string, unknown>;
  const { id, want, grant, since, project, slow, least, cores, background } = record;
  if (typeof id !== "string" || !isCount(want) || !isCount(grant)) return null;
  if (since !== null && typeof since !== "number") return null;
  const mark = {
    id,
    want,
    grant,
    since,
    ...(slow === true ? { slow: true } : {}),
    ...(isCount(least) && least > 1 ? { least } : {}),
    ...(typeof cores === "number" && Number.isFinite(cores) && cores >= 0 ? { cores } : {}),
    ...(isCount(background) ? { background } : {}),
    ...execInfoOf(record),
  };
  if (project === null || project === undefined) return mark;
  const p = project as Record<string, unknown>;
  if (typeof p.id !== "string" || !isCount(p.slots)) return mark;
  return { ...mark, project: { id: p.id, slots: p.slots } };
}

/** The `kind: "exec"` fields (spec 030 D6); none when any is missing or malformed. */
function execInfoOf(record: Record<string, unknown>): { exec?: ExecMarkInfo } {
  const { kind, pid, permitIndex, worktreeId, command } = record;
  if (kind !== "exec" || !isCount(pid) || typeof worktreeId !== "string") return {};
  if (typeof command !== "string" || !(permitIndex === null || isCount(permitIndex))) return {};
  return { exec: { pid, permitIndex, worktreeId, command } };
}

function isCount(value: unknown): value is number {
  return typeof value === "number" && Number.isInteger(value) && value >= 0;
}
