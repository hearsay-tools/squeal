import { existsSync } from "node:fs";
import { afterEach, describe, expect, it, vi } from "vitest";
import { COVERAGE_RECORD_VERSION, encodeRecord } from "../../src/core/code/coverage/record.js";
import {
  codeStorePath,
  isCodeStoreOpenFailure,
  openCodeStore,
} from "../../src/core/code/store/open.js";
import {
  type CoverageRequest,
  openExistingCodeStore,
  readStaleCoverage,
} from "../../src/core/reach/stale-coverage.js";
import { DEFAULT_POLICY } from "../../src/core/types/policy.js";
import { fakeRepo, seedStore } from "../status/helpers.js";

/*
 * Spec 015 D11 as amended 2026-12-07 (row 015-134): `squeal impact` reads
 * a recording runner's newest stored coverage record when none is at its
 * current key, by the exact (project, path) of the record's result, picks
 * the winner by stored time before it reads any record, and never creates
 * `code.sqlite`.
 */

const CODE_ON = { complexity: { ...DEFAULT_POLICY.complexity, enabled: true } };

/** Code stores a test opened; the store `seedStore` opened closes itself. */
const codes: { close(): void }[] = [];
afterEach(() => {
  for (const code of codes.splice(0)) code.close();
});

const A = "test/a.test.ts";

function setup() {
  const repo = fakeRepo();
  const store = seedStore(repo);
  const result = (project: string, path: string, key: string, at: number) =>
    store.results.putMany([
      {
        check: { kind: "file", project, testPath: path },
        key,
        outcome: "pass",
        durationMs: 1000,
        location: null,
        fingerprint: null,
        summary: null,
        errors: [],
        provenance: {
          worktreeId: repo.mainId,
          revision: 1,
          commit: null,
          dirty: true,
          runId: "run-1",
          recordedAt: at,
        },
      },
    ]);
  const writer = openCodeStore(repo.commonDir, CODE_ON);
  if (isCodeStoreOpenFailure(writer)) throw new Error(JSON.stringify(writer));
  let closed = false;
  codes.push({ close: () => closed || writer.close() });
  const close = () => {
    closed = true;
    writer.close();
  };
  /** A record at `key` stored at `at`: `called` ran a function, `loaded` loaded only. */
  const coverage = (key: string, at: number, called: string[], loaded: string[] = []) => {
    const source = (path: string, hit: 0 | 1) => ({
      path,
      blob: `blob-${path}`,
      lines: "",
      covered: "",
      functions: [
        [1, 0, 9, 1, 1],
        [2, 2, 4, 3, hit],
      ] as [number, number, number, number, 0 | 1][],
    });
    writer.coverage.put(
      { resultKey: key, providerVersion: COVERAGE_RECORD_VERSION },
      encodeRecord({
        v: 1,
        sources: [...called.map((p) => source(p, 1)), ...loaded.map((p) => source(p, 0))],
        unread: [],
      }),
      at,
    );
  };
  const reader = () => {
    const code = openExistingCodeStore(repo.commonDir, 1000);
    if (code === null) throw new Error("no code store");
    codes.push(code);
    return code;
  };
  return { repo, store, result, coverage, close, reader };
}

const request = (path: string, key: string | null, project = "", runner = "vitest" as const) =>
  ({ ref: { project, path }, key, runner }) satisfies CoverageRequest;

describe("openExistingCodeStore", () => {
  it("returns null and never creates code.sqlite when it is absent", () => {
    const repo = fakeRepo();
    expect(openExistingCodeStore(repo.commonDir, 1000)).toBeNull();
    expect(existsSync(codeStorePath(repo.commonDir))).toBe(false);
  });

  it("opens an existing file with no policy at all, so complexity off still reads it", () => {
    const { close, reader } = setup();
    close();
    const code = reader();
    expect(code.storedRecords(COVERAGE_RECORD_VERSION)).toEqual([]);
  });
});

describe("readStaleCoverage", () => {
  it("with coverage off, reads the newest stored record of the test file at any key, labelled stale", () => {
    const { store, result, coverage, close, reader } = setup();
    result("", A, "key-old", 1);
    result("", A, "key-newer", 2);
    result("", A, "key-now", 3);
    coverage("key-old", 100, ["src/old.ts"]);
    coverage("key-newer", 200, ["src/one.ts"], ["src/two.ts"]);
    close();
    const read = readStaleCoverage(store, reader(), [request(A, "key-now")], { current: false });
    const [view] = read.views;
    expect(view?.fresh).toBe(false);
    expect(view?.view).toMatchObject({ kind: "record", called: new Set(["src/one.ts"]) });
    expect(view?.view.kind === "record" && [...view.view.loaded].sort()).toEqual([
      "src/one.ts",
      "src/two.ts",
    ]);
    expect(read.source).toBe("stale");
    expect(read.summary).toEqual({ testFiles: 1, oldestAt: 200, newestAt: 200 });
  });

  it("keeps projects apart: a record of one project's path never serves another's", () => {
    const { store, result, coverage, close, reader } = setup();
    result("web", A, "key-web", 1);
    result("api", A, "key-api-old", 1);
    coverage("key-web", 300, ["src/web.ts"]);
    close();
    const read = readStaleCoverage(
      store,
      reader(),
      [request(A, "key-web-now", "web"), request(A, "key-api-now", "api")],
      { current: false },
    );
    expect(read.views[0]?.view).toMatchObject({ kind: "record", called: new Set(["src/web.ts"]) });
    expect(read.views[1]?.view).toEqual({ kind: "unknown" });
    expect(read.summary).toEqual({ testFiles: 1, oldestAt: 300, newestAt: 300 });
  });

  it("with coverage on, reads the current key's record as current and falls back for the rest", () => {
    const { store, result, coverage, close, reader } = setup();
    const B = "test/b.test.ts";
    result("", A, "key-a", 1);
    result("", B, "key-b-old", 1);
    coverage("key-a", 50, ["src/a.ts"]);
    coverage("key-b-old", 40, ["src/b.ts"]);
    close();
    const read = readStaleCoverage(
      store,
      reader(),
      [request(A, "key-a"), request(B, "key-b"), request("test/c.test.ts", "key-c")],
      { current: true },
    );
    expect(read.views.map((v) => [v.fresh, v.view.kind])).toEqual([
      [true, "record"],
      [false, "record"],
      [false, "none"],
    ]);
    expect(read.source).toBe("mixed");
    expect(read.summary).toEqual({ testFiles: 1, oldestAt: 40, newestAt: 40 });
  });

  it("reads only the winner's record, and nothing for pytest", () => {
    const { store, result, coverage, close, reader } = setup();
    result("", A, "key-1", 1);
    result("", A, "key-2", 2);
    result("", "test_p.py", "key-p", 2);
    coverage("key-1", 10, ["src/one.ts"]);
    coverage("key-2", 20, ["src/two.ts"]);
    coverage("key-p", 20, ["src/p.py"]);
    close();
    const code = reader();
    const get = vi.spyOn(code.coverage, "get");
    const read = readStaleCoverage(
      store,
      code,
      [
        request(A, "key-now"),
        { ref: { project: "", path: "test_p.py" }, key: "k", runner: "pytest" },
      ],
      { current: false },
    );
    expect(get.mock.calls.map(([key]) => key.resultKey)).toEqual(["key-2"]);
    expect(read.views[1]).toEqual({ view: { kind: "unknown" }, fresh: false });
  });

  it("falls back by unique path across projects when no exact project matches (015-138)", () => {
    const { store, result, coverage, close, reader } = setup();
    result("", A, "key-unnamed", 1);
    coverage("key-unnamed", 300, ["src/old.ts"]);
    close();
    const read = readStaleCoverage(store, reader(), [request(A, "key-unit-now", "unit")], {
      current: false,
    });
    expect(read.views[0]).toMatchObject({
      fresh: false,
      view: { kind: "record", called: new Set(["src/old.ts"]) },
    });
    expect(read.source).toBe("stale");
    expect(read.summary).toEqual({ testFiles: 1, oldestAt: 300, newestAt: 300 });
  });

  it("reads none without a code store", () => {
    const { store } = setup();
    const read = readStaleCoverage(store, null, [request(A, "key")], { current: true });
    expect(read).toEqual({
      views: [{ view: { kind: "none" }, fresh: false }],
      source: "none",
      summary: null,
    });
  });
});
