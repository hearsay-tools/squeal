import { describe, expect, it } from "vitest";
import { statusWords } from "../../src/cli/status-at-side-words.js";
import type { KeysAt } from "../../src/core/commit/at-keys.js";
import type { KeyAt } from "../../src/core/commit/at-keys-checkout.js";
import { type Changed, changedText } from "../../src/core/commit/at-keys-walk.js";
import { checkoutFacts } from "../../src/core/commit-side/checkout.js";
import { decide } from "../../src/core/commit-side/side.js";
import { testFileId } from "../../src/core/keys/reverse-index.js";
import type { RelativePath } from "../../src/core/types/common.js";
import type { TestFileRef } from "../../src/core/types/keys.js";
import { AT, COMMIT, FAIL_OWN, KEY, OTHER, OWN, PASS_OTHER, PASS_OWN, PATH } from "./helpers.js";

/*
 * Row 023-97 (spec 023, card 3): temporary checkout adapter (`checkoutFacts`),
 * verifying both gathered facts and their `decide` + `statusWords` outcomes.
 * Includes the three former checkout-state cases moved from `test/cli/status-at.test.ts:109-116`.
 */

const REF: TestFileRef = { project: "", path: PATH };

function makeKeysAt(over: Partial<KeysAt> = {}): KeysAt {
  return {
    commit: COMMIT,
    files: new Map<string, KeyAt>(),
    failure: null,
    checkoutMs: 12,
    store: true,
    ...over,
  };
}

describe("checkoutFacts (row 023-97)", () => {
  it("changed checkout: a keyed file gathers side.changed and decides not comparable (W10)", () => {
    const changed: Changed = { path: "src/gen.ts" as RelativePath, by: "install" };
    const at = makeKeysAt({
      changed,
      files: new Map([[testFileId(REF), { key: KEY, stored: [PASS_OWN] }]]),
    });
    const facts = checkoutFacts({ commit: COMMIT, at, inCommit: () => true });
    expect(facts.side).toEqual({ source: "checkout", commit: COMMIT, changed });
    expect(facts.file(REF)).toEqual({
      inCommit: true,
      listing: { kind: "keyed", key: KEY },
      records: [{ record: PASS_OWN, byTree: false }],
    });
    const state = decide(facts.side, facts.file(REF));
    expect(state).toEqual({
      state: "not comparable",
      why: { kind: "changed", changed, condition: false },
    });
    expect(statusWords(state, { commit: COMMIT, own: OWN })).toEqual({
      state: "not comparable",
      reason: changedText(changed),
    });
  });

  it("changed checkout: unlisted files read absent or not determined, not changed (W21)", () => {
    const changed: Changed = { path: "src/gen.ts" as RelativePath, by: "install" };
    const at = makeKeysAt({ changed });
    const inCommit = (path: RelativePath) => path === PATH;
    const facts = checkoutFacts({ commit: COMMIT, at, inCommit });

    const missingRef: TestFileRef = { project: "", path: "test/gone.test.ts" as RelativePath };
    const missingState = decide(facts.side, facts.file(missingRef));
    expect(missingState).toEqual({ state: "absent", detail: null });
    expect(statusWords(missingState, { commit: COMMIT, own: OWN })).toEqual({ state: "absent" });

    const unlistedState = decide(facts.side, facts.file(REF));
    expect(unlistedState).toEqual({
      state: "not determined",
      why: { kind: "no runner lists it", source: "checkout" },
    });
    expect(statusWords(unlistedState, { commit: COMMIT, own: OWN })).toEqual({
      state: "not determined",
      reason: `no runner lists it at ${AT}`,
    });
  });

  it("failed checkout: an unlisted file the commit holds reads <reason>: <detail> (W8)", () => {
    const failure = { reason: "install", detail: "pnpm install: exit 1" } as const;
    const at = makeKeysAt({ failure });
    const facts = checkoutFacts({ commit: COMMIT, at, inCommit: (p) => p === PATH });
    expect(facts.side).toEqual({
      source: "checkout",
      commit: COMMIT,
      checkoutFailed: failure,
    });

    const heldState = decide(facts.side, facts.file(REF));
    expect(heldState).toEqual({
      state: "not determined",
      why: { kind: "checkout failed", reason: "install", detail: "pnpm install: exit 1" },
    });
    expect(statusWords(heldState, { commit: COMMIT, own: OWN })).toEqual({
      state: "not determined",
      reason: "install: pnpm install: exit 1",
    });

    const missingRef: TestFileRef = { project: "", path: "test/new.test.ts" as RelativePath };
    const missingState = decide(facts.side, facts.file(missingRef));
    expect(missingState).toEqual({ state: "absent", detail: null });
    expect(statusWords(missingState, { commit: COMMIT, own: OWN })).toEqual({ state: "absent" });
  });

  it("failed checkout: a keyed file (e.g. CI-settled) keeps its records while side.checkoutFailed is gathered", () => {
    const failure = { reason: "checkout", detail: "git worktree add failed" } as const;
    const at = makeKeysAt({
      failure,
      files: new Map([[testFileId(REF), { key: KEY, stored: [PASS_OWN] }]]),
    });
    const facts = checkoutFacts({ commit: COMMIT, at, inCommit: () => true });
    expect(facts.side.checkoutFailed).toEqual(failure);
    const state = decide(facts.side, facts.file(REF));
    expect(state).toEqual({
      state: "result",
      key: KEY,
      records: [PASS_OWN],
      byTree: false,
      ranHere: false,
    });
    expect(statusWords(state, { commit: COMMIT, own: OWN })).toMatchObject({
      state: "pass",
      key: KEY,
      origin: { kind: "own", worktreeId: OWN },
    });
  });

  it("absent file: unlisted and not in the commit tree (moved from status-at.test.ts:109)", () => {
    const facts = checkoutFacts({ commit: COMMIT, at: makeKeysAt(), inCommit: () => false });
    expect(facts.file(REF)).toEqual({ inCommit: false, listing: { kind: "unlisted" } });
    const state = decide(facts.side, facts.file(REF));
    expect(state).toEqual({ state: "absent", detail: null });
    expect(statusWords(state, { commit: COMMIT, own: OWN })).toEqual({ state: "absent" });
  });

  it("unlisted file of a completed listing: in commit tree, no failure (W2)", () => {
    const facts = checkoutFacts({ commit: COMMIT, at: makeKeysAt(), inCommit: () => true });
    expect(facts.file(REF)).toEqual({ inCommit: true, listing: { kind: "unlisted" } });
    const state = decide(facts.side, facts.file(REF));
    expect(state).toEqual({
      state: "not determined",
      why: { kind: "no runner lists it", source: "checkout" },
    });
    expect(statusWords(state, { commit: COMMIT, own: OWN })).toEqual({
      state: "not determined",
      reason: `no runner lists it at ${AT}`,
    });
  });

  it("keyer's absent answer (moved from status-at.test.ts:110-111)", () => {
    const at = makeKeysAt({
      files: new Map([[testFileId(REF), { notDetermined: { reason: "absent", detail: "gone" } }]]),
    });
    const facts = checkoutFacts({ commit: COMMIT, at, inCommit: () => false });
    expect(facts.file(REF)).toEqual({
      inCommit: false,
      listing: { kind: "keyer", reason: "absent", detail: "gone" },
    });
    const state = decide(facts.side, facts.file(REF));
    expect(state).toEqual({ state: "absent", detail: "gone" });
    expect(statusWords(state, { commit: COMMIT, own: OWN })).toEqual({ state: "absent" });
  });

  it("keyer's changed answer reads not comparable with the keyer's detail", () => {
    const detail = "install modified src/a.ts";
    const at = makeKeysAt({
      files: new Map([[testFileId(REF), { notDetermined: { reason: "changed", detail } }]]),
    });
    const facts = checkoutFacts({ commit: COMMIT, at, inCommit: () => true });
    expect(facts.file(REF)).toEqual({
      inCommit: true,
      listing: { kind: "keyer", reason: "changed", detail },
    });
    const state = decide(facts.side, facts.file(REF));
    expect(state).toEqual({
      state: "not comparable",
      why: { kind: "keyer changed", detail },
    });
    expect(statusWords(state, { commit: COMMIT, own: OWN })).toEqual({
      state: "not comparable",
      reason: detail,
    });
  });

  it("keyer's install failure reads <reason>: <detail> (moved from status-at.test.ts:112-116)", () => {
    const at = makeKeysAt({
      files: new Map([
        [testFileId(REF), { notDetermined: { reason: "install", detail: "npm ci: exit 1" } }],
      ]),
    });
    const facts = checkoutFacts({ commit: COMMIT, at, inCommit: () => true });
    expect(facts.file(REF)).toEqual({
      inCommit: true,
      listing: { kind: "keyer", reason: "install", detail: "npm ci: exit 1" },
    });
    const state = decide(facts.side, facts.file(REF));
    expect(state).toEqual({
      state: "not determined",
      why: { kind: "keyer", reason: "install", detail: "npm ci: exit 1" },
    });
    expect(statusWords(state, { commit: COMMIT, own: OWN })).toEqual({
      state: "not determined",
      reason: "install: npm ci: exit 1",
    });
  });

  it("keyed file with no records decides to run and maps to no result", () => {
    const at = makeKeysAt({
      files: new Map([[testFileId(REF), { key: KEY, stored: [] }]]),
    });
    const facts = checkoutFacts({ commit: COMMIT, at, inCommit: () => true });
    expect(facts.file(REF)).toEqual({
      inCommit: true,
      listing: { kind: "keyed", key: KEY },
      records: [],
    });
    const state = decide(facts.side, facts.file(REF));
    expect(state).toEqual({ state: "to run", key: KEY, store: true });
    expect(statusWords(state, { commit: COMMIT, own: OWN })).toEqual({
      state: "no result",
      key: KEY,
    });
  });

  it("keyed file with records marks every record byTree: false and preserves pass/fail and origin", () => {
    const projRef: TestFileRef = { project: "pkg", path: PATH };
    const at = makeKeysAt({
      files: new Map([
        [testFileId(REF), { key: KEY, stored: [PASS_OTHER] }],
        [testFileId(projRef), { key: KEY, stored: [FAIL_OWN] }],
      ]),
    });
    const facts = checkoutFacts({ commit: COMMIT, at, inCommit: () => true });

    const passFile = facts.file(REF);
    expect(passFile.records).toEqual([{ record: PASS_OTHER, byTree: false }]);
    const passState = decide(facts.side, passFile);
    expect(passState).toEqual({
      state: "result",
      key: KEY,
      records: [PASS_OTHER],
      byTree: false,
      ranHere: false,
    });
    expect(statusWords(passState, { commit: COMMIT, own: OWN })).toEqual({
      state: "pass",
      key: KEY,
      origin: { kind: "worktree", worktreeId: OTHER, commit: COMMIT },
    });

    const failState = decide(facts.side, facts.file(projRef));
    expect(failState).toEqual({
      state: "result",
      key: KEY,
      records: [FAIL_OWN],
      byTree: false,
      ranHere: false,
    });
    expect(statusWords(failState, { commit: COMMIT, own: OWN })).toEqual({
      state: "fail",
      key: KEY,
      origin: { kind: "own", worktreeId: OWN, commit: COMMIT },
      failed: ["adds numbers"],
    });
  });
});
