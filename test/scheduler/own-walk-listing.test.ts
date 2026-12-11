import { mkdirSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { OWN_WALKS_TABLE } from "../../src/core/store/list-walks.js";
import { connectionOf } from "../../src/core/store/store.js";
import type { Policy } from "../../src/core/types/policy.js";
import { git } from "../hash/git-repo.js";
import { RUN_MISSING } from "../helpers/baseline.js";
import { writeInstall } from "../keys/install.js";
import {
  type CatchUpFile,
  type CatchUpRepo,
  catchUpRepo,
  catchUpSide,
} from "./catch-up-fixture.js";
import { SLOW } from "./cleanup.js";

/*
 * Row 025-58 (spec 025 D21): a test file whose list names a directory
 * (`data/`, a listing path) and a resolution candidate absent here
 * (`src/gone.ts`), with no writing walk stored: row 011-487's rule leaves it
 * unproven at every start, as the 13 files of `research/restart-profile-after.md`
 * were. Before this row its own walk was never recorded, since the stat
 * cache lists no directory; now the second unchanged start walks it no more.
 * Real store, keying and scheduler; a runner whose walk returns that list.
 */

const T = "test/a.test.ts";
const GONE = "src/gone.ts";
const DIR = "data";
const FILES: CatchUpFile[] = [{ path: T, ms: 1, imports: [] }];
const LOOKUP_ONLY: Partial<Policy> = { baseline: { onStart: "lookup-only" } };

interface Started {
  /** The walks the start asked the runner for. */
  readonly walks: number;
  /** This repository's own-walk records after the start. */
  readonly records: number;
}

/** A start of `root` to its quiet point, then its close; `during` runs inside each walk. */
async function start(
  repo: CatchUpRepo,
  root: string,
  policy: Partial<Policy>,
  during?: () => void,
): Promise<Started> {
  let walks = 0;
  const side = catchUpSide(repo, root, {
    files: FILES,
    hostSlots: 1,
    policy,
    wrapRunner: (runner) => {
      runner.closure = async (testFile) => {
        walks++;
        during?.();
        return { testFile, paths: [T, GONE, `${DIR}/`] };
      };
      return runner;
    },
  });
  await side.scheduler.start();
  await side.quiet();
  await side.scheduler.close();
  side.stopBeat();
  const conn = connectionOf(side.store);
  const table = conn.get("SELECT 1 AS found FROM sqlite_master WHERE name = ?", OWN_WALKS_TABLE);
  const records = table === null ? 0 : conn.all(`SELECT 1 FROM ${OWN_WALKS_TABLE}`).length;
  return { walks, records };
}

/** A repository whose `data/` holds two committed names, run once, then one start that records. */
async function recorded() {
  const repo = catchUpRepo(FILES, [`${DIR}/one.txt`, `${DIR}/two.txt`]);
  expect((await start(repo, repo.main, RUN_MISSING)).walks, "no stored list").toBe(1);
  const second = await start(repo, repo.main, LOOKUP_ONLY);
  expect(second.walks, "unproven by row 011-487's rule: walked, the list unchanged").toBe(1);
  expect(second.records, "the walk is recorded: the list has a view").toBe(1);
  return repo;
}

const at = (root: string, name: string) => join(root, DIR, name);

describe("a list naming a directory the stat cache has not listed (row 025-58)", SLOW, () => {
  it("is proven at the second no-change start, and after", async () => {
    const repo = await recorded();
    for (const round of [3, 4]) {
      expect((await start(repo, repo.main, LOOKUP_ONLY)).walks, `start ${round}`).toBe(0);
    }
  });

  it("an entry added or removed forces a walk, even where a result at the key it returns to stands", async () => {
    const repo = await recorded();
    writeFileSync(at(repo.main, "three.txt"), "x\n");
    // Run with three names: a pass now stands at both keys, and the walk is recorded at three names.
    expect((await start(repo, repo.main, RUN_MISSING)).walks, "added").toBe(1);
    expect((await start(repo, repo.main, LOOKUP_ONLY)).walks, "recorded at three").toBe(0);
    rmSync(at(repo.main, "three.txt"));
    expect((await start(repo, repo.main, LOOKUP_ONLY)).walks, "removed: two names' key hits").toBe(
      1,
    );
    expect((await start(repo, repo.main, LOOKUP_ONLY)).walks, "recorded at two again").toBe(0);
    writeFileSync(at(repo.main, "three.txt"), "x\n");
    expect((await start(repo, repo.main, LOOKUP_ONLY)).walks, "added back: three's key hits").toBe(
      1,
    );
  });

  it("the directory deleted, or a file at its path, forces a walk", async () => {
    const repo = await recorded();
    rmSync(join(repo.main, DIR), { recursive: true });
    // Run here, so the next start's lookup hits at the new key: a miss is walked by its recheck.
    expect((await start(repo, repo.main, RUN_MISSING)).walks, "deleted").toBe(1);
    expect((await start(repo, repo.main, LOOKUP_ONLY)).walks, "recorded absent").toBe(0);
    writeFileSync(join(repo.main, DIR), "a file\n");
    // A file where the directory was lists as absent, for the key and the view alike.
    expect((await start(repo, repo.main, LOOKUP_ONLY)).walks, "a file there").toBe(0);
  });

  it("an entry added while the recording walk runs records nothing; the next start walks", async () => {
    const repo = catchUpRepo(FILES, [`${DIR}/one.txt`, `${DIR}/two.txt`]);
    await start(repo, repo.main, RUN_MISSING);
    let once = true;
    const during = await start(repo, repo.main, LOOKUP_ONLY, () => {
      if (once) writeFileSync(at(repo.main, "three.txt"), "x\n");
      once = false;
    });
    expect(during.walks).toBeGreaterThan(0);
    expect(during.records, "the view moved during the walk").toBe(0);
    expect((await start(repo, repo.main, LOOKUP_ONLY)).walks).toBe(1);
  });

  it("another worktree's write, its directory holding other names, is walked here", async () => {
    const repo = await recorded();
    mkdirSync(join(repo.other, DIR), { recursive: true });
    writeFileSync(at(repo.other, "other.txt"), "x\n");
    expect((await start(repo, repo.other, RUN_MISSING)).walks, "the other worktree").toBe(1);
    expect((await start(repo, repo.main, LOOKUP_ONLY)).walks, "its write of the row").toBe(1);
    expect((await start(repo, repo.main, LOOKUP_ONLY)).walks, "this worktree's own again").toBe(0);
  });

  it("another branch's commit of a name, checked out here, is walked", async () => {
    const repo = await recorded();
    git(repo.other, ["checkout", "-qb", "b"]);
    writeFileSync(at(repo.other, "branch.txt"), "x\n");
    git(repo.other, ["add", "-A"]);
    git(repo.other, ["commit", "-qm", "b: a name in data"]);
    expect((await start(repo, repo.other, RUN_MISSING)).walks).toBe(1);
    git(repo.main, ["merge", "-q", "--ff-only", "b"]);
    expect((await start(repo, repo.main, LOOKUP_ONLY)).walks, "the branch's name here").toBe(1);
  });

  it("a package change forces a walk (review 0.1.785 B1)", async () => {
    const repo = catchUpRepo(FILES, [`${DIR}/one.txt`, `${DIR}/two.txt`]);
    writeInstall(repo.main, { "node_modules/ext": { version: "1.0.0" } });
    await start(repo, repo.main, RUN_MISSING);
    expect((await start(repo, repo.main, LOOKUP_ONLY)).records).toBe(1);
    expect((await start(repo, repo.main, LOOKUP_ONLY)).walks, "unchanged").toBe(0);
    writeInstall(repo.main, { "node_modules/ext": { version: "2.0.0" } });
    expect((await start(repo, repo.main, LOOKUP_ONLY)).walks, "another install").toBe(1);
  });
});
