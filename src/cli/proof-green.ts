import { randomUUID } from "node:crypto";
import { setTimeout as sleep } from "node:timers/promises";
import { commonDirOf, type KeyedFile, withStores } from "../core/commit/at-keys-checkout.js";
import {
  type DaemonAsked,
  type DaemonFactsInput,
  daemonFacts,
} from "../core/commit-side/daemon.js";
import { type DaemonListing, daemonListing } from "../core/commit-side/daemon-store.js";
import { needsOf } from "../core/commit-side/needs.js";
import {
  type CommitSideState,
  decide,
  type FileAskError,
  type SideSetup,
} from "../core/commit-side/side.js";
import { readPolicy } from "../core/daemon/policy.js";
import { compare } from "../core/fs/compare.js";
import { testFileId } from "../core/keys/reverse-index.js";
import type { CommitAskState } from "../core/types/commit-ask.js";
import type { AbsolutePath, RelativePath, WorktreeId } from "../core/types/common.js";
import type { TestFileRef } from "../core/types/keys.js";
import type { Store } from "../core/types/store.js";
import type { TestFileKeyRecord } from "../core/types/store-records.js";
import type { OpenSide, SideAnswer, SideFile } from "./proof-side.js";
import { proofWords } from "./proof-side-words.js";
import { listingOutage, storeOutage } from "./remote-outage-text.js";
import type { AtOptions } from "./status-at.js";
import { idOf } from "./status-at-after.js";
import { commitAllowlist, environmentOf } from "./status-at-call.js";
import { readUntilQueued, wakeCommit } from "./status-at-commit-ask.js";
import { type AtDaemons, type CommitDaemonInput, realDaemons } from "./status-at-daemons.js";
import { keptAlive } from "./status-at-now-ask.js";

/*
 * Spec 023 D7.6 (row 023-42; card 3, row 023-100): a proof's green side
 * with no condition and no repeat, on the commit daemon at HEAD. Holds the
 * session only (ready, keyed, admit, run); every file's side comes from
 * `proofWords(decide(...))` over facts gathered by `daemonFacts`.
 */

const SETUP_EVERY_MS = 250;

export interface GreenInput {
  readonly root: AbsolutePath;
  readonly head: string;
  readonly files: readonly TestFileRef[];
  readonly named: ReadonlySet<RelativePath>;
  readonly daemons: AtDaemons;
  readonly commit: CommitDaemonInput | null;
  readonly deadline: number;
}

export interface GreenDaemon {
  readonly daemons: AtDaemons;
  readonly commit: CommitDaemonInput | null;
}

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

type Ready =
  | { readonly ready: true; readonly tree: AbsolutePath }
  | { readonly ready: false; readonly tree: AbsolutePath | null; readonly setup: SideSetup };

type GreenAsk =
  | { readonly kind: "ask"; readonly own: CommitAskState }
  | { readonly kind: "budget" }
  | { readonly kind: "error"; readonly error: FileAskError };

interface Session {
  readonly input: GreenInput;
  readonly tree: AbsolutePath;
  readonly treeId: WorktreeId;
  readonly commonDir: AbsolutePath;
  readonly by: number;
}

/** D7.6: the green side on the commit daemon at HEAD, `body` called while open. */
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

  const ready = await readyTree(input, by);
  if (!ready.ready) {
    const setSetup = (main: Store | null) => {
      const treeId = ready.tree === null ? null : idOf(ready.tree);
      const rows = main === null || treeId === null ? [] : main.testFileKeys.list(treeId);
      const facts = factsOf(main, input.head, ready.tree, treeId, {
        rows,
        setup: ready.setup,
        waited: false,
      });
      for (const ref of input.files) {
        files.set(testFileId(ref), proofWords(decide(facts.side, facts.file(ref)), words));
      }
    };
    if (ready.tree === null) setSetup(null);
    else await withStores(commonDirOf(input.root), async (main) => setSetup(main));
    return finish(input.files, 0, undefined);
  }
  const s: Session = {
    input,
    tree: ready.tree,
    treeId: idOf(ready.tree),
    commonDir: commonDirOf(input.root),
    by,
  };
  const listing = await wokenListing(s);
  const needs = await greenNeeds(s);
  if (typeof needs !== "function") {
    const facts = factsOf(null, input.head, s.tree, s.treeId, {
      rows: listing.rows,
      setup: needs,
      closureNotStored: listing.closureNotStored,
      records: listing.records,
      waited: false,
    });
    for (const ref of input.files) {
      files.set(testFileId(ref), proofWords(decide(facts.side, facts.file(ref)), words));
    }
    return finish(input.files, 0, undefined);
  }

  const needsByFile = new Map<string, RelativePath>();
  for (const file of listing.keyed) {
    const needed = needs(file);
    if (needed !== null) needsByFile.set(testFileId(file.ref), needed as RelativePath);
  }
  const openFacts = factsOf(null, input.head, s.tree, s.treeId, {
    rows: listing.rows,
    unkeyedAt: "open",
    closureNotStored: listing.closureNotStored,
    records: listing.records,
    needs: needsByFile,
    waited: false,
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
  const owner = randomUUID();
  let asked: GreenAsk | null = null;
  const pick = (refs: readonly TestFileRef[], skipDone: boolean) =>
    refs
      .map((r) => pending.get(testFileId(r)))
      .filter((f): f is KeyedFile => f !== undefined && (!skipDone || !files.has(testFileId(f.ref))));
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
  const missing = input.files.filter((ref) => !listing.keyed.some((k) => k.ref.path === ref.path));
  const refs = [...listing.keyed.map((f) => f.ref), ...missing];
  const blocked = refs.filter((ref) => !files.has(testFileId(ref)) && !pending.has(testFileId(ref)));
  const openFailed = missing.length > 0 ? await openFailedOf(s) : undefined;
  if (blocked.length > 0) await fillBlocked(s, listing, blocked, openFailed, files);
  for (const ref of refs) {
    const id = testFileId(ref);
    if (!files.has(id)) files.set(id, proofWords(decide(openFacts.side, openFacts.file(ref)), words));
  }
  return finish(refs, ran, value);
}

async function fillBlocked(
  s: Session,
  listing: DaemonListing,
  blocked: readonly TestFileRef[],
  openFailed: string | undefined,
  files: Map<string, SideFile>,
): Promise<void> {
  await withStores(s.commonDir, async (main) => {
    const keys = main === null ? [] : main.testFileKeys.list(s.treeId);
    const treeRoot = main?.worktrees.get(s.treeId)?.root;
    const facts = factsOf(main, s.input.head, s.tree, s.treeId, {
      rows: listing.rows,
      unkeyedAt: "open",
      closureNotStored: listing.closureNotStored,
      records: listing.records,
      outageOf: listingOutage,
      waited: false,
      openFailed,
    });
    for (const ref of blocked) {
      const state = decide(facts.side, facts.file(ref));
      const outage = blockedOutage(main, s.treeId, keys, ref, state);
      files.set(
        testFileId(ref),
        proofWords(state, { commit: s.input.head, outage, ...(treeRoot === undefined ? {} : { treeRoot }) }),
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

async function readyTree(input: GreenInput, by: number): Promise<Ready> {
  const { daemons } = input;
  if (input.commit === null || Date.now() >= by) {
    return { ready: false, tree: null, setup: { phase: "unreached", why: { kind: "budget" } } };
  }
  const tree = await keptAlive(daemons.commit({ ...input.commit, deadline: by }));
  if (typeof tree !== "string") {
    const why = Date.now() >= by
      ? { kind: "problem" as const, text: tree.problem, late: true }
      : { kind: "problem" as const, text: tree.problem };
    return { ready: false, tree: null, setup: { phase: "unreached", why } };
  }
  for (;;) {
    const read = await keptAlive(daemons.commitRead(tree, [], by)).catch(String);
    if (typeof read === "string") {
      return { ready: false, tree, setup: { phase: "unreached", why: { kind: "read failed", detail: read } } };
    }
    const { setup } = read;
    if (setup.phase === "ready") return { ready: true, tree };
    if (setup.phase === "failed") return { ready: false, tree, setup: { phase: "failed", text: setup.text } };
    if (setup.phase === "changed") {
      return { ready: false, tree, setup: { phase: "changed", changed: { path: setup.path, by: setup.by } } };
    }
    if (Date.now() >= by) return { ready: false, tree, setup: { phase: "installing" } };
    await keptAlive(sleep(Math.min(SETUP_EVERY_MS, Math.max(0, by - Date.now()))));
  }
}

async function wokenListing(s: Session): Promise<DaemonListing> {
  const read = () => withStores(s.commonDir, async (main) => daemonListing(main, s.treeId, s.input.named));
  const first = await read();
  const keyed = new Set(first.keyed.filter((f) => "key" in f.at).map((f) => f.ref.path));
  const missing = [...s.input.named].filter((path) => !keyed.has(path)).sort(compare);
  if (first.done || missing.length === 0) return first;
  return (await wakeCommit(s.input.daemons, s.tree, s.by)) ? await read() : first;
}

async function greenNeeds(s: Session): Promise<((file: KeyedFile) => string | null) | SideSetup> {
  const within = () => s.by - Date.now();
  if (within() <= 0) return { phase: "unreached", why: { kind: "budget" } };
  return keptAlive(
    needsOf({ root: s.input.root, commit: s.input.head, tree: s.tree, copied: s.input.named, within }),
  ).catch((error: unknown): SideSetup =>
    within() <= 0
      ? { phase: "unreached", why: { kind: "budget" } }
      : { phase: "unreached", why: { kind: "tree read failed", detail: String(error) } },
  );
}

async function askGreen(s: Session, toAsk: readonly KeyedFile[], owner: string): Promise<GreenAsk> {
  if (Date.now() >= s.by) return { kind: "budget" };
  const named = [...new Set(toAsk.map((f) => f.ref.path))].sort();
  const ask = { owner, changed: [], named, allMissing: false, root: s.input.root };
  const refused = await keptAlive(s.input.daemons.commitAsk(s.tree, ask, s.by)).catch(String);
  if (refused !== null) return { kind: "error", error: { why: "refused", text: refused } };
  const read = await keptAlive(readUntilQueued(s.input.daemons, s.tree, [owner], s.by, s.by));
  const own = read.asks.find((a) => a.owner === owner);
  if (own === undefined) return { kind: "error", error: { why: "not kept", text: read.problem ?? null } };
  if (own.phase === "failed") return { kind: "error", error: { why: "failed", text: own.text ?? null } };
  return { kind: "ask", own };
}

async function runGreen(
  s: Session,
  asked: GreenAsk,
  toRun: readonly KeyedFile[],
  owner: string,
  files: Map<string, SideFile>,
): Promise<number> {
  let own: CommitAskState | undefined;
  if (asked.kind === "ask") {
    own =
      asked.own.phase === "queued"
        ? asked.own
        : ((await keptAlive(readUntilQueued(s.input.daemons, s.tree, [owner], s.by, s.by))).asks.find(
            (a) => a.owner === owner,
          ) ?? asked.own);
    const ids = new Set(toRun.map((f) => testFileId(f.ref)));
    const mine = own.files.filter((ref) => ids.has(testFileId(ref)));
    if (own.phase === "queued" && mine.length > 0) {
      await keptAlive(s.input.daemons.wait(s.tree, mine, s.by)).catch(String);
    }
  }
  let ran = 0;
  await withStores(s.commonDir, async (main) => {
    const rows = main === null ? [] : main.testFileKeys.list(s.treeId, toRun.map((f) => f.ref));
    const facts = factsOf(main, s.input.head, s.tree, s.treeId, {
      rows,
      own,
      unkeyedAt: "read",
      wasListed: true,
      waited: true,
      ...(asked.kind === "budget"
        ? { terminalBudget: true }
        : asked.kind === "error"
          ? { terminalAsk: asked.error }
          : {}),
    });
    for (const file of toRun) {
      const side = proofWords(decide(facts.side, facts.file(file.ref)), { commit: s.input.head });
      files.set(testFileId(file.ref), side);
      if (side.from === "run") ran += 1;
    }
  });
  return ran;
}

async function openFailedOf(s: Session): Promise<string | undefined> {
  if (Date.now() >= s.by) return undefined;
  const read = await s.input.daemons.commitRead(s.tree, [], s.by).catch(String);
  return typeof read === "string" ? undefined : read.openFailed;
}

function factsOf(
  main: Store | null,
  commit: string,
  root: AbsolutePath | null,
  treeId: WorktreeId | null,
  extra: Omit<DaemonFactsInput, "commit" | "asked" | "treeId" | "inCommit" | "setupCovers" | "stored"> & {
    readonly openFailed?: string | undefined;
    readonly own?: CommitAskState | undefined;
  },
) {
  const { openFailed, own, ...rest } = extra;
  const asked: DaemonAsked = {
    root,
    setup: { phase: "ready" },
    asks: own === undefined ? [] : [own],
    files: own === undefined ? [] : own.files,
    pending: new Set(),
    problems: [],
    groupOf: () => "",
    ...(openFailed === undefined ? {} : { openFailed }),
  };
  return daemonFacts(main, {
    commit,
    asked,
    treeId,
    inCommit: () => true,
    setup: { phase: "ready" },
    setupCovers: "every file",
    stored: "any",
    ...rest,
  });
}
