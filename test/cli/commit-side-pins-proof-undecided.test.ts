import { describe, expect, it } from "vitest";
import { withSide } from "../../src/cli/proof-side.js";
import { commitEntries } from "../../src/core/commit/at-keys-verify.js";
import { worktreeIdFor } from "../../src/core/fs/git-layout.js";
import { testFileId } from "../../src/core/keys/reverse-index.js";
import { NO_CONDITIONS } from "../../src/core/proof/conditions.js";
import { keying } from "../commit/at-keys-fixture.js";
import { installChanged, proofRepo, TEST } from "./commit-side-pins-kit.js";
import { RELAUNCH } from "./status-at-kit.js";

/*
 * Row 023-99 (spec 023, card 3, repair F1): pin for an unconditioned proof
 * temporary-checkout side whose install changes the checkout and whose body
 * leaves a file undecided (`withSide`).
 */

describe("proof undecided file in a changed checkout pin (row 023-99)", () => {
  it("F1: unconditioned changed checkout with undecided body reads unknown with the changed text", async () => {
    const repo = proofRepo();
    const entries = await commitEntries(repo.f.root, repo.head);
    const answer = await withSide(
      {
        root: repo.f.root,
        own: worktreeIdFor(repo.f.root),
        side: { code: repo.head, tests: repo.head },
        files: [TEST],
        also: [],
        tests: entries,
        code: entries,
        named: new Set([TEST.path]),
        keying: {
          ...keying(repo.f),
          install: installChanged("src/a.ts", "export const value = 99;\n"),
        },
        relaunch: RELAUNCH,
        env: process.env,
        deadline: performance.now() + 60_000,
        forward: () => {},
        conditions: NO_CONDITIONS,
        repeat: 1,
      },
      async () => undefined,
    );
    expect(answer.files.get(testFileId(TEST))).toEqual({
      end: { end: "unknown", reason: "install changed the checkout: src/a.ts" },
      from: null,
      stored: false,
      notStored: null,
      runs: 0,
    });
  });
});
