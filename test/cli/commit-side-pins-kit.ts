import { idOf } from "../../src/cli/commit-daemon/worktree-id.js";
import type { AtDaemons } from "../../src/cli/status-at-daemons.js";
import type { InstallResult } from "../../src/core/checkout/install.js";
import { sideKeys } from "../../src/core/commit/at-keys-side.js";
import { appendNote } from "../../src/core/notes.js";
import { writeRemoteSummary } from "../../src/core/status/remote-status.js";
import type {
  CommitAskState,
  CommitReadResponse,
  CommitSetup,
} from "../../src/core/types/commit-ask.js";
import {
  type AbsolutePath,
  type EpochMs,
  PAYLOAD_SCHEMA_VERSION,
  type RelativePath,
  type RevisionNumber,
  type WorktreeId,
} from "../../src/core/types/common.js";
import type { CheckKey, TestFileRef } from "../../src/core/types/keys.js";
import type { NotRunReason } from "../../src/core/types/not-run.js";
import type { KnownState } from "../../src/core/types/state.js";
import { type Fixture, fixture, git, keying, link, ref, write } from "../commit/at-keys-fixture.js";
import { result } from "../store/helpers.js";
import { run, standIn, standInTree, testOf, withStore } from "./status-at-kit.js";

/*
 * Row 023-95 (spec 023, card 3): shared fixtures and stand-in commit daemon
 * builders for the W1-W24 wording pins (`commit-side-pins-status.test.ts`,
 * `commit-side-pins-proof.test.ts`).
 */

export const TEST = ref("test/a.test.ts");
export const OTHER = ref("test/b.test.ts");
export const CALLER_WT = "wt-other-worktree" as WorktreeId;
export const KEY_A: CheckKey = "pin-key-a";
export const KEY_B: CheckKey = "pin-key-b";

export const REFUSED_SUMMARY =
  "command cmd:lan-1: refused (degraded disk: 12 MB/s); background and edit runs of vitest; planning remote; environment match-local";
export const REFUSED_LISTING =
  'runner testFiles failed: remote cmd:lan-1 refused: degraded disk: 12 MB/s; not planned here (whenLost "not-run")';
/** Row 026-74: the not-run reason a daemon stores on that note (`tryRunner`). */
export const REFUSED_LISTING_NOT_RUN: NotRunReason = {
  kind: "not-planned",
  remote: "cmd:lan-1",
  state: "refused",
  why: "degraded disk: 12 MB/s",
};

export interface TwoCommitRepo {
  readonly f: Fixture;
  readonly base: string;
  readonly head: string;
}

function makeRepo(
  baseFiles: Record<string, string>,
  headFiles: Record<string, string>,
): TwoCommitRepo {
  const f = fixture({
    "squeal.config.json": "{}\n",
    "src/a.ts": "export const value = 1;\n",
    ...baseFiles,
  });
  const base = git(f.root, "rev-parse", "HEAD").trim();
  const head = f.commit({ "src/a.ts": "export const value = 2;\n", ...headFiles });
  return { f, base, head };
}

/** Two-commit repo for `status --at` where both commits hold `test/a.test.ts` and `src/a.ts` changes 1 -> 2. */
export const twoCommitRepo = (
  baseExtra: Record<string, string> = {},
  headExtra: Record<string, string> = {},
) => makeRepo({ [TEST.path]: testOf("a", 2), ...baseExtra }, headExtra);

/** Two-commit repo for `squeal proof`: `base` has the bug (1); `head` fixes it (2) and adds `test/a.test.ts`. */
export const proofRepo = (
  baseExtra: Record<string, string> = {},
  headExtra: Record<string, string> = {},
) => makeRepo(baseExtra, { [TEST.path]: testOf("a", 2), ...headExtra });

export interface CommitDaemonMock {
  readonly tree?: AbsolutePath;
  readonly commit?: AtDaemons["commit"];
  readonly commitAsk?: AtDaemons["commitAsk"];
  readonly setup?: CommitSetup;
  readonly asks?: (
    owners: readonly string[] | undefined,
    queued: Map<string, readonly TestFileRef[]>,
  ) => readonly CommitAskState[];
  readonly commitRead?: AtDaemons["commitRead"];
  readonly incomplete?: Readonly<Record<string, readonly RelativePath[]>>;
  readonly openFailed?: string;
  readonly onAsk?: (tree: AbsolutePath, files: readonly TestFileRef[]) => void;
  readonly onWait?: (root: string, files: readonly TestFileRef[]) => void;
  readonly select?: (named: readonly RelativePath[]) => readonly TestFileRef[];
  readonly refused?: readonly { readonly ref: TestFileRef; readonly reason: string }[];
  readonly ownOnly?: readonly { readonly ref: TestFileRef; readonly reason: string }[];
  readonly askPhase?: CommitAskState["phase"];
  readonly askText?: string;
  readonly find?: AtDaemons["find"];
}

/** Builds a stand-in `AtDaemons` for `status --at --run/--wait` and `proof` green daemon pins. */
export function mockDaemons(f: Fixture, opts: CommitDaemonMock = {}) {
  const tree = opts.tree ?? standInTree(f);
  const queued = new Map<string, readonly TestFileRef[]>();
  const select = opts.select;
  const base = standIn(tree, (root, files) => opts.onWait?.(root, files), {
    ...(select === undefined ? {} : { select: (ask) => select(ask.named) }),
    ...(opts.onAsk === undefined ? {} : { rows: opts.onAsk }),
    ...(opts.incomplete === undefined ? {} : { incomplete: opts.incomplete }),
  });
  const ports: AtDaemons = {
    ...base.ports,
    ...(opts.find === undefined ? {} : { find: opts.find }),
    ...(opts.commit === undefined ? {} : { commit: opts.commit }),
    async commitAsk(t, ask, deadline) {
      if (opts.commitAsk !== undefined) return opts.commitAsk(t, ask, deadline);
      const files =
        opts.select?.(ask.named) ?? ask.named.map((path): TestFileRef => ({ project: "", path }));
      queued.set(ask.owner, files);
      return base.ports.commitAsk(t, ask, deadline);
    },
    async commitRead(t, owners, deadline) {
      if (opts.commitRead !== undefined) return opts.commitRead(t, owners, deadline);
      const baseRead = await base.ports.commitRead(t, owners, deadline);
      if (typeof baseRead === "string") return baseRead;
      const asks: readonly CommitAskState[] =
        opts.asks !== undefined
          ? opts.asks(owners, queued)
          : baseRead.asks.map((a) => ({
              ...a,
              ...(opts.askPhase === undefined ? {} : { phase: opts.askPhase }),
              ...(opts.askText === undefined ? {} : { text: opts.askText }),
              ...(opts.refused === undefined ? {} : { refused: opts.refused }),
              ...(opts.ownOnly === undefined ? {} : { ownOnly: opts.ownOnly }),
            }));
      const answer: CommitReadResponse = {
        schemaVersion: PAYLOAD_SCHEMA_VERSION,
        ok: true,
        type: "commit-read",
        setup: opts.setup ?? baseRead.setup,
        asks,
        ...(opts.incomplete === undefined ? {} : { incomplete: opts.incomplete }),
        ...(opts.openFailed === undefined ? {} : { openFailed: opts.openFailed }),
      };
      return answer;
    },
  };
  return { tree, ports };
}

export const putKeyRow = (
  f: Fixture,
  tree: AbsolutePath,
  testFile: TestFileRef,
  key: CheckKey | null,
  pending: "queued" | "running" | null = null,
): void =>
  withStore(f, (s) =>
    s.testFileKeys.upsertMany([
      { worktreeId: idOf(tree), testFile, key, revision: 1 as RevisionNumber, pending },
    ]),
  );

export const putClosure = (
  f: Fixture,
  tree: AbsolutePath,
  testFile: TestFileRef,
  paths: readonly RelativePath[],
): void =>
  withStore(f, (s) =>
    s.testFiles.put({
      testFile,
      closure: {
        testFile,
        paths: [...paths],
        complete: false,
        method: "static imports plus declared inputs",
      },
      updatedAt: 1 as EpochMs,
      updatedBy: idOf(tree),
    }),
  );

export function putResult(
  f: Fixture,
  testFile: TestFileRef,
  key: CheckKey,
  opts: {
    readonly worktreeId: WorktreeId;
    readonly outcome?: "pass" | "fail";
    readonly withStage?: boolean;
    readonly runId?: string;
  },
): void {
  const outcome = opts.outcome ?? "pass";
  const errors =
    outcome === "fail"
      ? [
          {
            name: "AssertionError",
            message: "expected 1 to be 2",
            diff: "- 2\n+ 1",
            stack: null,
            location: null,
            ...(opts.withStage === false ? {} : { stage: "body" as const }),
          },
        ]
      : [];
  withStore(f, (s) =>
    s.results.putMany([
      result(
        { kind: "test", project: testFile.project, testPath: testFile.path, fullName: "value" },
        key,
        { outcome, worktreeId: opts.worktreeId, runId: opts.runId ?? "run-pin", errors },
      ),
    ]),
  );
}

export const putKnownState = (
  f: Fixture,
  tree: AbsolutePath,
  state: Omit<KnownState, "worktreeId">,
): void => withStore(f, (s) => s.knownStates.upsertMany([{ ...state, worktreeId: idOf(tree) }]));

export const putOutage = (
  f: Fixture,
  tree: AbsolutePath,
  summary: string,
  notes: readonly (readonly [topic: string, text: string, notRun?: NotRunReason])[] = [],
): void =>
  withStore(f, (store) => {
    const id = idOf(tree);
    writeRemoteSummary(store, id, summary);
    for (const [topic, text, notRun] of notes)
      appendNote(store, id, {
        at: 1 as EpochMs,
        revision: 1 as RevisionNumber,
        text,
        topic,
        ...(notRun === undefined ? {} : { notRun }),
      });
  });

export const installChanged =
  (path: RelativePath, content: string) =>
  async (tree: AbsolutePath): Promise<InstallResult> => {
    link(tree);
    write(tree, { [path]: content });
    return { ok: true, command: "link", ms: 0 };
  };

export const installFailed =
  (reason: string, log = "") =>
  async (): Promise<InstallResult> => ({ ok: false, command: "install", ms: 0, reason, log });

/** Keys the red side (`code: base, tests: head`) once and stores an assertion failure so green-after-ask pins skip running vitest. */
export async function seedRedFailure(
  f: Fixture,
  base: string,
  head: string,
  testFile: TestFileRef = TEST,
  withStage = true,
): Promise<CheckKey> {
  const keys = await sideKeys({
    ...keying(f),
    root: f.root,
    code: base,
    tests: head,
    files: [testFile],
  });
  const at = [...keys.values()][0];
  if (at === undefined || !("key" in at))
    throw new Error(`could not key red side: ${JSON.stringify(at)}`);
  putResult(f, testFile, at.key, {
    worktreeId: CALLER_WT,
    outcome: "fail",
    withStage,
    runId: "run-red-seed",
  });
  return at.key;
}

export interface SideJson {
  readonly state: string;
  readonly key?: string;
  readonly reason?: string;
  readonly setup?: string;
  readonly pending?: string;
  readonly notSelected?: boolean;
  readonly closure?: string;
  readonly origin?: { readonly kind: string; readonly worktreeId: string | null };
  readonly failed?: readonly string[];
}

export const atOf = (out: string, path: string): SideJson | undefined =>
  (JSON.parse(out).files as { path: string; at: SideJson }[]).find((x) => x.path === path)?.at;

export const runDaemon = (
  repo: TwoCommitRepo,
  daemons: AtDaemons,
  args: Partial<Parameters<typeof run>[1]> = {},
) =>
  run(
    repo.f,
    { commit: repo.base, paths: [TEST.path], json: true, run: { allMissing: false }, ...args },
    { cacheRoot: repo.f.cacheRoot, daemons },
  );
