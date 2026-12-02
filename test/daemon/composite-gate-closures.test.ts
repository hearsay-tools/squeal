import { describe, expect, it } from "vitest";
import { CompositeGate } from "../../src/core/daemon/composite-gate.js";
import { assembleClosure } from "../../src/core/keys/closure.js";
import { dependencyKeys } from "../../src/core/keys/dependencies.js";
import { KeyIndex } from "../../src/core/keys/key-index.js";
import { RunnerGate } from "../../src/core/scheduler/runner-gate.js";
import type { CheckGroup } from "../../src/core/types/check-groups.js";
import type { RelativePath } from "../../src/core/types/common.js";
import type { EnvironmentHash, FileHash, TestFileRef } from "../../src/core/types/keys.js";
import { DEFAULT_POLICY, type Policy } from "../../src/core/types/policy.js";
import type {
  FileImports,
  InvalidatedPath,
  ModuleGlobs,
  RunnerAdapter,
  RunnerClosure,
  RunnerPackages,
} from "../../src/core/types/runner.js";
import { NO_TRAITS } from "../../src/core/types/runner-traits.js";
import { groupPolicy } from "../scheduler/group-lanes-fixture.js";

/*
 * Row 025-42 (Q39 Cache): `CompositeGate` caches each closure without
 * `imports`, returns the runner's full closure to the caller, and adds no
 * `await` or state read before `closures.set`.
 */

const REF: TestFileRef = { project: "", path: "test/a.test.ts" };
const MANUAL_VITEST: readonly CheckGroup[] = [{ name: "unit", runner: "vitest", at: "manual" }];

function deferred<T>() {
  let resolve!: (value: T) => void;
  const promise = new Promise<T>((r) => {
    resolve = r;
  });
  return { promise, resolve };
}

const DEFAULT_IMPORTS: readonly FileImports[] = [
  { path: REF.path, sha1: "sha-test", static: ["src/a.ts"], dynamic: [] },
  { path: "src/a.ts", sha1: "sha-a", static: [], dynamic: [] },
];

function sampleClosure(
  paths: readonly RelativePath[] = [REF.path, "src/a.ts"],
  imports: readonly FileImports[] | null = DEFAULT_IMPORTS,
): RunnerClosure {
  const packages: RunnerPackages = {
    imports: [{ from: "src/a.ts", name: "acorn" }],
    builtins: ["node:fs"],
  };
  const globs: readonly ModuleGlobs[] = [
    { path: "src/a.ts", directories: ["fixtures"], recursive: [] },
  ];
  return {
    testFile: REF,
    paths,
    packages,
    globs,
    ...(imports === null ? {} : { imports }),
  };
}

function makeGate() {
  const policy: Policy = { ...DEFAULT_POLICY, ...groupPolicy({ checks: MANUAL_VITEST }) };
  const runnerGate = new RunnerGate(() => policy);
  const compositeGate = new CompositeGate(runnerGate);
  return { runnerGate, compositeGate };
}

function makeAdapter(
  onClosure: (testFile: TestFileRef) => Promise<RunnerClosure>,
  onInvalidate: (paths: readonly InvalidatedPath[]) => void = () => {},
): RunnerAdapter {
  return {
    name: "vitest",
    adapterVersion: "1",
    traits: NO_TRAITS,
    invalidate: async (paths) => {
      onInvalidate(paths);
      return { recreatedProjects: [] };
    },
    affected: async () => ({ direct: [], transitive: [] }),
    closure: onClosure,
    enumerate: async () => [],
    testFiles: async () => [REF],
    environment: async () => [],
    run: async () => {
      throw new Error("not run here");
    },
    close: async () => {},
  };
}

describe("CompositeGate closure cache (row 025-42)", () => {
  it("the cache holds no imports after a fetch", async () => {
    const { runnerGate, compositeGate } = makeGate();
    const full = sampleClosure();
    let calls = 0;
    const adapter = makeAdapter(async () => {
      calls += 1;
      return full;
    });

    const hold = runnerGate.hold(["vitest"]);
    const fetched = await compositeGate.closure(adapter, REF);
    hold.release();

    expect(fetched).toBe(full);
    expect(fetched.imports).toEqual(full.imports);
    expect(calls).toBe(1);

    // Runner is now shut: answered from the cache with no imports and no adapter call.
    const cached = await compositeGate.closure(adapter, REF);
    expect(calls).toBe(1);
    expect("imports" in cached).toBe(false);
    expect(cached.imports).toBeUndefined();

    // A closure that already had no imports stays without them too.
    const lean = sampleClosure([REF.path], null);
    let leanCalls = 0;
    const leanAdapter = makeAdapter(async () => {
      leanCalls += 1;
      return lean;
    });
    const hold2 = runnerGate.hold(["vitest"]);
    expect(await compositeGate.closure(leanAdapter, REF)).toBe(lean);
    hold2.release();
    const leanCached = await compositeGate.closure(leanAdapter, REF);
    expect(leanCalls).toBe(1);
    expect(leanCached).toBe(lean);
    expect("imports" in leanCached).toBe(false);
  });

  it("a shut runner answers closure() with today's paths, packages and hashes", async () => {
    const { runnerGate, compositeGate } = makeGate();
    const full = sampleClosure();
    const adapter = makeAdapter(async () => full);

    const hold = runnerGate.hold(["vitest"]);
    const open = await compositeGate.closure(adapter, REF);
    hold.release();
    const shut = await compositeGate.closure(adapter, REF);

    expect(shut.testFile).toEqual(open.testFile);
    expect(shut.paths).toEqual(open.paths);
    expect(shut.packages).toEqual(open.packages);
    expect(shut.globs).toEqual(open.globs);

    // Keying with the open closure and the shut cached closure yields the exact same key hash.
    const hashes: Readonly<Record<string, FileHash>> = {
      [REF.path]: "hash-test" as FileHash,
      "src/a.ts": "hash-a" as FileHash,
    };
    const envHash = "env-hash-1" as EnvironmentHash;
    const deps = dependencyKeys(
      {
        fingerprint: "lock-fp",
        patches: "",
        note: null,
        graph: {
          identities: (entries, excluded) =>
            entries
              .map((entry) => `${entry.name}@1.0.0`)
              .filter((id) => excluded === undefined || !excluded.has(id)),
          opaque: () => false,
        },
      },
      { imports: [], builtins: [] },
    );
    const keyFor = (closure: RunnerClosure) => {
      const index = new KeyIndex((path) => hashes[path]);
      index.setEnvironment(REF.project, envHash);
      index.setClosure(assembleClosure(closure, []), deps.of(closure.packages));
      return index.key(REF);
    };
    expect(deps.of(shut.packages)).toBe(deps.of(open.packages));
    expect(keyFor(shut)).not.toBeNull();
    expect(keyFor(shut)).toBe(keyFor(open));
  });

  it("two requests for one test file's closure at once", async () => {
    const { runnerGate, compositeGate } = makeGate();
    const d1 = deferred<RunnerClosure>();
    const d2 = deferred<RunnerClosure>();
    const c1 = sampleClosure([REF.path, "src/v1.ts"]);
    const c2 = sampleClosure([REF.path, "src/v2.ts"]);
    let calls = 0;
    const adapter = makeAdapter(() => {
      calls += 1;
      return calls === 1 ? d1.promise : d2.promise;
    });

    const hold = runnerGate.hold(["vitest"]);
    const p1 = compositeGate.closure(adapter, REF);
    const p2 = compositeGate.closure(adapter, REF);
    expect(calls).toBe(2);

    // Second request resolves first, first resolves last: last writer wins in the cache.
    d2.resolve(c2);
    expect(await p2).toBe(c2);
    d1.resolve(c1);
    expect(await p1).toBe(c1);
    hold.release();

    const cached = await compositeGate.closure(adapter, REF);
    expect(calls).toBe(2);
    expect(cached.paths).toEqual(c1.paths);
    expect(cached.packages).toEqual(c1.packages);
    expect("imports" in cached).toBe(false);
  });

  it("an invalidation between the runner's answer and the cache write", async () => {
    const { runnerGate, compositeGate } = makeGate();
    const pending = deferred<RunnerClosure>();
    const full = sampleClosure([REF.path, "src/a.ts"]);
    const invalidated: InvalidatedPath[][] = [];
    const adapter = makeAdapter(
      () => pending.promise,
      (paths) => invalidated.push([...paths]),
    );

    const hold = runnerGate.hold(["vitest"]);
    const fetching = compositeGate.closure(adapter, REF);
    // Resolve the runner's answer, then invalidate before the awaiting turn completes.
    pending.resolve(full);
    const inv = compositeGate.invalidate([adapter], [{ path: "src/a.ts", kind: "change" }]);
    const [answered] = await Promise.all([fetching, inv]);
    hold.release();

    expect(answered).toBe(full);
    expect(invalidated).toEqual([[{ path: "src/a.ts", kind: "change" }]]);
    // Invalidation does not evict the closure cache; the written entry stays without imports.
    const cached = await compositeGate.closure(adapter, REF);
    expect(cached.paths).toEqual(full.paths);
    expect(cached.packages).toEqual(full.packages);
    expect("imports" in cached).toBe(false);
  });

  it("a runner that shuts between two fetches of one closure", async () => {
    const { runnerGate, compositeGate } = makeGate();
    const v1 = sampleClosure([REF.path, "src/v1.ts"]);
    const v2 = sampleClosure([REF.path, "src/v2.ts"]);
    const second = deferred<RunnerClosure>();
    let calls = 0;
    const adapter = makeAdapter(async () => {
      calls += 1;
      return calls === 1 ? v1 : second.promise;
    });

    // First fetch populates the cache with V1 (without imports).
    const hold = runnerGate.hold(["vitest"]);
    expect(await compositeGate.closure(adapter, REF)).toBe(v1);

    // Second fetch starts while open; runner shuts before the second fetch resolves.
    const inFlight = compositeGate.closure(adapter, REF);
    expect(calls).toBe(2);
    hold.release();
    expect(runnerGate.shut("vitest")).toBe(true);

    // While shut and fetch 2 is still in flight, a shut request answers cached V1 without imports.
    const whileShut = await compositeGate.closure(adapter, REF);
    expect(calls).toBe(2);
    expect(whileShut.paths).toEqual(v1.paths);
    expect("imports" in whileShut).toBe(false);
    expect(runnerGate.owing(["vitest"])).toEqual(["vitest"]);

    // Fetch 2 resolves with V2: no new state read before `closures.set`, so V2 replaces V1 lean.
    second.resolve(v2);
    expect(await inFlight).toBe(v2);
    const afterSet = await compositeGate.closure(adapter, REF);
    expect(calls).toBe(2);
    expect(afterSet.paths).toEqual(v2.paths);
    expect(afterSet.packages).toEqual(v2.packages);
    expect("imports" in afterSet).toBe(false);
  });
});
