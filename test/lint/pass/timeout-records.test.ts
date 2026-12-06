import { describe, expect, it } from "vitest";
import { lintScope, readTimeouts } from "../../../src/core/lint/pass/records.js";
import { FakeProvider, lintPass, lintTree, outcomes, storeOf } from "./helpers.js";

/*
 * Review 0.1.762 B2 (row 017-41): a `lint-timeouts` entry lives as long as
 * the check's pending retry. The keying that removes or excludes the check,
 * resolves it from a stored result, or keys it anew drops the entry in the
 * same transaction; one that keys it again at the timed-out key keeps it.
 */

const FILES = ["src/a.js", "src/b.js", "src/c.js"];

/** `a` failing, `b` and `c` passing after their first pass. */
async function linted() {
  const tree = lintTree()
    .write("src/a.js", "bad no-undef\n")
    .write("src/b.js", "ok\n")
    .write("src/c.js", "ok\n");
  tree.revise();
  const provider = new FakeProvider();
  const rig = lintPass(tree, provider);
  rig.pass.nudge();
  await rig.pass.idle();
  const store = storeOf(tree);
  const step = async (edit: () => void) => {
    edit();
    tree.revise();
    rig.pass.nudge();
    await rig.pass.idle();
  };
  /** Runs `meanwhile` once, during the next lint call: what the agent does while it runs. */
  const during = (meanwhile: () => void) => {
    provider.beforeLint = () => {
      provider.beforeLint = null;
      meanwhile();
      tree.revise();
      rig.pass.nudge();
    };
  };
  const timeouts = () => Object.fromEntries(readTimeouts(store.meta, lintScope(tree.id, "eslint")));
  return { tree, provider, store, step, during, timeouts, ...rig };
}

describe("a timeout record lives as long as its check's retry (review 0.1.762 B2)", () => {
  it("a file deleted while its lint timed out leaves no entry, path after path", async () => {
    const rig = await linted();
    for (const path of FILES) {
      rig.provider.timeOut.set(path, 1);
      rig.during(() => rig.tree.remove(path));
      await rig.step(() => rig.tree.write(path, "ok\n\n"));
      expect(rig.provider.calls.at(-1)).toEqual([path]);
      expect(outcomes(rig.store, rig.tree)[path]).toBeUndefined();
      expect(rig.timeouts()).toEqual({});
    }
    expect(rig.store.states.list(rig.tree.id)).toEqual([]);
    expect(rig.errors).toEqual([]);
    await rig.pass.close();
  });

  it("a removed path added back at the timed-out key starts with a fresh retry", async () => {
    const rig = await linted();
    rig.provider.timeOut.set("src/a.js", 1);
    rig.during(() => rig.tree.remove("src/a.js"));
    await rig.step(() => rig.tree.write("src/a.js", "ok\n"));
    expect(rig.timeouts()).toEqual({});

    // The same bytes, the same key: one timeout is retried, as for any new check.
    rig.provider.timeOut.set("src/a.js", 1);
    await rig.step(() => rig.tree.write("src/a.js", "ok\n"));
    expect(rig.provider.calls.slice(-2)).toEqual([["src/a.js"], ["src/a.js"]]);
    expect(outcomes(rig.store, rig.tree)["src/a.js"]).toBe("pass");
    expect(rig.timeouts()).toEqual({});
    await rig.pass.close();
  });

  it("a keying that resolves the file from its stored result drops its entry", async () => {
    const rig = await linted();
    rig.provider.timeOut.set("src/a.js", 1);
    // Back to the bytes it failed at while the lint at the new bytes timed out.
    rig.during(() => rig.tree.write("src/a.js", "bad no-undef\n"));
    await rig.step(() => rig.tree.write("src/a.js", "ok\n"));
    expect(rig.provider.calls).toHaveLength(2);
    expect(outcomes(rig.store, rig.tree)["src/a.js"]).toBe("fail");
    expect(rig.timeouts()).toEqual({});

    // The timed-out bytes again: their first timeout is retried, not read as a second one.
    rig.provider.timeOut.set("src/a.js", 1);
    await rig.step(() => rig.tree.write("src/a.js", "ok\n"));
    expect(rig.provider.calls.slice(2)).toEqual([["src/a.js"], ["src/a.js"]]);
    expect(outcomes(rig.store, rig.tree)["src/a.js"]).toBe("pass");
    await rig.pass.close();
  });

  it("a keying at new bytes drops the old key's entry before their lint", async () => {
    const rig = await linted();
    rig.provider.timeOut.set("src/a.js", 1);
    const seen: Record<string, string>[] = [];
    rig.during(() => {
      rig.tree.write("src/a.js", "ok\n\n\n");
      rig.provider.beforeLint = () => seen.push(rig.timeouts());
    });
    await rig.step(() => rig.tree.write("src/a.js", "ok\n"));
    expect(rig.provider.calls.slice(1)).toEqual([["src/a.js"], ["src/a.js"]]);
    // The keying of the new bytes ran before their lint, and left no entry at the old key.
    expect(seen).toEqual([{}]);
    expect(outcomes(rig.store, rig.tree)["src/a.js"]).toBe("pass");
    expect(rig.timeouts()).toEqual({});
    await rig.pass.close();
  });

  it("a keying at the timed-out key keeps the entry: the next timeout there is the second", async () => {
    const rig = await linted();
    rig.provider.timeOut.set("src/a.js", 2);
    // Edited and edited back during the call: the keying sees `a` changed, at the same key.
    rig.during(() => {
      rig.tree.write("src/a.js", "ok\n\n");
      rig.tree.revise();
      rig.tree.write("src/a.js", "ok\n");
    });
    await rig.step(() => rig.tree.write("src/a.js", "ok\n"));
    expect(rig.provider.calls.slice(1)).toEqual([["src/a.js"], ["src/a.js"]]);
    expect(rig.store.states.list(rig.tree.id, { paths: ["src/a.js"] })[0]).toMatchObject({
      outcome: "unknown",
      reason: "timed out after 5 s",
    });
    expect(rig.timeouts()).toEqual({});
    await rig.pass.close();
  });
});
