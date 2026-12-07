import { execFileSync } from "node:child_process";
import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { describe, expect, it } from "vitest";
import { publishExport } from "../../src/core/ci/publish.js";
import { KEY_FORMAT_VERSION } from "../../src/core/keys/key-format.js";
import { askRetry } from "../../src/core/retry/records.js";
import { readStatus } from "../../src/core/status/snapshot.js";
import { listImports } from "../../src/core/store/imports.js";
import { storePaths } from "../../src/core/store/paths.js";
import { exportResults } from "../../src/core/store/transfer.js";
import { encodeBundle } from "../../src/core/store/transfer-bundle.js";
import type { WorktreeId } from "../../src/core/types/common.js";
import type { StatusSnapshot } from "../../src/core/types/status.js";
import { git } from "../hash/git-repo.js";
import { CODE_OFF } from "../helpers/policy.js";
import { currentPasses, type DormantWorld, dormantWorld } from "./dormant-daemon-fixture.js";
import { type FixtureRepo, SLOW, waitFor, withStore } from "./helpers.js";

/*
 * Spec 026 D29.1 (row 026-68): the shared CI reader's first pass waits for
 * the dormant listing, so the worktree's environments are recorded before
 * its first import, which keys CI's results into it at once: one import,
 * no second. The worktree is a second one of the CI clone, whose closures
 * the store holds and whose results were removed, so only the import gives
 * them. (A fresh clone holds no closures: its listing keys nothing, and
 * the import's results wait for the first wake.) Review 0.1.679 N1 (D14.5 as amended, row 026-61): the reader's
 * import callback in a real daemon wakes nothing while the remote is
 * dormant, and with a retry request queued in the store it wakes it.
 */

const CONFIG = { ...CODE_OFF, shared: { ref: "refs/squeal" } };
const CREATE = /^\/v1\/instances$/;

interface Published {
  readonly world: DormantWorld;
  /** A second worktree of the clone, at the exported commit. */
  readonly dev: FixtureRepo;
  /** A docs commit on `origin`'s main with CI's export of it: a new start point, nothing to wake. */
  docsCommit(): Promise<void>;
}

/** CI: the fixture's suite run and its export published on a bare `origin`, then a fresh clone. */
async function published(): Promise<Published> {
  const world = await dormantWorld({ "squeal.config.json": JSON.stringify(CONFIG) });
  const { repo } = world;
  const remote = join(dirname(repo.root), "origin.git");
  execFileSync("git", ["init", "-q", "--bare", "-b", "main", remote]);
  git(repo.root, ["remote", "add", "origin", remote]);
  git(repo.root, ["push", "-q", "origin", "main"]);
  const head = () => git(repo.root, ["rev-parse", "HEAD"]).trim();
  const { bundle } = withStore(repo, (store) =>
    exportResults(store, repo.worktreeId as WorktreeId, {
      squealVersion: "0.0.0-test",
      keyFormat: KEY_FORMAT_VERSION,
      commit: head(),
      dirty: false,
      createdAt: 1_762_000_000_000,
      source: { kind: "local" },
    }),
  );
  const publish = async () => {
    const done = await publishExport({
      root: repo.root,
      bytes: encodeBundle({ ...bundle, header: { ...bundle.header, commit: head() } }),
      keep: 100,
      remote: "origin",
      prefix: "refs/squeal",
    });
    expect(done).not.toHaveProperty("refused");
  };
  await publish();
  const db = new DatabaseSync(storePaths(repo.commonDir).database);
  try {
    db.exec("DELETE FROM results");
  } finally {
    db.close();
  }
  const dev = world.worktree("dev");
  return {
    world,
    dev,
    docsCommit: async () => {
      mkdirSync(join(repo.root, "docs"), { recursive: true });
      writeFileSync(join(repo.root, "docs/foo.md"), "# Foo\n");
      git(repo.root, ["add", "-A"]);
      git(repo.root, ["commit", "-qm", "docs"]);
      git(repo.root, ["push", "-q", "origin", "main"]);
      await publish();
    },
  };
}

function importsOf(root: string): StatusSnapshot["imports"] {
  const status = readStatus(root, { imports: "all" });
  return "imports" in status ? status.imports : undefined;
}

const imports = (repo: FixtureRepo) => withStore(repo, (store) => listImports(store));

describe("a dormant worktree's CI import (row 026-68)", SLOW, () => {
  it("imports once after the listing, keyed into the worktree at once, and wakes nothing", async () => {
    const { world, dev, docsCommit } = await published();
    world.lane({ environmentMode: "match-local" });
    const d = await world.start(dev);
    await d.daemon.ready;
    const why = () => `${d.logs.join("\n")}\n${JSON.stringify(importsOf(dev.root))}`;
    await waitFor(() => imports(dev).length > 0, 60_000, "the CI import").catch((error: Error) => {
      throw new Error(`${error.message}\n${why()}`);
    });
    await waitFor(() => currentPasses(dev) > 0, 30_000, "the imported results").catch(
      (error: Error) => {
        throw new Error(`${error.message}\n${why()}`);
      },
    );
    const listed = d.logs.findIndex((line) => /^dormant listing: \d+ test files/.test(line));
    const imported = d.logs.findIndex((line) => line.startsWith("CI results: imported"));
    expect(listed, why()).toBeGreaterThanOrEqual(0);
    expect(imported, "the first import follows the listing").toBeGreaterThan(listed);
    const current = currentPasses(dev);
    expect(importsOf(dev.root), why()).toMatchObject([{ currentFiles: current }]);
    await new Promise((resolve) => setTimeout(resolve, 2_000));
    expect(imports(dev), "no second import").toHaveLength(1);
    expect(currentPasses(dev)).toBe(current);

    // N1: the reader's callback woke nothing.
    expect(world.api.calls, "the import wakes nothing").toEqual([]);
    expect(readStatus(dev.root)).toMatchObject({ remoteState: "dormant" });

    // A retry request queued in the store for a listed file: the next import's callback wakes.
    withStore(dev, (store) => {
      const row = store.testFileKeys.list(dev.worktreeId as WorktreeId).find((r) => r.key !== null);
      if (row?.key === null || row === undefined) throw new Error("no keyed file");
      askRetry(store, {
        testFile: row.testFile,
        key: row.key,
        session: "s",
        reason: "environment",
        at: Date.now(),
        worktreeId: dev.worktreeId as WorktreeId,
      });
    });
    await docsCommit();
    git(dev.root, ["merge", "-q", "--ff-only", "main"]);
    await waitFor(() => imports(dev).length === 2, 60_000, "the docs commit's import").catch(
      (error: Error) => {
        throw new Error(`${error.message}\n${why()}`);
      },
    );
    await waitFor(
      () => world.api.calls.some((c) => c.method === "POST" && CREATE.test(c.path)),
      30_000,
      "the queued retry's wake",
    );
  });
});
