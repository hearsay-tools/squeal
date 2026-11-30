import { randomUUID } from "node:crypto";
import { commonDirOf, type KeyedFile, withStores } from "../core/commit/at-keys-checkout.js";
import type { CommitDaemonInput } from "../core/commit-side/client.js";
import type { DaemonFacts } from "../core/commit-side/daemon.js";
import { daemonOpenFacts } from "../core/commit-side/daemon-proof.js";
import type { DaemonListing } from "../core/commit-side/daemon-store.js";
import { type CommitSideState, decide } from "../core/commit-side/side.js";
import { readPolicy } from "../core/daemon/policy.js";
import { testFileId } from "../core/keys/reverse-index.js";
import type { AbsolutePath, RelativePath, WorktreeId } from "../core/types/common.js";
import type { TestFileRef } from "../core/types/keys.js";
import type { Store } from "../core/types/store.js";
import type { TestFileKeyRecord } from "../core/types/store-records.js";
import { commitAllowlist, environmentOf } from "./commit-daemon/environment.js";
import { keptAlive } from "./commit-daemon/keep-alive.js";
import { idOf } from "./commit-daemon/worktree-id.js";
import {
  askGreen,
  type GreenAsk,
  type GreenSession,
  greenNeeds,
  openFailedOf,
  readyTree,
  runGreen,
  wokenListing,
} from "./proof-green-steps.js";
import type { OpenSide, SideAnswer, SideFile } from "./proof-side.js";
import { proofWords } from "./proof-side-words.js";
import { listingOutage, storeOutage } from "./remote-outage-text.js";
import type { AtOptions } from "./status-at.js";
import { type AtDaemons, realDaemons } from "./status-at-daemons.js";

/*
 * Spec 023 D7.6 (row 023-42; card 3, row 023-100): a proof's green side with
 * no condition and no repeat, on the commit daemon at HEAD, the same commit
 * worktree `status --at` uses (D7.1). The call makes the worktree (no install)
 * and starts its daemon when none serves it, waits for its setup (the daemon
 * installs and keys), then reads each named file's row there: its live key,
 * the result stored at it, its stored closure. A stored result is read, not
 * run (D5.1). A file with none is asked of the daemon by its own path once
 * D5.2 admits it, before the red side runs, and read only when the red side
 * decides (`proof-green-steps.ts`). Every step ends by the proof's one
 * deadline; what is not done then reads `not run (budget)` with the rerun
 * line, and goes on in the daemon. The daemon's whole-checkout check (setup
 * `changed`) and D4.9 (`needs <path>`) read not comparable (D5.5). The green
 * side is the committed HEAD: nothing is read from the working tree, whose
 * uncommitted paths the report names.
 */

export interface GreenInput {
  readonly root: AbsolutePath;
  /** The committed HEAD the side is at. */
  readonly head: string;
  /** The named files, as named (the default project). */
  readonly files: readonly TestFileRef[];
  readonly named: ReadonlySet<RelativePath>;
  readonly daemons: AtDaemons;
  /**
   * The commit worktree's input (fingerprint, ceiling, cache root, notes), less its deadline;
   * `null` when the budget ended before it was read.
   */
  readonly commit: CommitDaemonInput | null;
  /** `performance.now()` when the proof's budget ends. */
  readonly deadline: number;
}

/**
 * D7.6: the commit daemon the green side reads and runs on, its worktree's input `null` when
 * the budget ended before it was read.
 */
export interface GreenDaemon {
  readonly daemons: AtDaemons;
  readonly commit: CommitDaemonInput | null;
}

/**
 * D7.6: the commit daemon at `head` and its worktree's input (D7.1's fingerprint, D7.4's
 * ceiling); its input `null` when the commit's allowlist is not read by `deadline` (review
 * 0.1.597 B3: an allowlist not read would name another worktree).
 */
export async function greenDaemon(
  root: AbsolutePath,
  head: string,
  env: NodeJS.ProcessEnv,
  note: (text: string) => void,
  options: AtOptions,
  deadline: number,
): Promise<GreenDaemon> {
  const daemons = options.daemons ?? realDaemons({ note });
  const allowlist = await keptAlive(
    commitAllowlist(root, head, deadline - performance.now()),
  ).catch(() => null);
  if (allowlist === null) return { daemons, commit: null };
  const limit = readPolicy(root).daemon.maxCommitDaemons;
  return {
    daemons,
    commit: {
      root,
      commit: head,
      environment: environmentOf(allowlist, env),
      note,
      ...(limit == null ? {} : { limit }),
      ...(options.cacheRoot === undefined ? {} : { cacheRoot: options.cacheRoot }),
      ...(options.placeWaitMs === undefined ? {} : { placeWaitMs: options.placeWaitMs }),
    },
  };
}

/**
 * D7.6: the green side on the commit daemon at HEAD, `body` called with its
 * keyed files while the side is open (as `withSide` does), then each named
 * file's side.
 */
export async function withGreenDaemon<T>(
  input: GreenInput,
  body: (open: OpenSide) => Promise<T>,
): Promise<SideAnswer & { readonly value: T | undefined }> {
  const started = performance.now();
  const by = Date.now() + Math.max(0, input.deadline - performance.now());
  const words = { commit: input.head };
  const files = new Map<string, SideFile>();
  const finish = (refs: readonly TestFileRef[], ran: number, value: T | undefined) => ({
    files,
    refs,
    ran,
    changed: null,
    checkoutMs: Math.round(performance.now() - started),
    value,
  });
  const setAll = (facts: DaemonFacts, refs: readonly TestFileRef[]) => {
    for (const ref of refs) {
      files.set(testFileId(ref), proofWords(decide(facts.side, facts.file(ref)), words));
    }
  };

  const ready = await readyTree(input, by);
  if (!ready.ready) {
    const decideSetup = (main: Store | null) => {
      const treeId = ready.tree === null ? null : idOf(ready.tree);
      const rows = main === null || treeId === null ? [] : main.testFileKeys.list(treeId);
      const facts = daemonOpenFacts(main, {
        commit: input.head,
        treeId,
        rows,
        setup: ready.setup,
      });
      setAll(facts, input.files);
    };
    if (ready.tree === null) decideSetup(null);
    else await withStores(commonDirOf(input.root), async (main) => decideSetup(main));
    return finish(input.files, 0, undefined);
  }

  const s: GreenSession = {
    input,
    tree: ready.tree,
    treeId: idOf(ready.tree),
    commonDir: commonDirOf(input.root),
    by,
  };
  const listing = await wokenListing(s);
  const needs = await greenNeeds(s);
  if (typeof needs !== "function") {
    const facts = daemonOpenFacts(null, {
      commit: input.head,
      treeId: s.treeId,
      listing,
      setup: needs,
    });
    setAll(facts, input.files);
    return finish(input.files, 0, undefined);
  }

  const needsByFile = new Map<string, RelativePath>();
  for (const file of listing.keyed) {
    const needed = needs(file);
    if (needed !== null) needsByFile.set(testFileId(file.ref), needed as RelativePath);
  }
  const openFacts = daemonOpenFacts(null, {
    commit: input.head,
    treeId: s.treeId,
    listing,
    needs: needsByFile,
  });
  const pending = new Map<string, KeyedFile>();
  for (const file of listing.keyed) {
    const id = testFileId(file.ref);
    const state = decide(openFacts.side, openFacts.file(file.ref));
    if (state.state === "no result") pending.set(id, file);
    else if (state.state === "result" || state.state === "not comparable") {
      files.set(id, proofWords(state, words));
    }
  }

  let ran = 0;
  // Asked once D5.2 admits the files (the stop, the case), before the red side runs
  // (`proof-green-steps.ts`); read only when it decides. A stopped proof asks nothing
  // (review 0.1.597 B2).
  const owner = randomUUID();
  let asked: GreenAsk | null = null;
  const pick = (refs: readonly TestFileRef[], skipDone: boolean) =>
    refs
      .map((r) => pending.get(testFileId(r)))
      .filter(
        (f): f is KeyedFile => f !== undefined && (!skipDone || !files.has(testFileId(f.ref))),
      );
  const value = await body({
    keyed: listing.keyed,
    admit: async (refs) => {
      const toAsk = pick(refs, false);
      if (toAsk.length > 0 && asked === null) asked = await askGreen(s, toAsk, owner);
    },
    run: async (refs) => {
      const toRun = pick(refs, true);
      if (toRun.length > 0 && asked !== null) ran += await runGreen(s, asked, toRun, owner, files);
    },
  });

  // The named files no runner at HEAD lists, each as it was named.
  const missing = input.files.filter((ref) => !listing.keyed.some((k) => k.ref.path === ref.path));
  const refs = [...listing.keyed.map((f) => f.ref), ...missing];
  const blocked = refs.filter((r) => !files.has(testFileId(r)) && !pending.has(testFileId(r)));
  const openFailed = missing.length > 0 ? await openFailedOf(s) : undefined;
  if (blocked.length > 0) await fillBlocked(s, listing, blocked, openFailed, files);
  setAll(
    openFacts,
    refs.filter((r) => !files.has(testFileId(r))),
  );
  return finish(refs, ran, value);
}

/**
 * Row 026-31 (gh-278): each blocked file's unknown reason, with the remote
 * outage the commit daemon recorded when it explains that file (listing
 * incomplete or per-file `storeOutage`). Review 0.1.637 B4: read per file so a
 * sibling's unrelated detail stays as it was. Row 023-94 (review 0.1.675 B1,
 * S1): a daemon whose listing never completed reads why, while `no runner
 * lists it` stays for a completed listing. Review 0.1.676 B3: `treeRoot` is
 * the commit daemon's worktree, which a force command names.
 */
async function fillBlocked(
  s: GreenSession,
  listing: DaemonListing,
  blocked: readonly TestFileRef[],
  openFailed: string | undefined,
  files: Map<string, SideFile>,
): Promise<void> {
  await withStores(s.commonDir, async (main) => {
    const keys = main === null ? [] : main.testFileKeys.list(s.treeId);
    const treeRoot = main?.worktrees.get(s.treeId)?.root;
    const facts = daemonOpenFacts(main, {
      commit: s.input.head,
      treeId: s.treeId,
      listing,
      outageOf: listingOutage,
      ...(openFailed === undefined ? {} : { openFailed }),
    });
    for (const ref of blocked) {
      const state = decide(facts.side, facts.file(ref));
      const outage = blockedOutage(main, s.treeId, keys, ref, state);
      files.set(
        testFileId(ref),
        proofWords(state, {
          commit: s.input.head,
          outage,
          ...(treeRoot === undefined ? {} : { treeRoot }),
        }),
      );
    }
  });
}

function blockedOutage(
  main: Store | null,
  treeId: WorktreeId,
  keys: readonly TestFileKeyRecord[],
  ref: TestFileRef,
  state: CommitSideState,
) {
  if (main === null || state.state !== "not determined") return null;
  if (state.why.kind === "no runner lists it") return listingOutage(main, treeId, keys, [ref.path]);
  if (state.why.kind === "unkeyed" || state.why.kind === "closure not stored") {
    return storeOutage(main, treeId, [ref.path]);
  }
  return null;
}
