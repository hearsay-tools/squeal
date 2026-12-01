import { existsSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it, onTestFinished } from "vitest";
import { startDaemon } from "../../src/core/daemon/daemon.js";
import {
  readContainerSummary,
  writeContainerSummary,
} from "../../src/core/status/container-status.js";
import { isStoreOpenFailure, openStore } from "../../src/core/store/open.js";
import { git } from "../hash/git-repo.js";
import { SOURCE_LAUNCH } from "../runner-host/process-helpers.js";
import { createFixtureRepo, readNotes, SLOW, waitFor, withStore } from "./helpers.js";

/*
 * Row 011-480 (design `runner-assembly.md`): pins of what a daemon started in
 * this process shows from outside before lines 970-1271 of `Daemon.#run` move
 * into the runner assembly module (row 011-482).
 */

const GOOD_VITEST_CONFIG = `import { defineConfig } from "vitest/config";

export default defineConfig({
  test: {
    include: ["test/**/*.test.ts"],
    testTimeout: 60_000,
  },
});
`;

function markerVitestConfig(markerPath: string): string {
  return `import { writeFileSync } from "node:fs";
import { defineConfig } from "vitest/config";

writeFileSync(${JSON.stringify(markerPath)}, "loaded\\n");

export default defineConfig({
  test: {
    include: ["test/**/*.test.ts"],
    testTimeout: 60_000,
  },
});
`;
}

function seedContainerSummary(repo: ReturnType<typeof createFixtureRepo>, summary: string): void {
  const created = openStore(repo.commonDir, { create: true, busyTimeoutMs: 10_000 });
  if (isStoreOpenFailure(created)) throw new Error(`store: ${JSON.stringify(created)}`);
  created.close();
  withStore(repo, (store) => writeContainerSummary(store, repo.worktreeId, summary));
}

describe("the runner assembly at daemon start (row 011-480)", SLOW, () => {
  it("keeps a fresh daemon's Vitest closed until dependencies are installed (task 001-113)", async () => {
    // Case A: package.json declares a dependency and nothing is installed.
    const waitingRepo = createFixtureRepo({
      files: {
        "package.json": `${JSON.stringify({
          name: "squeal-fixture-await-install",
          private: true,
          type: "module",
          dependencies: { "declared-not-installed": "1.0.0" },
        })}\n`,
      },
    });
    onTestFinished(waitingRepo.cleanup);
    const waitingMarker = join(waitingRepo.runtimeDir, "vitest-loaded-a");
    writeFileSync(join(waitingRepo.root, "vitest.config.ts"), markerVitestConfig(waitingMarker));
    git(waitingRepo.root, ["add", "vitest.config.ts"]);
    git(waitingRepo.root, ["commit", "-qm", "marker config"]);

    const waitingDaemon = await startDaemon({
      root: waitingRepo.root,
      env: waitingRepo.env,
      log: () => {},
    });
    if ("reason" in waitingDaemon) throw new Error(waitingDaemon.message);
    onTestFinished(async () => {
      await waitingDaemon.stop("stop-requested");
    });
    await waitingDaemon.ready;
    expect(existsSync(waitingMarker)).toBe(false);

    // Case B, control: the fixture's own package.json declares no dependencies.
    const readyRepo = createFixtureRepo();
    onTestFinished(readyRepo.cleanup);
    const readyMarker = join(readyRepo.runtimeDir, "vitest-loaded-b");
    writeFileSync(join(readyRepo.root, "vitest.config.ts"), markerVitestConfig(readyMarker));
    git(readyRepo.root, ["add", "vitest.config.ts"]);
    git(readyRepo.root, ["commit", "-qm", "marker config"]);

    const readyDaemon = await startDaemon({
      root: readyRepo.root,
      env: readyRepo.env,
      log: () => {},
    });
    if ("reason" in readyDaemon) throw new Error(readyDaemon.message);
    onTestFinished(async () => {
      await readyDaemon.stop("stop-requested");
    });
    await readyDaemon.ready;
    expect(existsSync(readyMarker)).toBe(true);
  });

  it("notes when Vitest cannot start and when it recovers after the config changes", async () => {
    const repo = createFixtureRepo({
      files: {
        "vitest.config.ts": 'throw new Error("broken vitest config boom");\n',
      },
    });
    onTestFinished(repo.cleanup);

    const daemon = await startDaemon({
      root: repo.root,
      env: repo.env,
      log: () => {},
      timings: { checkMs: 50 },
    });
    if ("reason" in daemon) throw new Error(daemon.message);
    onTestFinished(async () => {
      await daemon.stop("stop-requested");
    });
    await daemon.ready;

    const failureNotes = readNotes(repo).filter((note) =>
      note.endsWith("; every check of this worktree is unknown until the config loads"),
    );
    expect(failureNotes).toEqual([
      "vitest could not start: broken vitest config boom; every check of this worktree is unknown until the config loads",
    ]);

    const notesBefore = readNotes(repo).length;
    writeFileSync(join(repo.root, "vitest.config.ts"), GOOD_VITEST_CONFIG);
    const afterRecovery = await waitFor(
      () => {
        const added = readNotes(repo).slice(notesBefore);
        return added.length > 0 ? added : null;
      },
      60_000,
      "Vitest recovery note",
    );
    expect(afterRecovery).toEqual(["Vitest started after the config changed"]);
  });

  it("logs the missing-bundle container route line for a source runner host", async () => {
    const repo = createFixtureRepo();
    onTestFinished(repo.cleanup);
    const lines: string[] = [];

    const daemon = await startDaemon({
      root: repo.root,
      env: repo.env,
      runnerHost: SOURCE_LAUNCH,
      log: (line) => lines.push(line),
    });
    if ("reason" in daemon) throw new Error(daemon.message);
    onTestFinished(async () => {
      await daemon.stop("stop-requested");
    });
    await daemon.ready;

    const matching = lines.filter(
      (line) =>
        line.startsWith("containers: no container route: ") &&
        line.endsWith(
          " is not inside a complete Squeal bundle (its observe/, jest/ and pytest/ runtime files are missing)",
        ),
    );
    expect(matching).toEqual([
      `containers: no container route: ${SOURCE_LAUNCH.cli} is not inside a complete Squeal bundle (its observe/, jest/ and pytest/ runtime files are missing)`,
    ]);
  });

  it("clears a stale container summary before ready without a runner host", async () => {
    const repo = createFixtureRepo();
    onTestFinished(repo.cleanup);
    seedContainerSummary(repo, "container old (ready)");

    const daemon = await startDaemon({
      root: repo.root,
      env: repo.env,
      log: () => {},
    });
    if ("reason" in daemon) throw new Error(daemon.message);
    onTestFinished(async () => {
      await daemon.stop("stop-requested");
    });
    await daemon.ready;

    const summary = withStore(repo, (store) => readContainerSummary(store, repo.worktreeId));
    expect(summary).toBeUndefined();
  });

  it("clears a stale container summary before ready with a source runner host", async () => {
    const repo = createFixtureRepo();
    onTestFinished(repo.cleanup);
    seedContainerSummary(repo, "container old (ready)");

    const daemon = await startDaemon({
      root: repo.root,
      env: repo.env,
      runnerHost: SOURCE_LAUNCH,
      log: () => {},
    });
    if ("reason" in daemon) throw new Error(daemon.message);
    onTestFinished(async () => {
      await daemon.stop("stop-requested");
    });
    await daemon.ready;

    const summary = withStore(repo, (store) => readContainerSummary(store, repo.worktreeId));
    expect(summary).toBeUndefined();
  });
});
