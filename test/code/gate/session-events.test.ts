import { describe, expect, it, vi } from "vitest";
import { type BaseEvent, type BaseRun, gateAtBase } from "../../../src/core/code/gate/session.js";
import { baseAsk, fakeAdapters, scratchRepo } from "./session-events-kit.js";

/*
 * Spec 020 (row 020-71): event kinds, order and keep-after-report pins for
 * `gateAtBase` using fake adapters and scratch repositories.
 */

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
      "note",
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
      "note",
      "selected",
      "estimated",
      "run-start",
      "overran",
      "run-end",
      "report",
      "keep",
    ]);
  });
});
