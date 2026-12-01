import { mkdirSync, writeFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import {
  codeStorePath,
  isCodeStoreOpenFailure,
  openCodeStore,
} from "../../../src/core/code/store/open.js";
import { storePaths } from "../../../src/core/store/paths.js";
import { ON } from "../helpers.js";
import { daemonPass, worktree } from "./helpers.js";

/*
 * Row 021-45 (reproduced by 021-42; `specifications/021-remote-store-and-execution/research/opener-drifts.md`):
 * corrupt-cache race between two daemons sharing one clone's `code.sqlite`.
 * Pass A finds the file corrupt and logs; inside A's `log` callback (the
 * window before A enters `withRecoveryLock`), pass B opens, deletes, recreates
 * and writes its count. Under `withRecoveryLock`, A re-opens B's fresh file
 * and deletes nothing, so B's write survives in the file on disk.
 */

describe("corrupt code store race (021-45)", () => {
  it("keeps pass B's count when pass B recovers inside pass A's log window", async () => {
    const treeA = worktree("w1");
    const treeB = worktree("w2", treeA.commonDir);
    treeA.write("src/a.ts", "alpha 23 A1\n").revise();
    treeB.write("src/b.ts", "beta 25 B1\n").revise();

    mkdirSync(storePaths(treeA.commonDir).dir, { recursive: true });
    writeFileSync(codeStorePath(treeA.commonDir), "not a database, not at all".repeat(200));

    const passB = daemonPass(treeB, {});
    const logsA: string[] = [];
    let interleaved = false;
    const passA = daemonPass(treeA, {
      log: (text) => {
        logsA.push(text);
        if (text.includes("was corrupt") && !interleaved) {
          interleaved = true;
          passB.code.nudge();
        }
      },
    });

    passA.code.nudge();
    await Promise.all([passA.code.idle(), passB.code.idle()]);
    await passA.code.close();
    await passB.code.close();

    expect(interleaved).toBe(true);
    expect(logsA.join("\n")).toMatch(/code store was corrupt/);
    expect(passB.logs.join("\n")).toMatch(/code store was corrupt/);
    expect(passA.errors).toEqual([]);
    expect(passB.errors).toEqual([]);
    expect(passA.reports.map((r) => `${r.mode} ${r.counted}`)).toEqual(["first 1"]);
    expect(passB.reports.map((r) => `${r.mode} ${r.counted}`)).toEqual(["first 1"]);

    const fresh = openCodeStore(treeA.commonDir, ON, { create: false });
    if (isCodeStoreOpenFailure(fresh)) {
      throw new Error(`fresh openCodeStore failed: ${JSON.stringify(fresh)}`);
    }
    try {
      const blobA = treeA.source.file("src/a.ts")?.hash;
      const blobB = treeB.source.file("src/b.ts")?.hash;
      expect(blobA).toBeDefined();
      expect(blobB).toBeDefined();

      expect(fresh.counts.get(blobA as string, "typescript", 1)).not.toBeNull();
      expect(fresh.states.list(treeA.id)).toHaveLength(1);

      // Row 021-45: A re-opens under the recovery lock, sees B's fresh file, and deletes nothing.
      expect(fresh.counts.get(blobB as string, "typescript", 1)).not.toBeNull();
      expect(fresh.states.list(treeB.id)).toHaveLength(1);
    } finally {
      fresh.close();
    }
  });
});
