import { spawn } from "node:child_process";
import { once } from "node:events";
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { createInterface } from "node:readline";
import { afterEach, describe, expect, it, vi } from "vitest";
import { lintStorePath } from "../../../src/core/lint/store/open.js";
import {
  acknowledgeLint,
  readLintNews,
  registerLint,
  tellLint,
} from "../../../src/core/lint/surface/deliver.js";
import { lintStoreSource } from "../../../src/core/lint/surface/source.js";
import { readTold } from "../../../src/core/lint/surface/told.js";
import { FakeProvider, lintPass, lintTree } from "../pass/helpers.js";
import { consumer, lintRig, ownAfter, said, sourceOf } from "./helpers.js";

/*
 * Spec 017 D8 as amended 2026-12-03 (row 017-39, gh-284): a clean keying
 * summary (0 failing, 0 stale) never forces a Stop continuation. `0 -> 0`
 * is told on no boundary; the mark advances silently. `N -> 0` is told once
 * at a non-blocking boundary; at Stop it rides on other news or waits.
 * Delivery acknowledges with at least STATUS_BUSY_TIMEOUT_MS.
 */

const NEW_CONFIG = "export default [{ rules: { 'no-console': 'off' } }];\n";
const STOP = { stop: true } as const;

/** The mark's keying of `who`, as the lint store holds it. */
function keyingOf(rig: Awaited<ReturnType<typeof lintRig>>, who: ReturnType<typeof consumer>) {
  return readTold(rig.store.meta, who)?.keying ?? null;
}

/** Reads and acknowledges as the delivery does, with `options`; the news, `null` when silent. */
function deliver(
  rig: Awaited<ReturnType<typeof lintRig>>,
  who: ReturnType<typeof consumer>,
  at: number,
  options: { stop?: boolean; ride?: boolean } = {},
) {
  const read = readLintNews(rig.source, who, at, () => ownAfter(1), options);
  if (read?.ack != null) acknowledgeLint(rig.source, who, read.ack);
  return read?.news ?? null;
}

describe("a clean 0 -> 0 keying summary (017 D8, row 017-39)", () => {
  it("is not told after a first keying, and the mark advances", async () => {
    const tree = lintTree().write("src/a.js", "ok\n");
    tree.revise();
    const source = sourceOf(tree);
    const early = consumer(tree, "early");
    registerLint(source, early, 5_000);
    const { pass } = lintPass(tree, new FakeProvider());
    pass.nudge();
    await pass.idle();
    for (const stop of [false, true]) {
      const read = readLintNews(source, early, 5_100, () => ownAfter(0), { stop });
      expect(read?.news).toBeNull();
    }
    expect(tellLint(source, early, 5_100, () => ownAfter(0))).toBeNull();
    // Acknowledged silently: the next read has nothing to write.
    expect(readLintNews(source, early, 5_200, () => ownAfter(0))?.ack).toBeNull();
    await pass.close();
  });

  it("is not told after a config keying at any boundary, and later edits still are", async () => {
    for (const stop of [false, true]) {
      const rig = await lintRig({ "src/a.js": "ok\n" });
      const me = consumer(rig.tree);
      registerLint(rig.source, me, 5_000);
      const before = keyingOf(rig, me);
      rig.tree.write("eslint.config.js", NEW_CONFIG);
      await rig.revise();
      expect(deliver(rig, me, 5_100, { stop })).toBeNull();
      expect(keyingOf(rig, me)).toBe((before ?? 0) + 1);
      expect(deliver(rig, me, 5_200, { stop })).toBeNull();
      rig.tree.write("src/a.js", "bad no-alert\n");
      await rig.revise();
      expect(deliver(rig, me, 5_300, { stop })?.entries.map(said)).toEqual([
        "pass-to-fail src/a.js +no-alert",
      ]);
    }
  });
});

describe("a clean N -> 0 keying summary (017 D8, row 017-39)", () => {
  async function cleared() {
    const rig = await lintRig({ "src/a.js": "bad no-console\n" });
    const me = consumer(rig.tree);
    expect(registerLint(rig.source, me, 5_000)).toEqual({ v: 1, failing: 1, stale: 0 });
    rig.provider.off.add("no-console");
    rig.tree.write("eslint.config.js", NEW_CONFIG);
    await rig.revise();
    return { rig, me };
  }
  const summary = { reason: "config", revision: 2, failing: 0, stale: 0 };

  it("waits at Stop alone without advancing the mark, then is told once at the next boundary", async () => {
    const { rig, me } = await cleared();
    const before = keyingOf(rig, me);
    expect(deliver(rig, me, 5_100, STOP)).toBeNull();
    expect(deliver(rig, me, 5_150, STOP)).toBeNull();
    expect(keyingOf(rig, me)).toBe(before);
    expect(deliver(rig, me, 5_200)).toEqual({ v: 1, entries: [], more: 0, summary });
    expect(keyingOf(rig, me)).toBe((before ?? 0) + 1);
    expect(deliver(rig, me, 5_300)).toBeNull();
    expect(deliver(rig, me, 5_300, STOP)).toBeNull();
  });

  it("rides at Stop on other news, once", async () => {
    const { rig, me } = await cleared();
    expect(deliver(rig, me, 5_100, { stop: true, ride: true })).toEqual({
      v: 1,
      entries: [],
      more: 0,
      summary,
    });
    expect(deliver(rig, me, 5_200)).toBeNull();
  });

  it("waits at Stop alone even after an undelivered pre-keying edit without clearing the view", async () => {
    const rig = await lintRig({ "src/a.js": "bad no-console\n" });
    const me = consumer(rig.tree);
    expect(registerLint(rig.source, me, 5_000)).toEqual({ v: 1, failing: 1, stale: 0 });
    // An undelivered edit transition before the config keying clears the rule.
    rig.tree.write("src/a.js", "bad no-console\nbad no-undef\n");
    await rig.revise();
    rig.provider.off.add("no-console");
    rig.provider.off.add("no-undef");
    rig.tree.write("eslint.config.js", NEW_CONFIG);
    await rig.revise();

    const before = keyingOf(rig, me);
    expect(deliver(rig, me, 5_100, STOP)).toBeNull();
    expect(keyingOf(rig, me)).toBe(before);
    // The next non-Stop boundary must still see the failing view and tell the N -> 0 closure.
    expect(deliver(rig, me, 5_200)).toEqual({
      v: 1,
      entries: [],
      more: 0,
      summary: { reason: "config", revision: 3, failing: 0, stale: 0 },
    });
    expect(keyingOf(rig, me)).toBe((before ?? 0) + 1);
    expect(deliver(rig, me, 5_300)).toBeNull();
  });

  it("rides at Stop on a lint transition after the keying", async () => {
    const rig = await lintRig({ "src/a.js": "bad no-console\n", "src/b.js": "bad no-alert\n" });
    const me = consumer(rig.tree);
    registerLint(rig.source, me, 5_000);
    rig.provider.off.add("no-console");
    rig.tree.write("eslint.config.js", NEW_CONFIG);
    await rig.revise();
    rig.tree.write("src/b.js", "ok\n");
    await rig.revise();
    const news = deliver(rig, me, 5_100, STOP);
    expect(news?.summary).toEqual(summary);
    expect(news?.entries.map(said)).toEqual(["fail-to-pass src/b.js -no-alert"]);
    expect(deliver(rig, me, 5_200)).toBeNull();
  });
});

describe("a non-clean keying summary (017 D8)", () => {
  it("is still told at Stop once", async () => {
    const rig = await lintRig({ "src/a.js": "ok\n", "src/b.js": "bad no-console\n" });
    const me = consumer(rig.tree);
    registerLint(rig.source, me, 5_000);
    rig.tree.write("src/a.js", "bad no-alert\n");
    rig.tree.write("eslint.config.js", NEW_CONFIG);
    await rig.revise();
    expect(deliver(rig, me, 5_100, STOP)?.summary).toEqual({
      reason: "config",
      revision: 2,
      failing: 2,
      stale: 0,
    });
    expect(deliver(rig, me, 5_200, STOP)).toBeNull();
  });
});

describe("the lint acknowledgement's lock wait (017 D8, row 017-39)", () => {
  const children: ReturnType<typeof spawn>[] = [];
  afterEach(() => {
    for (const child of children.splice(0)) child.kill();
  });

  /** Holds the lint store's write lock in another process for `ms`; resolves once it holds it. */
  async function holdLock(path: string, ms: number) {
    const script = `
      const { DatabaseSync } = require("node:sqlite");
      const db = new DatabaseSync(process.argv[1]);
      db.exec("BEGIN IMMEDIATE");
      console.log("locked");
      setTimeout(() => { db.exec("COMMIT"); db.close(); }, Number(process.argv[2]));
    `;
    const child = spawn(process.execPath, ["-e", script, path, String(ms)], {
      stdio: ["ignore", "pipe", "inherit"],
    });
    children.push(child);
    const lines = createInterface({ input: child.stdout });
    const [line] = (await once(lines, "line")) as [string];
    expect(line).toBe("locked");
    return child;
  }

  it("waits at least STATUS_BUSY_TIMEOUT_MS though reads wait 150 ms", async () => {
    const rig = await lintRig({ "src/a.js": "bad no-console\n" });
    const me = consumer(rig.tree);
    registerLint(rig.source, me, 5_000);
    rig.tree.write("src/a.js", "bad no-alert\n");
    await rig.revise();
    await rig.pass.close();
    writeFileSync(
      join(rig.tree.root, "squeal.config.json"),
      JSON.stringify({ lint: { enabled: true } }),
    );
    const source = lintStoreSource(rig.tree.commonDir, rig.tree.root, { busyTimeoutMs: 150 });
    const read = readLintNews(source, me, 5_100, () => ownAfter(1));
    expect(read?.news?.entries).toHaveLength(1);
    const child = await holdLock(lintStorePath(rig.tree.commonDir), 400);
    acknowledgeLint(source, me, read?.ack ?? expect.unreachable());
    await vi.waitFor(() => expect(child.exitCode).not.toBeNull());
    expect(readLintNews(source, me, 5_200, () => ownAfter(1))?.news).toBeNull();
  });
});
