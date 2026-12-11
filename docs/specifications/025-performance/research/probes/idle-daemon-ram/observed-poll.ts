// Probe for row 025-55 (spec 025 D18): what the observed poll and a SharedPaths view cost
// before and after, on a temporary store whose `meta` holds values the size of a large
// clone's (observedModules 26 MiB, observed 8.6 MiB; research `idle-daemon-ram.md` 2).
// Run from the repository root:
//   node --expose-gc --import tsx docs/specifications/025-performance/research/probes/idle-daemon-ram/observed-poll.ts
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { getHeapStatistics } from "node:v8";
import { compare } from "../../../../../../src/core/fs/compare.js";
import { metaDigest, SharedPaths } from "../../../../../../src/core/keys/shared-paths.js";
import { isStoreOpenFailure, openStore } from "../../../../../../src/core/store/open.js";
import type { Store } from "../../../../../../src/core/types/store.js";

const gc = (globalThis as { gc?: () => void }).gc;
if (gc === undefined) throw new Error("run with --expose-gc");
const heap = () => {
  gc();
  gc();
  return getHeapStatistics().used_heap_size;
};
const mib = (bytes: number) => (bytes / 2 ** 20).toFixed(1);

const dir = mkdtempSync(join(tmpdir(), "squeal-observed-poll-"));
try {
  const store = openStore(dir, { busyTimeoutMs: 10_000 });
  if (isStoreOpenFailure(store)) throw new Error(JSON.stringify(store));
  const paths = Array.from(
    { length: 6_000 },
    (_, i) => `packages/server/src/features/area-${i % 40}/module-name-${String(i).padStart(5, "0")}.ts`,
  );
  const entries = (count: number, members: number) => {
    const out: Record<string, string[]> = {};
    for (let e = 0; e < count; e += 1) {
      const own = new Set<string>();
      for (let m = 0; m < members; m += 1) own.add(paths[(e * 7 + m * 13) % paths.length] as string);
      out[`packages/server/test/unit/area-${e % 40}/case-${String(e).padStart(5, "0")}.test.ts`] = [
        ...own,
      ].sort(compare);
    }
    return JSON.stringify(out);
  };
  const keys = ["observed.server", "observedDirect.server", "observedModules.server", "observedStartup.server"];
  store.transaction(() => {
    store.meta.set("observed.server", entries(1_500, 100));
    store.meta.set("observedDirect.server", entries(200, 20));
    store.meta.set("observedModules.server", entries(4_500, 100));
    store.meta.set("observedStartup.server", JSON.stringify(paths.slice(0, 20)));
  });
  for (const key of keys) console.log(`${key}: ${mib(store.meta.get(key)?.length ?? 0)} MiB`);

  const median = (fn: () => void, runs = 15) => {
    const times: number[] = [];
    for (let i = 0; i < runs; i += 1) {
      const start = performance.now();
      fn();
      times.push(performance.now() - start);
    }
    return times.sort((a, b) => a - b)[Math.floor(runs / 2)]?.toFixed(1);
  };

  // The lifecycle poll (lifecycle.ts startTimers `readObserved`), one tick with nothing changed.
  const oldRead = () => JSON.stringify(keys.map((key) => store.meta.get(key)));
  const newRead = () => keys.map((key) => metaDigest(store.meta.get(key)) ?? "-").join(" ");
  let oldSnapshot: string | null = oldRead();
  let newSnapshot: string | null = newRead();
  console.log(`poll snapshot kept: before ${mib(oldSnapshot.length)} MiB, after ${newSnapshot.length} chars`);
  console.log(`one poll, nothing changed: before ${median(() => void (oldRead() === oldSnapshot))} ms`);
  console.log(`one poll, nothing changed: after ${median(() => void (newRead() === newSnapshot))} ms`);
  console.log(`  of which the reads alone: ${median(() => void keys.map((key) => store.meta.get(key)))} ms`);
  oldSnapshot = null;
  newSnapshot = null;

  // A view of observedModules: heap it keeps, and a refresh with nothing changed.
  const reference = (s: Store, key: string) => {
    const sets = new Map<string, Set<string>>();
    let read: string | null = null;
    return {
      refresh() {
        const raw = s.meta.get(key);
        if (raw === read) return;
        read = raw;
        for (const [entry, list] of Object.entries(JSON.parse(raw ?? "{}") as Record<string, string[]>)) {
          const known = sets.get(entry) ?? new Set<string>();
          for (const path of list) known.add(path);
          sets.set(entry, known);
        }
      },
    };
  };
  for (const [name, make] of [
    ["before (text and a Set of strings per entry)", () => reference(store, "observedModules.server")],
    ["after (digest and path numbers)", () => new SharedPaths(store, "observedModules.server")],
  ] as const) {
    const base = heap();
    const view = make();
    view.refresh();
    const kept = heap() - base;
    const unchanged = median(() => view.refresh());
    // A commit elsewhere moves the store's change marker: the value is read and hashed again.
    const moved = median(() => {
      store.transaction(() => store.meta.set("unrelated", String(Math.random())));
      view.refresh();
    });
    console.log(`observedModules view ${name}: keeps ${mib(kept)} MiB; refresh, nothing changed: ${unchanged} ms; after another commit: ${moved} ms`);
  }
  store.close();
} finally {
  rmSync(dir, { recursive: true, force: true });
}
