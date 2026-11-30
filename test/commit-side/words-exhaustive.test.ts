import { describe, expect, it } from "vitest";
import { proofWords } from "../../src/cli/proof-side-words.js";
import { statusWords } from "../../src/cli/status-at-side-words.js";
import { COMMIT, OWN, PATH } from "./helpers.js";

describe("commit-side words exhaustiveness", () => {
  it("enforces exhaustiveness over CommitSideState and every reason union at compile time", () => {
    const check = () => {
      // @ts-expect-error unknown CommitSideState variant does not compile
      statusWords({ state: "invented" }, { commit: COMMIT, own: OWN });
      // @ts-expect-error unknown CommitSideState variant does not compile
      proofWords({ state: "invented" }, { commit: COMMIT, path: PATH });
      statusWords(
        // @ts-expect-error unknown NotComparable reason does not compile
        { state: "not comparable", why: { kind: "invented" } },
        { commit: COMMIT, own: OWN },
      );
      proofWords(
        // @ts-expect-error unknown NotComparable reason does not compile
        { state: "not comparable", why: { kind: "invented" } },
        { commit: COMMIT, path: PATH },
      );
      statusWords(
        // @ts-expect-error unknown NotDetermined reason does not compile
        { state: "not determined", why: { kind: "invented" } },
        { commit: COMMIT, own: OWN },
      );
      proofWords(
        // @ts-expect-error unknown NotDetermined reason does not compile
        { state: "not determined", why: { kind: "invented" } },
        { commit: COMMIT, path: PATH },
      );
      statusWords(
        // @ts-expect-error unknown Unreached reason does not compile
        { state: "not determined", why: { kind: "unreached", why: { kind: "invented" } } },
        { commit: COMMIT, own: OWN },
      );
      proofWords(
        // @ts-expect-error unknown Unreached reason does not compile
        { state: "not determined", why: { kind: "unreached", why: { kind: "invented" } } },
        { commit: COMMIT, path: PATH },
      );
      statusWords(
        // @ts-expect-error unknown UnlistedWhy reason does not compile
        { state: "not determined", why: { kind: "listing incomplete", why: { kind: "invented" } } },
        { commit: COMMIT, own: OWN },
      );
      proofWords(
        // @ts-expect-error unknown UnlistedWhy reason does not compile
        { state: "not determined", why: { kind: "listing incomplete", why: { kind: "invented" } } },
        { commit: COMMIT, path: PATH },
      );
      statusWords(
        // @ts-expect-error unknown KeptWhy reason does not compile
        { state: "not determined", why: { kind: "kept", why: { kind: "invented" } } },
        { commit: COMMIT, own: OWN },
      );
      proofWords(
        // @ts-expect-error unknown KeptWhy reason does not compile
        { state: "not determined", why: { kind: "kept", why: { kind: "invented" } } },
        { commit: COMMIT, path: PATH },
      );
    };
    expect(typeof check).toBe("function");
  });
});
