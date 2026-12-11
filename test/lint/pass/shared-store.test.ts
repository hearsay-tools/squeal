import type { DatabaseSync } from "node:sqlite";
import { afterEach, describe, expect, it } from "vitest";
import { shareLintStore } from "../../../src/core/lint/pass/shared-store.js";
import { Connection } from "../../../src/core/store/connection.js";
import type { FakeWorktree } from "../../code/pass/helpers.js";
import { FakeProvider, fakeOxlint, lintPass, lintTree, storeOf } from "./helpers.js";

/* Spec 025 D19 (row 025-56): a daemon's lint passes, one per tool, hold one lint.sqlite connection. */

const passes: { close(): Promise<void> }[] = [];
afterEach(async () => {
  for (const pass of passes.splice(0)) await pass.close();
});

/** A share whose every connection the test sees, open or closed. */
function counted() {
  const made: DatabaseSync[] = [];
  const share = shareLintStore({
    connection: (db) => {
      made.push(db);
      return new Connection(db);
    },
  });
  return { share, made, open: () => made.filter((db) => db.isOpen).length };
}

/** An ESLint pass and an oxlint pass over `tree`, with one share, as the daemon makes them. */
function both(tree: FakeWorktree, share = counted()) {
  const runs = (["eslint", "oxlint"] as const).map((tool) => {
    const provider = tool === "eslint" ? new FakeProvider() : fakeOxlint();
    const run = lintPass(tree, provider, { tool, share: share.share });
    passes.push(run.pass);
    return run;
  });
  const settle = async () => {
    for (const run of runs) {
      run.pass.nudge();
      await run.pass.idle();
    }
  };
  return { ...share, runs, settle };
}

const checks = (tree: FakeWorktree) =>
  storeOf(tree)
    .states.list(tree.id)
    .map((s) => `${s.check.path} ${s.check.tool} ${s.outcome}`);

describe("one lint.sqlite connection for a daemon's lint passes (025 D19)", () => {
  it("two tools' passes open the lint store once", async () => {
    const tree = lintTree().write(".oxlintrc.json", "{}\n").write("src/a.js", "ok\n");
    tree.revise();
    const { made, open, runs, settle } = both(tree);
    await settle();
    expect(made).toHaveLength(1);
    expect(open()).toBe(1);
    expect(checks(tree)).toEqual(
      expect.arrayContaining(["src/a.js eslint pass", "src/a.js oxlint pass"]),
    );
    expect(runs.flatMap((r) => r.errors)).toEqual([]);
  });

  it("closing one pass leaves the other linting on the same connection; the last close closes it", async () => {
    const tree = lintTree().write(".oxlintrc.json", "{}\n").write("src/a.js", "ok\n");
    tree.revise();
    const { made, open, runs, settle } = both(tree);
    await settle();
    const [eslint, oxlint] = runs;
    if (eslint === undefined || oxlint === undefined) throw new Error("two passes");

    await eslint.pass.close();
    expect(open()).toBe(1);
    tree.write("src/a.js", "bad no-console\n");
    tree.revise();
    oxlint.pass.nudge();
    await oxlint.pass.idle();
    expect(checks(tree)).toContain("src/a.js oxlint fail");
    expect(made).toHaveLength(1);
    expect(oxlint.errors).toEqual([]);

    await oxlint.pass.close();
    expect(open()).toBe(0);
  });

  it("a pass nudged after the others closed opens the store again", async () => {
    const tree = lintTree().write(".oxlintrc.json", "{}\n").write("src/a.js", "ok\n");
    tree.revise();
    const share = counted();
    const first = both(tree, share);
    await first.settle();
    for (const run of first.runs) await run.pass.close();
    expect(share.open()).toBe(0);

    const again = lintPass(tree, new FakeProvider(), { share: share.share });
    passes.push(again.pass);
    tree.write("src/a.js", "bad no-undef\n");
    tree.revise();
    again.pass.nudge();
    await again.pass.idle();
    expect(share.made).toHaveLength(2);
    expect(share.open()).toBe(1);
    expect(checks(tree)).toContain("src/a.js eslint fail");
  });
});

describe("shareLintStore", () => {
  it("a failed open holds nothing, and the next take opens again", () => {
    const share = shareLintStore();
    const user = {};
    expect(share.take(user, () => ({ reason: "off" }))).toEqual({ reason: "off" });
    let opens = 0;
    const tree = lintTree();
    const store = share.take(user, () => {
      opens++;
      return storeOf(tree);
    });
    expect("reason" in store).toBe(false);
    expect(opens).toBe(1);
  });

  it("a user that gives twice, or never took, closes nothing another holds", () => {
    const share = shareLintStore();
    const tree = lintTree();
    const [a, b] = [{}, {}];
    let closed = 0;
    const open = () => {
      const store = storeOf(tree);
      return {
        ...store,
        close: () => {
          closed++;
        },
      };
    };
    share.take(a, open);
    share.take(b, open);
    share.give(a);
    share.give(a);
    share.give({});
    expect(closed).toBe(0);
    share.give(b);
    expect(closed).toBe(1);
  });

  it("joins only a store a pass holds, and a joined user keeps it open past the pass's give (review 0.1.788 B2)", () => {
    const share = shareLintStore();
    const tree = lintTree();
    const [pass, cache] = [{}, {}];
    expect(share.join(cache)).toBeNull();
    let closed = 0;
    share.take(pass, () => ({
      ...storeOf(tree),
      close: () => {
        closed++;
      },
    }));
    const joined = share.join(cache);
    expect(joined).not.toBeNull();
    share.give(pass);
    expect(closed).toBe(0);
    joined?.close();
    expect(closed).toBe(1);
    expect(share.join(cache)).toBeNull();
  });
});
