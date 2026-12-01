import { mkdirSync, statSync, writeFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import {
  isLintStoreOpenFailure,
  lintStorePath,
  openLintStore,
} from "../../../src/core/lint/store/open.js";
import { storePaths } from "../../../src/core/store/paths.js";
import {
  type PassEventMap,
  type ProtocolChild,
  startPassRecovery,
  startRecoveryLockHolder,
} from "../../store/recovery-lock-holder.js";
import { LINT_ON } from "../helpers.js";
import { FakeProvider, lintPass, lintTree, outcomes } from "./helpers.js";

/*
 * Row 021-45 (reproduced by 021-42; `specifications/021-remote-store-and-execution/research/opener-drifts.md`):
 * corrupt-cache race between two daemons sharing one clone's `lint.sqlite`.
 * The first case triggers pass B's synchronous open/delete/recreate inside pass
 * A's `log` callback, so A re-opens B's fresh file without deleting it. The
 * second holds `locks/store-recovery.sqlite` in another process (`BEGIN EXCLUSIVE`)
 * so A's recovery must wait until release before re-opening and writing.
 */

describe("corrupt lint store race (021-45)", () => {
  it("keeps pass B's lint result when pass B recovers inside pass A's log window", async () => {
    const treeA = lintTree("w1");
    const treeB = lintTree("w2", treeA.commonDir);
    treeA.write("src/a.js", "bad no-undef\n").revise();
    treeB.write("src/b.js", "bad no-console\n").revise();

    mkdirSync(storePaths(treeA.commonDir).dir, { recursive: true });
    writeFileSync(lintStorePath(treeA.commonDir), "not a database, not at all".repeat(200));

    const rigB = lintPass(treeB, new FakeProvider());
    const logsA: string[] = [];
    let interleaved = false;
    const rigA = lintPass(treeA, new FakeProvider(), {
      log: (text) => {
        logsA.push(text);
        if (text.includes("was corrupt") && !interleaved) {
          interleaved = true;
          rigB.pass.nudge();
        }
      },
    });

    rigA.pass.nudge();
    await Promise.all([rigA.pass.idle(), rigB.pass.idle()]);
    await rigA.pass.close();
    await rigB.pass.close();

    expect(interleaved).toBe(true);
    expect(logsA.join("\n")).toMatch(/lint store was corrupt/);
    expect(rigB.logs.join("\n")).toMatch(/lint store was corrupt/);
    expect(rigA.errors).toEqual([]);
    expect(rigB.errors).toEqual([]);
    expect(rigA.reports.map((r) => `${r.mode} ${r.linted}`)).toEqual(["first 1"]);
    expect(rigB.reports.map((r) => `${r.mode} ${r.linted}`)).toEqual(["first 1"]);

    const fresh = openLintStore(treeA.commonDir, LINT_ON, { create: false });
    if (isLintStoreOpenFailure(fresh)) {
      throw new Error(`fresh openLintStore failed: ${JSON.stringify(fresh)}`);
    }
    try {
      expect(outcomes(fresh, treeA)).toEqual({ "src/a.js": "fail" });

      // Row 021-45: A re-opens under the recovery lock, sees B's fresh file, and deletes nothing.
      expect(outcomes(fresh, treeB)).toEqual({ "src/b.js": "fail" });
      expect(fresh.states.list(treeB.id)).toHaveLength(1);
    } finally {
      fresh.close();
    }
  });

  it("waits on the recovery lock held by another process, deletes nothing, and keeps both rows", async () => {
    const treeA = lintTree("w1");
    treeA.write("src/a.js", "bad no-undef\n").revise();
    const blobA = treeA.source.file("src/a.js")?.hash;
    expect(blobA).toBeDefined();

    const target = lintStorePath(treeA.commonDir);
    mkdirSync(storePaths(treeA.commonDir).dir, { recursive: true });
    const corruptSentinel = "not a database, not at all".repeat(200);
    writeFileSync(target, corruptSentinel);
    const corruptStat = statSync(target);

    const holder = startRecoveryLockHolder({
      kind: "lint",
      commonDir: treeA.commonDir,
      corruptSentinel,
      corruptFile: { dev: corruptStat.dev, ino: corruptStat.ino },
      holderWorktreeId: "holder",
      holderBlob: "blob-holder-1",
      holderKey: "key-holder-1",
    });
    let pass: ProtocolChild<PassEventMap> | null = null;
    try {
      await holder.waitFor("locked");

      pass = startPassRecovery({
        kind: "lint",
        commonDir: treeA.commonDir,
        root: treeA.root,
        worktreeId: treeA.id,
        filePath: "src/a.js",
        fileText: "bad no-undef\n",
        fileBlob: blobA as string,
      });

      await pass.waitFor("corrupt-logged");

      holder.send("replace");
      const replaced = await holder.waitFor("replaced");
      expect(replaced.corruptIntact).toBe(true);

      const during = openLintStore(treeA.commonDir, LINT_ON, { create: false });
      if (isLintStoreOpenFailure(during)) {
        throw new Error(`during-lock openLintStore failed: ${JSON.stringify(during)}`);
      }
      try {
        expect(
          during.results.get(
            { kind: "lint", path: "src/holder.js", tool: "eslint" },
            "key-holder-1",
          ),
        ).not.toBeNull();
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

      const fresh = openLintStore(treeA.commonDir, LINT_ON, { create: false });
      if (isLintStoreOpenFailure(fresh)) {
        throw new Error(`fresh openLintStore failed: ${JSON.stringify(fresh)}`);
      }
      try {
        expect(
          fresh.results.get(
            { kind: "lint", path: "src/holder.js", tool: "eslint" },
            "key-holder-1",
          ),
        ).not.toBeNull();
        expect(fresh.states.list("holder")).toHaveLength(1);
        expect(outcomes(fresh, treeA)).toEqual({ "src/a.js": "fail" });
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
