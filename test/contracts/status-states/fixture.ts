import { mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { worktreeIdFor } from "../../../src/core/fs/git-layout.js";
import { isStoreOpenFailure, openStore } from "../../../src/core/store/open.js";
import type { CheckId, FileCheckId, TestCheckId } from "../../../src/core/types/check.js";
import type { KnownState } from "../../../src/core/types/state.js";
import type { Store } from "../../../src/core/types/store.js";

/*
 * Row 032-13: the scratch repository and store a case is built in. The same
 * shapes as `test/status/helpers.ts` (`fakeRepo`, `seedStore`, `check`,
 * `state`) and `test/status/slow-tier-seed.ts` (`seed`), made here because
 * those import `test/unit-cleanup.ts`, which registers a Vitest hook when
 * loaded and so cannot run under `tsx`. Every write goes through the real
 * repositories of `openStore`.
 */

/** The pinned clock of every case: `NOW` of `test/status/slow-tier-seed.ts`, 2026-10-09T12:00:00Z. */
export const NOW = Date.UTC(2026, 9, 9, 12, 0, 0);
export const SLOW_A = "test/e2e/a.test.ts";
export const SLOW_B = "test/e2e/b.test.ts";
export const FAST = "src/a.test.ts";
export const SLOW_POLICY = {
  slow: { include: ["test/e2e/**/*.test.ts"] },
  inputs: { "test/e2e/**/*.test.ts": ["plugins/**"] },
};

/** A repository on disk without git: a main worktree with a `.git` directory, and linked ones. */
export interface FakeRepo {
  readonly commonDir: string;
  readonly main: string;
  readonly mainId: string;
  addWorktree(name: string): { readonly root: string; readonly id: string };
}

/** Scratch directories made by one case, removed by `dispose`. */
export class Scratch {
  readonly #dirs: string[] = [];
  readonly #stores: Store[] = [];

  dir(prefix: string): string {
    const dir = realpathSync(mkdtempSync(join(tmpdir(), prefix)));
    this.#dirs.push(dir);
    return dir;
  }

  repo(): FakeRepo {
    const main = this.dir("squeal-states-");
    const commonDir = join(main, ".git");
    mkdirSync(commonDir);
    writeFileSync(join(commonDir, "HEAD"), "ref: refs/heads/main\n");
    return {
      commonDir,
      main,
      mainId: worktreeIdFor(main),
      addWorktree: (name) => {
        const root = this.dir(`squeal-${name}-`);
        const gitdir = join(commonDir, "worktrees", name);
        mkdirSync(gitdir, { recursive: true });
        writeFileSync(join(gitdir, "commondir"), "../..\n");
        writeFileSync(join(root, ".git"), `gitdir: ${gitdir}\n`);
        return { root, id: worktreeIdFor(root) };
      },
    };
  }

  store(repo: FakeRepo): Store {
    const store = openStore(repo.commonDir, { busyTimeoutMs: 10_000 });
    if (isStoreOpenFailure(store)) throw new Error(`open failed: ${JSON.stringify(store)}`);
    this.#stores.push(store);
    return store;
  }

  dispose(): void {
    for (const store of this.#stores) {
      try {
        store.close();
      } catch {
        // Closed by the case already.
      }
    }
    for (const dir of this.#dirs.reverse()) rmSync(dir, { recursive: true, force: true });
  }
}

export function check(path: string, fullName: string): TestCheckId {
  return { kind: "test", project: "", testPath: path, fullName };
}

export function fileCheck(path: string): FileCheckId {
  return { kind: "file", project: "", testPath: path };
}

/** A known state with every optional field empty, as `test/status/helpers.ts` makes one. */
export function state(
  worktreeId: string,
  check: CheckId,
  overrides: Partial<Omit<KnownState, "worktreeId" | "check">> = {},
): KnownState {
  return {
    worktreeId,
    check,
    outcome: "pass",
    validity: "current",
    pendingPhase: null,
    observedAt: 1,
    commit: null,
    origin: { kind: "own" },
    durationMs: 5,
    location: null,
    summary: null,
    fingerprint: null,
    ...overrides,
  };
}

/** The live daemon `seed` registers: started a minute before `NOW`, its heartbeat a second old. */
export const LIVE_DAEMON = {
  socketPath: "/run/squeal.sock",
  startedAt: NOW - 60_000,
  heartbeatAt: NOW - 1_000,
  heartbeatIntervalMs: 5_000,
  squealVersion: "0.0.0",
};

/**
 * `seed` of `test/status/slow-tier-seed.ts`: the main worktree, `policy`
 * written, revisions 1 to `revisions` changing `changes`, and keys for two
 * slow files and a fast one, none pending.
 */
export function seed(
  scratch: Scratch,
  policy: object | null = SLOW_POLICY,
  { revisions = 2, changes = ["src/a.ts"], alive = true } = {},
): { readonly repo: FakeRepo; readonly store: Store } {
  const repo = scratch.repo();
  if (policy !== null) writeFileSync(join(repo.main, "squeal.config.json"), JSON.stringify(policy));
  const store = scratch.store(repo);
  store.worktrees.upsert({
    id: repo.mainId,
    root: repo.main,
    commonDir: repo.commonDir,
    isMain: true,
    registeredAt: 1,
    daemon: alive ? LIVE_DAEMON : null,
  });
  store.transaction(() => {
    for (let n = 1; n <= revisions; n++) {
      store.revisions.append({
        worktreeId: repo.mainId,
        createdAt: n,
        head: null,
        dirty: true,
        trigger: "watch",
        changes: changes.map((path) => ({ path, oldHash: null, newHash: `h${n}` })),
      });
    }
  });
  keys(store, repo.mainId, { [SLOW_A]: null, [SLOW_B]: null, [FAST]: null });
  return { repo, store };
}

export function keys(
  store: Store,
  worktreeId: string,
  pending: Record<string, "queued" | "running" | null>,
): void {
  store.testFileKeys.upsertMany(
    Object.entries(pending).map(([path, phase]) => ({
      worktreeId,
      testFile: { project: "", path },
      key: `key-${path}`,
      revision: 1,
      pending: phase,
    })),
  );
}
