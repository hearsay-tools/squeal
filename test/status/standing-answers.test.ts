import { describe, expect, it } from "vitest";
import { buildSnapshotWithReads } from "../../src/core/status/snapshot.js";
import { readNamedFiles, standingsOf } from "../../src/core/status/standing.js";
import type { FileAnswer } from "../../src/core/types/verdict.js";
import { inheritedStale } from "../cli/status-wait-ask-fixture.js";
import { A, B, NOW, ref, repoWith } from "../cli/status-wait-fixture.js";

/*
 * Row 011-477: `readNamedFiles` and `standingsOf`'s optional `answers` parameter
 * supplies each file's class, word, and `asked` standing without re-applying `fileAnswer`.
 */

describe("standing with supplied FileAnswer entries (row 011-477)", () => {
  it("gives an asked entry the exact asked standing without re-classing", () => {
    const { repo, store } = repoWith([], [B]);
    inheritedStale(store, repo.mainId);
    const { snapshot, reads } = buildSnapshotWithReads(store, repo.main, NOW);
    const answers: readonly FileAnswer[] = [
      { testFile: ref(A), state: "pending", asked: true },
      { testFile: ref(B), state: "current", verdict: "pass" },
    ];

    const files = readNamedFiles(
      store,
      repo.mainId,
      repo.main,
      [ref(A), ref(B)],
      snapshot.daemon,
      NOW,
      undefined,
      reads,
      answers,
    );

    expect(files).toEqual([
      { testFile: ref(A), state: "pending", standing: { kind: "asked" } },
      { testFile: ref(B), state: "current", verdict: "pass" },
    ]);
  });

  it("uses a passed entry's class and word as given without calling fileAnswer again", () => {
    const { repo, store } = repoWith([], [B]);
    inheritedStale(store, repo.mainId);
    const { snapshot, reads } = buildSnapshotWithReads(store, repo.main, NOW);
    // Deliberately invert A (stale in store) -> current/pass and B (current/pass in store) -> stale/fail.
    const answers: readonly FileAnswer[] = [
      { testFile: ref(A), state: "current", verdict: "pass" },
      { testFile: ref(B), state: "stale", verdict: "fail" },
    ];

    const standings = standingsOf(
      store,
      repo.mainId,
      repo.main,
      snapshot.daemon,
      NOW,
      undefined,
      reads,
    );
    const files = standings([ref(A), ref(B)], answers);

    expect(files[0]).toEqual({ testFile: ref(A), state: "current", verdict: "pass" });
    expect(files[1]).toMatchObject({
      testFile: ref(B),
      state: "stale",
      verdict: "fail",
      standing: { kind: "stale", verdict: "fail" },
    });
  });
});
