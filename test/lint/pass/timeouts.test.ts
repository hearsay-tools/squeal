import { describe, expect, it, vi } from "vitest";
import { failedKey, lintScope, offKey, timeoutsKey } from "../../../src/core/lint/pass/records.js";
import { lintStatus, lintStop } from "../../../src/core/lint/surface/report.js";
import { keyingLinted } from "../../../src/core/lint/surface/snapshot.js";
import { LINT_ON } from "../helpers.js";
import { sourceOf } from "../surface/helpers.js";
import { FakeProvider, HUNG, history, lintPass, lintTree, outcomes, storeOf } from "./helpers.js";

/*
 * Row 017-41 (gh-140; the human, 2026-12-06: "Retry once, never turn
 * off"): a part D3's guard ended leaves its files as they were, `pending`
 * with no transition, and lints them again on the next part with no edit,
 * restart or config refresh. A second timeout at the same key reads
 * `unknown` naming it; an edit, a new key, gets its own retry.
 */

const BLOCKING = { ...LINT_ON, lint: { ...LINT_ON.lint, blocking: true } };

/** `a` failing and `b` passing after their first pass. */
async function linted(provider = new FakeProvider()) {
  const tree = lintTree().write("src/a.js", "bad no-undef\n").write("src/b.js", "ok\n");
  tree.revise();
  const rig = lintPass(tree, provider);
  rig.pass.nudge();
  await rig.pass.idle();
  const step = async (edit: () => void) => {
    edit();
    tree.revise();
    rig.pass.nudge();
    await rig.pass.idle();
  };
  return { tree, provider, step, store: storeOf(tree), ...rig };
}

describe("a part the guard ended (row 017-41)", () => {
  it("leaves its files pending with no transition, and the next part lints them", async () => {
    const rig = await linted();
    const seen: Record<string, string>[] = [];
    rig.provider.beforeLint = () => seen.push(outcomes(rig.store, rig.tree));
    rig.provider.timeOut.set("src/a.js", 1);
    await rig.step(() => rig.tree.write("src/a.js", "ok\n"));

    expect(rig.provider.calls.slice(1)).toEqual([["src/a.js"], ["src/a.js"]]);
    // At the retry, the timed-out file still reads pending: nothing was written for it.
    expect(seen[1]).toEqual({ "src/a.js": "pending", "src/b.js": "pass" });
    expect(outcomes(rig.store, rig.tree)).toEqual({ "src/a.js": "pass", "src/b.js": "pass" });
    expect(history(rig.store, rig.tree, "src/a.js")).toEqual(["fail-to-pass -no-undef"]);
    expect(rig.store.meta.get(timeoutsKey(lintScope(rig.tree.id, "eslint")))).toBeNull();
    expect(rig.errors).toEqual([]);
    await rig.pass.close();
  });

  it("a second timeout at the same key reads unknown naming it; an edit retries again", async () => {
    const rig = await linted();
    const a = () => rig.store.states.list(rig.tree.id, { paths: ["src/a.js"] })[0];
    rig.provider.timeOut.set("src/a.js", 2);
    await rig.step(() => rig.tree.write("src/a.js", "ok\n"));
    expect(rig.provider.calls.slice(1)).toEqual([["src/a.js"], ["src/a.js"]]);
    expect(a()).toMatchObject({ outcome: "unknown", reason: "timed out after 5 s" });
    expect(history(rig.store, rig.tree, "src/a.js")).toEqual([]);

    // A new key: one timeout is retried, and the file passes.
    rig.provider.timeOut.set("src/a.js", 1);
    await rig.step(() => rig.tree.write("src/a.js", "ok\n\n"));
    expect(rig.provider.calls.slice(3)).toEqual([["src/a.js"], ["src/a.js"]]);
    expect(a()).toMatchObject({ outcome: "pass", reason: null });
    expect(history(rig.store, rig.tree, "src/a.js")).toEqual(["fail-to-pass -no-undef"]);
    await rig.pass.close();
  });

  it("a timed-out file of a first keying lints on the next part; any number of timeouts never turns lint off", async () => {
    const provider = new FakeProvider();
    provider.timeOut.set("src/a.js", 1);
    provider.timeOut.set("src/b.js", 2);
    const rig = await linted(provider);
    expect(provider.calls).toEqual([
      ["src/a.js", "src/b.js"],
      ["src/a.js", "src/b.js"],
    ]);
    expect(outcomes(rig.store, rig.tree)).toEqual({ "src/a.js": "fail", "src/b.js": "unknown" });
    expect(provider.closed).toBe(0);
    await rig.pass.close();
  });

  it("a pass that ends after a timeout leaves the retry, and the record, to the next pass", async () => {
    const rig = await linted();
    const scope = lintScope(rig.tree.id, "eslint");
    const recorded: (string | null)[] = [];
    rig.provider.timeOut.set("src/a.js", 2);
    // A nudge during each lint ends the pass after its part: the retry is the next pass's.
    rig.provider.beforeLint = () => {
      recorded.push(rig.store.meta.get(timeoutsKey(scope)));
      rig.pass.nudge();
    };
    await rig.step(() => rig.tree.write("src/a.js", "ok\n"));
    expect(rig.provider.calls.slice(1)).toEqual([["src/a.js"], ["src/a.js"]]);
    expect(rig.reports.length).toBeGreaterThanOrEqual(3);
    // The second pass's lint saw the first pass's timeout at the same key; its own made it unknown.
    expect(recorded[0]).toBeNull();
    expect(Object.keys(JSON.parse(recorded[1] ?? "{}"))).toEqual(["src/a.js"]);
    expect(outcomes(rig.store, rig.tree)).toEqual({ "src/a.js": "unknown", "src/b.js": "pass" });
    expect(rig.store.meta.get(timeoutsKey(scope))).toBeNull();
    await rig.pass.close();
  });
});

describe("a provider load the start budget ended (row 017-41)", () => {
  const nudged = async (rig: Awaited<ReturnType<typeof linted>>) => {
    rig.pass.nudge();
    await rig.pass.idle();
  };

  it("once: every judged file reads pending, its result kept, and the pass loads it again by itself", async () => {
    // Review 0.1.762 B1: an old result never reads current while the load waits.
    const rig = await linted();
    const source = sourceOf(rig.tree, () => BLOCKING);
    const id = rig.tree.id;
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    try {
      rig.provider.hang = 1;
      await rig.step(() => rig.tree.write("eslint.config.js", "export default [{}];\n"));
      expect(rig.provider.closed).toBe(1);
      expect(outcomes(rig.store, rig.tree)).toEqual({
        "src/a.js": "pending",
        "src/b.js": "pending",
      });
      const states = rig.store.states.list(id);
      expect(states.map((s) => s.judged?.outcome)).toEqual(["fail", "pass"]);
      expect(rig.store.transitions.lastId(id)).toBe(0);
      expect(lintStatus(source, id, null)).toMatchObject({
        failing: 0,
        pending: 2,
        linting: { done: 0, total: 2 },
      });
      expect(lintStop(source, id, null)?.notCurrent).toEqual({ pending: 2, stale: 0, unknown: 0 });
      expect(keyingLinted(rig.store, id, states)).toBe(false);

      // No nudge: the pass's own wake loads it again and keys the new config.
      await vi.advanceTimersByTimeAsync(1_000);
      await rig.pass.idle();
      expect(rig.provider.opened).toBe(2);
      expect(outcomes(rig.store, rig.tree)).toEqual({ "src/a.js": "fail", "src/b.js": "pass" });
      expect(lintStatus(source, id, null)).toMatchObject({ failing: 1, pending: 0 });
      expect(lintStatus(source, id, null)?.linting).toBeUndefined();
      expect(keyingLinted(rig.store, id, rig.store.states.list(id))).toBe(true);
      expect(rig.store.transitions.lastId(id)).toBe(0);
      expect(rig.store.meta.get(failedKey(id))).toBeNull();
      expect(rig.store.meta.get(offKey(id))).toBeNull();
      expect(rig.errors).toEqual([]);
    } finally {
      vi.useRealTimers();
    }
    await rig.pass.close();
  });

  it("once at a restart: the files wait pending, not quiet, and read their results again with no transition", async () => {
    const first = await linted();
    await first.pass.close();
    const id = first.tree.id;
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    try {
      // A new session whose first load times out: no config keying is due, so no keying waits.
      first.provider.hang = 1;
      const rig = lintPass(first.tree, first.provider);
      rig.pass.nudge();
      await rig.pass.idle();
      expect(outcomes(first.store, first.tree)).toEqual({
        "src/a.js": "pending",
        "src/b.js": "pending",
      });
      expect(keyingLinted(first.store, id, first.store.states.list(id))).toBe(true);

      await vi.advanceTimersByTimeAsync(1_000);
      await rig.pass.idle();
      expect(first.provider.opened).toBe(3);
      expect(outcomes(first.store, first.tree)).toEqual({ "src/a.js": "fail", "src/b.js": "pass" });
      // Their keys did not move: each reads its stored result, linted by no call.
      expect(first.provider.calls).toHaveLength(1);
      expect(first.store.transitions.lastId(id)).toBe(0);
      expect(rig.errors).toEqual([]);
      await rig.pass.close();
    } finally {
      vi.useRealTimers();
    }
  });

  it("twice in a row: every file reads unknown naming it, and the load waits for a config change", async () => {
    const rig = await linted();
    rig.provider.hang = 2;
    await rig.step(() => rig.tree.write("eslint.config.js", "export default [{}];\n"));
    await nudged(rig);
    expect(rig.provider.opened).toBe(2);
    expect(outcomes(rig.store, rig.tree)).toEqual({ "src/a.js": "unknown", "src/b.js": "unknown" });
    expect(rig.store.states.list(rig.tree.id).map((s) => s.reason)).toEqual([HUNG, HUNG]);
    expect(rig.store.meta.get(failedKey(rig.tree.id))).toBe(HUNG);
    expect(rig.store.meta.get(offKey(rig.tree.id))).toBeNull();

    // No load on each pass, nor at an edit: only a config or package change tries again.
    await nudged(rig);
    await rig.step(() => rig.tree.write("src/b.js", "ok\n\n"));
    expect(rig.provider.opened).toBe(2);
    await rig.step(() => rig.tree.write("eslint.config.js", "export default [{ }];\n"));
    expect(rig.provider.opened).toBe(3);
    expect(outcomes(rig.store, rig.tree)).toEqual({ "src/a.js": "fail", "src/b.js": "pass" });
    expect(rig.store.meta.get(failedKey(rig.tree.id))).toBeNull();
    expect(rig.errors).toEqual([]);
    await rig.pass.close();
  });
});
