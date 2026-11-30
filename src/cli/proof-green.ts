import { randomUUID } from "node:crypto";
import { setTimeout as sleep } from "node:timers/promises";
import { commonDirOf, type KeyedFile, withStores } from "../core/commit/at-keys-checkout.js";
import { changedText } from "../core/commit/at-keys-walk.js";
import { needsOf } from "../core/commit-side/needs.js";
import { readPolicy } from "../core/daemon/policy.js";
import { testFileId } from "../core/keys/reverse-index.js";
import { NOT_RUN_BUDGET } from "../core/proof/verdict.js";
import type { CommitSetup } from "../core/types/commit-ask.js";
import type { AbsolutePath, RelativePath, WorktreeId } from "../core/types/common.js";
import type { TestFileRef } from "../core/types/keys.js";
import type { Store } from "../core/types/store.js";
import { openFailedOf, wokenKeyed } from "./proof-green-rows.js";
import { askGreen, type GreenAsk, type RunInput, readGreen } from "./proof-green-run.js";
import { endOfRecords } from "./proof-run.js";
import type { OpenSide, SideAnswer, SideFile } from "./proof-side.js";
import {
  listingOutage,
  outageProofText,
  reasonOutage,
  sideOutageText,
  storeOutage,
} from "./remote-outage-text.js";
import type { AtOptions } from "./status-at.js";
import { idOf } from "./status-at-after.js";
import { commitAllowlist, environmentOf } from "./status-at-call.js";
import { type AtDaemons, type CommitDaemonInput, realDaemons } from "./status-at-daemons.js";
import { keptAlive } from "./status-at-now-ask.js";
import { PROOF_RETRY, unlistedWhy } from "./status-at-unlisted.js";

/*
 * Spec 023 D7.6 (row 023-42): a proof's green side with no condition and
 * no repeat, on the commit daemon at HEAD, the same commit worktree
 * `status --at` uses (D7.1). The call makes the worktree (no install) and
 * starts its daemon when none serves it, waits for its setup (the daemon
 * installs and keys), then reads each named file's row there: its live
 * key, the result stored at it, its stored closure. A stored result is
 * read, not run (D5.1). A file with none is asked of the daemon by its
 * own path once D5.2 admits it, before the red side runs, and read
 * only when the red side decides (`proof-green-run.ts`). Every step ends
 * by the proof's one deadline; what is not done then reads `not run
 * (budget)` with the rerun line, and goes on in the daemon. The daemon's
 * whole-checkout check (setup `changed`) and D4.9 (`needs <path>`) read
 * not comparable (D5.5). The green side is the committed HEAD: nothing is
 * read from the working tree, whose uncommitted paths the report names.
 */

/** How often the call reads the commit daemon's setup until it is done. */
const SETUP_EVERY_MS = 250;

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
  const commit: CommitDaemonInput = {
    root,
    commit: head,
    environment: environmentOf(allowlist, env),
    note,
    ...(limit === null || limit === undefined ? {} : { limit }),
    ...(options.cacheRoot === undefined ? {} : { cacheRoot: options.cacheRoot }),
    ...(options.placeWaitMs === undefined ? {} : { placeWaitMs: options.placeWaitMs }),
  };
  return { daemons, commit };
}

/** The commit daemon's tree once its setup is done, or why the side reads none. */
type Ready = { readonly tree: AbsolutePath } | { readonly side: SideFile };

/**
 * D7.6: the green side on the commit daemon at HEAD, `body` called with
 * its keyed files while the side is open (as `withSide` does), then each
 * named file's side.
 */
export async function withGreenDaemon<T>(
  input: GreenInput,
  body: (open: OpenSide) => Promise<T>,
): Promise<SideAnswer & { readonly value: T | undefined }> {
  const started = performance.now();
  const by = Date.now() + Math.max(0, input.deadline - performance.now());
  const at = input.head.slice(0, 9);
  const files = new Map<string, SideFile>();
  const ready = await readyTree(input, by);
  const answer = (refs: readonly TestFileRef[], ran: number, value: T | undefined) => {
    for (const ref of refs)
      if (!files.has(testFileId(ref))) files.set(testFileId(ref), unknown("not run (not needed)"));
    const checkoutMs = Math.round(performance.now() - started);
    return { files, refs, ran, changed: null, checkoutMs, value };
  };
  if ("side" in ready) {
    for (const ref of input.files) files.set(testFileId(ref), ready.side);
    return answer(input.files, 0, undefined);
  }
  const { tree } = ready;
  const commonDir = commonDirOf(input.root);
  const keyed = await wokenKeyed(input.daemons, input.root, tree, input.named, by);
  const needs = await greenNeeds(input, tree, by);
  if (typeof needs !== "function") {
    for (const ref of input.files) files.set(testFileId(ref), needs);
    return answer(input.files, 0, undefined);
  }
  const pending = new Map<string, KeyedFile>();
  for (const file of keyed) {
    if (!("key" in file.at)) continue;
    const needed = needs(file);
    if (needed !== null) files.set(testFileId(file.ref), unknown(`needs ${needed}`));
    else if (file.at.stored.length > 0) files.set(testFileId(file.ref), stored(file));
    else pending.set(testFileId(file.ref), file);
  }
  let ran = 0;
  const run: RunInput = { daemons: input.daemons, root: input.root, tree, commonDir, by, at };
  // Asked once D5.2 admits the files (the stop, the case), before the red side runs
  // (`proof-green-run.ts`); read only when it decides. A stopped proof asks nothing (review
  // 0.1.597 B2).
  const owner = randomUUID();
  let asked: GreenAsk | null = null;
  const open: OpenSide = {
    keyed,
    admit: async (refs) => {
      const toAsk = refs
        .map((ref) => pending.get(testFileId(ref)))
        .filter((f): f is KeyedFile => f !== undefined);
      if (toAsk.length > 0 && asked === null) asked = await askGreen(run, toAsk, owner);
    },
    run: async (refs) => {
      const toRun = refs
        .map((ref) => pending.get(testFileId(ref)))
        .filter((f): f is KeyedFile => f !== undefined && !files.has(testFileId(f.ref)));
      if (toRun.length === 0 || asked === null) return;
      const sides = await readGreen(run, asked, toRun, owner);
      for (const [id, side] of sides) files.set(id, side);
      ran += [...sides.values()].filter((side) => side.from === "run").length;
    },
  };
  const value = await body(open);
  const refs = [...keyed.map((f) => f.ref), ...unlisted(input.files, keyed)];
  const blocked = refs.flatMap((ref): BlockedFile[] => {
    const file = keyed.find((f) => testFileId(f.ref) === testFileId(ref));
    if (file === undefined) return [{ ref, why: `no runner lists it at ${at}`, listing: true }];
    if ("notDetermined" in file.at)
      return [{ ref, why: file.at.notDetermined.detail, listing: false }];
    return [];
  });
  const id = idOf(tree);
  const failed = blocked.some((b) => b.listing)
    ? await openFailedOf(input.daemons, tree, by)
    : undefined;
  const texts =
    blocked.length === 0
      ? []
      : await withStores(commonDir, async (main) => blockedTexts(main, id, blocked, at, failed));
  blocked.forEach(({ ref }, i) => {
    files.set(testFileId(ref), unknown(texts[i] ?? ""));
  });
  return answer(refs, ran, value);
}

/** A named file the commit daemon does not list (`listing`), or could not key, and why. */
export interface BlockedFile {
  readonly ref: TestFileRef;
  readonly why: string;
  readonly listing: boolean;
}

/**
 * Row 026-31 (gh-278): each blocked file's unknown reason, with the remote
 * outage the commit daemon (`id`, in `main`) recorded when it explains that
 * file: its own detail or recorded reason names it, or, for a file the
 * daemon does not list, the remote keeps the daemon's files from being
 * listed. Review 0.1.637 B4: read per file, so a sibling's unrelated detail
 * stays as it was. Never a pass: the side stays unknown.
 */
export function blockedTexts(
  main: Store | null,
  id: WorktreeId,
  blocked: readonly BlockedFile[],
  at?: string,
  openFailed?: string,
): string[] {
  const keys = main?.testFileKeys.list(id) ?? [];
  // Row 023-94, review 0.1.675 B1 and S1: a daemon whose listing never completed reads why, as
  // status --at does (could not open its runners, dormant, a lease wait, refused or lost);
  // `no runner lists it` stays for a completed listing.
  const unlisted = main === null ? null : unlistedWhy(main, id, PROOF_RETRY, openFailed);
  const daemon = at === undefined ? "its commit daemon" : `its commit daemon at ${at}`;
  // Review 0.1.676 B3: the commit daemon's worktree, which a force command names.
  const root = main?.worktrees.get(id)?.root;
  return blocked.map((b) => {
    if (reasonOutage(b.why) !== null) return sideOutageText(b.why);
    if (b.listing && unlisted !== null) return `${daemon}: ${unlisted}`;
    const paths = [b.ref.path];
    const outage =
      main === null
        ? null
        : b.listing
          ? listingOutage(main, id, keys, paths)
          : storeOutage(main, id, paths);
    return outage === null ? b.why : `${b.why}: ${outageProofText(outage, root)}`;
  });
}

/**
 * The commit worktree at HEAD with its daemon serving it (made, no
 * install, and started when none serves it), read until its setup is
 * done, failed or changed, or `by`.
 */
async function readyTree(input: GreenInput, by: number): Promise<Ready> {
  const { daemons } = input;
  const at = input.head.slice(0, 9);
  if (input.commit === null || Date.now() >= by) return { side: unknown(NOT_RUN_BUDGET) };
  const tree = await keptAlive(daemons.commit({ ...input.commit, deadline: by }));
  if (typeof tree !== "string") {
    const late = Date.now() >= by;
    return { side: late ? unknown(NOT_RUN_BUDGET) : unknown(tree.problem) };
  }
  let setup: CommitSetup | null = null;
  for (;;) {
    const read = await keptAlive(daemons.commitRead(tree, [], by)).catch(String);
    if (typeof read === "string") return { side: unknown(`its commit daemon at ${at}: ${read}`) };
    setup = read.setup;
    if (setup.phase === "ready") return { tree };
    if (setup.phase === "failed")
      return { side: unknown(`the commit daemon's setup at ${at} failed: ${setup.text}`) };
    if (setup.phase === "changed") return { side: unknown(changedText(setup)) };
    if (Date.now() >= by) return { side: unknown(NOT_RUN_BUDGET) };
    await keptAlive(sleep(Math.min(SETUP_EVERY_MS, Math.max(0, by - Date.now()))));
  }
}

/**
 * D4.9 over the daemon's stored closure, which holds the reads Squeal
 * observed too. A listed folder (`test/fixtures/`, or `./`) is no blob, so
 * it reads `needs <folder>`: its key hashes the tracked names only, so a
 * result stored from a listing with ignored or untracked names would
 * stand for the commit's (review 0.1.597 B1). Its git reads end by `by`
 * (B3); one that does not reads `not run (budget)` for every file.
 */
async function greenNeeds(
  input: GreenInput,
  tree: AbsolutePath,
  by: number,
): Promise<((file: KeyedFile) => string | null) | SideFile> {
  const within = () => by - Date.now();
  if (within() <= 0) return unknown(NOT_RUN_BUDGET);
  const copied = input.named;
  return keptAlive(needsOf({ root: input.root, commit: input.head, tree, copied, within })).catch(
    (error: unknown) =>
      within() <= 0
        ? unknown(NOT_RUN_BUDGET)
        : unknown(`the commit's tree at ${input.head.slice(0, 9)}: ${String(error)}`),
  );
}

/** The named files no runner at HEAD lists, each as it was named. */
function unlisted(named: readonly TestFileRef[], keyed: readonly KeyedFile[]): TestFileRef[] {
  return named.filter((ref) => !keyed.some((k) => k.ref.path === ref.path));
}

function stored(file: KeyedFile): SideFile {
  const records = "key" in file.at ? file.at.stored : [];
  return { end: endOfRecords(records), from: "store", stored: true, notStored: null, runs: 0 };
}

export function unknown(reason: string): SideFile {
  return { end: { end: "unknown", reason }, from: null, stored: false, notStored: null, runs: 0 };
}
