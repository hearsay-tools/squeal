import { createHash } from "node:crypto";
import { readdirSync, utimesSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { storePaths } from "../../src/core/store/paths.js";
import {
  isKept,
  KEPT_EXPORTS,
  keepExport,
  keptExport,
} from "../../src/core/store/transfer-kept.js";
import { fakeCommonDir, open } from "./helpers.js";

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
});
