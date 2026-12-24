import { mkdirSync, realpathSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { onTestFinished, vi } from "vitest";
import { requestDaemon } from "../../src/core/daemon/client.js";
import { type RunningDaemon, startDaemon } from "../../src/core/daemon/daemon.js";
import { remoteStackOf } from "../../src/core/daemon/dormant-listing-wiring.js";
import { socketPathFor } from "../../src/core/daemon/paths.js";
import { worktreeIdFor } from "../../src/core/fs/git-layout.js";
import { coreEnvironmentInputs } from "../../src/core/keys/environment.js";
import {
  recordVerifiedMachine,
  verifiedPool,
} from "../../src/core/runner-host/remote/machine-record.js";
import { isLocalPool } from "../../src/core/runner-host/remote/pools.js";
import type { MachineCore } from "../../src/core/runner-host/remote/remote-key.js";
import { remoteSettingsPath } from "../../src/core/runner-host/remote/settings.js";
import type { WorktreeId } from "../../src/core/types/common.js";
import type { KnownState } from "../../src/core/types/state.js";
import { git } from "../hash/git-repo.js";
import { SOURCE_LAUNCH } from "../runner-host/process-helpers.js";
import {
  fakeSshAt,
  type MockApi,
  mockAgent37Api,
} from "../runner-host/remote/providers/agent37-api-mock.js";
import { createFixtureRepo, type FixtureRepo, waitFor, withStore } from "./helpers.js";

/*
 * Spec 026 D27, D28, D29.1 (row 026-68): a real daemon, in this process,
 * whose remote is an `agent37` lane over the mock API (row 026-15) and a
 * fake `ssh`, so a wake would show as an API call and reach no network.
 * The main worktree stores every result with no remote; each other
 * worktree of the clone starts with the lane and lists on this machine.
 * HOME, the user's config and state are the fixture's own. The listing has
 * no deadline here (`dormant-listing-clock.ts`).
 */

vi.mock("../../src/core/daemon/dormant-listing.js", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../../src/core/daemon/dormant-listing.js")>();
  const { withoutDeadline } = await import("./dormant-listing-clock.js");
  const clock = withoutDeadline(actual.DORMANT_LISTING_BOUNDS.deadlineMs);
  return {
    ...actual,
    createDormantListing: (options: Parameters<typeof actual.createDormantListing>[0]) =>
      actual.createDormantListing({ clock, ...options }),
  };
});

/** The test files of the scheduler fixture (`createFixtureRepo`). */
export const FILES = 5;

/**
 * The one fixture file a listing leaves `unknown`: it imports a git-ignored
 * generated file, so no closure the store holds keys it here (D28.3).
 */
export const GENERATED = "test/gen.test.ts";

/** The files a listing adopts a stored result for. */
export const ADOPTED = FILES - 1;

export interface Started {
  readonly daemon: RunningDaemon;
  readonly logs: string[];
  stop(): Promise<void>;
}

export interface DormantWorld {
  /** The main worktree: its daemon stored a result for every test file. */
  readonly repo: FixtureRepo;
  readonly api: MockApi;
  /** The `ssh` argument lists run so far. */
  readonly ssh: () => string[][];
  /**
   * Writes `remote.json` with the agent37 lane plus `more` under the
   * repository's root, or `at`'s (another clone's); `null` names none.
   */
  lane(more: Record<string, unknown> | null, at?: FixtureRepo): void;
  /** A new worktree of the clone on a branch of its own, at the main commit. */
  worktree(name: string): FixtureRepo;
  /** A daemon of `repo`, with runner hosts from the sources, stopped when the test finishes. */
  start(repo: FixtureRepo): Promise<Started>;
  /** Records `machine` as the lane's last verified machine (D26), as a connect under remote-key does. */
  record(machine: MachineCore): void;
}

/** The fixture with `files` committed; its main worktree's results stored unless `seed` is false. */
export async function dormantWorld(
  files: Record<string, string> = {},
  seed = true,
): Promise<DormantWorld> {
  const repo = createFixtureRepo({ files });
  onTestFinished(repo.cleanup);
  const api = await mockAgent37Api();
  onTestFinished(() => api.close());
  const fake = fakeSshAt(join(repo.runtimeDir, "fake-remote"));
  Object.assign(repo.env, {
    HOME: join(repo.runtimeDir, "home"),
    PATH: `${fake.bin}:${repo.env.PATH ?? ""}`,
    AGENT37_API_KEY: "sk_part5_daemon_7e21",
  });
  for (const name of ["https_proxy", "http_proxy", "HTTPS_PROXY", "HTTP_PROXY"]) {
    delete repo.env[name];
  }
  mkdirSync(repo.env.HOME as string, { recursive: true });
  const lane = (more: Record<string, unknown> | null, at: FixtureRepo = repo) => {
    const path = remoteSettingsPath(repo.env);
    mkdirSync(dirname(path), { recursive: true });
    const entry = {
      provider: "agent37",
      providerConfig: { apiBaseUrl: api.url, node: process.execPath, bootstrap: "tree-sync" },
      lanes: "all",
      runners: "all",
      whenLost: "not-run",
      ...more,
    };
    writeFileSync(
      path,
      JSON.stringify({ repositories: more === null ? {} : { [at.root]: entry } }),
    );
  };
  const world: DormantWorld = {
    repo,
    api,
    ssh: fake.argv,
    lane,
    worktree: (name) => worktreeOf(repo, name),
    start: (at) => started(at),
    record: (machine) =>
      withStore(repo, (store) => {
        const found = remoteStackOf(repo.root, repo.commonDir, repo.env);
        const pool = found?.stack.pools[0];
        if (found === null || pool === undefined || isLocalPool(pool)) throw new Error("no lane");
        recordVerifiedMachine(store, verifiedPool(found.key, pool), machine, Date.now());
      }),
  };
  if (seed) await seeded(world);
  return world;
}

/** The main worktree's daemon, with no remote, runs every file and stops. */
async function seeded(world: DormantWorld): Promise<void> {
  world.lane(null);
  const main = await world.start(world.repo);
  await main.daemon.ready;
  await requestDaemon(world.repo.socketPath, { type: "run-all" }, 10_000);
  await waitFor(() => currentPasses(world.repo) === FILES, 120_000, "the main worktree's results");
  await main.stop();
}

async function started(repo: FixtureRepo): Promise<Started> {
  const logs: string[] = [];
  const daemon = await startDaemon({
    root: repo.root,
    env: repo.env,
    runnerHost: SOURCE_LAUNCH,
    log: (line) => logs.push(line),
  });
  if ("reason" in daemon) throw new Error(daemon.message);
  let stopped = false;
  const stop = async () => {
    if (stopped) return;
    stopped = true;
    await daemon.stop("stop-requested");
  };
  onTestFinished(stop);
  return { daemon, logs, stop };
}

/** `git worktree add` of `repo` beside it, sharing its store, runtime dir and env. */
function worktreeOf(repo: FixtureRepo, name: string): FixtureRepo {
  const path = join(dirname(repo.root), name);
  git(repo.root, ["worktree", "add", "-q", "-b", name, path]);
  const root = realpathSync(path);
  const worktreeId = worktreeIdFor(root);
  return {
    root,
    commonDir: repo.commonDir,
    worktreeId,
    runtimeDir: repo.runtimeDir,
    socketPath: socketPathFor(worktreeId, { XDG_RUNTIME_DIR: repo.runtimeDir }),
    env: repo.env,
    cleanup: () => {},
  };
}

/** The test checks of `repo`'s worktree, as the store holds them. */
export function testStates(repo: FixtureRepo): KnownState[] {
  return withStore(repo, (store) =>
    store.knownStates.list(repo.worktreeId as WorktreeId).filter((k) => k.check.kind === "test"),
  );
}

/** This machine, as a connect under remote-key would record it when the remote equals it. */
export const THIS_MACHINE: MachineCore = machineOf(
  coreEnvironmentInputs({ squealVersion: "", installedDependencies: "", allowlist: [] }),
);

/** How many test files of `repo`'s worktree pass with a current result. */
export function currentPasses(repo: FixtureRepo): number {
  const files = new Set(
    testStates(repo)
      .filter((k) => k.validity === "current" && k.outcome === "pass")
      .flatMap((k) => (k.check.kind === "test" ? [k.check.testPath] : [])),
  );
  return files.size;
}

function machineOf({ nodeVersion, platform, arch }: MachineCore): MachineCore {
  return { nodeVersion, platform, arch };
}
