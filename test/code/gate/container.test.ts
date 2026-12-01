import { mkdirSync, rmSync } from "node:fs";
import { join, resolve } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { fileRun } from "../../../src/cli/code-gate-files.js";
import type { GateRun, StoredEvidence } from "../../../src/core/code/gate/collect.js";
import { storedDurations } from "../../../src/core/code/gate/durations.js";
import { evaluate } from "../../../src/core/code/gate/evaluate.js";
import { UNRUN_GAPS } from "../../../src/core/code/gate/rule.js";
import type { GateAdapters } from "../../../src/core/code/gate/runners.js";
import {
  QUALITY_POLICY_VERSION,
  type TestFileEvidence,
} from "../../../src/core/code/gate/types.js";
import { isStoreOpenFailure, openStore } from "../../../src/core/store/open.js";
import type { AbsolutePath } from "../../../src/core/types/common.js";
import type { TestFileRef } from "../../../src/core/types/keys.js";
import type { RunnerAdapter } from "../../../src/core/types/runner.js";
import { initRepo } from "../../hash/git-repo.js";
import {
  ADAPTERS,
  changedSet,
  collect,
  SLOW,
  scopeOf,
  sourcesOf,
  tellOf,
} from "./collect-fixture.js";
import { BLOB, fn, POLICY, source, TIMES, testFile, VERSIONS } from "./evaluate-fixture.js";

/*
 * Spec 020 D20 (row 020-75): collector and evaluator pins for a node:test
 * entry that names a container target.
 */

const SCRATCH = resolve(import.meta.dirname, "../../fixtures/code/gate/.tmp");

const cleanups: (() => void)[] = [];
afterEach(() => {
  for (const cleanup of cleanups.splice(0)) cleanup();
});

function tempRepo(files: Readonly<Record<string, string>>): string {
  mkdirSync(SCRATCH, { recursive: true });
  const root = join(SCRATCH, `container-${crypto.randomUUID()}`);
  cleanups.push(() => rmSync(root, { recursive: true, force: true }));
  initRepo(root, files);
  return root;
}

const MIXED_FILES: Readonly<Record<string, string>> = {
  "package.json": `${JSON.stringify({ name: "gate-container-unit", private: true, type: "module" })}\n`,
  "squeal.config.json": `${JSON.stringify({
    nodeTest: [
      { name: "api", include: ["test/api*.test.mjs"], container: "backend" },
      { name: "host", include: ["test/host*.test.mjs"] },
    ],
    containers: { backend: { image: "example:latest" } },
    checks: [{ name: "e2e", at: "manual", runner: "nodeTest", tests: ["test/*-slow.test.mjs"] }],
  })}\n`,
  "src/shared.mjs": "export function shared(x) {\n  return x + 1;\n}\n",
  "test/api.test.mjs":
    'import test from "node:test";\nimport assert from "node:assert/strict";\nimport { shared } from "../src/shared.mjs";\n\ntest("api", () => assert.equal(shared(1), 2));\n',
  "test/api-slow.test.mjs":
    'import test from "node:test";\nimport assert from "node:assert/strict";\nimport { shared } from "../src/shared.mjs";\n\ntest("api slow", () => assert.equal(shared(2), 3));\n',
  "test/host.test.mjs":
    'import test from "node:test";\nimport assert from "node:assert/strict";\nimport { shared } from "../src/shared.mjs";\n\ntest("host", () => assert.equal(shared(3), 4));\n',
  "test/host-slow.test.mjs":
    'import test from "node:test";\nimport assert from "node:assert/strict";\nimport { shared } from "../src/shared.mjs";\n\ntest("host slow", () => assert.equal(shared(4), 5));\n',
};

describe("collector: container node:test entries (row 020-75)", () => {
  it(
    "never calls sources.stored, sources.stores.leftOut, or ran with a container pick or its files (including left-out files)",
    SLOW,
    async () => {
      const root = tempRepo(MIXED_FILES);
      const changed = await changedSet(root, ["src/shared.mjs"]);
      const scope = scopeOf(root);

      const storedCalls: { runner: string; files: readonly TestFileRef[] }[] = [];
      const leftOutCalls: { runner: string; files: readonly TestFileRef[] }[] = [];
      const ranCalls: GateRun[] = [];

      const stored: StoredEvidence = async (runner, files) => {
        storedCalls.push({ runner, files });
        return new Map();
      };
      const leftOut: StoredEvidence = async (runner, files) => {
        leftOutCalls.push({ runner, files });
        return new Map();
      };

      const { evidence, notes } = await collect(root, changed, {
        scope,
        sources: sourcesOf({
          stored,
          leftOut,
          ran: async (run) => {
            ranCalls.push(run);
          },
        }),
      });

      expect(storedCalls.flatMap((c) => c.files)).toEqual([
        { project: "host", path: "test/host.test.mjs" },
      ]);
      expect(leftOutCalls.flatMap((c) => c.files)).toEqual([
        { project: "host", path: "test/host-slow.test.mjs" },
      ]);
      expect(ranCalls.flatMap((r) => r.files)).toEqual([
        { project: "host", path: "test/host.test.mjs" },
      ]);
      expect(notes).toContain(
        'node:test project "api" runs in container target "backend": the gate does not run its 1 selected test file on this machine',
      );
      expect(evidence.containers).toEqual([
        { project: "api", target: "backend", notRun: ["test/api.test.mjs"] },
      ]);
      expect(evidence.testFiles.find((f) => f.path === "test/api.test.mjs")).toMatchObject({
        completed: false,
        inContainer: "backend",
      });
      expect(evidence.testFiles.find((f) => f.path === "test/host.test.mjs")).toMatchObject({
        completed: true,
      });
    },
  );

  it(
    "reads a held file's closure once, at the hold before stored lookup and selection, and never runs it",
    SLOW,
    async () => {
      const root = tempRepo(MIXED_FILES);
      const changed = await changedSet(root, ["src/shared.mjs"]);
      const events: string[] = [];

      const adapters: GateAdapters = {
        vitest: ADAPTERS.vitest,
        nodeTest: async (project, opts) => {
          events.push(`open:${project.name}`);
          const real = await ADAPTERS.nodeTest(project, opts);
          return new Proxy(real, {
            get(target, key) {
              const value: unknown = Reflect.get(target, key, target);
              if (typeof value !== "function") return value;
              if (key === "closure") {
                return (ref: TestFileRef) => {
                  events.push(`closure:${project.name}:${ref.path}`);
                  return target.closure(ref);
                };
              }
              if (key === "run") {
                return (
                  files: readonly TestFileRef[],
                  runOpts: Parameters<RunnerAdapter["run"]>[1],
                ) => {
                  for (const file of files) events.push(`run:${project.name}:${file.path}`);
                  return target.run(files, runOpts);
                };
              }
              return value.bind(target);
            },
          });
        },
      };

      await collect(root, changed, {
        adapters,
        sources: sourcesOf({
          stored: async (_runner, files) => {
            events.push(`stored:${files.map((f) => `${f.project}:${f.path}`).join(",")}`);
            return new Map();
          },
        }),
        tell: tellOf({
          note: (text) => events.push(`note:${text}`),
          selected: () => events.push("selected"),
        }),
      });

      const apiClosures = events.filter((e) => e.startsWith("closure:api:"));
      expect(apiClosures).toEqual([
        "closure:api:test/api-slow.test.mjs",
        "closure:api:test/api.test.mjs",
      ]);
      expect(events.filter((e) => e.startsWith("run:api:"))).toEqual([]);

      const holdNoteAt = events.findIndex((e) =>
        e.startsWith('note:node:test project "api" runs in container target "backend":'),
      );
      const closureAt = events.indexOf("closure:api:test/api.test.mjs");
      const storedAt = events.findIndex((e) => e.startsWith("stored:"));
      const selectedAt = events.indexOf("selected");
      expect(holdNoteAt).toBeGreaterThan(-1);
      expect(closureAt).toBeGreaterThan(holdNoteAt);
      expect(storedAt).toBeGreaterThan(closureAt);
      expect(selectedAt).toBeGreaterThan(storedAt);
    },
  );
});

describe("collector: --narrow and a container entry (row 020-75, review 0.1.709 B1)", () => {
  it(
    "asks the main store's observed rows and durations of no container file, selected or left out, and holds every file it selects",
    SLOW,
    async () => {
      const root = tempRepo(MIXED_FILES);
      const changed = await changedSet(root, ["src/shared.mjs"]);
      // The repository's real main store, empty, behind the gate's own readers.
      const made = openStore(join(root, ".git") as AbsolutePath);
      if (isStoreOpenFailure(made)) throw new Error(made.reason);
      made.close();
      const real = storedDurations(root as AbsolutePath);
      if (real === null) throw new Error("no main store to read durations from");
      cleanups.push(() => real.close());
      const asked: string[] = [];
      const ask = (what: string, ref: TestFileRef) =>
        asked.push(`${what}:${ref.project}:${ref.path}`);

      const { evidence } = await collect(root, changed, {
        scope: scopeOf(root),
        narrow: true,
        observed: {
          directOf: (ref) => {
            ask("direct", ref);
            return real.observed.directOf(ref);
          },
          readsOf: (ref) => {
            ask("reads", ref);
            return real.observed.readsOf(ref);
          },
        },
        durations: (ref) => {
          ask("duration", ref);
          return real.of(ref);
        },
      });

      // The host entry is narrowed as before: its listed files are asked, the left-out one too.
      expect(asked).toContain("duration:host:test/host.test.mjs");
      expect(asked).toContain("direct:host:test/host-slow.test.mjs");
      expect(asked.filter((a) => a.includes(":api:"))).toEqual([]);
      // Not narrowed: the file the scope runs is held, the one it leaves out stays left out.
      expect(evidence.containers).toEqual([
        { project: "api", target: "backend", notRun: ["test/api.test.mjs"] },
      ]);
      expect(evidence.testFiles.filter((f) => f.inContainer !== undefined)).toHaveLength(1);
    },
  );
});

describe("evaluator and fileRun: in-container gap (row 020-75)", () => {
  it("raises QUALITY_POLICY_VERSION to 5 and orders in-container first in UNRUN_GAPS", () => {
    expect(QUALITY_POLICY_VERSION).toBe(5);
    expect(UNRUN_GAPS).toEqual(["in-container", "not-prepared", "not-finished"]);
  });

  it("rules out a pass beside a passing loader and keeps CC over limit as a violation", () => {
    const clean = fn("clean", [1, 4], 2);
    const complex = fn("complex", [6, 12], 25);
    const counted = { path: "src/a.mjs", blob: BLOB, functions: [clean, complex] };
    const changed = {
      ref: "main",
      baseCommit: "base",
      headCommit: "head",
      dirty: false,
      paths: ["src/a.mjs"],
      functions: [
        { path: "src/a.mjs", blob: BLOB, change: "edited" as const, count: clean },
        { path: "src/a.mjs", blob: BLOB, change: "edited" as const, count: complex },
      ],
      counted: [counted],
      inErrors: [],
      uncounted: [],
    };
    const passing = testFile(
      "test/host.test.mjs",
      ["src/a.mjs"],
      [source("src/a.mjs", [clean, complex])],
      {
        runner: "node-test",
      },
    );
    const held: TestFileEvidence = {
      runner: "node-test",
      path: "test/api.test.mjs",
      completed: false,
      failed: [],
      skipped: false,
      loads: ["src/a.mjs"],
      record: null,
      inContainer: "backend",
    };

    const report = evaluate(
      changed,
      {
        testFiles: [passing, held],
        timedOut: false,
        budgetSeconds: 60,
        containers: [{ project: "api", target: "backend", notRun: ["test/api.test.mjs"] }],
      },
      POLICY,
      VERSIONS,
      TIMES,
    );

    expect(report.functions.find((f) => f.qualifiedName === "clean")).toMatchObject({
      state: "incomplete",
      gap: "in-container",
    });
    expect(report.functions.find((f) => f.qualifiedName === "complex")).toMatchObject({
      state: "violation",
      gap: null,
    });
    expect(report.verdict).toBe("violations");
    const nodeRun = report.runs.find((r) => r.runner === "node-test");
    expect(nodeRun?.inContainer).toEqual([
      { project: "api", target: "backend", notRun: ["test/api.test.mjs"] },
    ]);
    expect(nodeRun?.notFinished).toEqual([]);
  });

  it("fileRun maps inContainer to outcome not-run with reason container before notPrepared", () => {
    const held: TestFileEvidence = {
      runner: "node-test",
      path: "test/api.test.mjs",
      completed: false,
      failed: [],
      skipped: false,
      loads: ["src/a.mjs"],
      record: null,
      inContainer: "backend",
      notPrepared: true,
    };
    expect(fileRun(held)).toEqual({
      runner: "node-test",
      path: "test/api.test.mjs",
      outcome: "not-run",
      from: "run",
      failed: [],
      skipped: false,
      reason: "container",
    });
  });
});
