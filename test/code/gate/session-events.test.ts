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
import { collectWithStores, type GateKeying } from "../../../src/core/code/gate/with-stores.js";
import type { TestFileRef } from "../../../src/core/types/keys.js";
import type { RunnerAdapter, RunReport } from "../../../src/core/types/runner.js";
import { NO_TRAITS } from "../../../src/core/types/runner-traits.js";
import { initRepo, writeFile } from "../../hash/git-repo.js";
import { quiet } from "./host-load.js";

vi.mock("../../../src/core/code/gate/with-stores.js", { spy: true });

/*
 * Spec 020 (row 020-71): event kinds, order, keying pass-through and
 * keep-after-report pins for `gateAtBase` with fake adapters and scratch repos.
 */

const TEST_REF: TestFileRef = { project: "unit", path: "test/math.test.mjs" };
const EMPTY_REPORT = {
  end: "completed",
  completedFiles: [],
  results: [],
  fileErrors: [],
} as unknown as RunReport;
const TEST_KEYING: GateKeying = { adapters: async () => [], observedSuffix: "+test-observed" };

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

function scratchRepo(config?: Record<string, unknown>): string {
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

interface FakeHooks {
  readonly onRun?: (
    files: readonly TestFileRef[],
    fileStarted: (ref: TestFileRef) => () => void,
  ) => Promise<void>;
  readonly failOpen?: { readonly note: string; readonly message: string };
}

function fakeAdapters(log: string[], hooks: FakeHooks = {}): GateAdapters {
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

const baseAsk = (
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
  env: {},
  rerunCommand: (seconds) => `squeal code --base main --timeout ${seconds}`,
  runners: { gate: adapters, keying: TEST_KEYING },
  seams: { hostLoad: quiet },
  ...overrides,
});

describe("gateAtBase: event stream and keep-after-report (row 020-71)", () => {
  it("plain run: emits selected then estimated, calls report, and returns keep only after report", async () => {
    const log: string[] = [];
    const events: BaseEvent[] = [];
    let reportedRun: BaseRun | null = null;
    const outcome = await gateAtBase(
      baseAsk(scratchRepo(), fakeAdapters(log)),
      (e) => {
        events.push(e);
        log.push(e.kind);
      },
      (run) => {
        reportedRun = run;
        log.push("report");
        return "verdict-token";
      },
    );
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

  it("hands the driver's keying value unchanged to collectWithStores", async () => {
    const keying: GateKeying = { adapters: async () => [], observedSuffix: "+driver-observed" };
    const spy = vi.mocked(collectWithStores);
    spy.mockClear();
    const outcome = await gateAtBase(
      baseAsk(scratchRepo(), fakeAdapters([]), {
        runners: { gate: fakeAdapters([]), keying },
      }),
      () => {},
      () => 0,
    );
    if ("refused" in outcome) throw new Error(outcome.refused);
    await outcome.keep();

    expect(spy).toHaveBeenCalledTimes(1);
    expect(spy.mock.calls[0]?.[4]).toBe(keying);
  });

  it("base policy problem: emits policy-problem before selected and estimated", async () => {
    const root = scratchRepo({
      coverage: { enabled: false },
      complexity: { threshold: -1 },
      nodeTest: [{ name: "unit", include: ["test/*.test.mjs"] }],
    });
    const log: string[] = [];
    const problems: { commit: string; text: string }[] = [];
    const outcome = await gateAtBase(
      baseAsk(root, fakeAdapters(log)),
      (e) => {
        if (e.kind === "policy-problem") problems.push({ commit: e.commit, text: e.text });
        log.push(e.kind);
      },
      () => {
        log.push("report");
        return 0;
      },
    );
    if ("refused" in outcome) throw new Error(outcome.refused);
    await outcome.keep();
    log.push("keep");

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
      coverage: { enabled: false },
      nodeTest: [
        {
          name: "unit",
          include: ["test/*.test.mjs"],
          prepare: { command: [process.execPath, "-e", "console.log('prepared-ok')"] },
        },
      ],
    });
    const log: string[] = [];
    let prepareText = "";
    const outcome = await gateAtBase(
      baseAsk(root, fakeAdapters(log)),
      (e) => {
        if (e.kind === "prepare-output") prepareText += e.text;
        log.push(e.kind);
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
    expect(log.indexOf("estimated")).toBeGreaterThan(log.indexOf("selected"));
    expect(log.indexOf("prepare-output")).toBeGreaterThan(log.indexOf("estimated"));
    expect(log.indexOf("run-start")).toBeGreaterThan(log.indexOf("prepare-output"));
    expect(log.indexOf("report")).toBeGreaterThan(log.indexOf("run-start"));
    expect(log.indexOf("keep")).toBeGreaterThan(log.indexOf("report"));
  });

  it("overrun: emits overran between run-start and run-end, before report", async () => {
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
      baseAsk(scratchRepo(), adapters, { budgetSeconds: 20 }),
      (e) => {
        if (e.kind === "overran") overruns.push(e.file.path);
        log.push(e.kind);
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

  it("refusals: bad ref, unknown scope group, and setup error resolve refused without calling report", async () => {
    const root = scratchRepo();
    const report = vi.fn(() => 0);
    expect(
      await gateAtBase(
        baseAsk(root, fakeAdapters([]), { ref: "no-such-ref-xyz" }),
        () => {},
        report,
      ),
    ).toEqual({ refused: expect.stringContaining("--base"), usage: false });
    expect(
      await gateAtBase(
        baseAsk(root, fakeAdapters([]), { groups: ["missing-group"] }),
        () => {},
        report,
      ),
    ).toEqual({ refused: expect.stringContaining("missing-group"), usage: true });

    const notes: string[] = [];
    const setupError = await gateAtBase(
      baseAsk(
        root,
        fakeAdapters([], { failOpen: { note: "setup note", message: "runner failed" } }),
      ),
      (e) => {
        if (e.kind === "note") notes.push(e.text);
      },
      report,
    );
    expect(setupError).toEqual({ refused: "runner failed", usage: false });
    expect(notes).toEqual(["setup note"]);
    expect(report).not.toHaveBeenCalled();
  });

  it("listener throw on selected: resolves refused with the error message and does not call report", async () => {
    const report = vi.fn(() => 0);
    const outcome = await gateAtBase(
      baseAsk(scratchRepo(), fakeAdapters([])),
      (e) => {
        if (e.kind === "selected") throw new Error("listener exploded on selected");
      },
      report,
    );
    expect(outcome).toEqual({ refused: "listener exploded on selected", usage: false });
    expect(report).not.toHaveBeenCalled();
  });

  it("rethrows when report throws and excludes files-only event kinds from BaseEvent", async () => {
    const checkTypeOnly = (event: BaseEvent) => {
      // @ts-expect-error run-ended belongs only to FilesEvent
      if (event.kind === "run-ended") return;
      // @ts-expect-error keep-decided belongs only to FilesEvent
      if (event.kind === "keep-decided") return;
    };
    await expect(
      gateAtBase(baseAsk(scratchRepo(), fakeAdapters([])), checkTypeOnly, () => {
        throw new Error("report exploded");
      }),
    ).rejects.toThrow("report exploded");
  });
});
