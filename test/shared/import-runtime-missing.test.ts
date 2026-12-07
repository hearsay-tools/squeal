import { describe, expect, it } from "vitest";
import { runtimeFilesMetaKey } from "../../src/core/keys/runtime-applied.js";
import { formatStatus } from "../../src/core/status/format-status.js";
import { readStatus } from "../../src/core/status/snapshot.js";
import type { AppliedRuntimeReader } from "../../src/core/types/policy.js";
import type { Store } from "../../src/core/types/store.js";
import { fileName } from "../scheduler/claims-fixture.js";
import { dormantOf, freshClone, importOf } from "./dormant-import-kit.js";

/*
 * Row 018-82 (spec 026 D28.3, spec 018 D5 as amended for row 018-81): a
 * dormant worktree's runtime-selected test file whose runtime file is absent
 * gets no tentative key, and the daemon records why for it: the path
 * `missing`, not `runner closure is unverified`. So the import's line names
 * the path, as row 018-81 built it for: in a fresh Squawk clone without
 * `.ai/qa/test-env.json`, all 121 `e2e` records read the unverified reason
 * and the line named no path (`research/import-first-start-proof.md`).
 */

const SLOW = { timeout: 60_000 } as const;
const ENV_FILE = ".ai/qa/test-env.json";
const RUNTIME = { runtimeFiles: [{ project: "", tests: [fileName(0)], paths: [ENV_FILE] }] };

/** The runtime application of the first file that `worktreeId`'s last commit wrote. */
function readerOf(store: Store, worktreeId: string): AppliedRuntimeReader | undefined {
  const raw = store.meta.get(runtimeFilesMetaKey(worktreeId));
  if (raw === null) throw new Error("no runtime applications written");
  const { readers } = JSON.parse(raw) as { readers: AppliedRuntimeReader[] };
  return readers.find((r) => r.testFile.path === fileName(0));
}

describe("a dormant worktree whose runtime file is absent (row 018-82)", SLOW, () => {
  it("records the path missing, and status --full names it after CI's import", async () => {
    const { dev } = await freshClone();
    const a = await dormantOf(dev, undefined, RUNTIME);
    expect(readerOf(a.d.store, a.d.worktreeId)).toMatchObject({
      key: null,
      paths: [],
      conflicts: [{ path: ENV_FILE, reason: "missing" }],
      verified: false,
    });

    await a.imported();
    expect(a.d.keyOf(fileName(0)), "no key while the runtime file is missing").toBeNull();
    const ran = importOf(dev);
    expect(ran.noKeyInputs).toEqual([{ path: ENV_FILE, reason: "missing" }]);
    expect(ran.notCurrent).toMatchObject({ noKey: 1 });
    const text = formatStatus(readStatus(dev, { imports: "all" }), Date.now(), "squeal", {
      full: true,
    });
    expect(text).toContain(`1 no local key yet (${ENV_FILE} missing)`);
    expect(a.d.runner.runs, "nothing ran").toEqual([]);
    expect(a.wakes(), "the import woke nothing").toBe(0);
  });
});
