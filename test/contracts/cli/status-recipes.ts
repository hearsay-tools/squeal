import {
  chmodSync,
  mkdirSync,
  mkdtempSync,
  realpathSync,
  rmSync,
  utimesSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { acquireDaemonLock, type DaemonLock } from "../../../src/core/daemon/lock.js";
import {
  isLintStoreOpenFailure,
  lintStorePath,
  openLintStore,
} from "../../../src/core/lint/store/open.js";
import { spawnMarkFor, stopMarkFor } from "../../../src/core/presence/marks.js";
import { writeCheckpointProgress } from "../../../src/core/scheduler/checkpoint-progress.js";
import { publishPromotions } from "../../../src/core/scheduler/promotions-row.js";
import { META_STORE_RECOVERED } from "../../../src/core/store/open.js";
import { lockFileFor } from "../../../src/core/store/paths.js";
import type { AbsolutePath, RelativePath, RevisionNumber } from "../../../src/core/types/common.js";
import type { KnownState } from "../../../src/core/types/state.js";
import type { Store } from "../../../src/core/types/store.js";
import { codeState, fn, fnCheck, putFile } from "../../code/delivery/helpers.js";
import {
  appendRevisions,
  check,
  type FakeRepo,
  fakeRepo,
  fileCheck,
  seedStore,
  state,
} from "../../status/helpers.js";
import { keys, NOW, SLOW_POLICY, seed, states } from "../../status/slow-tier-seed.js";
import { adopt, bundle, here, imported } from "../status-sections/imports-fixture.js";
import { FAILURE_CASES } from "../status-states/failure-cases.js";
import { Scratch } from "../status-states/fixture.js";
import { idOf } from "../status-states/outstanding-cases.js";
import { WORKTREE } from "../store/fixture.js";
import { codeStore } from "./code-recipes.js";
import { deadDaemonRecipe } from "./code-stores.js";

/*
 * Row 032-08: the worktree states pathless `status --json` is compared in
 * (spec 032 D7, D10 1b). Each recipe builds its stores with today's
 * fixtures and returns the directory the command runs in.
 */

/** A directory inside no git worktree. */
export function outsideRecipe(): string {
  return realpathSync(mkdtempSync(join(tmpdir(), "squeal-outside-")));
}

/** No `store.sqlite`, and a config the loader reports a problem in. */
export function noStoreConfigRecipe(): string {
  const { repo, store } = seed({ nope: true, runner: { timeoutMs: "soon" } });
  store.close();
  rmSync(join(repo.commonDir, "squeal"), { recursive: true, force: true });
  return repo.main;
}

/** A registered worktree with a live daemon and nothing else: no revision, no key. */
export function emptyRecipe(): string {
  const repo = fakeRepo();
  const store = seedStore(repo);
  store.worktrees.upsert({
    id: repo.mainId,
    root: repo.main,
    commonDir: repo.commonDir,
    isMain: true,
    registeredAt: 1,
    daemon: {
      socketPath: "/run/squeal.sock",
      startedAt: NOW - 60_000,
      heartbeatAt: NOW - 1_000,
      heartbeatIntervalMs: 5_000,
      squealVersion: "0.0.0",
    },
  });
  store.close();
  return repo.main;
}

/** A store in which this worktree has no row. */
export function unregisteredRecipe(): string {
  const repo = fakeRepo();
  seedStore(repo).close();
  return repo.main;
}

/** `store.sqlite` at `user_version` `version`. */
export function storeVersionRecipe(version: number): () => string {
  return () => {
    const { repo, store } = seed();
    store.close();
    const db = new DatabaseSync(join(repo.commonDir, "squeal", "store.sqlite"));
    db.exec(`PRAGMA user_version = ${version}`);
    db.close();
    return repo.main;
  };
}

/**
 * The seeded store after `sql` (review wave 2d B1): a row or table that
 * makes TypeScript's read throw, so status prints `String(error)`. With
 * `inFlight`, run `r` of revision 2 is open since `NOW - 1000` first.
 */
export function damagedStoreRecipe(sql: string, { inFlight = false } = {}): () => string {
  return () => {
    const { repo, store } = seed();
    if (inFlight) {
      store.runs.start({
        id: "r",
        worktreeId: repo.mainId,
        revision: 2 as RevisionNumber,
        testFiles: [],
        checkpointId: null,
        logDir: "/tmp/r",
        startedAt: NOW - 1_000,
      });
    }
    store.close();
    const db = new DatabaseSync(join(repo.commonDir, "squeal", "store.sqlite"));
    db.exec(sql);
    db.close();
    return repo.main;
  };
}

/** Locks the parity test's process holds while both sides run; never released. */
const HELD: DaemonLock[] = [];

/** The daemon lock of the main worktree held by this process, as a running daemon holds it. */
function holdLock(commonDir: string, worktreeId: string): void {
  const lock = acquireDaemonLock(lockFileFor(commonDir as AbsolutePath, worktreeId));
  if (lock === null) throw new Error("the daemon lock is taken");
  HELD.push(lock);
}

/** A live daemon whose lock this process holds; the heartbeat as the clock reads it. */
export function heldLockRecipe(): string {
  const { repo, store } = seed();
  store.close();
  holdLock(repo.commonDir, repo.mainId);
  return repo.main;
}

/** No daemon: a stop mark and a spawn mark beside a lock nobody holds, and an exit note. */
export function deadMarksRecipe(): string {
  const { repo, store } = seed(SLOW_POLICY, { alive: false });
  store.close();
  const lockFile = lockFileFor(repo.commonDir as AbsolutePath, repo.mainId);
  const lock = acquireDaemonLock(lockFile);
  lock?.release();
  const mark = (path: string, text: string) => {
    mkdirSync(dirname(path), { recursive: true });
    writeFileSync(path, text);
    utimesSync(path, (NOW - 5_000) / 1000, (NOW - 5_000) / 1000);
  };
  mark(stopMarkFor(lockFile), JSON.stringify({ at: NOW - 30_000, by: "squeal stop" }));
  mark(spawnMarkFor(lockFile), JSON.stringify({ at: NOW - 20_000 }));
  return repo.main;
}

/** Row 032-13's failures with stack frames, inherited and unknown ones, retries and a flaky mark. */
export function failuresRecipe(): string {
  const built = FAILURE_CASES[0]?.build(new Scratch());
  if (built === undefined) throw new Error("no failures case");
  built.store.close();
  return built.repo.main;
}

/** A store a daemon recovered from corruption (spec 001 D12). */
export function recoveredRecipe(): string {
  const { repo, store } = seed();
  store.meta.set(
    META_STORE_RECOVERED,
    JSON.stringify({ at: NOW - 3_600_000, movedTo: "/x/store.sqlite.corrupt", found: "daemon" }),
  );
  store.close();
  return repo.main;
}

/**
 * The daemon's notes, one a listing failure with its not-run reason, which
 * `statusSnapshotJson` leaves out of `daemonNotes` (row 026-74).
 */
export function notesRecipe(): string {
  const { repo, store } = seed();
  store.meta.set(
    `notes.${repo.mainId}`,
    JSON.stringify([
      { at: NOW - 9_000, revision: 1, text: "daemon started", topic: "start" },
      {
        at: NOW - 8_000,
        revision: 2,
        text: "runner testFiles failed: lan-1 cannot be reached",
        notRun: { kind: "remote-unreachable", remote: "lan-1" },
      },
    ]),
  );
  store.close();
  return repo.main;
}

/** Complexity and lint on: a code store with a function over the threshold, a lint failure. */
export function codeLintRecipe(): string {
  const { repo, store } = seed({
    ...SLOW_POLICY,
    complexity: { enabled: true },
    lint: { enabled: true },
  });
  store.close();
  const id = repo.mainId;
  const code = codeStore(repo);
  putFile(code, id, "src/a.ts", [fn("hot", 25, 3)]);
  code.states.upsertMany([codeState(id, fnCheck("hot", "src/a.ts"), 25, { revision: 2 })]);
  code.close();
  const lint = openLintStore(repo.commonDir as AbsolutePath, { lint: { enabled: true } } as never);
  if (isLintStoreOpenFailure(lint)) throw new Error(JSON.stringify(lint));
  lint.states.upsertMany([
    {
      worktreeId: id,
      check: { kind: "lint", path: "src/a.ts", tool: "eslint" },
      outcome: "fail",
      judged: { key: "key-a", outcome: "fail", fingerprint: null, blob: "blob-a", revision: 2 },
      stale: false,
      reason: null,
      changedAt: 2,
    },
  ]);
  lint.close();
  return repo.main;
}

/** A config the loader reports problems in, and one with a key it does not know. */
export function configRecipe(config: object): () => string {
  return () => {
    const { repo, store } = seed(config);
    store.close();
    return repo.main;
  };
}

/** Test files no result covers, whose names sort apart by locale (`ś` and `ss`). */
export function localeRecipe(): string {
  const { repo, store } = seed();
  keys(store, repo, { "test/ś.test.ts": null, "test/ss.test.ts": null, "test/Z.test.ts": null });
  store.close();
  return repo.main;
}

/** Lint on, its store an empty file (`user_version` 0), which TypeScript migrates in place. */
export function lintOlderRecipe(): string {
  const { repo, store } = seed({ ...SLOW_POLICY, lint: { enabled: true } });
  store.close();
  const path = lintStorePath(repo.commonDir as AbsolutePath);
  mkdirSync(dirname(path), { recursive: true });
  writeFileSync(path, "");
  return repo.main;
}

/**
 * `shared.ref` set and imports with files here (row 032-14's imports
 * fixtures): with `nodeDiffers`, the newest import was recorded on another
 * Node, so TypeScript reads the project's pinned Node (`sharedOf`'s `pin`).
 * The fixtures write the contract's fixed worktree id; the rows are moved
 * to this worktree's id afterwards.
 */
export function sharedRecipe(nodeDiffers: boolean): () => string {
  return () => {
    const { repo, store } = seed({ ...SLOW_POLICY, shared: { ref: "refs/squeal" } });
    here(store);
    if (nodeDiffers) {
      imported(store, bundle({ ci: { nodeVersion: "v26.13.0" } }), "imp", 5);
      const ci = { nodeVersion: "v22.19.0", platform: "darwin" };
      imported(store, bundle({ ci, ciHash: "env-ci-2" }), "imp2", 6);
    } else {
      imported(store, bundle({ ci: { nodeVersion: "v26.13.0" } }), "imp", 5);
      imported(store, bundle({ ciHash: "env-ci-2" }), "imp2", 6);
    }
    adopt(store);
    store.close();
    rehome(join(repo.commonDir, "squeal", "store.sqlite"), WORKTREE, repo.mainId);
    return repo.main;
  };
}

/** Every `worktree_id` column's `from` set to `to`. */
function rehome(path: string, from: string, to: string): void {
  const db = new DatabaseSync(path);
  const tables = db.prepare("SELECT name FROM sqlite_schema WHERE type = 'table'").all() as {
    name: string;
  }[];
  for (const { name } of tables) {
    const columns = db.prepare(`PRAGMA table_info("${name}")`).all() as { name: string }[];
    if (columns.some((c) => c.name === "worktree_id")) {
      db.prepare(`UPDATE "${name}" SET worktree_id = ? WHERE worktree_id = ?`).run(to, from);
    }
  }
  db.close();
}

/** `HEAD` in the git dir cannot be read: TypeScript's `readGitHead` throws. */
export function unreadableHeadRecipe(): string {
  const { repo, store } = seed();
  store.close();
  chmodSync(join(repo.commonDir, "HEAD"), 0);
  return repo.main;
}

/**
 * Row 032-22 (review wave 3, the daylight-saving request): two promoted
 * files, each in a batch of its own whose estimated end is 02:30 in
 * Warsaw, once before the 2026-10-25 fall-back change (00:30 UTC, summer
 * time) and once after it (01:30 UTC, winter time). Each line names its
 * batch's end in the local zone: 02:30:00 twice in Warsaw, 00:30:00 and
 * 01:30:00 in UTC. The two never share a line: a published batch's
 * position is its own (`publishedBatches`), and the position is part of
 * the group (`groupId`).
 */
export function fallBackRecipe(): string {
  const { repo, store } = seed();
  keys(store, repo, { "src/b.test.ts": "queued", "src/c.test.ts": "queued" });
  const batch = (path: string, end: number) => ({
    files: [idOf(path)],
    until: NOW + 60_000,
    batch: { files: [idOf(path)], estimatedEnd: end },
  });
  publishPromotions(
    store,
    repo.mainId,
    [
      batch("src/b.test.ts", Date.UTC(2026, 9, 25, 0, 30)),
      batch("src/c.test.ts", Date.UTC(2026, 9, 25, 1, 30)),
    ],
    NOW - 500,
  );
  store.close();
  return repo.main;
}

/**
 * Row 032-22: the Antigravity plugin's manifest and config under a home of
 * the case's own, `HOME` for both sides; `enabled` false disables it, `null`
 * writes no config, so the manifest's `disabled` decides. `version` is the
 * manifest's (review wave-3c B2: a lone surrogate is a nonempty string).
 */
export function antigravityHome(
  enabled: boolean | null,
  manifest: Readonly<Record<string, unknown>> = { version: "0.1.0" },
): string {
  const home = realpathSync(mkdtempSync(join(tmpdir(), "squeal-home-")));
  const plugin = join(home, ".gemini", "config", "plugins", "squeal");
  mkdirSync(plugin, { recursive: true });
  writeFileSync(join(plugin, "plugin.json"), JSON.stringify(manifest));
  if (enabled !== null) {
    writeFileSync(
      join(home, ".gemini", "config", "config.json"),
      JSON.stringify({ plugins: { squeal: { enabled } } }),
    );
  }
  return home;
}

/**
 * Review wave-3c B2: two notes whose stopped commands sort differently as
 * JavaScript strings than with each lone surrogate read as U+FFFD: `\ud800z`
 * before `\ufffda`, as Node's ICU collates them.
 */
export function loneSurrogateNotesRecipe(): string {
  const { repo, store } = seed();
  const stopped = (command: string) => ({ what: "after tier", commands: [command] });
  store.meta.set(
    `notes.${repo.mainId}`,
    JSON.stringify([
      { at: NOW - 2_000, revision: 2, text: "stopped", stopped: stopped("\ud800z") },
      { at: NOW - 1_000, revision: 2, text: "stopped", stopped: stopped("\ufffda") },
    ]),
  );
  store.close();
  return repo.main;
}

/**
 * Review wave-3c B3: `deadDaemonRecipe(true)` with 6,000 untracked files whose
 * names make `git status`'s output about 1.3 MB, past `spawnSync`'s default
 * 1 MiB `maxBuffer`: git's answer is lost, so no notice is printed.
 */
export function gitOverflowRecipe(): string {
  const root = deadDaemonRecipe(true)();
  const many = join(root, "many");
  mkdirSync(many);
  for (let i = 0; i < 6_000; i++) writeFileSync(join(many, `${"x".repeat(200)}${i}`), "");
  return root;
}

/**
 * Review wave-3c B5: a checkpoint of `kind` at revision 2, 4 of 20 test files
 * done, and 8 test files without checks, 3 of them running. `owed`: its
 * daemon stopped first (`Checkpoint owed:`, task 001-219), no daemon now;
 * else a live daemon runs it (an outstanding group, and `freshText`'s
 * running files without checks, task 001-217).
 */
export function checkpointRecipe(kind: "baseline" | "run-all", owed: boolean): () => string {
  return () => {
    const { repo, store } = seed(null, { alive: !owed });
    const record = store.checkpoints.start({
      id: "cp-1",
      worktreeId: repo.mainId,
      revision: 2 as RevisionNumber,
      kind,
      testFiles: [],
      startedAt: NOW - 90_000,
    });
    writeCheckpointProgress(store, repo.mainId, {
      id: record.id,
      kind,
      revision: 2 as RevisionNumber,
      startedAt: record.startedAt,
      done: 4,
      total: 20,
      ...(owed
        ? {
            owed: {
              ids: ["cp-1"],
              remaining: [{ project: "", path: "test/f1.test.ts" as RelativePath }],
              strict: [],
            },
          }
        : {}),
    });
    store.testFileKeys.upsertMany(
      Array.from({ length: 8 }, (_, i) => ({
        worktreeId: repo.mainId,
        testFile: { project: "", path: `test/f${i}.test.ts` as RelativePath },
        key: `key-${i}`,
        revision: 2 as RevisionNumber,
        pending: i < 3 ? ("running" as const) : ("queued" as const),
      })),
    );
    store.close();
    return repo.main;
  };
}

/**
 * Review wave-3c B5: a pass, a skip, a stale and an unknown test of one test
 * file, every test file listed: `Affected checks:` names skipped, stale and
 * unknown. `fileLevel`: file-level checks too, a stale and an unknown, so each
 * count names its test files apart.
 */
export function countsRecipe(fileLevel: boolean): () => string {
  return () => {
    const { repo, store } = seed(null);
    const id = repo.mainId;
    const unknown: Partial<KnownState> = {
      outcome: "unknown",
      validity: "unknown",
      observedAt: null,
      origin: null,
    };
    store.knownStates.upsertMany([
      state(id, check("src/a.test.ts", "passes"), { observedAt: 2 }),
      state(id, check("src/a.test.ts", "todo"), { outcome: "skip" }),
      state(id, check("src/a.test.ts", "old"), { validity: "stale" }),
      state(id, check("src/a.test.ts", "never"), unknown),
      ...(fileLevel
        ? [
            state(id, fileCheck("src/a.test.ts"), { observedAt: 2 }),
            state(id, fileCheck("src/b.test.ts"), { validity: "stale" }),
            state(id, fileCheck("src/c.test.ts"), unknown),
          ]
        : []),
    ]);
    keys(store, repo, {
      "src/a.test.ts": null,
      ...(fileLevel ? { "src/b.test.ts": null, "src/c.test.ts": null } : {}),
    });
    store.close();
    return repo.main;
  };
}

/** Review wave-3c B5: three test files of a manual group, queued: `on request` (row 011-426). */
export function onRequestRecipe(): string {
  const files = ["test/browser/a.test.ts", "test/browser/b.test.ts", "test/browser/c.test.ts"];
  const { repo, store } = seed(
    { checks: [{ name: "browser", runner: "vitest", tests: ["test/browser/**"], at: "manual" }] },
    { revisions: 3 },
  );
  keys(store, repo, Object.fromEntries(files.map((path) => [path, "queued" as const])));
  states(
    store,
    repo,
    files.map(() => ({ validity: "pending" as const })),
    files,
  );
  store.close();
  return repo.main;
}

/**
 * A registered worktree with a live daemon and two revisions, no key row and
 * no policy: what `unlistedFailureRecipe` and `quietRecipe` add to.
 */
function revisedWorktree(): { repo: FakeRepo; store: Store } {
  const repo = fakeRepo();
  const store = seedStore(repo);
  store.worktrees.upsert({
    id: repo.mainId,
    root: repo.main,
    commonDir: repo.commonDir,
    isMain: true,
    registeredAt: 1,
    daemon: {
      socketPath: "/run/squeal.sock",
      startedAt: NOW - 60_000,
      heartbeatAt: NOW - 1_000,
      heartbeatIntervalMs: 5_000,
      squealVersion: "0.0.0",
    },
  });
  appendRevisions(store, repo.mainId, 2, { head: null, dirty: true });
  return { repo, store };
}

/** Review wave-3c B5: a known failure before the daemon listed the test files (no key row). */
export function unlistedFailureRecipe(): string {
  const { repo, store } = revisedWorktree();
  store.knownStates.upsertMany([
    state(repo.mainId, check("src/a.test.ts", "breaks"), {
      outcome: "fail",
      observedAt: 2,
      summary: "expected 1, received 2",
    }),
  ]);
  store.close();
  return repo.main;
}

/** Review wave-3c B5: `failuresRecipe` from its `src` directory, so `base` is `src`. */
export function failuresInSrcRecipe(): string {
  const src = join(failuresRecipe(), "src");
  mkdirSync(src, { recursive: true });
  return src;
}

/** Review wave-3c B5: one listed test file with a current pass and no note: `More:` names one part. */
export function quietRecipe(): string {
  const { repo, store } = revisedWorktree();
  store.knownStates.upsertMany([
    state(repo.mainId, check("src/a.test.ts", "passes"), { observedAt: 2 }),
  ]);
  keys(store, repo, { "src/a.test.ts": null });
  store.close();
  return repo.main;
}

/** Review wave-3c B5: no `store.sqlite`, and `config` written: the unavailable text's config lines. */
export function noStoreConfigOf(config: object): () => string {
  return () => {
    const { repo, store } = seed(config);
    store.close();
    rmSync(join(repo.commonDir, "squeal"), { recursive: true, force: true });
    return repo.main;
  };
}

/**
 * Review wave-3c-r2 B3: `deadDaemonRecipe(true)` with `new.ts` in the root,
 * for a `git` that lists it and exits 0 only on the deadline's `SIGTERM`
 * (`sigtermGitPath`).
 */
export function deadDaemonNewFileRecipe(): string {
  const root = deadDaemonRecipe(true)();
  writeFileSync(join(root, "new.ts"), "");
  return root;
}

/**
 * A `PATH` whose first `git` writes `?? new.ts`, keeps running and exits 0
 * on `SIGTERM`: `spawnSync` and the notice's collector send it at their 1 s
 * `timeout`, and `status` 0 answers with what it wrote.
 */
export function sigtermGitPath(): string {
  const dir = realpathSync(mkdtempSync(join(tmpdir(), "squeal-git-sigterm-")));
  const git = join(dir, "git");
  writeFileSync(
    git,
    "#!/bin/sh\ntrap 'exit 0' TERM\nprintf '?? new.ts\\0'\nwhile :; do sleep 0.05; done\n",
  );
  chmodSync(git, 0o755);
  return `${dir}:${process.env.PATH ?? ""}`;
}
