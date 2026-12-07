import { existsSync } from "node:fs";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import type { PermitRecord } from "../slow/slot.js";
import { readRecord } from "../slow/slot-holding.js";
import { isBusy } from "../store/connection.js";
import type { AbsolutePath } from "../types/common.js";
import { poolPermitFile } from "./pool.js";

/*
 * Spec 030 D5.4 (review 0.1.775 B2): inspects the host capacity pool's
 * `pool.<i>.lock` files so a permit wait or timeout can still name live lock
 * holders after their fresh mark expired (for example a stopped process) or
 * when a lock file is unreadable. Mirrors `slow/slot.ts`'s `heldPermits`:
 * tests each lock without blocking, never reports a free file's historical
 * last holder, and reads held records via SQLite's lock-free `immutable` URI.
 */

export interface HeldPoolPermit {
  readonly permitIndex: number;
  readonly file: string;
  readonly record: PermitRecord;
  readonly unknown?: true;
}

/**
 * Returns every `pool.<i>.lock` (`0 <= i < hostSlots`) in `dir` that is
 * currently locked (or whose lock probe failed with a non-busy error), with
 * its immutable holder record. Missing or free files are skipped.
 */
export function heldPoolPermits(dir: AbsolutePath, hostSlots: number): readonly HeldPoolPermit[] {
  const held: HeldPoolPermit[] = [];
  const slots = Math.max(1, Math.floor(hostSlots));
  for (let permitIndex = 0; permitIndex < slots; permitIndex++) {
    const file = poolPermitFile(permitIndex);
    const path = join(dir, file);
    if (!existsSync(path)) continue;
    let free: boolean;
    try {
      free = permitFree(path);
    } catch {
      held.push({ permitIndex, file, record: { kind: "unreadable" }, unknown: true });
      continue;
    }
    if (!free) held.push({ permitIndex, file, record: readPermitRecord(path) });
  }
  return held;
}

function readPermitRecord(path: AbsolutePath): PermitRecord {
  const record = readRecord(path);
  return typeof record === "string" ? { kind: record } : { kind: "holder", ...record };
}

function permitFree(path: AbsolutePath): boolean {
  const db = new DatabaseSync(path);
  try {
    db.exec("PRAGMA busy_timeout = 0");
    db.exec("BEGIN EXCLUSIVE");
    db.exec("ROLLBACK");
    return true;
  } catch (error) {
    if (isBusy(error)) return false;
    throw error;
  } finally {
    db.close();
  }
}
