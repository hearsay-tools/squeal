import { type KeyedFile, withStores } from "../core/commit/at-keys-checkout.js";
import { daemonWaitedFacts } from "../core/commit-side/daemon-proof.js";
import { type DaemonListing, daemonListing } from "../core/commit-side/daemon-store.js";
import { needsOf } from "../core/commit-side/needs.js";
import { decide, type FileAskError, type SideSetup } from "../core/commit-side/side.js";
import { storedReason } from "../core/daemon/at-asks.js";
import { listingsHeld } from "../core/daemon/commit-listings.js";
import { compare } from "../core/fs/compare.js";
import { listedDirectory } from "../core/keys/observed.js";
import { testFileId } from "../core/keys/reverse-index.js";
import type { CommitAskState } from "../core/types/commit-ask.js";
import type { AbsolutePath, WorktreeId } from "../core/types/common.js";
import type { Store } from "../core/types/store.js";
import { readUntilQueued, wakeCommit } from "./commit-daemon/ask.js";
import { keptAlive } from "./commit-daemon/keep-alive.js";
import type { GreenInput } from "./proof-green.js";
import type { SideFile } from "./proof-side.js";
import { proofWords } from "./proof-side-words.js";
import { untilCommit } from "./wait/commit.js";
import { REAL_PORTS, type WaitPorts } from "./wait/socket.js";

/*
 * Spec 023 D7.6 (row 023-42; card 3, row 023-100): the green side's commit
 * daemon steps (ready, wake/list, D4.9 needs, ask, wait/read, open-failed).
 * One `commit-ask` names the admitted files' own paths with no change, sent
 * once D5.2 admits them (a stopped proof asks nothing, review 0.1.597 B2) and
 * before the red side runs: a red run whose test rewrote an input its key did
 * not cover yet can land at HEAD's pre-run key, and a daemon asked after it
 * would read that result as green (`proof-mutated.test.ts`). It is read only
 * when the red side decides: the call waits, then reads each file at its live
 * key again, so a run that observed new inputs is read at the key it completed
 * at. Every step ends by the proof's one deadline (review 0.1.597 B3); what is
 * still queued or running then reads `not run (budget)` and goes on in the
 * daemon, where the rerun reads it.
 */

export type Ready =
  | { readonly ready: true; readonly tree: AbsolutePath }
  | { readonly ready: false; readonly tree: AbsolutePath | null; readonly setup: SideSetup };

export type GreenAsk =
  | { readonly kind: "ask"; readonly own: CommitAskState }
  | { readonly kind: "budget" }
  | { readonly kind: "error"; readonly error: FileAskError };

export interface GreenSession {
  readonly input: GreenInput;
  readonly tree: AbsolutePath;
  readonly treeId: WorktreeId;
  readonly commonDir: AbsolutePath;
  readonly by: number;
}

/**
 * The commit worktree at HEAD with its daemon serving it (made, no install,
 * and started when none serves it), read until its setup is done, failed or
 * changed, or `by`.
 */
export async function readyTree(
  input: GreenInput,
  by: number,
  ports: Pick<WaitPorts, "now" | "pause"> = REAL_PORTS,
): Promise<Ready> {
  const stop = (tree: AbsolutePath | null, setup: SideSetup): Ready => ({
    ready: false,
    tree,
    setup,
  });
  if (input.commit === null || ports.now() >= by) {
    return stop(null, { phase: "unreached", why: { kind: "budget" } });
  }
  const tree = await keptAlive(input.daemons.commit({ ...input.commit, deadline: by }));
  if (typeof tree !== "string") {
    return stop(null, {
      phase: "unreached",
      why: { kind: "problem", text: tree.problem, ...(ports.now() >= by ? { late: true } : {}) },
    });
  }
  const end = await untilCommit(
    { loop: "setup", daemons: input.daemons, tree, deadline: by },
    ports,
  );
  switch (end.kind) {
    case "ready":
      return { ready: true, tree };
    case "failed":
      return stop(tree, { phase: "failed", text: end.text });
    case "changed":
      return stop(tree, { phase: "changed", changed: { path: end.path, by: end.by } });
    case "read failed":
      return stop(tree, { phase: "unreached", why: { kind: "read failed", detail: end.detail } });
    case "deadline":
      return stop(tree, { phase: "installing" });
  }
}

/**
 * Row 023-94 (issue #329): the named files as `daemonListing` reads them,
 * once a commit daemon whose listing never completed (its first wake found no
 * pool free, or its remote was refused or lost) was woken again by a
 * `commit-wake` (`wakeCommit`: opens runners and queues no run, so nothing
 * runs before D5.2 admits a file), by `by`, when it keys a named file not. A
 * daemon that completed its listing is not asked again.
 */
export async function wokenListing(s: GreenSession): Promise<DaemonListing> {
  const read = () =>
    withStores(s.commonDir, async (main) => daemonListing(main, s.treeId, s.input.named));
  const first = await read();
  const keyed = new Set(first.keyed.filter((f) => "key" in f.at).map((f) => f.ref.path));
  const missing = [...s.input.named].filter((path) => !keyed.has(path)).sort(compare);
  if (first.done || missing.length === 0) return first;
  return (await wakeCommit(s.input.daemons, s.tree, s.by)) ? await read() : first;
}

/**
 * D4.9 over the daemon's stored closure, which holds the reads Squeal observed
 * too. A listed folder (`test/fixtures/`, or `./`) is no blob: as in the
 * commit daemon (row 023-64; row 023-108, gh-282), it is held when the commit
 * worktree lists exactly the names the commit tracks there, and reads
 * `needs <folder>` otherwise, since its key hashes the tracked names only and
 * a result stored from a listing with ignored or untracked names would stand
 * for the commit's (review 0.1.597 B1). A held folder's reader counts only the
 * commit worktree's result (`folderReaders`). Its git reads end by `by` (B3);
 * one that does not reads `not run (budget)` for every file.
 */
export async function greenNeeds(
  s: GreenSession,
): Promise<((file: KeyedFile) => string | null) | SideSetup> {
  const within = () => s.by - Date.now();
  if (within() <= 0) return { phase: "unreached", why: { kind: "budget" } };
  const opts = {
    root: s.input.root,
    commit: s.input.head,
    tree: s.tree,
    copied: s.input.named,
    within,
    listed: (blobs: Parameters<typeof listingsHeld>[1]) => listingsHeld(s.tree, blobs),
  };
  return keptAlive(needsOf(opts)).catch(
    (error: unknown): SideSetup =>
      within() <= 0
        ? { phase: "unreached", why: { kind: "budget" } }
        : { phase: "unreached", why: { kind: "tree read failed", detail: String(error) } },
  );
}

/**
 * Row 023-108 (row 023-70, review 0.1.611 B1): each keyed file whose stored
 * closure lists a folder, with the reason the commit daemon gives a result
 * another worktree wrote there (`storedReason`). Such a file holds only the
 * commit worktree's result: nothing records the names another tree's run
 * listed. As the daemon's `listings` port reads it, a folder `needs` let
 * through, held or absent, counts.
 */
export function folderReaders(keyed: readonly KeyedFile[]): Map<string, string> {
  const out = new Map<string, string>();
  for (const file of keyed) {
    if (!("key" in file.at)) continue;
    const listing = (file.at.loads ?? []).find((path) => listedDirectory(path) !== null);
    if (listing !== undefined) out.set(testFileId(file.ref), storedReason(listing));
  }
  return out;
}

/** D7.6: one ask of `toAsk`'s own paths, read back until the daemon queued it or `by`. */
export async function askGreen(
  s: GreenSession,
  toAsk: readonly KeyedFile[],
  owner: string,
): Promise<GreenAsk> {
  if (Date.now() >= s.by) return { kind: "budget" };
  const named = [...new Set(toAsk.map((f) => f.ref.path))].sort();
  const ask = { owner, changed: [], named, allMissing: false, root: s.input.root };
  const refused = await keptAlive(s.input.daemons.commitAsk(s.tree, ask, s.by)).catch(String);
  if (refused !== null) return { kind: "error", error: { why: "refused", text: refused } };
  const read = await keptAlive(readUntilQueued(s.input.daemons, s.tree, [owner], s.by, s.by));
  const own = read.asks.find((a) => a.owner === owner);
  if (own === undefined) {
    return { kind: "error", error: { why: "not kept", text: read.problem ?? null } };
  }
  if (own.phase === "failed") {
    return { kind: "error", error: { why: "failed", text: own.text ?? null } };
  }
  return { kind: "ask", own };
}

/**
 * Wait for `asked` and decide each of `toRun` at its post-wait live key via
 * `daemonWaitedFacts` + `decide` + `proofWords`. Review 0.1.611 B1 (row
 * 023-70): a file that lists a folder holds only the commit worktree's result,
 * and a queued file ran here only when the commit worktree wrote its result.
 */
export async function runGreen(
  s: GreenSession,
  asked: GreenAsk,
  toRun: readonly KeyedFile[],
  owner: string,
  files: Map<string, SideFile>,
): Promise<number> {
  let own: CommitAskState | undefined;
  if (asked.kind === "ask") {
    // The ask as it stands now: one still waiting for setup or selecting is read again.
    own =
      asked.own.phase === "queued"
        ? asked.own
        : ((
            await keptAlive(readUntilQueued(s.input.daemons, s.tree, [owner], s.by, s.by))
          ).asks.find((a) => a.owner === owner) ?? asked.own);
    const ids = new Set(toRun.map((f) => testFileId(f.ref)));
    const mine = own.files.filter((ref) => ids.has(testFileId(ref)));
    if (own.phase === "queued" && mine.length > 0) {
      await keptAlive(s.input.daemons.wait(s.tree, mine, s.by)).catch(String);
    }
  }
  let ran = 0;
  await withStores(s.commonDir, async (main: Store | null) => {
    const refs = toRun.map((f) => f.ref);
    const rows = main === null ? [] : main.testFileKeys.list(s.treeId, refs);
    const terminal =
      asked.kind === "budget"
        ? { terminalBudget: true }
        : asked.kind === "error"
          ? { terminalAsk: asked.error }
          : {};
    const facts = daemonWaitedFacts(main, {
      commit: s.input.head,
      treeId: s.treeId,
      rows,
      ...(own === undefined ? {} : { own }),
      ...terminal,
    });
    for (const ref of refs) {
      const side = proofWords(decide(facts.side, facts.file(ref)), { commit: s.input.head });
      files.set(testFileId(ref), side);
      if (side.from === "run") ran += 1;
    }
  });
  return ran;
}

/**
 * Review 0.1.675 S1: why the commit daemon could not open its runners, as its
 * snapshot tells it, read by `by`; `undefined` when it could, or no read
 * answered.
 */
export async function openFailedOf(s: GreenSession): Promise<string | undefined> {
  if (Date.now() >= s.by) return undefined;
  const read = await s.input.daemons.commitRead(s.tree, [], s.by).catch(String);
  return typeof read === "string" ? undefined : read.openFailed;
}
