import { describe, expect, it, vi } from "vitest";
import { runGateFiles } from "../../src/cli/code-gate-files.js";
import { gateFilesAt } from "../../src/core/code/gate/session.js";
import type { AbsolutePath } from "../../src/core/types/common.js";
import { quiet } from "../code/gate/host-load.js";
import { fakeAdapters, scratchRepo, TEST_REF } from "../code/gate/session-events-kit.js";

vi.mock("../../src/core/code/gate/session.js", { spy: true });

/*
 * Spec 020 (row 020-72, review 0.1.696 N1): `runGateFiles` tells the session
 * which kinds it has a handler for, so a call with no `output` or `progress`
 * registers no collector callback for them. Fake adapters, `store` off.
 */

async function heard(handlers: { output?: true; progress?: true }): Promise<string[]> {
  await runGateFiles({
    root: scratchRepo() as AbsolutePath,
    files: [TEST_REF.path],
    budgetSeconds: 60,
    store: false,
    adapters: fakeAdapters([]),
    hostLoad: quiet,
    ...(handlers.output === undefined ? {} : { output: () => {} }),
    ...(handlers.progress === undefined ? {} : { progress: () => {} }),
  });
  return [...(vi.mocked(gateFilesAt).mock.calls.at(-1)?.[0].hears ?? [])];
}

describe("runGateFiles: the kinds it hears (row 020-72)", () => {
  it("hears notes alone without handlers, and each kind with its handler", async () => {
    expect(await heard({})).toEqual(["policy-problem", "note"]);
    expect(await heard({ output: true })).toEqual(["policy-problem", "note", "prepare-output"]);
    expect(await heard({ progress: true })).toEqual([
      "policy-problem",
      "note",
      "run-ended",
      "keep-decided",
    ]);
  });
});
