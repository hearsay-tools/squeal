import { describe, expect, it, onTestFinished, vi } from "vitest";
import { startDaemon } from "../../src/core/daemon/daemon.js";
import { readHeader } from "../../src/core/state/header.js";
import { FakeProvider, fakeOxlint } from "../lint/pass/helpers.js";
import { createFixtureRepo, delay, SLOW, waitFor, withStore } from "./helpers.js";

/*
 * Spec 025 D19 (row 025-56), against a real daemon with complexity on and two
 * lint tools: its passes hold one lint.sqlite connection, and its idle
 * release runs `PRAGMA shrink_memory` on every store, code and lint
 * connection it holds. The test sees each connection the daemon's modules
 * make through a recording `DatabaseSync`.
 */

interface Made {
  readonly path: string;
  readonly ran: string[];
  readonly db: { readonly isOpen: boolean };
}
const made = vi.hoisted(() => [] as Made[]);
vi.mock("node:sqlite", async (original) => {
  const sqlite = await original<typeof import("node:sqlite")>();
  class Recorded extends sqlite.DatabaseSync {
    readonly ran: string[] = [];
    constructor(...args: ConstructorParameters<typeof sqlite.DatabaseSync>) {
      super(...args);
      made.push({ path: String(args[0]), ran: this.ran, db: this });
    }
    override exec(sql: string): void {
      this.ran.push(sql);
      super.exec(sql);
    }
  }
  return { ...sqlite, DatabaseSync: Recorded };
});

const SHRINK = "PRAGMA shrink_memory";
const openTo = (file: string) =>
  made.filter((m) => m.db.isOpen && m.path.endsWith(`/squeal/${file}`));

describe("a daemon's SQLite connections at its idle release (025 D19)", SLOW, () => {
  it("lints two tools over one lint.sqlite connection, and shrinks each store, code and lint connection once idle", async () => {
    const repo = createFixtureRepo({
      files: {
        "squeal.config.json": `${JSON.stringify({
          complexity: { enabled: true },
          coverage: { enabled: false },
          lint: { enabled: true, tools: ["eslint", "oxlint"] },
        })}\n`,
      },
    });
    onTestFinished(repo.cleanup);
    const eslint = new FakeProvider();
    eslint.extensions.add(".ts");
    const oxlint = fakeOxlint();
    oxlint.extensions.add(".ts");
    let offset = 0;
    const gc = vi.fn();
    const lines: string[] = [];
    const daemon = await startDaemon({
      root: repo.root,
      env: repo.env,
      now: () => Date.now() + offset,
      log: (line) => lines.push(line),
      gc: () => gc,
      heapInUse: () => 100 * 2 ** 20,
      timings: { checkMs: 50 },
      lintProviders: { eslint: () => eslint, oxlint: () => oxlint },
    });
    if ("reason" in daemon) throw new Error(daemon.message);
    onTestFinished(async () => {
      await daemon.stop("stop-requested");
    });
    await daemon.ready;
    await waitFor(
      () => withStore(repo, (store) => readHeader(store, repo.worktreeId).counts.pending === 0),
      60_000,
      "the baseline done",
    );
    await waitFor(
      () => (eslint.opened > 0 && oxlint.opened > 0 && openTo("code.sqlite").length > 0) || null,
      30_000,
      "both lint passes and the code pass",
    );
    expect(openTo("lint.sqlite")).toHaveLength(1);

    const held = [...openTo("store.sqlite"), ...openTo("code.sqlite"), ...openTo("lint.sqlite")];
    // Under load a later tier may start the quiet again after the clock moved: move it until it held.
    await waitFor(
      async () => {
        offset += 61_000;
        await delay(200);
        return gc.mock.calls.length > 0;
      },
      60_000,
      "the idle GC",
    );
    const release = lines.find((line) => line.startsWith("idle: gave back the page cache"));
    expect(release).toBeDefined();
    const still = held.filter((m) => m.db.isOpen);
    expect(still.length).toBeGreaterThanOrEqual(3);
    for (const m of still) expect(m.ran.filter((sql) => sql === SHRINK)).toHaveLength(1);
    // The test's own reads, closed by now, are no connection the daemon holds.
    const others = made.filter((m) => !m.db.isOpen && m.ran.includes(SHRINK));
    expect(others).toEqual([]);
    expect(release).toBe(`idle: gave back the page cache of ${still.length} SQLite connections`);
  });
});
