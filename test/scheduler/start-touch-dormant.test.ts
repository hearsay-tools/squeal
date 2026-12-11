import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { expect, it } from "vitest";
import { LIST_PACKAGES_TABLE } from "../../src/core/store/list-packages.js";
import type { Policy } from "../../src/core/types/policy.js";
import { git } from "../hash/git-repo.js";
import { type CatchUpFile, type CatchUpRepo, catchUpRepo } from "./catch-up-fixture.js";
import { SLOW } from "./cleanup.js";
import { dormantSide, fakeListing, listingOf, UNIT } from "./dormant-fixture.js";
import { groupPolicy } from "./group-lanes-fixture.js";
import { drop, EXT_ONLY, seen, startSide, touchSame } from "./start-touch-fixture.js";
import { install, installGraph, SRC, T } from "./stored-packages-fixture.js";

/*
 * Row 025-65 repair (review 025-w20 B2): a dormant start's runtime
 * reconciliation (`reconcileRuntime`) can find a path touched after the
 * lookup's first keying took a stored list naming it. Before anything is
 * settled, every file whose list names a start-touched path, runtime-selected
 * or not, leaves the index: unknown, its walk owed to the wake.
 */

const U = "test/u.test.ts";
const FILES: CatchUpFile[] = [
  { path: T, ms: 1, imports: [SRC] },
  { path: U, ms: 1, imports: ["src/u.ts"] },
];

/** A dormant start over `FILES` whose listing's environments read no packages, rested. */
async function dormantOf(repo: CatchUpRepo, runtimeFiles: Policy["runtimeFiles"]) {
  const listing = fakeListing(async () => {
    const plain = await listingOf(FILES);
    return {
      ...plain,
      environments: plain.environments.map((e) => ({
        ...e,
        packages: { imports: [], builtins: [] },
      })),
    };
  });
  const d = await dormantSide({
    repo,
    root: repo.main,
    files: FILES,
    listing: listing.call,
    policy: {
      ...groupPolicy({ checks: [UNIT] }),
      baseline: { onStart: "lookup-only" },
      runtimeFiles,
    },
  });
  await d.side.scheduler.dormantListingSettled();
  await d.side.rest();
  return d;
}

it(
  "a same-byte touch only the runtime reconciliation finds leaves the file unknown",
  SLOW,
  async () => {
    const GEN = "src/gen.ts";
    const repo = catchUpRepo(FILES);
    writeFileSync(join(repo.main, ".gitignore"), `node_modules/\n${GEN}\n`);
    writeFileSync(join(repo.main, GEN), "export const gen = 1;\n");
    writeFileSync(join(repo.main, SRC), 'import "./gen";\n');
    install(repo.main, "1.0.0");
    git(repo.main, ["add", ".gitignore", SRC]);
    git(repo.main, ["commit", "-qm", "imports ignored gen"]);
    const runtimeFiles = [{ project: "", tests: [U], paths: [GEN] }];
    const seed = await startSide(repo, repo.main, {
      files: FILES,
      runMissing: true,
      policy: { runtimeFiles },
    });
    expect(seed.current(T)).toBe(true);
    await seed.close();
    touchSame(repo.main, GEN);
    const d = await dormantOf(repo, runtimeFiles);
    expect(d.side.current(T)).toBe(false);
    expect(d.counts.get("closure") ?? 0).toBe(0);
    await d.side.scheduler.close();
  },
);

it(
  "a runtime-late touch does not expose a raced package pass (and its control)",
  SLOW,
  async () => {
    const repo = catchUpRepo(FILES);
    git(repo.main, ["rm", "-q", "--cached", SRC]);
    writeFileSync(join(repo.main, ".gitignore"), `node_modules/\n${SRC}\n`);
    writeFileSync(join(repo.main, SRC), 'import "ext";\nimport "ext2";\n');
    installGraph(repo.main);
    git(repo.main, ["add", ".gitignore"]);
    git(repo.main, ["commit", "-qm", "ignored runtime-selected source"]);
    const runtimeFiles = [{ project: "", tests: [U], paths: [SRC] }];
    const policy = { runtimeFiles };
    const first = await startSide(repo, repo.main, { files: FILES, runMissing: true, policy });
    expect(first.current(T)).toBe(true);
    const old = first.key();
    await first.close();
    installGraph(repo.main, true);
    const raced = await startSide(repo, repo.main, {
      files: FILES,
      policy,
      race: { mid: EXT_ONLY },
    });
    await raced.close();
    const d = await dormantOf(repo, runtimeFiles);
    const current = d.side.current(T);
    const key = d.side.store.testFileKeys
      .list(d.side.worktreeId)
      .find((k) => k.testFile.path === T)?.key;
    await d.side.scheduler.close();
    // The raced walk stored its list and packages under the restored bytes, at the old key.
    expect(key).not.toBe(old);
    expect(current).toBe(false);
    drop(d.side, LIST_PACKAGES_TABLE);
    const { side: _, ...control } = await seen(repo, repo.main, { files: FILES, policy });
    expect(control.key).not.toBe(old);
    expect(control.current).toBe(false);
  },
);
