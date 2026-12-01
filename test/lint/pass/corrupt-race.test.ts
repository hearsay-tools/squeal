import { mkdirSync, writeFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import {
  isLintStoreOpenFailure,
  lintStorePath,
  openLintStore,
} from "../../../src/core/lint/store/open.js";
import { storePaths } from "../../../src/core/store/paths.js";
import { LINT_ON } from "../helpers.js";
import { FakeProvider, lintPass, lintTree, outcomes } from "./helpers.js";

/*
 * Row 021-45 (reproduced by 021-42; `specifications/021-remote-store-and-execution/research/opener-drifts.md`):
 * corrupt-cache race between two daemons sharing one clone's `lint.sqlite`.
 * Pass A finds the file corrupt and logs; inside A's `log` callback (the
 * window before A enters `withRecoveryLock`), pass B opens, deletes, recreates
 * and writes its lint results. Under `withRecoveryLock`, A re-opens B's fresh
 * file and deletes nothing, so B's write survives in the file on disk.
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
});
