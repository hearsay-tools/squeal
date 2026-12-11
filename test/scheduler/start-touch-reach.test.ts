import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import type { Hasher } from "../../src/core/hash/hasher.js";
import type { RelativePath } from "../../src/core/types/common.js";
import { git } from "../hash/git-repo.js";
import { type CatchUpFile, catchUpRepo } from "./catch-up-fixture.js";
import { SLOW } from "./cleanup.js";
import { drop, type Started, seen, startSide, touchSame } from "./start-touch-fixture.js";
import { install, packagesRepo, SRC, setImports, T } from "./stored-packages-fixture.js";

/*
 * Row 025-65: a start re-walks exactly the test files whose stored lists
 * name a path it found touched (its stat moved, its bytes did not), and
 * nothing for a touch no list names or a start with nothing touched. Then
 * the brief's three interleavings: each ends with the next start keying as
 * a start with no stored list does (the control), and none walks a file
 * twice when once is enough.
 */

const U = "test/u.test.ts";
const USRC = "src/u.ts";
const FREE = "src/free.ts";
const TWO: CatchUpFile[] = [
  { path: T, ms: 1, imports: [SRC] },
  { path: U, ms: 1, imports: [USRC] },
];

function twoFiles() {
  const repo = catchUpRepo(TWO, [FREE]);
  writeFileSync(join(repo.main, ".gitignore"), "node_modules/\n");
  install(repo.main, "1.0.0");
  setImports(repo.main, "ext");
  git(repo.main, ["add", ".gitignore", SRC]);
  git(repo.main, ["commit", "-qm", "imports ext"]);
  return repo;
}

describe("a start walks the files whose lists name a path it found touched (row 025-65)", () => {
  it(
    "walks exactly that file, none for an unnamed touch, none with nothing touched",
    SLOW,
    async () => {
      const repo = twoFiles();
      const walksOf = async (runMissing = false) => {
        const s = await startSide(repo, repo.main, { files: TWO, runMissing });
        await s.close();
        return s.walked().sort();
      };
      // The first start runs both files, so every later start's lookup hits.
      expect(await walksOf(true)).toEqual([T, U].sort());
      // A no-change restart: every list and package record proves itself.
      expect(await walksOf()).toEqual([]);
      touchSame(repo.main, SRC);
      expect(await walksOf()).toEqual([T]);
      // The walk ended the touch: the next start trusts the lists again.
      expect(await walksOf()).toEqual([]);
      touchSame(repo.main, FREE);
      expect(await walksOf()).toEqual([]);
      touchSame(repo.main, USRC);
      touchSame(repo.main, SRC);
      expect(await walksOf()).toEqual([T, U].sort());
    },
  );
});

/*
 * A path the runtime reconciliation reconciles (`reconcileRuntime`: a cached
 * path git ignores that a `runtimeFiles` rule names) is reconciled after the
 * first keying, so a stored list naming it is walked before the lookup
 * (`walkTouchedLate`). `T`'s walk lists the ignored `src/gen.ts`; a rule
 * names it for `U`, so `T` is no runtime-selected file.
 */
it("walks a stored list naming a path the runtime reconciliation found touched", SLOW, async () => {
  const GEN = "src/gen.ts";
  const repo = twoFiles();
  writeFileSync(join(repo.main, ".gitignore"), `node_modules/\n${GEN}\n`);
  writeFileSync(join(repo.main, GEN), "export const gen = 1;\n");
  writeFileSync(join(repo.main, SRC), 'import "./gen";\n');
  git(repo.main, ["commit", "-qam", "imports a generated file"]);
  const policy = { runtimeFiles: [{ project: "", tests: [U], paths: [GEN] }] };
  const walksOf = async (runMissing = false) => {
    const s = await startSide(repo, repo.main, { files: TWO, runMissing, policy });
    await s.close();
    return s.walked().filter((path) => path === T);
  };
  expect(await walksOf(true)).toEqual([T]);
  expect(await walksOf()).toEqual([]);
  touchSame(repo.main, GEN);
  expect(await walksOf()).toEqual([T]);
  expect(await walksOf()).toEqual([]);
});

/** `SRC` imports `ext`; one start walked and ran it; then `SRC` is touched while no daemon runs. */
async function touchedWhileDown() {
  const repo = packagesRepo();
  const a = await startSide(repo, repo.main, { runMissing: true });
  expect(a.walks()).toBe(1);
  await a.close();
  touchSame(repo.main, SRC);
  return repo;
}

/** The next start and the control (no stored list), each with every check failing. */
async function nextAndControl(repo: ReturnType<typeof packagesRepo>) {
  const { side, ...next } = await seen(repo, repo.main);
  drop(side, "test_files");
  const { side: _, ...control } = await seen(repo, repo.main);
  expect(control.walks).toBe(1);
  return { next, control };
}

describe("row 025-65 interleavings", () => {
  for (const batch of [true, false]) {
    it(
      `(1) touched while down and again during the start's walk, batch ${batch}`,
      SLOW,
      async () => {
        const repo = await touchedWhileDown();
        let again = true;
        const b = await startSide(repo, repo.main, {
          after: (path, s) => {
            if (!again || path !== T) return;
            again = false;
            touchSame(repo.main, SRC);
            if (batch) void s.fire(SRC);
          },
        });
        // The second touch may hide other bytes from the walk: its batch walks again; else the next start.
        expect(b.walks()).toBe(batch ? 2 : 1);
        await b.close();
        const { next, control } = await nextAndControl(repo);
        expect(next).toEqual({ ...control, walks: batch ? 0 : 1 });
      },
    );
  }

  it(
    "(2) a batch naming the touched path arrives during the start's reconciliation",
    SLOW,
    async () => {
      const repo = await touchedWhileDown();
      let fired: Promise<void> | null = null;
      const during = (base: Hasher, side: () => Started | undefined): Hasher => ({
        ...base,
        hash: async (path: RelativePath) => {
          const s = side();
          if (path === SRC && fired === null && s !== undefined) fired = s.fire(SRC);
          return base.hash(path);
        },
      });
      const b = await startSide(repo, repo.main, { hasher: during });
      expect(fired).not.toBeNull();
      // The batch waits for the start's lock and finds the stat the start recorded: one walk.
      expect(b.walks()).toBe(1);
      await b.close();
      const { next, control } = await nextAndControl(repo);
      expect(next).toEqual({ ...control, walks: 0 });
    },
  );

  const EDITED = 'import "ext";\nimport "ext2";\n';
  for (const when of ["before", "after"] as const) {
    for (const batch of [true, false]) {
      it(
        `(3) edited for real ${when} the start's walk reads it, batch ${batch}`,
        SLOW,
        async () => {
          const repo = await touchedWhileDown();
          let edit = true;
          const real = (path: string, s: Started) => {
            if (!edit || path !== T) return;
            edit = false;
            writeFileSync(join(repo.main, SRC), EDITED);
            if (batch) void s.fire(SRC);
          };
          const b = await startSide(
            repo,
            repo.main,
            when === "before" ? { during: real } : { after: real },
          );
          // The edit's batch walks again; with none, the next start finds the edit.
          expect(b.walks()).toBe(batch ? 2 : 1);
          await b.close();
          const { next, control } = await nextAndControl(repo);
          expect(next.key).toBe(control.key);
          expect(next.current).toBe(control.current);
        },
      );
    }
  }
});
