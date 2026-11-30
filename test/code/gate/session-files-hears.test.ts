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
 * Spec 020 (rows 020-72 and 020-73, review 0.1.696 N1): the files-only
 * session tells the collector only the kinds the listener owns (`GateTell.kinds`),
 * as the driver gave `output`, `ended` and `decided` only with a handler.
 * Fake adapters; no real runner starts.
 */

const OPTIONAL = ["prepare-output", "run-ended", "keep-decided"];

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
  const kinds = vi.mocked(collectWithStores).mock.calls.at(-1)?.[3].tell?.kinds ?? new Set();
  return OPTIONAL.filter((kind) => (kinds as ReadonlySet<string>).has(kind));
}

describe("gateFilesAt: the collector's callbacks follow the kinds heard (row 020-72)", () => {
  it("owns none of the three optional kinds for a listener of notes alone", async () => {
    expect(await registered(["policy-problem", "note"])).toEqual([]);
  });

  it("owns prepare-output alone when it is heard, and all three with every kind", async () => {
    expect(await registered(["policy-problem", "note", "prepare-output"])).toEqual([
      "prepare-output",
    ]);
    expect(
      await registered(["policy-problem", "note", "prepare-output", "run-ended", "keep-decided"]),
    ).toEqual(OPTIONAL);
    expect(await registered()).toEqual(OPTIONAL);
  });
});
