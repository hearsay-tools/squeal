// Probe (row 025-56 survey): every SQLite file a running daemon holds open, read from
// /proc/self/fd, with lint on for two tools and complexity and coverage on. Linux only.
// Run: copy to test/lint/pass/probe-connections.test.ts, then
// `PROBE_OUT=<file> pnpm exec vitest run test/lint/pass/probe-connections.test.ts`; delete the copy.
import { readdirSync, readlinkSync, writeFileSync } from "node:fs";
import { describe, expect, it, onTestFinished, vi } from "vitest";

const live = vi.hoisted(() => new Map<object, { path: string; stack: string; cache?: unknown }>());
vi.mock("node:sqlite", async (original) => {
  const sqlite = await original<typeof import("node:sqlite")>();
  class Tracked extends sqlite.DatabaseSync {
    constructor(...args: ConstructorParameters<typeof sqlite.DatabaseSync>) {
      super(...args);
      const stack = (new Error().stack ?? "").split("\n").slice(2, 9).join("\n");
      live.set(this, { path: String(args[0]), stack });
    }
    override close(): void {
      live.delete(this);
      super.close();
    }
  }
  return { ...sqlite, DatabaseSync: Tracked };
});
import { startDaemon } from "../../../src/core/daemon/daemon.js";
import { readHeader } from "../../../src/core/state/header.js";
import { createFixtureRepo, SLOW, waitFor, withStore } from "../../daemon/helpers.js";
import { FakeProvider, fakeOxlint } from "./helpers.js";

function sqliteFds(dir: string): Record<string, number> {
  const counts: Record<string, number> = {};
  for (const fd of readdirSync("/proc/self/fd")) {
    let target: string;
    try {
      target = readlinkSync(`/proc/self/fd/${fd}`);
    } catch {
      continue;
    }
    if (!target.startsWith(dir) || !/\.sqlite(-wal|-shm)?$/.test(target)) continue;
    const name = target.slice(dir.length + 1);
    counts[name] = (counts[name] ?? 0) + 1;
  }
  return counts;
}

describe("probe: the daemon's SQLite connections", SLOW, () => {
  it("lists them", async () => {
    const repo = createFixtureRepo({
      files: {
        "squeal.config.json": `${JSON.stringify({
          complexity: { enabled: true },
          coverage: { enabled: true },
          lint: { enabled: true, tools: ["eslint", "oxlint"] },
        })}\n`,
      },
    });
    onTestFinished(repo.cleanup);
    const eslint = new FakeProvider();
    eslint.extensions.add(".ts");
    const oxlint = fakeOxlint();
    oxlint.extensions.add(".ts");
    const daemon = await startDaemon({
      root: repo.root,
      env: repo.env,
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
    await waitFor(() => (eslint.opened > 0 && oxlint.opened > 0 ? true : null), 30_000, "lint");
    await new Promise((r) => setTimeout(r, 3_000));
    const counts = sqliteFds(repo.commonDir);
    const held = [...live.entries()].map(([db, at]) => {
      let cache: unknown = null;
      try {
        cache = (db as import("node:sqlite").DatabaseSync).prepare("PRAGMA cache_size").get();
      } catch (error) {
        cache = String(error);
      }
      return { ...at, cache };
    });
    writeFileSync(
      process.env.PROBE_OUT ?? "/dev/stderr",
      `${JSON.stringify({ counts, held }, null, 2)}\n`,
    );
    expect(Object.keys(counts).length).toBeGreaterThan(0);
  });
});
