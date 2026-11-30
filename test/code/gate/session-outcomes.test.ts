import { describe, expect, it, vi } from "vitest";
import { type BaseEvent, gateAtBase } from "../../../src/core/code/gate/session.js";
import { collectWithStores, type GateKeying } from "../../../src/core/code/gate/with-stores.js";
import { baseAsk, fakeAdapters, scratchRepo } from "./session-events-kit.js";

vi.mock("../../../src/core/code/gate/with-stores.js", { spy: true });

/*
 * Spec 020 (row 020-71): keying pass-through, refusals, listener/report throws
 * and closed event union pins for `gateAtBase`.
 */

describe("gateAtBase: keying, refusals and throws (row 020-71)", () => {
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
    // Review 0.1.696 N3: the keep is observed inside the collector's own result.
    const actual = await vi.importActual<
      typeof import("../../../src/core/code/gate/with-stores.js")
    >("../../../src/core/code/gate/with-stores.js");
    const log: string[] = [];
    vi.mocked(collectWithStores).mockImplementationOnce(async (...args) => {
      const collected = await actual.collectWithStores(...args);
      const keep = async () => {
        log.push("keep");
        await collected.keep();
      };
      return { ...collected, keep };
    });
    await expect(
      gateAtBase(baseAsk(scratchRepo(), fakeAdapters([])), checkTypeOnly, () => {
        log.push("report");
        throw new Error("report exploded");
      }),
    ).rejects.toThrow("report exploded");
    expect(log).toEqual(["report", "keep"]);
  });
});
