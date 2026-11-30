import { describe, expect, it } from "vitest";
import { proofWords } from "../../src/cli/proof-side-words.js";
import type { KeyAt } from "../../src/core/commit/at-keys-checkout.js";
import type { Changed } from "../../src/core/commit/at-keys-walk.js";
import { sideFacts } from "../../src/core/commit-side/checkout.js";
import { decide } from "../../src/core/commit-side/side.js";
import { testFileId } from "../../src/core/keys/reverse-index.js";
import type { RelativePath } from "../../src/core/types/common.js";
import type { TestFileRef } from "../../src/core/types/keys.js";
import type { ResultRecord } from "../../src/core/types/store-records.js";
import { AT, COMMIT, FAIL_OWN, KEY, PASS_OWN, PATH, unknownProof } from "./helpers.js";

/*
 * Row 023-99 (spec 023, card 3): proof temporary-checkout adapter (`sideFacts`),
 * verifying both gathered facts and their `decide` + `proofWords` outcomes across
 * every fact and wording pair (W2, W8, W9, W10, W11, W17, W19, W20).
 */

const REF: TestFileRef = { project: "", path: PATH };
const ID = testFileId(REF);

const FAIL_STAGED: ResultRecord = {
  ...FAIL_OWN,
  errors: FAIL_OWN.errors.map((e) => ({ ...e, stage: "body" as const })),
};

const FAIL_IMPORT: ResultRecord = {
  ...FAIL_OWN,
  errors: FAIL_OWN.errors.map((e) => ({ ...e, phase: "load" as const })),
};

describe("sideFacts (row 023-99)", () => {
  it("W10 (conditioned): changed checkout gives onChanged not comparable (condition) and keeps closure facts", () => {
    const change: Changed = { path: "src/a.ts" as RelativePath, by: "install" };
    const facts = sideFacts({
      commit: COMMIT,
      keyed: [{ ref: REF, at: { key: KEY, stored: [PASS_OWN] } }],
      change,
      conditioned: true,
      forced: true,
      missingImport: new Map([[ID, "src/missing.ts" as RelativePath]]),
      needs: new Map([[ID, "src/gen.ts" as RelativePath]]),
    });
    expect(facts.side).toEqual({
      source: "checkout",
      commit: COMMIT,
      changed: change,
      onChanged: "not comparable (condition)",
      stored: "none",
    });
    const file = facts.file(REF);
    expect(file).toEqual({
      inCommit: true,
      listing: { kind: "keyed", key: KEY },
      records: [{ record: PASS_OWN, byTree: false }],
      missingImport: { path: "src/missing.ts", code: COMMIT },
      needs: "src/gen.ts",
    });
    const state = decide(facts.side, file);
    expect(state).toEqual({
      state: "not comparable",
      why: { kind: "changed", changed: change, condition: true },
    });
    expect(proofWords(state, { commit: COMMIT })).toEqual(
      unknownProof("install changed the checkout: src/a.ts; the condition is not known to hold"),
    );
  });

  it("W10 (unconditioned): changed checkout inside beforeRemove gives onChanged run unstored", () => {
    const change: Changed = { path: "src/a.ts" as RelativePath, by: "install" };
    const facts = sideFacts({
      commit: COMMIT,
      keyed: [{ ref: REF, at: { key: KEY, stored: [PASS_OWN] } }],
      change,
      conditioned: false,
      forced: false,
    });
    expect(facts.side).toEqual({
      source: "checkout",
      commit: COMMIT,
      changed: change,
      onChanged: "run unstored",
      stored: "reusable",
    });
    const state = decide(facts.side, facts.file(REF));
    expect(state).toEqual({ state: "to run", key: KEY, store: false });
  });

  it("F1 (returned keyer changed): after-pass reads keyer changed as not comparable with changed text", () => {
    const detail = "install changed the checkout: src/a.ts";
    const keys = new Map<string, KeyAt>([[ID, { notDetermined: { reason: "changed", detail } }]]);
    const facts = sideFacts({ commit: COMMIT, keys, conditioned: false, forced: false });
    expect(facts.file(REF)).toEqual({
      inCommit: true,
      listing: { kind: "keyer", reason: "changed", detail },
    });
    const state = decide(facts.side, facts.file(REF));
    expect(state).toEqual({ state: "not comparable", why: { kind: "keyer changed", detail } });
    expect(proofWords(state, { commit: COMMIT })).toEqual(
      unknownProof("install changed the checkout: src/a.ts"),
    );
  });

  it("W17 (unstaged failure): stored failure with no stage sets lacksStage and is run again", () => {
    const facts = sideFacts({
      commit: COMMIT,
      keyed: [{ ref: REF, at: { key: KEY, stored: [FAIL_OWN] } }],
      change: null,
      conditioned: false,
      forced: false,
    });
    expect(facts.file(REF)).toEqual({
      inCommit: true,
      listing: { kind: "keyed", key: KEY },
      records: [{ record: FAIL_OWN, byTree: false }],
      lacksStage: true,
    });
    const state = decide(facts.side, facts.file(REF));
    expect(state).toEqual({ state: "to run", key: KEY, store: true });
  });

  it("W17 (staged and load failures): reusable stored failures read from store", () => {
    const stagedFacts = sideFacts({
      commit: COMMIT,
      keyed: [{ ref: REF, at: { key: KEY, stored: [FAIL_STAGED] } }],
      conditioned: false,
      forced: false,
    });
    expect(stagedFacts.file(REF).lacksStage).toBeUndefined();
    const stagedState = decide(stagedFacts.side, stagedFacts.file(REF));
    expect(stagedState).toEqual({
      state: "result",
      key: KEY,
      records: [FAIL_STAGED],
      byTree: false,
      ranHere: false,
    });
    expect(proofWords(stagedState, { commit: COMMIT })).toEqual({
      end: { end: "fail", failures: [{ test: "adds numbers", errors: FAIL_STAGED.errors }] },
      from: "store",
      stored: true,
      notStored: null,
      runs: 0,
    });

    const loadFacts = sideFacts({
      commit: COMMIT,
      keyed: [{ ref: REF, at: { key: KEY, stored: [FAIL_IMPORT] } }],
      conditioned: false,
      forced: false,
    });
    expect(loadFacts.file(REF).lacksStage).toBeUndefined();
    expect(decide(loadFacts.side, loadFacts.file(REF)).state).toBe("result");
  });

  it("stored pass (reusable vs forced): unforced reads store; forced sets stored none and runs unstored", () => {
    const unforced = sideFacts({
      commit: COMMIT,
      keyed: [{ ref: REF, at: { key: KEY, stored: [PASS_OWN] } }],
      conditioned: false,
      forced: false,
    });
    const storedState = decide(unforced.side, unforced.file(REF));
    expect(proofWords(storedState, { commit: COMMIT })).toEqual({
      end: { end: "pass" },
      from: "store",
      stored: true,
      notStored: null,
      runs: 0,
    });

    const forced = sideFacts({
      commit: COMMIT,
      keyed: [{ ref: REF, at: { key: KEY, stored: [PASS_OWN] } }],
      conditioned: false,
      forced: true,
    });
    expect(forced.side.stored).toBe("none");
    expect(decide(forced.side, forced.file(REF))).toEqual({
      state: "to run",
      key: KEY,
      store: false,
    });
  });

  it("missingImport and W11 (needs): gathers both closure facts; decide puts missingImport before needs", () => {
    const both = sideFacts({
      commit: COMMIT,
      keyed: [{ ref: REF, at: { key: KEY, stored: [PASS_OWN] } }],
      conditioned: false,
      forced: false,
      missingImport: new Map([[ID, "src/new.ts" as RelativePath]]),
      needs: new Map([[ID, "src/gen.ts" as RelativePath]]),
    });
    expect(both.file(REF)).toMatchObject({
      missingImport: { path: "src/new.ts", code: COMMIT },
      needs: "src/gen.ts",
    });
    const importState = decide(both.side, both.file(REF));
    expect(importState).toEqual({
      state: "not comparable",
      why: { kind: "imports", path: "src/new.ts", code: COMMIT },
    });
    expect(proofWords(importState, { commit: COMMIT })).toEqual(
      unknownProof(`imports src/new.ts, absent at ${AT}`),
    );

    const needsOnly = sideFacts({
      commit: COMMIT,
      keyed: [{ ref: REF, at: { key: KEY, stored: [PASS_OWN] } }],
      conditioned: false,
      forced: false,
      needs: new Map([[ID, "src/gen.ts" as RelativePath]]),
    });
    const needsState = decide(needsOnly.side, needsOnly.file(REF));
    expect(needsState).toEqual({
      state: "not comparable",
      why: { kind: "needs", path: "src/gen.ts" },
    });
    expect(proofWords(needsState, { commit: COMMIT })).toEqual(unknownProof("needs src/gen.ts"));
  });

  it("W8: checkout/install failure in keys becomes keyer listing and prints detail without prefix", () => {
    const keys = new Map<string, KeyAt>([
      [ID, { notDetermined: { reason: "install", detail: "install: exit 1" } }],
    ]);
    const facts = sideFacts({ commit: COMMIT, keys, conditioned: false, forced: false });
    expect(facts.file(REF)).toEqual({
      inCommit: true,
      listing: { kind: "keyer", reason: "install", detail: "install: exit 1" },
    });
    const state = decide(facts.side, facts.file(REF));
    expect(state).toEqual({
      state: "not determined",
      why: { kind: "keyer", reason: "install", detail: "install: exit 1" },
    });
    expect(proofWords(state, { commit: COMMIT })).toEqual(unknownProof("install: exit 1"));
  });

  it("W9: absent file in keys preserves the keyer's own detail", () => {
    const detail = `${PATH} does not exist at deadbeef`;
    const keys = new Map<string, KeyAt>([[ID, { notDetermined: { reason: "absent", detail } }]]);
    const facts = sideFacts({ commit: COMMIT, keys, conditioned: false, forced: false });
    expect(facts.file(REF)).toEqual({
      inCommit: true,
      listing: { kind: "keyer", reason: "absent", detail },
    });
    const state = decide(facts.side, facts.file(REF));
    expect(state).toEqual({ state: "absent", detail });
    expect(proofWords(state, { commit: COMMIT })).toEqual(unknownProof(detail));
  });

  it("W2: named path no runner listed gives unlisted with inCommit true", () => {
    const facts = sideFacts({
      commit: COMMIT,
      keyed: [],
      keys: new Map(),
      conditioned: false,
      forced: false,
    });
    expect(facts.file(REF)).toEqual({ inCommit: true, listing: { kind: "unlisted" } });
    const state = decide(facts.side, facts.file(REF));
    expect(state).toEqual({
      state: "not determined",
      why: { kind: "no runner lists it", source: "checkout" },
    });
    expect(proofWords(state, { commit: COMMIT })).toEqual(
      unknownProof(`no runner lists it at ${AT}`),
    );
  });

  it("W19: remote outage detail passes through proofWords' sideOutageText", () => {
    const outage =
      'install: remote cmd:lan-1 refused (degraded disk: 12 MB/s); not run here (whenLost "not-run")';
    const keys = new Map<string, KeyAt>([
      [ID, { notDetermined: { reason: "install", detail: outage } }],
    ]);
    const facts = sideFacts({ commit: COMMIT, keys, conditioned: false, forced: false });
    const state = decide(facts.side, facts.file(REF));
    expect(proofWords(state, { commit: COMMIT })).toEqual(
      unknownProof(
        `${outage}; the side stays unknown; run the proof again once the remote is ready`,
      ),
    );
  });

  it("W20: keyed file with no stored result decides to run and maps to not run (not needed)", () => {
    const facts = sideFacts({
      commit: COMMIT,
      keyed: [{ ref: REF, at: { key: KEY, stored: [] } }],
      conditioned: false,
      forced: false,
    });
    const state = decide(facts.side, facts.file(REF));
    expect(state).toEqual({ state: "to run", key: KEY, store: true });
    expect(proofWords(state, { commit: COMMIT })).toEqual(unknownProof("not run (not needed)"));
  });
});
