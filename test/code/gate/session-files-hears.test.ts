import { describe, expect, it, vi } from "vitest";
import {
  type FilesAsk,
  type FilesEvent,
  gateFilesAt,
} from "../../../src/core/code/gate/session.js";
import { collectWithStores } from "../../../src/core/code/gate/with-stores.js";
import type { AbsolutePath } from "../../../src/core/types/common.js";
import { quiet } from "./host-load.js";
import { fakeAdapters, scratchRepo, TEST_KEYING, TEST_REF } from "./session-events-kit.js";

vi.mock("../../../src/core/code/gate/with-stores.js", { spy: true });

/*
 * Spec 020 (row 020-72, review 0.1.696 N1): the files-only session gives the
 * collector a progress callback only for a kind the listener owns, as the
 * driver gave `output`, `ended` and `decided` only with a handler. Fake
 * adapters; no real runner starts.
 */

const OPTIONAL = ["output", "ended", "decided"];

async function registered(hears?: readonly FilesEvent["kind"][]): Promise<string[]> {
  const ask: FilesAsk = {
    root: scratchRepo() as AbsolutePath,
    files: [TEST_REF.path],
    budgetSeconds: 60,
    store: true,
    rerunFailures: false,
    runners: { gate: fakeAdapters([]), keying: TEST_KEYING },
    seams: () => ({ hostLoad: quiet }),
    ...(hears === undefined ? {} : { hears: new Set(hears) }),
  };
  await gateFilesAt(ask, () => {});
  const options = vi.mocked(collectWithStores).mock.calls.at(-1)?.[3] ?? {};
  return Object.keys(options).filter((key) => OPTIONAL.includes(key));
}

describe("gateFilesAt: the collector's callbacks follow the kinds heard (row 020-72)", () => {
  it("registers none of output, ended and decided for a listener of notes alone", async () => {
    expect(await registered(["policy-problem", "note"])).toEqual([]);
  });

  it("registers output alone with prepare-output, and all three with every kind", async () => {
    expect(await registered(["policy-problem", "note", "prepare-output"])).toEqual(["output"]);
    expect(
      await registered(["policy-problem", "note", "prepare-output", "run-ended", "keep-decided"]),
    ).toEqual(["output", "ended", "decided"]);
    expect(await registered()).toEqual(["output", "ended", "decided"]);
  });
});
