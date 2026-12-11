import { afterAll, describe, expect, it } from "vitest";
import { exposeGc, type GcFunction, readHeapInUse } from "../../src/core/daemon/idle-gc.js";
import { compare } from "../../src/core/fs/compare.js";
import { metaDigest, pathTableOf, SharedPaths } from "../../src/core/keys/shared-paths.js";
import type { RelativePath } from "../../src/core/types/common.js";
import type { Store } from "../../src/core/types/store.js";
import { fakeCommonDir, open } from "../store/helpers.js";

/*
 * Row 025-55 (spec 025 D18): `SharedPaths` keeps a digest of the stored value, not its text, and
 * every view of one store holds each distinct path once, in one path table.
 */

/** A store of `meta` alone, its value built afresh at each read, so the store holds no string. */
function metaStore(): Store & { values: Map<string, Buffer> } {
  const values = new Map<string, Buffer>();
  const meta = {
    get: (key: string) => values.get(key)?.toString("utf8") ?? null,
    set: (key: string, value: string) => void values.set(key, Buffer.from(value, "utf8")),
    delete: (key: string) => void values.delete(key),
  };
  return { meta, values, transaction: <T>(fn: () => T) => fn() } as unknown as Store & {
    values: Map<string, Buffer>;
  };
}

/** `SharedPaths` as it was before row 025-55: the stored text kept, a `Set` of strings per entry. */
class ReferencePaths {
  readonly #sets = new Map<string, Set<RelativePath>>();
  #read: string | null | undefined = undefined;
  readonly #unwritten = new Map<string, Set<RelativePath>>();
  constructor(
    private readonly store: Store,
    readonly key: string,
    private readonly shape: "map" | "list" = "map",
  ) {}
  of(entry = ""): readonly RelativePath[] {
    if (this.#read === undefined) this.refresh();
    return [...(this.#sets.get(entry) ?? [])].sort(compare);
  }
  refresh(): string[] {
    const raw = this.store.meta.get(this.key);
    if (raw === this.#read) return [];
    this.#read = raw;
    const grown: string[] = [];
    for (const [entry, paths] of Object.entries(parseRef(raw, this.shape))) {
      if (mergeRef(this.#sets, entry, paths).length > 0) grown.push(entry);
    }
    return grown;
  }
  see(entry: string, paths: readonly RelativePath[]): RelativePath[] {
    if (this.#read === undefined) this.refresh();
    const added = mergeRef(this.#sets, entry, paths);
    if (added.length > 0) mergeRef(this.#unwritten, entry, added);
    return added;
  }
  write(): void {
    if (this.#unwritten.size === 0) return;
    const stored = parseRef(this.store.meta.get(this.key), this.shape);
    let missing = false;
    for (const [entry, paths] of this.#unwritten) {
      const held = new Set(stored[entry] ?? []);
      const lacked = [...paths].filter((p) => !held.has(p));
      if (lacked.length === 0) this.#unwritten.delete(entry);
      else {
        stored[entry] = [...held, ...lacked].sort(compare);
        missing = true;
      }
    }
    if (!missing) return;
    const text =
      this.shape === "list"
        ? JSON.stringify(stored[""] ?? [])
        : JSON.stringify(
            Object.fromEntries(Object.entries(stored).sort(([a], [b]) => compare(a, b))),
          );
    this.store.meta.set(this.key, text);
  }
}

function mergeRef(sets: Map<string, Set<string>>, entry: string, paths: readonly string[]) {
  const known = sets.get(entry) ?? new Set<string>();
  const added = paths.filter((p) => !known.has(p));
  for (const path of added) known.add(path);
  sets.set(entry, known);
  return added;
}

function parseRef(raw: string | null, shape: "map" | "list"): Record<string, string[]> {
  if (raw === null) return {};
  let value: unknown;
  try {
    value = JSON.parse(raw);
  } catch {
    return {};
  }
  const entries = shape === "list" ? { "": value } : value;
  if (typeof entries !== "object" || entries === null || Array.isArray(entries)) return {};
  return Object.fromEntries(
    Object.entries(entries).flatMap(([entry, paths]) =>
      Array.isArray(paths) ? [[entry, paths.filter((p) => typeof p === "string")]] : [],
    ),
  );
}

/**
 * Wraps `store`'s `meta.get` in place, so the store stays the one `openStore` made and keeps its
 * change marker. Returns the count of reads.
 */
function onRead(store: Store, around: (read: () => string | null) => string | null): () => number {
  const meta = store.meta;
  let reads = 0;
  (store as { meta: Store["meta"] }).meta = {
    ...meta,
    get: (key: string) => {
      reads += 1;
      return around(() => meta.get(key));
    },
  };
  return () => reads;
}

/** A small seeded generator, so a failing sequence repeats. */
function random(seed: number): () => number {
  let state = seed >>> 0;
  return () => {
    state = (state * 1_664_525 + 1_013_904_223) >>> 0;
    return state / 2 ** 32;
  };
}

describe("SharedPaths against the view it replaced (row 025-55)", () => {
  /**
   * The store each implementation gets, and the writer another worktree writes through: a `meta`
   * map (no change marker, so the digest decides), or SQLite (the marker decides first) with the
   * other worktree on a second connection.
   */
  const stores = {
    mock: () => {
      const store = metaStore();
      return { store, other: store };
    },
    sqlite: () => {
      const dir = fakeCommonDir();
      return { store: open(dir), other: open(dir) };
    },
  };
  const cases = (["map", "list"] as const).flatMap((shape) =>
    (["mock", "sqlite"] as const).map((kind) => ({ shape, kind })),
  );
  for (const { shape, kind } of cases) {
    it(`reports, returns and stores the same for one sequence of stored values (${shape}, ${kind})`, () => {
      const next = random(shape === "map" ? 25_055 : 55_025);
      const pick = <T>(items: readonly T[]): T => items[Math.floor(next() * items.length)] as T;
      const pathPool = Array.from({ length: 24 }, (_, i) => `src/dir${i % 5}/file-${i}.ts`);
      const entries = shape === "list" ? [""] : ["a.test.ts", "b.test.ts", "c.test.ts"];
      const paths = () =>
        Array.from({ length: 1 + Math.floor(next() * 5) }, () => pick(pathPool)).concat(
          next() < 0.2 ? [pick(pathPool), pick(pathPool)] : [],
        );
      const value = () => {
        if (next() < 0.1) return "{not json";
        const record = Object.fromEntries(
          entries.map((e) => [e, [...new Set(paths())].sort(compare)]),
        );
        return shape === "list" ? JSON.stringify(record[""]) : JSON.stringify(record);
      };
      // Each implementation over its own store; another worktree's write goes to both.
      const [oldSide, newSide] = [stores[kind](), stores[kind]()];
      const [oldStore, newStore] = [oldSide.store, newSide.store];
      const old = new ReferencePaths(oldStore, "k", shape);
      const now = new SharedPaths(newStore, "k", shape);
      const history: string[] = [];
      for (let step = 0; step < 2_000; step += 1) {
        const roll = next();
        const entry = pick(entries);
        if (roll < 0.25) {
          // Another worktree writes: a new value, or one stored before (a change, then back).
          const text = history.length > 0 && next() < 0.4 ? pick(history) : value();
          history.push(text);
          for (const { other } of [oldSide, newSide]) {
            other.transaction(() => other.meta.set("k", text));
          }
        } else if (roll < 0.45) {
          expect(now.refresh()).toEqual(old.refresh());
        } else if (roll < 0.7) {
          const seen = paths();
          expect(now.see(entry, seen)).toEqual(old.see(entry, seen));
        } else if (roll < 0.85) {
          old.write();
          now.write();
          expect(newStore.meta.get("k")).toBe(oldStore.meta.get("k"));
        } else {
          expect(now.of(entry)).toEqual(old.of(entry));
        }
      }
      for (const entry of entries) expect(now.of(entry)).toEqual(old.of(entry));
    });
  }

  it("reads a value that changes and changes back between two refreshes as no change", () => {
    const store = metaStore();
    const view = new SharedPaths(store, "k");
    store.meta.set("k", '{"t":["a"]}');
    expect(view.refresh()).toEqual(["t"]);
    store.meta.set("k", '{"t":["a","b"]}');
    store.meta.set("k", '{"t":["a"]}');
    expect(view.refresh()).toEqual([]);
    store.meta.set("k", '{"t":["a","b"]}');
    expect(view.refresh()).toEqual(["t"]);
    expect(view.of("t")).toEqual(["a", "b"]);
  });

  // The change marker is read before the value: a commit landing just after the value's read
  // moves it, so the next refresh reads that commit (row 025-55).
  it("reads a commit that lands between the value's read and the next refresh", () => {
    const dir = fakeCommonDir();
    const [one, two] = [open(dir), open(dir)];
    let landAfterRead: (() => void) | null = () =>
      two.transaction(() => two.meta.set("k", '{"t":["a","b"]}'));
    const reads = onRead(one, (read) => {
      const value = read();
      const land = landAfterRead;
      landAfterRead = null;
      land?.();
      return value;
    });
    one.transaction(() => one.meta.set("k", '{"t":["a"]}'));
    const view = new SharedPaths(one, "k");
    expect(view.refresh()).toEqual(["t"]);
    expect(view.of("t")).toEqual(["a"]);
    expect(view.refresh()).toEqual(["t"]);
    expect(view.of("t")).toEqual(["a", "b"]);
    expect(view.refresh()).toEqual([]);
    // The marker holds from here: no commit, no read.
    const settled = reads();
    expect(view.refresh()).toEqual([]);
    expect(reads()).toBe(settled);
  });

  // Review 0.1.788 S1, first sequence: a read that throws keeps no marker, so the retry reads.
  it("reads again after a read that failed, and reports what another worktree committed", () => {
    const dir = fakeCommonDir();
    const [one, two] = [open(dir), open(dir)];
    one.transaction(() => one.meta.set("k", '{"t":["a"]}'));
    let fail = false;
    onRead(one, (read) => {
      if (fail) {
        fail = false;
        throw new Error("injected: a transient read failure");
      }
      return read();
    });
    const view = new SharedPaths(one, "k");
    expect(view.refresh()).toEqual(["t"]);
    two.transaction(() => two.meta.set("k", '{"t":["a","b"]}'));
    fail = true;
    expect(() => view.refresh()).toThrow("injected");
    expect(view.refresh()).toEqual(["t"]);
    expect(view.of("t")).toEqual(["a", "b"]);
  });

  // Review 0.1.788 S1, second sequence: `total_changes()` stays moved past a rolled-back change,
  // so a refresh inside a transaction keeps no marker.
  it("reads the stored value again after a refresh inside a transaction that rolled back", () => {
    const dir = fakeCommonDir();
    const [one, two] = [open(dir), open(dir)];
    one.transaction(() => one.meta.set("k", '{"t":["a"]}'));
    const view = new SharedPaths(one, "k");
    expect(view.refresh()).toEqual(["t"]);
    two.transaction(() => two.meta.set("k", '{"t":["a","b"]}'));
    expect(() =>
      one.transaction(() => {
        one.meta.set("k", "{}");
        expect(view.refresh()).toEqual([]);
        throw new Error("injected: the transaction rolls back");
      }),
    ).toThrow("injected");
    expect(one.meta.get("k")).toBe('{"t":["a","b"]}');
    expect(view.refresh()).toEqual(["t"]);
    expect(view.of("t")).toEqual(["a", "b"]);
  });

  it("merges another connection's write between two refreshes, as growth, once", () => {
    const dir = fakeCommonDir();
    const [one, two] = [open(dir), open(dir)];
    const [a, b] = [new SharedPaths(one, "k"), new SharedPaths(two, "k")];
    expect(a.of("t")).toEqual([]);
    b.see("t", ["lib/b.py"]);
    b.write();
    a.see("u", ["lib/a.py"]);
    a.write();
    expect(a.refresh()).toEqual(["t"]);
    expect(a.refresh()).toEqual([]);
    expect(b.refresh()).toEqual(["u"]);
    expect([a.of("t"), a.of("u")]).toEqual([b.of("t"), b.of("u")]);
  });
});

describe("the digest of a stored value", () => {
  it("is equal for equal text, differs for other text, and keeps null", () => {
    expect(metaDigest(null)).toBeNull();
    expect(metaDigest('{"t":["a"]}')).toBe(metaDigest(`{"t":${JSON.stringify(["a"])}}`));
    expect(metaDigest('{"t":["a"]}')).not.toBe(metaDigest('{"t":["b"]}'));
    expect(metaDigest("")).not.toBeNull();
  });
});

describe("one path table per store (row 025-55)", () => {
  it("holds each path of every view once, and a view's paths by the table's numbers", () => {
    const store = metaStore();
    const [x, y] = [new SharedPaths(store, "x"), new SharedPaths(store, "y", "list")];
    x.see("t1", ["b.ts", "a.ts"]);
    x.see("t2", ["a.ts", "c.ts"]);
    y.see("", ["c.ts", "a.ts"]);
    const table = pathTableOf(store);
    const ids = ["a.ts", "b.ts", "c.ts"].map((path) => table.known(path));
    expect(new Set(ids).size).toBe(3);
    expect(ids.map((id) => table.path(id as number))).toEqual(["a.ts", "b.ts", "c.ts"]);
    expect(table.known("d.ts")).toBeUndefined();
    expect(pathTableOf(metaStore()).known("a.ts")).toBeUndefined();
    expect([x.of("t1"), x.of("t2"), y.of()]).toEqual([
      ["a.ts", "b.ts"],
      ["a.ts", "c.ts"],
      ["a.ts", "c.ts"],
    ]);
  });
});

describe("what a view keeps in the heap (row 025-55)", () => {
  let gc: GcFunction | null = null;
  const collect = () => {
    gc ??= exposeGc();
    if (gc === null) throw new Error("no gc in this test thread");
    gc({ type: "major", execution: "sync", flavor: "last-resort" });
    gc({ type: "major", execution: "sync", flavor: "last-resort" });
    return readHeapInUse();
  };
  const views: unknown[] = [];
  afterAll(() => {
    views.length = 0;
  });

  // The store as a daemon reads it: node:sqlite gives each read as a string on V8's heap.
  const sqliteStore = (key: string, value: () => string) => {
    const store = open(fakeCommonDir());
    store.transaction(() => store.meta.set(key, value()));
    return store;
  };

  it("keeps no string the size of the stored value after refresh", () => {
    // 32 MiB of JSON whitespace around one small entry: what a kept text costs, alone.
    const store = sqliteStore(
      "k",
      () => `{"t.test.ts":["src/kept/path/of/some/length.ts"]${" ".repeat(32 * 2 ** 20)}}`,
    );
    const before = collect();
    const view = new SharedPaths(store, "k");
    expect(view.refresh()).toEqual(["t.test.ts"]);
    expect(view.refresh()).toEqual([]);
    views.push(view);
    const kept = collect() - before;
    expect(view.of("t.test.ts")).toEqual(["src/kept/path/of/some/length.ts"]);
    // The text kept would be 32 MiB; the view keeps its digest and one path.
    expect(kept).toBeLessThan(2 * 2 ** 20);
  });

  it("keeps each path of many entries once, not once per entry", () => {
    const distinct = Array.from(
      { length: 500 },
      (_, i) => `src/some/fairly/long/module/directory/name-${String(i).padStart(4, "0")}.ts`,
    );
    const entries: Record<string, string[]> = {};
    for (let e = 0; e < 400; e += 1) {
      entries[`test/e${String(e).padStart(3, "0")}.test.ts`] = distinct
        .filter((_, i) => (i + e) % 2 === 0)
        .sort(compare);
    }
    const store = sqliteStore("k", () => JSON.stringify(entries));
    const before = collect();
    const view = new SharedPaths(store, "k");
    view.refresh();
    views.push(view);
    const kept = collect() - before;
    expect(view.of("test/e001.test.ts")).toEqual(entries["test/e001.test.ts"]);
    // 100,000 members: one string each (~100 bytes) and a Set slot each was about 10 MiB.
    // Held as numbers into a table of 500 paths, about 1 MiB.
    expect(kept).toBeLessThan(3 * 2 ** 20);
  });
});
