import { mkdirSync, statSync, writeFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import {
  codeStorePath,
  isCodeStoreOpenFailure,
  openCodeStore,
} from "../../../src/core/code/store/open.js";
import { storePaths } from "../../../src/core/store/paths.js";
import {
  type PassEventMap,
  type ProtocolChild,
  startPassRecovery,
  startRecoveryLockHolder,
} from "../../store/recovery-lock-holder.js";
import { ON } from "../helpers.js";
import { daemonPass, worktree } from "./helpers.js";

/*
 * Row 021-45 (reproduced by 021-42; `specifications/021-remote-store-and-execution/research/opener-drifts.md`):
 * corrupt-cache race between two daemons sharing one clone's `code.sqlite`.
 * The first case triggers pass B's synchronous open/delete/recreate inside pass
 * A's `log` callback, so A re-opens B's fresh file without deleting it. The
 * second holds `locks/store-recovery.sqlite` in another process (`BEGIN EXCLUSIVE`)
 * so A's recovery must wait until release before re-opening and writing.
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

  it("waits on the recovery lock held by another process, deletes nothing, and keeps both rows", async () => {
    const treeA = worktree("w1");
    treeA.write("src/a.ts", "alpha 23 A1\n").revise();
    const blobA = treeA.source.file("src/a.ts")?.hash;
    expect(blobA).toBeDefined();

    const target = codeStorePath(treeA.commonDir);
    mkdirSync(storePaths(treeA.commonDir).dir, { recursive: true });
    const corruptSentinel = "not a database, not at all".repeat(200);
    writeFileSync(target, corruptSentinel);
    const corruptStat = statSync(target);

    const holder = startRecoveryLockHolder({
      kind: "code",
      commonDir: treeA.commonDir,
      corruptSentinel,
      corruptFile: { dev: corruptStat.dev, ino: corruptStat.ino },
      holderWorktreeId: "holder",
      holderBlob: "blob-holder-1",
    });
    let pass: ProtocolChild<PassEventMap> | null = null;
    try {
      await holder.waitFor("locked");

      pass = startPassRecovery({
        kind: "code",
        commonDir: treeA.commonDir,
        root: treeA.root,
        worktreeId: treeA.id,
        filePath: "src/a.ts",
        fileText: "alpha 23 A1\n",
        fileBlob: blobA as string,
      });

      await pass.waitFor("corrupt-logged");

      holder.send("replace");
      const replaced = await holder.waitFor("replaced");
      expect(replaced.corruptIntact).toBe(true);

      const during = openCodeStore(treeA.commonDir, ON, { create: false });
      if (isCodeStoreOpenFailure(during)) {
        throw new Error(`during-lock openCodeStore failed: ${JSON.stringify(during)}`);
      }
      try {
        expect(during.counts.get("blob-holder-1", "typescript", 1)).not.toBeNull();
        expect(during.states.list("holder")).toHaveLength(1);
      } finally {
        during.close();
      }
      const statWhileLocked = statSync(target);
      expect({ dev: statWhileLocked.dev, ino: statWhileLocked.ino }).toEqual(
        replaced.replacementFile,
      );
      expect(pass.saw("open-returned")).toBe(false);

      holder.send("release");
      const released = await holder.waitFor("released");
      expect(released.replacementIntact).toBe(true);

      await pass.waitFor("open-returned");
      const done = await pass.waitFor("done");
      expect(done.errors).toEqual([]);
      expect(done.reports).toEqual(["first 1"]);

      const statAfter = statSync(target);
      expect({ dev: statAfter.dev, ino: statAfter.ino }).toEqual(replaced.replacementFile);

      const fresh = openCodeStore(treeA.commonDir, ON, { create: false });
      if (isCodeStoreOpenFailure(fresh)) {
        throw new Error(`fresh openCodeStore failed: ${JSON.stringify(fresh)}`);
      }
      try {
        expect(fresh.counts.get("blob-holder-1", "typescript", 1)).not.toBeNull();
        expect(fresh.states.list("holder")).toHaveLength(1);
        expect(fresh.counts.get(blobA as string, "typescript", 1)).not.toBeNull();
        expect(fresh.states.list(treeA.id)).toHaveLength(1);
      } finally {
        fresh.close();
      }
    } finally {
      await holder.stop();
      await pass?.stop();
    }
  }, 30_000);
});
