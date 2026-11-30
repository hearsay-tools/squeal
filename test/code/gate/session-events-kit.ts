import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, vi } from "vitest";
import type { GateAdapters } from "../../../src/core/code/gate/runners.js";
import type { BaseAsk } from "../../../src/core/code/gate/session.js";
import type { GateKeying } from "../../../src/core/code/gate/with-stores.js";
import type { TestFileRef } from "../../../src/core/types/keys.js";
import type { RunnerAdapter, RunReport } from "../../../src/core/types/runner.js";
import { NO_TRAITS } from "../../../src/core/types/runner-traits.js";
import { initRepo, writeFile } from "../../hash/git-repo.js";
import { quiet } from "./host-load.js";

/*
 * Spec 020 (row 020-71): shared fake-adapter and scratch-repo kit for
 * `gateAtBase` session tests.
 */

export const TEST_REF: TestFileRef = { project: "unit", path: "test/math.test.mjs" };
export const EMPTY_REPORT = {
  end: "completed",
  completedFiles: [],
  results: [],
  fileErrors: [],
} as unknown as RunReport;
export const TEST_KEYING: GateKeying = {
  adapters: async () => [],
  observedSuffix: "+test-observed",
};

const BASE_FILES: Readonly<Record<string, string>> = {
  "package.json": '{"name":"session-events","private":true,"type":"module"}\n',
  "squeal.config.json": `${JSON.stringify({
    coverage: { enabled: false },
    nodeTest: [{ name: "unit", include: ["test/*.test.mjs"] }],
  })}\n`,
  "src/math.mjs": "export function double(x) {\n  return x * 2;\n}\n",
  "test/math.test.mjs": 'import { double } from "../src/math.mjs";\nexport { double };\n',
};

const roots: string[] = [];
afterEach(() => {
  vi.useRealTimers();
  for (const dir of roots.splice(0)) rmSync(dir, { recursive: true, force: true });
});

export function scratchRepo(config?: Record<string, unknown>): string {
  const root = mkdtempSync(join(tmpdir(), "squeal-session-events-"));
  roots.push(root);
  const files =
    config === undefined
      ? BASE_FILES
      : { ...BASE_FILES, "squeal.config.json": `${JSON.stringify(config)}\n` };
  initRepo(root, files);
  writeFile(root, "src/math.mjs", "export function double(x) {\n  return x + x;\n}\n");
  return root;
}

export interface FakeHooks {
  readonly onRun?: (
    files: readonly TestFileRef[],
    fileStarted: (ref: TestFileRef) => () => void,
  ) => Promise<void>;
  readonly failOpen?: { readonly note: string; readonly message: string };
}

export function fakeAdapters(log: string[], hooks: FakeHooks = {}): GateAdapters {
  return {
    vitest: async () => {
      throw new Error("unexpected vitest open");
    },
    nodeTest: async (_project, opts) => {
      if (hooks.failOpen !== undefined) {
        opts.note(hooks.failOpen.note);
        throw new Error(hooks.failOpen.message);
      }
      const adapter: Partial<RunnerAdapter> = {
        traits: NO_TRAITS,
        testFiles: async () => [TEST_REF],
        affected: async () => ({ direct: [TEST_REF], transitive: [] }),
        closure: async (ref) =>
          ({ testFile: ref, paths: [ref.path, "src/math.mjs"] }) as Awaited<
            ReturnType<RunnerAdapter["closure"]>
          >,
        run: async (files) => {
          log.push("run-start");
          if (hooks.onRun !== undefined) await hooks.onRun(files, opts.fileStarted);
          log.push("run-end");
          return EMPTY_REPORT;
        },
        close: async () => {},
      };
      return adapter as RunnerAdapter;
    },
  };
}

export const baseAsk = (
  root: string,
  adapters: GateAdapters,
  overrides: Partial<BaseAsk> = {},
): BaseAsk => ({
  root,
  ref: "main",
  paths: [],
  tests: [],
  groups: [],
  narrow: false,
  parts: [],
  budgetSeconds: 600,
  rerunStoredFailures: false,
  env: () => ({}),
  rerunCommand: () => (seconds) => `squeal code --base main --timeout ${seconds}`,
  runners: { gate: adapters, keying: TEST_KEYING },
  seams: () => ({ hostLoad: quiet }),
  ...overrides,
});
