import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { healsOnRecovery } from "../../src/core/not-run.js";
import { readImportGraph } from "../../src/core/store/import-graph.js";
import { SLOW } from "./cleanup.js";
import { A, B, deferred, lostThenBack, REF, REF_B, until } from "./recovery-fixture.js";

/*
 * Row 026-108 R1 (review 0.1.761, B1): a remote's recovery asks the runner
 * without the scheduler's lock (S4), so an edit can reconcile a revision
 * while it waits. A walk the runner read before that edit describes the
 * files before it: as for a refinement (`fresh-walks.ts`), it is never
 * stored at the key the edit set, and its test file is read again by the
 * edit's refinement.
 */

describe("a remote's recovery that an edit overtakes (row 026-108 R1)", SLOW, () => {
  it("stores no walk read before the edit at the edit's key", SLOW, async () => {
    const t = await lostThenBack();
    const { s, remote } = t;
    remote.graph = { [A]: ["src/a.ts"], [B]: ["src/b.ts"] };
    remote.down = false;
    remote.running = true;
    const answer = deferred();
    remote.answerHold = { path: A, gate: answer.promise, reached: false };
    const recovery = s.scheduler.requeueUnknown?.(healsOnRecovery) ?? Promise.resolve(0);
    // The recovery read A's closure, `A -> src/a.ts`; its answer is held.
    await until(() => remote.answerHold?.reached === true);
    // Meanwhile A starts importing a new module, and the edit is reconciled.
    writeFileSync(join(s.root, "src/new.ts"), "// src/new.ts\n");
    remote.graph = { [A]: ["src/a.ts", "src/new.ts"], [B]: ["src/b.ts"] };
    await s.edit("watch", A);
    const keyAfterEdit = t.keyOf(A);
    expect(keyAfterEdit).toBeDefined();
    // The edit's refinement waits at its first runner call, so what the recovery stored shows.
    const refinement = deferred();
    remote.invalidateHold = refinement.promise;
    remote.answerHold = null;
    answer.resolve();
    await recovery;
    expect(t.keyOf(A)).toBe(keyAfterEdit);
    const graph = readImportGraph(s.store, s.worktreeId);
    // No walk of A read before the edit is bound to the key the edit set.
    expect(graph.walk(REF)).toBeUndefined();
    // B's walk, which no edit changed underneath, is stored at B's key.
    expect([...(graph.walk(REF_B)?.imports.keys() ?? [])].sort()).toEqual(["src/b.ts", B]);
    // Released: the edit's refinement reads A again, and that walk is stored.
    remote.invalidateHold = null;
    refinement.resolve();
    await s.quiet();
    const after = readImportGraph(s.store, s.worktreeId).walk(REF);
    expect(after?.imports.get(A as never)?.static).toEqual(["src/a.ts", "src/new.ts"]);
    expect(s.current(A)).toBe(true);
    expect(s.current(B)).toBe(true);
  });

  it(
    "drops the walk of a file whose new import the edit changed; the edit's refinement reads it again",
    SLOW,
    async () => {
      const t = await lostThenBack();
      const { s, remote } = t;
      // A imports `src/new.ts` now; no key holds that path yet, so its edit moves no key.
      writeFileSync(join(s.root, "src/new.ts"), "// src/new.ts\n");
      remote.graph = { [A]: ["src/a.ts", "src/new.ts"], [B]: ["src/b.ts"] };
      remote.down = false;
      remote.running = true;
      const answer = deferred();
      remote.answerHold = { path: A, gate: answer.promise, reached: false };
      const recovery = s.scheduler.requeueUnknown?.(healsOnRecovery) ?? Promise.resolve(0);
      await until(() => remote.answerHold?.reached === true);
      await s.edit("watch", "src/new.ts");
      remote.answerHold = null;
      answer.resolve();
      await recovery;
      await s.quiet();
      // The walk read before the edit was dropped; the refinement after it read A again.
      const walk = readImportGraph(s.store, s.worktreeId).walk(REF);
      expect(walk?.imports.get(A as never)?.static).toEqual(["src/a.ts", "src/new.ts"]);
      expect(s.current(A)).toBe(true);
    },
  );
});
