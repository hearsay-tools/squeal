import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { namedWaitCommand } from "../../src/cli/named-print.js";
import { recordMoves } from "../../src/core/scheduler/rekeyed-moves.js";
import type { RevisionNumber } from "../../src/core/types/common.js";
import type { CheckKey, TestFileRef } from "../../src/core/types/keys.js";
import { state } from "../status/helpers.js";
import { A, BY_LIVE, NOW, ref, repoWith } from "./status-wait-fixture.js";
import { capture, focusing } from "./status-wait-focus-fixture.js";

/*
 * Card 10 (row 011-450): a `status --wait --check` over a Vitest file and a
 * Jest file sends `focus` for the Vitest file only, names the Jest file as
 * whole-file only, and returns at the Vitest focused answer without waiting
 * out the Jest file's whole run.
 */

const JEST_PROJECT = "web";
const JEST_PATH = "web/app.test.ts";
const JEST_REF: TestFileRef = { project: JEST_PROJECT, path: JEST_PATH };
const TEXT = "claude U";

function repoWithVitestAndJest() {
  const { repo, store } = repoWith([A]);
  writeFileSync(
    join(repo.main, "squeal.config.json"),
    JSON.stringify({
      jest: [{ name: JEST_PROJECT, config: "web/jest.config.js" }],
    }),
  );
  store.transaction(() => {
    store.testFileKeys.upsertMany([
      {
        worktreeId: repo.mainId,
        testFile: JEST_REF,
        key: `key-${JEST_PATH}-queued` as CheckKey,
        revision: 4 as RevisionNumber,
        pending: "queued",
      },
    ]);
    recordMoves(store, repo.mainId, [], [], 4 as RevisionNumber, NOW, BY_LIVE);
  });
  store.knownStates.upsertMany([
    state(
      repo.mainId,
      { kind: "test", project: JEST_PROJECT, testPath: JEST_PATH, fullName: "renders" },
      {
        validity: "pending",
        pendingPhase: "queued",
        observedAt: 3,
      },
    ),
  ]);
  return { repo, store };
}

describe("status --wait --check with a Jest file (row 011-450)", () => {
  it("ends on the Vitest focused answer and names the Jest file as whole-file only", async () => {
    const { repo, store } = repoWithVitestAndJest();
    const daemon = focusing(store, repo.mainId, { fails: ["claude U2 ci"] }, "accepted", 3_000);
    const io = capture(repo.main);

    const code = await namedWaitCommand(
      [A, JEST_PATH],
      { json: false, checks: [TEXT] },
      io,
      daemon.options,
    );

    expect(code).toBe(1);
    expect(daemon.sent.map((s) => [s.files, s.texts])).toEqual([[[ref(A)], [TEXT]]]);
    expect(daemon.promoted).toEqual([[ref(A), JEST_REF]]);
    const text = io.out.join("");
    expect(text).toContain(
      `Focused: ${JEST_PATH}: Jest runs whole files only; waiting for the file's run`,
    );
    expect(text).toContain("  FAIL  claude U2 ci");
    expect(text).toContain("Focused: 1 of 1 selected check failed; no verdict for the file yet:");
  });

  it("a Jest-only --check wait sends no focus request and names the reason", async () => {
    const { repo, store } = repoWithVitestAndJest();
    const daemon = focusing(store, repo.mainId, null, "accepted", 200);
    const io = capture(repo.main);

    const code = await namedWaitCommand(
      [JEST_PATH],
      { json: false, checks: [TEXT] },
      io,
      daemon.options,
    );

    expect(code).toBe(3);
    expect(daemon.sent).toEqual([]);
    expect(daemon.promoted).toEqual([[JEST_REF]]);
    const text = io.out.join("");
    expect(text).toContain(
      `Focused: ${JEST_PATH}: Jest runs whole files only; waiting for the file's run`,
    );
    expect(text).toMatch(/Named test files have no verdict: the deadline passed/);
  });
});
