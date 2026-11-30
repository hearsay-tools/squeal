import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { GateAdapters } from "../../../src/core/code/gate/runners.js";
import {
  type BaseAsk,
  type BaseEvent,
  type BaseRun,
  gateAtBase,
} from "../../../src/core/code/gate/session.js";
import type { TestFileRef } from "../../../src/core/types/keys.js";
import type { RunnerAdapter, RunReport } from "../../../src/core/types/runner.js";
import { NO_TRAITS } from "../../../src/core/types/runner-traits.js";
import { initRepo, writeFile } from "../../hash/git-repo.js";
import { quiet } from "./host-load.js";

/*
 * Spec 020 (row 020-71): event kinds, order and keep-after-report pins for
 * `gateAtBase` using fake adapters and scratch repositories.
 */

const TEST_REF: TestFileRef = { project: "unit", path: "test/math.test.mjs" };
const EMPTY_REPORT = {
  end: "completed",
  completedFiles: [],
  results: [],
  fileErrors: [],
} as unknown as RunReport;

const BASE_FILES: Readonly<Record<string, string>> = {
  "package.json": `${JSON.stringify({ name: "session-events", private: true, type: "module" })}\n`,
  "squeal.config.json": `${JSON.stringify({
    coverage: { enabled: false },
    nodeTest: [{ name: "unit", include: ["test/*.test.mjs"] }],
  })}\n`,
  "src/math.mjs": "export function double(x) {\n  return x * 2;\n}\n",
  "test/math.test.mjs":
    'import test from "node:test";\nimport assert from "node:assert/strict";\nimport { double } from "../src/math.mjs";\n\ntest("doubles", () => assert.equal(double(2), 4));\n',
};

const DOUBLED = "export function double(x) {\n  return x + x;\n}\n";

const roots: string[] = [];
afterEach(() => {
  vi.useRealTimers();
  for (const dir of roots.splice(0)) rmSync(dir, { recursive: true, force: true });
});

function scratchRepo(overrides: Readonly<Record<string, string>> = {}): string {
  const root = mkdtempSync(join(tmpdir(), "squeal-session-events-"));
  roots.push(root);
  initRepo(root, { ...BASE_FILES, ...overrides });
  writeFile(root, "src/math.mjs", DOUBLED);
  return root;
}

function fakeAdapters(
  log: string[],
  hooks: {
    readonly onRun?: (
      files: readonly TestFileRef[],
      fileStarted: (ref: TestFileRef) => () => void,
    ) => Promise<void>;
    readonly failOpen?: { readonly note: string; readonly message: string };
  } = {},
): GateAdapters {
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

function baseAsk(root: string, adapters: GateAdapters, overrides: Partial<BaseAsk> = {}): BaseAsk {
  return {
    root,
    ref: "main",
    paths: [],
    tests: [],
    groups: [],
    narrow: false,
    parts: [],
    budgetSeconds: 600,
    rerunStoredFailures: false,
    env: {},
    rerunCommand: (seconds) => `squeal code --base main --timeout ${seconds}`,
    runners: { gate: adapters, keying: async () => [] },
    seams: { hostLoad: quiet },
    ...overrides,
  };
}

describe("gateAtBase: event stream and keep-after-report (row 020-71)", () => {
  it("plain run: emits selected then estimated before the run, calls report, and returns keep only after report", async () => {
    const root = scratchRepo();
    const log: string[] = [];
    const events: BaseEvent[] = [];
    let reportedRun: BaseRun | null = null;

    const outcome = await gateAtBase(
      baseAsk(root, fakeAdapters(log)),
      (event) => {
        events.push(event);
        log.push(event.kind);
      },
      (run) => {
        reportedRun = run;
        log.push("report");
        return "verdict-token";
      },
    );

    expect("refused" in outcome).toBe(false);
    if ("refused" in outcome) throw new Error(outcome.refused);
    expect(outcome.reported).toBe("verdict-token");
    expect(reportedRun).not.toBeNull();
    log.push("keep-obtained");
    await outcome.keep();
    log.push("keep");

    expect(log).toEqual([
      "selected",
      "estimated",
      "run-start",
      "run-end",
      "report",
      "keep-obtained",
      "keep",
    ]);
    const estimated = events.find((e) => e.kind === "estimated");
    expect(estimated?.kind === "estimated" && estimated.wholeProjects).toEqual([]);
  });

  it("base policy problem: emits policy-problem before selected and estimated", async () => {
    const root = scratchRepo({
      "squeal.config.json": `${JSON.stringify({
        coverage: { enabled: false },
        complexity: { threshold: -1 },
        nodeTest: [{ name: "unit", include: ["test/*.test.mjs"] }],
      })}\n`,
    });
    const log: string[] = [];
    const problems: { commit: string; text: string }[] = [];

    const outcome = await gateAtBase(
      baseAsk(root, fakeAdapters(log)),
      (event) => {
        if (event.kind === "policy-problem") {
          problems.push({ commit: event.commit, text: event.text });
        }
        log.push(event.kind);
      },
      () => {
        log.push("report");
        return 0;
      },
    );

    if ("refused" in outcome) throw new Error(outcome.refused);
    await outcome.keep();
    log.push("keep");

    expect(problems.length).toBeGreaterThan(0);
    expect(problems[0]?.commit).toMatch(/^[0-9a-f]{40}$/);
    expect(log).toEqual([
      "policy-problem",
      "note",
      "selected",
      "estimated",
      "run-start",
      "run-end",
      "report",
      "keep",
    ]);
  });

  it("prepare: emits prepare-output after estimated and before the run", async () => {
    const root = scratchRepo({
      "squeal.config.json": `${JSON.stringify({
        coverage: { enabled: false },
        nodeTest: [
          {
            name: "unit",
            include: ["test/*.test.mjs"],
            prepare: { command: [process.execPath, "-e", "console.log('prepared-ok')"] },
          },
        ],
      })}\n`,
    });
    const log: string[] = [];
    let prepareText = "";

    const outcome = await gateAtBase(
      baseAsk(root, fakeAdapters(log)),
      (event) => {
        if (event.kind === "prepare-output") prepareText += event.text;
        log.push(event.kind);
      },
      () => {
        log.push("report");
        return 0;
      },
    );

    if ("refused" in outcome) throw new Error(outcome.refused);
    await outcome.keep();
    log.push("keep");

    expect(prepareText).toContain("prepared-ok");
    const estimatedIdx = log.indexOf("estimated");
    const prepareIdx = log.indexOf("prepare-output");
    const runStartIdx = log.indexOf("run-start");
    const reportIdx = log.indexOf("report");
    const keepIdx = log.indexOf("keep");
    expect(estimatedIdx).toBeGreaterThan(log.indexOf("selected"));
    expect(prepareIdx).toBeGreaterThan(estimatedIdx);
    expect(runStartIdx).toBeGreaterThan(prepareIdx);
    expect(reportIdx).toBeGreaterThan(runStartIdx);
    expect(keepIdx).toBeGreaterThan(reportIdx);
  });

  it("overrun: emits overran between run-start and run-end, before report", async () => {
    const root = scratchRepo();
    const log: string[] = [];
    const overruns: string[] = [];

    const adapters = fakeAdapters(log, {
      onRun: async (files, fileStarted) => {
        vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
        const end = files[0] === undefined ? () => {} : fileStarted(files[0]);
        try {
          await vi.advanceTimersByTimeAsync(10_500);
        } finally {
          end();
          vi.useRealTimers();
        }
      },
    });

    const outcome = await gateAtBase(
      baseAsk(root, adapters, { budgetSeconds: 20 }),
      (event) => {
        if (event.kind === "overran") overruns.push(event.file.path);
        log.push(event.kind);
      },
      () => {
        log.push("report");
        return 0;
      },
    );

    if ("refused" in outcome) throw new Error(outcome.refused);
    await outcome.keep();
    log.push("keep");

    expect(overruns).toEqual(["test/math.test.mjs"]);
    expect(log).toEqual([
      "selected",
      "estimated",
      "run-start",
      "overran",
      "run-end",
      "report",
      "keep",
    ]);
  });

  it("refusals: bad ref, unknown scope group, and collector setup error resolve refused without calling report", async () => {
    const root = scratchRepo();
    const report = vi.fn(() => 0);

    const badRef = await gateAtBase(
      baseAsk(root, fakeAdapters([]), { ref: "no-such-ref-xyz" }),
      () => {},
      report,
    );
    expect(badRef).toEqual({
      refused: expect.stringContaining("--base"),
      usage: false,
    });

    const badScope = await gateAtBase(
      baseAsk(root, fakeAdapters([]), { groups: ["missing-group"] }),
      () => {},
      report,
    );
    expect(badScope).toEqual({
      refused: expect.stringContaining("missing-group"),
      usage: true,
    });

    const notes: string[] = [];
    const setupError = await gateAtBase(
      baseAsk(
        root,
        fakeAdapters([], {
          failOpen: { note: "adapter setup note", message: "runner failed to start" },
        }),
      ),
      (event) => {
        if (event.kind === "note") notes.push(event.text);
      },
      report,
    );
    expect(setupError).toEqual({
      refused: "runner failed to start",
      usage: false,
    });
    expect(notes).toEqual(["adapter setup note"]);
    expect(report).not.toHaveBeenCalled();
  });

  it("rethrows when report throws and rejects files-only event kinds at the type level", async () => {
    const root = scratchRepo();
    const checkTypeOnly = (event: BaseEvent) => {
      // @ts-expect-error run-ended belongs only to FilesEvent
      if (event.kind === "run-ended") return;
      // @ts-expect-error keep-decided belongs only to FilesEvent
      if (event.kind === "keep-decided") return;
    };

    await expect(
      gateAtBase(baseAsk(root, fakeAdapters([])), checkTypeOnly, () => {
        throw new Error("report exploded");
      }),
    ).rejects.toThrow("report exploded");
  });
});
