import { describe, expect, it, vi } from "vitest";
import { runGateFiles } from "../../src/cli/code-gate-files.js";
import { ADAPTERS } from "../../src/cli/code-gate-runners.js";
import type { GateReport } from "../../src/core/code/gate/report.js";
import type { GateAdapters } from "../../src/core/code/gate/runners.js";
import { loadPolicy, readPolicy } from "../../src/core/daemon/policy.js";
import type { AbsolutePath } from "../../src/core/types/common.js";
import type { RunnerAdapter } from "../../src/core/types/runner.js";
import { git } from "../hash/git-repo.js";
import { edit, ownHomeAndTmp, repo, SLOW } from "./code-gate-fixture.js";
import { DOUBLED, NODE_BASE, runMoments } from "./code-gate-moments-kit.js";

vi.mock("../../src/core/daemon/policy.js", { spy: true });

/*
 * Spec 020 D21 (row 020-76): when the worktree's policy turns coverage or
 * complexity off, `squeal code --base` prints one stderr line before the
 * selection's lines naming the reason and the count of selected test files
 * that will run on this machine, and changes nothing else.
 */

const UNIT_POLICY = { nodeTest: [{ name: "unit", include: ["test/*.test.mjs"] }] };

function policyFiles(policy: Record<string, unknown>, extra: Record<string, string> = {}) {
  return {
    ...NODE_BASE,
    ...extra,
    "squeal.config.json": `${JSON.stringify(policy)}\n`,
  };
}

function featureBranch(
  baseFiles: Readonly<Record<string, string>>,
  branchFiles: Readonly<Record<string, string>> = { "src/math.mjs": DOUBLED },
): string {
  const root = repo(baseFiles);
  git(root, ["checkout", "-q", "-b", "feature"]);
  edit(root, branchFiles);
  git(root, ["add", "-A"]);
  git(root, ["commit", "-qm", "feature"]);
  return root;
}

/** Wraps `ADAPTERS.nodeTest` so opening emits one note, pinning line order after adapter notes. */
function notingAdapters(noteText: string): GateAdapters {
  return {
    vitest: ADAPTERS.vitest,
    nodeTest: async (project, opts) => {
      opts.note(noteText);
      return ADAPTERS.nodeTest(project, opts);
    },
  };
}

/** Logs every adapter call (`open`, `testFiles`, `affected`, `closure`, `environment`, `run`, `close`). */
function tracingAdapters(calls: string[]): GateAdapters {
  const watch = new Set(["testFiles", "affected", "closure", "environment", "run", "close"]);
  const wrap = (label: string, adapter: RunnerAdapter): RunnerAdapter =>
    new Proxy(adapter, {
      get(target, key) {
        const value: unknown = Reflect.get(target, key, target);
        if (typeof value !== "function") return value;
        if (typeof key === "string" && watch.has(key)) {
          return (...args: unknown[]) => {
            calls.push(`${key} ${label}`);
            return (value as (...a: unknown[]) => unknown).apply(target, args);
          };
        }
        return value.bind(target);
      },
    });
  return {
    vitest: async (opts) => {
      calls.push("open vitest");
      return wrap("vitest", await ADAPTERS.vitest(opts));
    },
    nodeTest: async (project, opts) => {
      calls.push(`open node:test:${project.name}`);
      return wrap(`node:test:${project.name}`, await ADAPTERS.nodeTest(project, opts));
    },
  };
}

/** Strips per-run timing and base/head commit SHAs so two fixture repos' JSON reports can be compared. */
function comparableReport(report: GateReport) {
  return {
    ...report,
    base: { ...report.base, commit: "<base>" },
    head: { ...report.head, commit: "<head>" },
    runs: report.runs.map((run) => ({ ...run, durationMs: 0 })),
  };
}

describe("squeal code --base when coverage or complexity is off (spec 020 D21, row 020-76)", () => {
  it(
    "coverage off: prints the line once at its place (singular and plural) and keeps exit code and JSON unchanged",
    SLOW,
    async () => {
      ownHomeAndTmp();
      const offRoot = featureBranch(policyFiles({ ...UNIT_POLICY, coverage: { enabled: false } }));
      const onRoot = featureBranch(policyFiles(UNIT_POLICY));

      const off = await runMoments(offRoot, ["--base", "main", "--json"], {
        adapters: notingAdapters("adapter open note"),
      });
      const on = await runMoments(onRoot, ["--base", "main", "--json"]);

      const expected =
        "stderr: squeal code: stored results were not read (coverage is off in squeal.config.json), so the 1 selected test file runs on this machine";
      expect(off.code).toBe(on.code);
      expect(off.log.filter((l) => l.includes("stored results were not read"))).toEqual([expected]);
      expect(off.stdout).not.toContain("stored results were not read");
      expect(comparableReport(JSON.parse(off.stdout) as GateReport)).toEqual(
        comparableReport(JSON.parse(on.stdout) as GateReport),
      );

      const openAt = off.log.indexOf("open node:test:unit");
      const noteAt = off.log.indexOf("stderr: squeal code: adapter open note");
      const lineAt = off.log.indexOf(expected);
      const selectAt = off.log.findIndex((l) => l.startsWith("stderr: squeal code: node:test: "));
      const runAt = off.log.findIndex((l) => l.startsWith("run "));
      expect(openAt).toBeGreaterThan(-1);
      expect(noteAt).toBeGreaterThan(openAt);
      expect(lineAt).toBeGreaterThan(noteAt);
      expect(selectAt).toBeGreaterThan(lineAt);
      expect(runAt).toBeGreaterThan(selectAt);

      // Plural count and both coverage + complexity off still name coverage.
      const twoRoot = featureBranch(
        policyFiles(
          { ...UNIT_POLICY, coverage: { enabled: false }, complexity: { enabled: false } },
          {
            "test/extra.test.mjs":
              'import test from "node:test";\nimport assert from "node:assert/strict";\nimport { double } from "../src/math.mjs";\n\ntest("extra", () => assert.equal(double(3), 6));\n',
          },
        ),
      );
      const two = await runMoments(twoRoot, ["--base", "main", "--json"]);
      expect(two.code).toBe(0);
      expect(two.log.filter((l) => l.includes("stored results were not read"))).toEqual([
        "stderr: squeal code: stored results were not read (coverage is off in squeal.config.json), so all 2 selected test files run on this machine",
      ]);
    },
  );

  it(
    "complexity off with coverage on: names complexity is off in squeal.config.json",
    SLOW,
    async () => {
      ownHomeAndTmp();
      const root = featureBranch(
        policyFiles({
          ...UNIT_POLICY,
          coverage: { enabled: true },
          complexity: { enabled: false },
        }),
      );

      const ran = await runMoments(root, ["--base", "main", "--json"]);
      expect(ran.code).toBe(0);
      expect(ran.log.filter((l) => l.includes("stored results were not read"))).toEqual([
        "stderr: squeal code: stored results were not read (complexity is off in squeal.config.json), so the 1 selected test file runs on this machine",
      ]);
    },
  );

  it("coverage on (default policy): prints no line on first or second run", SLOW, async () => {
    ownHomeAndTmp();
    const root = featureBranch(NODE_BASE);

    const first = await runMoments(root, ["--base", "main", "--json"]);
    const second = await runMoments(root, ["--base", "main", "--json"]);
    expect(first.code).toBe(0);
    expect(second.code).toBe(0);
    expect(first.stderr).not.toContain("stored results were not read");
    expect(second.stderr).not.toContain("stored results were not read");
  });

  it("coverage off with no file to run: prints no line", SLOW, async () => {
    ownHomeAndTmp();
    const root = featureBranch(policyFiles({ ...UNIT_POLICY, coverage: { enabled: false } }), {
      "src/unused.mjs": "export function idle() {\n  return 1;\n}\n",
    });

    const ran = await runMoments(root, ["--base", "main", "--json"]);
    expect(ran.stderr).not.toContain("stored results were not read");
  });

  it(
    "coverage off with a container entry beside a host entry: counts only host files and prints after the container line",
    SLOW,
    async () => {
      ownHomeAndTmp();
      const policy = {
        coverage: { enabled: false },
        nodeTest: [
          { name: "unit", include: ["test/math.test.mjs"], container: "backend" },
          { name: "host", include: ["test/host.test.mjs"] },
        ],
        containers: { backend: { image: "example:latest" } },
      };
      const base = policyFiles(policy, {
        "src/host.mjs": "export function triple(x) {\n  return x * 3;\n}\n",
        "test/host.test.mjs":
          'import test from "node:test";\nimport assert from "node:assert/strict";\nimport { triple } from "../src/host.mjs";\n\ntest("triples", () => assert.equal(triple(2), 6));\n',
      });
      const root = featureBranch(base, {
        "src/math.mjs": DOUBLED,
        "src/host.mjs": "export function triple(x) {\n  return x + x + x;\n}\n",
      });

      const ran = await runMoments(root, ["--base", "main", "--json"]);
      expect(ran.code).toBe(3);
      const containerLine =
        'stderr: squeal code: node:test project "unit" runs in container target "backend": the gate does not run its 1 selected test file on this machine';
      const offLine =
        "stderr: squeal code: stored results were not read (coverage is off in squeal.config.json), so the 1 selected test file runs on this machine";
      expect(ran.log.filter((l) => l.includes("stored results were not read"))).toEqual([offLine]);
      const containerAt = ran.log.indexOf(containerLine);
      const offAt = ran.log.indexOf(offLine);
      const selectAt = ran.log.findIndex((l) => l.startsWith("stderr: squeal code: node:test: "));
      expect(containerAt).toBeGreaterThan(-1);
      expect(offAt).toBeGreaterThan(containerAt);
      expect(selectAt).toBeGreaterThan(offAt);
    },
  );

  it(
    "files-only run (runGateFiles, store: true, coverage off): emits no stores-off note",
    SLOW,
    async () => {
      ownHomeAndTmp();
      const root = featureBranch(policyFiles({ ...UNIT_POLICY, coverage: { enabled: false } }));
      const notes: string[] = [];

      const ran = await runGateFiles({
        root: root as AbsolutePath,
        files: ["test/math.test.mjs"],
        budgetSeconds: 120,
        store: true,
        note: (text) => notes.push(text),
      });

      expect(ran.runs.map((r) => r.outcome)).toEqual(["passed"]);
      expect(notes.filter((n) => n.includes("stored results were not read"))).toEqual([]);
    },
  );

  it(
    "state-read pins: same policy reads, adapter calls up to stored lookup, and io.* / env reads as coverage on",
    SLOW,
    async () => {
      ownHomeAndTmp();
      const onRoot = featureBranch(policyFiles(UNIT_POLICY));
      const offRoot = featureBranch(policyFiles({ ...UNIT_POLICY, coverage: { enabled: false } }));
      const actualPolicy = await vi.importActual<typeof import("../../src/core/daemon/policy.js")>(
        "../../src/core/daemon/policy.js",
      );
      const readSpy = vi.mocked(readPolicy);
      const loadSpy = vi.mocked(loadPolicy);

      const onCalls: string[] = [];
      const offCalls: string[] = [];
      let activeCalls = onCalls;
      readSpy.mockImplementation((root) => {
        activeCalls.push("readPolicy");
        return actualPolicy.readPolicy(root);
      });
      loadSpy.mockImplementation((root) => {
        activeCalls.push("loadPolicy");
        return actualPolicy.loadPolicy(root);
      });
      try {
        const on = await runMoments(onRoot, ["--base", "main", "--json"], {
          adapters: tracingAdapters(onCalls),
          ioReads: true,
          envReads: ["SQUEAL_BIN", "PATH"],
        });

        activeCalls = offCalls;
        const off = await runMoments(offRoot, ["--base", "main", "--json"], {
          adapters: tracingAdapters(offCalls),
          ioReads: true,
          envReads: ["SQUEAL_BIN", "PATH"],
        });

        // Pin 1: worktree policy in storedFiles read once (no second readPolicy); ordered
        // policy reads before run match coverage on (and on coverage off, no later read).
        const isPolicy = (c: string) => c === "readPolicy" || c === "loadPolicy";
        const beforeRun = (calls: readonly string[]) => {
          const at = calls.findIndex((c) => c.startsWith("run "));
          return at < 0 ? calls : calls.slice(0, at);
        };
        expect(offCalls.filter(isPolicy)).toEqual(["loadPolicy", "readPolicy", "loadPolicy"]);
        expect(beforeRun(offCalls).filter(isPolicy)).toEqual(beforeRun(onCalls).filter(isPolicy));

        // Pin 3: adapter calls up to the stored lookup match coverage on (no extra closure/environment/store read).
        const isAdapter = (c: string) => !isPolicy(c);
        const beforeLookup = (calls: readonly string[]) => {
          const adapterCalls = calls.filter(isAdapter);
          const stop = adapterCalls.findIndex(
            (c) => c.startsWith("environment ") || c.startsWith("closure "),
          );
          return stop < 0 ? adapterCalls : adapterCalls.slice(0, stop);
        };
        expect(beforeLookup(offCalls)).toEqual(beforeLookup(onCalls));
        expect(beforeLookup(offCalls)).toEqual([
          "open node:test:unit",
          "testFiles node:test:unit",
          "affected node:test:unit",
        ]);
        expect(offCalls.filter((c) => c.startsWith("closure ")).length).toBeLessThanOrEqual(
          onCalls.filter((c) => c.startsWith("closure ")).length,
        );
        expect(offCalls.filter((c) => c.startsWith("environment ")).length).toBeLessThanOrEqual(
          onCalls.filter((c) => c.startsWith("environment ")).length,
        );

        // Pin 4: io.* and env reads match coverage on identically.
        expect(off.log.filter((l) => l.startsWith("io."))).toEqual(
          on.log.filter((l) => l.startsWith("io.")),
        );
        expect(off.log.filter((l) => l.startsWith("env "))).toEqual(
          on.log.filter((l) => l.startsWith("env ")),
        );
      } finally {
        readSpy.mockImplementation(actualPolicy.readPolicy);
        loadSpy.mockImplementation(actualPolicy.loadPolicy);
      }
    },
  );
});
