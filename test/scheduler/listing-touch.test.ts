import { rmSync, utimesSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { LISTING_VIEWS_TABLE } from "../../src/core/store/listing-views.js";
import { RUN_MISSING } from "../helpers/baseline.js";
import { aged } from "./aged-dirs.js";
import { type CatchUpFile, type CatchUpRepo, catchUpRepo } from "./catch-up-fixture.js";
import { SLOW } from "./cleanup.js";
import { type Started, type StartOptions, startListing } from "./listing-touch-fixture.js";

/*
 * Row 025-58, rebuilt on row 025-65's rule: a stored record whose list
 * names a directory listing depends on every entry of that directory and on
 * the directory itself. Three test files: `A` lists `data/` and an absent
 * resolution candidate (so only its own walk proves it, row 025-49), `C`
 * lists `data/` alone (row 011-487's rule proves it), `B` names no listing.
 * Real store, keying and scheduler; the daemon is down between starts.
 */

const A = "test/a.test.ts";
const B = "test/b.test.ts";
const C = "test/c.test.ts";
const SRC_B = "src/b.ts";
const FILES: CatchUpFile[] = [
  { path: A, ms: 1, imports: [] },
  { path: B, ms: 1, imports: [SRC_B] },
  { path: C, ms: 1, imports: [] },
];
const LISTS: Record<string, string[]> = {
  [A]: [A, "src/gone.ts", "data/"],
  [B]: [B, SRC_B],
  [C]: [C, "data/"],
};

const start = (
  repo: CatchUpRepo,
  root: string,
  opts: Omit<StartOptions, "files" | "lists"> = {},
): Promise<Started> => startListing(repo, root, { files: FILES, lists: LISTS, ...opts });

/** A repository whose stored lists are written, `data/` read, and a third start that walks none. */
async function steady(): Promise<CatchUpRepo> {
  const repo = catchUpRepo(FILES, [SRC_B, "data/one.txt", "data/two.txt"]);
  aged(repo.main);
  expect((await start(repo, repo.main, { policy: RUN_MISSING })).walked).toEqual([A, B, C]);
  expect((await start(repo, repo.main)).walked, "A's own walk is recorded").toEqual([A]);
  const third = await start(repo, repo.main);
  expect(third.walked, "the 13-file case: proven, every list").toEqual([]);
  for (const path of [A, B, C]) expect(third.current(path), path).toBe(true);
  return repo;
}

const past = () => new Date(Date.now() - 30_000);

describe("a listed directory between starts (row 025-58)", SLOW, () => {
  it("a no-change restart walks none, deletes nothing and looks nothing up", async () => {
    const repo = await steady();
    const again = await start(repo, repo.main);
    expect(again.walked).toEqual([]);
    expect(
      again.sql.filter((s) => /closure_paths/.test(s)),
      "no lookup by input path",
    ).toEqual([]);
    const forgets =
      /DELETE FROM (test_files|test_file_list_package_views|test_file_list_walks|test_file_imports|test_file_own_walks)\b/;
    expect(
      again.sql.filter((s) => forgets.test(s)),
      "no record deleted (`forgetListsNaming`)",
    ).toEqual([]);
    const reads = again.sql.filter((s) => s.includes(LISTING_VIEWS_TABLE));
    expect(
      reads.filter((s) => /^\s*SELECT path/.test(s)),
      "one read of the snapshot",
    ).toHaveLength(1);
    expect(
      reads.filter((s) => /INSERT/.test(s)),
      "and no write",
    ).toEqual([]);
  });

  it("an entry created and removed while down walks exactly the lists naming the directory", async () => {
    const repo = await steady();
    writeFileSync(join(repo.main, "data/tmp.txt"), "x\n");
    rmSync(join(repo.main, "data/tmp.txt"));
    const next = await start(repo, repo.main);
    expect(next.walked, "entries equal, the identity moved: touched").toEqual([A, C]);
    for (const path of [A, B, C]) expect(next.current(path), path).toBe(true);
    aged(repo.main);
    // The age moved the identity once more; the start after it reads it settled.
    expect((await start(repo, repo.main)).walked).toEqual([A, C]);
    expect(
      (await start(repo, repo.main)).walked,
      "the walk was A's first since the deletion",
    ).toEqual([A]);
    expect((await start(repo, repo.main)).walked).toEqual([]);
  });

  it("an entry swapped for a directory and back while down does the same", async () => {
    const repo = await steady();
    rmSync(join(repo.main, "data/one.txt"));
    writeFileSync(join(repo.main, "data/tmp.txt"), "x\n");
    rmSync(join(repo.main, "data/tmp.txt"));
    writeFileSync(join(repo.main, "data/one.txt"), "// data/one.txt\n");
    expect((await start(repo, repo.main)).walked).toEqual([A, C]);
  });

  it("a touched file inside a listed directory walks exactly the lists naming the directory", async () => {
    const repo = await steady();
    // Same bytes, its stat moved; no list names the file itself, and the directory stays as it was.
    utimesSync(join(repo.main, "data/one.txt"), past(), past());
    const next = await start(repo, repo.main);
    expect(next.walked, "a touched entry is a touch on its directory").toEqual([A, C]);
    for (const path of [A, B, C]) expect(next.current(path), path).toBe(true);
  });

  it("control: a touched file no listed directory holds walks none", async () => {
    const repo = await steady();
    utimesSync(join(repo.main, SRC_B), past(), past());
    expect((await start(repo, repo.main)).walked, "B's list names it: walked").toEqual([B]);
  });

  it("the same edits with a batch applied before the stop", async () => {
    const repo = await steady();
    const live = await start(repo, repo.main, {
      live: async (_side, batch) => {
        writeFileSync(join(repo.main, "data/tmp.txt"), "x\n");
        rmSync(join(repo.main, "data/tmp.txt"));
        utimesSync(join(repo.main, "data/one.txt"), past(), past());
        await batch("data/tmp.txt", "data/one.txt");
      },
    });
    expect(live.walked).toEqual([]);
    // The running daemon refreshes no listing; the next start finds the moved identity.
    const next = await start(repo, repo.main);
    expect(next.walked).toEqual([A, C]);
    for (const path of [A, B, C]) {
      expect(next.current(path), path).toBe(true);
      expect(next.key(path), path).toBe(live.key(path));
    }
  });

  it("a second worktree walks the shared list the deletion took once, then none", async () => {
    const repo = await steady();
    aged(repo.other);
    await start(repo, repo.other);
    // The deleting start's walk of C fails: C's shared list stays deleted.
    writeFileSync(join(repo.main, "data/tmp.txt"), "x\n");
    rmSync(join(repo.main, "data/tmp.txt"));
    expect((await start(repo, repo.main, { throwOn: C })).walked).toEqual([A, C]);
    const other = await start(repo, repo.other);
    expect(
      other.walked.filter((path) => path === C),
      "once",
    ).toEqual([C]);
    expect(
      (await start(repo, repo.other)).walked.filter((path) => path === C),
      "then none",
    ).toEqual([]);
  });
});
