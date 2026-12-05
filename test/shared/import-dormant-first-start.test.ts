import { describe, expect, it } from "vitest";
import { observedMetaKey } from "../../src/core/keys/observed.js";
import { importRekeys } from "../../src/core/store/transfer-rekeys.js";
import { fileName } from "../scheduler/claims-fixture.js";
import { COUNT, importedPasses } from "./daemon-kit.js";
import { dormantOf, freshClone, importOf } from "./dormant-import-kit.js";
import { storeOf } from "./reader-kit.js";

/*
 * Row 018-80 (`research/import-shared-closure-proof.md`, limit 2, open
 * question 1): in a fresh store, a dormant worktree's start keys its files
 * from the stored lists before the CI import writes the export's observed
 * entries. The import re-keys CI's results over this worktree's lists with
 * those entries (row 018-79), but the worktree's own keys took none of them:
 * its runner keying is deferred, so the regrow an import owes waited for the
 * next explicit request. Every file whose key the entries complete read
 * "content differs" until a restart (Squawk at `cbeda929`: 174 of 2,259
 * current at the first start). The import now keys the files whose observed
 * set grew from the lists the worktree already keys by, as a start does,
 * with no runner work.
 */

const SLOW = { timeout: 60_000 } as const;

describe(
  "a dormant worktree's first start in a fresh store, then CI's import (row 018-80)",
  SLOW,
  () => {
    it("keys the files the import's observed entries complete, current with no restart, and runs nothing", async () => {
      const { commit, dev } = await freshClone();
      const a = await dormantOf(dev);
      const before = a.d.keyOf(fileName(0));
      expect(before, "the listing keyed the stored lists").toBeTruthy();

      await a.imported();
      expect(a.reader.commits()).toEqual([commit]);
      expect(a.d.keyOf(fileName(0)), "the import's observed entries moved the key").not.toBe(
        before,
      );
      expect(importedPasses(a.d)).toBe(COUNT);
      expect(importOf(dev)).toMatchObject({ testFiles: COUNT, currentFiles: COUNT });
      expect(a.d.runner.runs, "nothing ran").toEqual([]);
      expect(a.wakes(), "the import woke nothing").toBe(0);
    });

    it("keeps a file whose list still lacks an exported input refused (review wave-5 B1)", async () => {
      const { dev } = await freshClone();
      // The store holds an observed entry of the first file, another one than CI's: the import
      // adds none for it (spec 018 D3, step 4), so its list here lacks CI's `INPUT`.
      const first = fileName(0);
      storeOf(dev).meta.set(observedMetaKey(""), JSON.stringify({ [first]: ["data/other.txt"] }));
      const a = await dormantOf(dev);
      await a.imported();
      const row = importRekeys(a.d.store, a.d.worktreeId).find((r) => r.path === first);
      expect(row).toMatchObject({ refused: "list" });
      expect(importedPasses(a.d)).toBe(COUNT - 1);
      expect(importOf(dev)).toMatchObject({ currentFiles: COUNT - 1, notCurrent: { closure: 1 } });
      expect(a.d.runner.runs).toEqual([]);
    });
  },
);
