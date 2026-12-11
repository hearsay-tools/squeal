import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { LIST_PACKAGES_TABLE } from "../../src/core/store/list-packages.js";
import { git } from "../hash/git-repo.js";
import { SLOW } from "./cleanup.js";
import {
  BOTH,
  drop,
  EXT_ONLY,
  type Race,
  seeded,
  seen,
  startSide,
} from "./start-touch-fixture.js";
import { installGraph, packagesRepo, SRC } from "./stored-packages-fixture.js";

/*
 * Row 025-65 (`research/released-walk-provenance.md`, P1, P2, P3, P5b): a
 * walk that read `SRC` while it held other bytes, restored before the walk
 * ended, stores its list, its packages and (with walk entries) its walk
 * under the restored bytes. A running daemon's next batch finds `SRC`
 * touched and walks again (task 001-159, the `after` variants). When the
 * daemon stops first, the next start finds the same touch and walks the
 * file too: it keys as a start does with the proof records deleted (the
 * control), so a pass stored under another install reads stale.
 *
 * The install graph (review 025-w17 B1): `ext@1` depends on `ext2@1`; the
 * install moves the direct `ext2` to v2, so a walk that read `ext` alone
 * keys at the old pass's key `old`, and one that read both does not.
 */

const batches = [undefined, "after"] as const;
const raceOf = (batch: "after" | undefined): Race => ({
  mid: EXT_ONLY,
  ...(batch === undefined ? {} : { batch }),
});

describe("a start finds a listed file touched since a walk read other bytes (row 025-65)", () => {
  for (const batch of batches) {
    it(`P1: the start's own walk, batch ${batch ?? "none"}`, SLOW, async () => {
      const { repo, old } = await seeded();
      installGraph(repo.main, true);
      // The install moved the view: the start walks, and the walk reads `ext` alone.
      const b = await startSide(repo, repo.main, { race: raceOf(batch) });
      expect(b.walks()).toBe(batch === undefined ? 1 : 2);
      await b.close();
      const { side, ...next } = await seen(repo, repo.main);
      drop(side, LIST_PACKAGES_TABLE);
      const { side: _, ...control } = await seen(repo, repo.main);
      expect(readFileSync(join(repo.main, SRC), "utf8")).toBe(BOTH);
      expect(control.walks).toBe(1);
      expect(control.key).not.toBe(old);
      // The `after` re-walk queued `T` as an edit, whose run stored a real pass at the new key.
      if (batch === undefined) expect(control.current).toBe(false);
      expect(next).toEqual(batch === undefined ? control : { ...control, walks: 0 });
    });

    it(`P2: a refinement's walk, batch ${batch ?? "none"}`, SLOW, async () => {
      const { repo } = await seeded();
      writeFileSync(join(repo.main, SRC), `${BOTH}// other bytes\n`);
      installGraph(repo.main, true);
      const b = await startSide(repo, repo.main);
      // An edit back to the seeded bytes: the refinement walks, and the walk reads `ext` alone.
      writeFileSync(join(repo.main, SRC), BOTH);
      b.arm(raceOf(batch));
      await b.apply();
      await b.close();
      const { side, ...next } = await seen(repo, repo.main);
      drop(side, LIST_PACKAGES_TABLE);
      const { side: _, ...control } = await seen(repo, repo.main);
      expect(control.walks).toBe(1);
      // The `after` re-walk queued `T` as an edit, whose run stored a real pass at the new key.
      if (batch === undefined) expect(control.current).toBe(false);
      expect(next).toEqual(batch === undefined ? control : { ...control, walks: 0 });
    });

    it(`P3: \`run --all\`'s retry walk, batch ${batch ?? "none"}`, SLOW, async () => {
      const { repo } = await seeded();
      installGraph(repo.main, true);
      // The start's walk fails: `T` blocked, the ledger broken. `run --all` retries it.
      const b = await startSide(repo, repo.main, { throwFirst: true });
      b.arm(raceOf(batch));
      await b.side.scheduler.requestFullSuite();
      await b.side.quiet();
      await b.close();
      const { side, ...next } = await seen(repo, repo.main);
      drop(side, LIST_PACKAGES_TABLE);
      const { side: _, ...control } = await seen(repo, repo.main);
      expect(control.walks).toBe(1);
      if (batch === undefined) expect(control.current).toBe(false);
      expect(next).toEqual(batch === undefined ? control : { ...control, walks: 0 });
    });
  }

  /*
   * P5b (rows 023-46, 011-487): with walk entries a raced walk's list is
   * stored with its walk at its key. `SRC` imports `./b`; the raced walk
   * read `./c`. The next start that runs what it misses must not run at the
   * raced walk's key, and a later edit of `src/b.ts` must read stale.
   */
  for (const walkEntries of [true, false]) {
    it(`P5b: a stored walk, walk entries ${walkEntries}`, SLOW, async () => {
      const repo = packagesRepo();
      installGraph(repo.main);
      writeFileSync(join(repo.main, "src/b.ts"), "export const b = 1;\n");
      writeFileSync(join(repo.main, "src/c.ts"), "export const c = 1;\n");
      git(repo.main, ["add", "src/b.ts", "src/c.ts"]);
      git(repo.main, ["commit", "-qm", "b c"]);
      writeFileSync(join(repo.main, SRC), 'import "./b";\n');
      const b = await startSide(repo, repo.main, {
        race: { mid: 'import "./c";\n' },
        walkEntries,
      });
      await b.close();
      const c = await startSide(repo, repo.main, { runMissing: true, walkEntries });
      const ranAt = { walks: c.walks(), key: c.key() };
      await c.close();
      writeFileSync(join(repo.main, "src/b.ts"), "export const b = 2;\n");
      const { side, ...next } = await seen(repo, repo.main, { walkEntries });
      drop(side, "test_files");
      const { side: _, ...control } = await seen(repo, repo.main, { walkEntries });
      // The start after the race walks once, and keys `SRC` as importing `./b`.
      expect(ranAt.walks).toBe(1);
      expect(control).toEqual({ walks: 1, key: control.key, current: false });
      expect(next).toEqual({ ...control, walks: next.walks });
    });
  }
});
