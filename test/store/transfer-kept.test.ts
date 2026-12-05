import { createHash } from "node:crypto";
import {
  mkdirSync,
  mkdtempSync,
  readdirSync,
  rmSync,
  symlinkSync,
  utimesSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { describe, expect, it, onTestFinished } from "vitest";
import { storePaths } from "../../src/core/store/paths.js";
import {
  isKept,
  KEPT_EXPORTS,
  keepExport,
  keptExport,
  PARTIAL_AGE_MS,
} from "../../src/core/store/transfer-kept.js";
import { fakeCommonDir, open } from "./helpers.js";

/** An empty folder outside the store, removed when the test ends. */
function outside(): string {
  const dir = mkdtempSync(join(tmpdir(), "squeal-outside-"));
  onTestFinished(() => rmSync(dir, { recursive: true, force: true }));
  return dir;
}

/*
 * Spec 018 D11 as amended 2026-12-05 (row 018-79): an import's export is
 * kept beside the store, so a worktree re-keys it later without a fetch;
 * the newest `KEPT_EXPORTS` stay, and a file that is not whole reads as
 * not kept.
 */

const hashOf = (bytes: Buffer) => createHash("sha256").update(bytes).digest("hex");

describe("the exports kept beside the store (row 018-79)", () => {
  it("keeps an export, reads it back whole, and keeps only the newest ones", () => {
    const commonDir = fakeCommonDir();
    const store = open(commonDir);
    const folder = join(storePaths(commonDir).dir, "exports");
    const hashes: string[] = [];
    for (let i = 0; i <= KEPT_EXPORTS; i++) {
      const bytes = Buffer.from(`export ${i}`);
      const hash = hashOf(bytes);
      expect(keepExport(store, hash, bytes)).toBeNull();
      // Older by a minute each: the first is the oldest.
      const at = new Date(Date.now() - (KEPT_EXPORTS - i) * 60_000);
      utimesSync(join(folder, hash), at, at);
      hashes.push(hash);
    }
    expect(
      keepExport(store, hashes.at(-1) as string, Buffer.from(`export ${KEPT_EXPORTS}`)),
    ).toBeNull();
    expect(readdirSync(folder).sort()).toEqual(hashes.slice(1).sort());
    expect(isKept(store, hashes[0] as string)).toBe(false);
    expect(keptExport(store, hashes[1] as string)?.toString()).toBe("export 1");
  });

  it("reads a kept file whose bytes are not the export's as not kept", () => {
    const commonDir = fakeCommonDir();
    const store = open(commonDir);
    const bytes = Buffer.from("export");
    const hash = hashOf(bytes);
    expect(keepExport(store, hash, bytes)).toBeNull();
    writeFileSync(join(storePaths(commonDir).dir, "exports", hash), "cut sh");
    expect(keptExport(store, hash)).toBeNull();
  });

  // Review 0.1.754 S1: a failed or interrupted keep leaves no partial beyond the bound.
  it("leaves no partial when the rename fails", () => {
    const commonDir = fakeCommonDir();
    const store = open(commonDir);
    const folder = join(storePaths(commonDir).dir, "exports");
    const bytes = Buffer.from("export");
    const hash = hashOf(bytes);
    // A folder at the export's name: the rename fails.
    mkdirSync(join(folder, hash), { recursive: true });
    expect(keepExport(store, hash, bytes)).toMatch(/^could not keep the export: /);
    expect(readdirSync(folder)).toEqual([hash]);
  });

  it("removes a partial older than the bound, and never a newer one, a live writer's", () => {
    const commonDir = fakeCommonDir();
    const store = open(commonDir);
    const folder = join(storePaths(commonDir).dir, "exports");
    mkdirSync(folder, { recursive: true });
    const hash = "a".repeat(64);
    const abandoned = `${hash}.4242.1.partial`;
    const live = `${hash}.4243.2.partial`;
    writeFileSync(join(folder, abandoned), "cut");
    writeFileSync(join(folder, live), "writing");
    const old = new Date(Date.now() - PARTIAL_AGE_MS - 60_000);
    utimesSync(join(folder, abandoned), old, old);
    const bytes = Buffer.from("export");
    expect(keepExport(store, hashOf(bytes), bytes)).toBeNull();
    expect(readdirSync(folder).sort()).toEqual([hashOf(bytes), live].sort());
  });

  // Review 0.1.754 S2: the kept exports never leave the Squeal directory.
  it("refuses an exports folder that is a symbolic link, and writes nothing through it", () => {
    const commonDir = fakeCommonDir();
    const store = open(commonDir);
    const elsewhere = outside();
    mkdirSync(storePaths(commonDir).dir, { recursive: true });
    symlinkSync(elsewhere, join(storePaths(commonDir).dir, "exports"));
    const bytes = Buffer.from("export");
    const hash = hashOf(bytes);
    expect(keepExport(store, hash, bytes)).toMatch(/symbolic link/);
    expect(readdirSync(elsewhere)).toEqual([]);
    writeFileSync(join(elsewhere, hash), bytes);
    expect(keptExport(store, hash)).toBeNull();
    expect(isKept(store, hash)).toBe(false);
  });
});
