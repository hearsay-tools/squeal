import { describe, expect, it } from "vitest";
import { DORMANT_TEXT } from "../../src/core/runner-host/remote/daemon-lane.js";
import { endInstallWait, recordInstallWait } from "../../src/core/scheduler/install-wait.js";
import { recordRefinedApplied } from "../../src/core/scheduler/refined.js";
import { readHeader } from "../../src/core/state/header.js";
import { readListing } from "../../src/core/state/listing-facts.js";
import { writeRemoteSummary } from "../../src/core/status/remote-status.js";
import type { RevisionNumber } from "../../src/core/types/common.js";
import { key, NOW, repoWith } from "../cli/status-wait-fixture.js";

/*
 * Row 025-47 (option B): the listing facts `readListing` reads without any
 * state are the ones the whole header holds, in every state the rule turns
 * on: nothing listed, a dormant remote, a completed checkpoint, an install
 * wait, a refined revision behind the current one, and a key row.
 */

describe("readListing says what the header says (row 025-47)", () => {
  it("agrees with readHeader's listing fields through each listing state", () => {
    const { repo, store } = repoWith([]);
    const id = repo.mainId;
    const agree = (why: string) => {
      const keys = store.testFileKeys.list(id);
      const header = readHeader(store, id, undefined, keys);
      const facts = readListing(store, id, keys);
      expect(facts, why).toEqual({
        revision: header.revision,
        refinedRevision: header.refinedRevision,
        runnerPartPending: header.runnerPartPending,
        testFilesListed: header.testFilesListed,
        ...(header.remoteState === undefined ? {} : { remoteState: header.remoteState }),
        ...(header.remoteLeaseWait === undefined
          ? {}
          : { remoteLeaseWait: header.remoteLeaseWait }),
      });
      return facts;
    };

    expect(agree("nothing listed").testFilesListed).toBe(false);
    writeRemoteSummary(store, id, `agent37 ${DORMANT_TEXT}`);
    expect(agree("dormant").remoteState).toBe("dormant");
    writeRemoteSummary(store, id, "");
    store.checkpoints.start({
      id: "cp",
      worktreeId: id,
      revision: 4 as RevisionNumber,
      kind: "run-all",
      testFiles: [],
      startedAt: NOW,
    });
    store.checkpoints.finish("cp", "completed", NOW);
    expect(agree("a completed checkpoint lists").testFilesListed).toBe(true);
    recordInstallWait(store, id, [], "pnpm install");
    expect(agree("no checkpoint lists while an install is awaited").testFilesListed).toBe(false);
    endInstallWait(store, id);
    recordRefinedApplied(store, id, 3 as RevisionNumber);
    expect(agree("refined behind").runnerPartPending).toBe(true);
    recordInstallWait(store, id, [], "pnpm install");
    key(store, id, "src/a.test.ts", null);
    expect(agree("a key row lists, install or not").testFilesListed).toBe(true);
  });
});
