import type { BeforeRemove, KeyedFile } from "../core/commit/at-keys-checkout.js";
import { sideKeys } from "../core/commit/at-keys-side.js";
import type { Changed, CheckoutOptions, KeyingOptions } from "../core/commit/at-keys-walk.js";
import { sideFacts } from "../core/commit-side/checkout.js";
import { needsOf } from "../core/commit-side/needs.js";
import { decide } from "../core/commit-side/side.js";
import { testFileId } from "../core/keys/reverse-index.js";
import { type Conditions, hasConditions, hiddenInRepository } from "../core/proof/conditions.js";
import { type Entry, missingImport, type Side } from "../core/proof/sides.js";
import type { SideEnd } from "../core/proof/verdict.js";
import type { AbsolutePath, RelativePath, WorktreeId } from "../core/types/common.js";
import type { TestFileRef } from "../core/types/keys.js";
import { forcedReason, runFiles } from "./proof-run.js";
import { proofWords } from "./proof-side-words.js";

/*
 * Spec 023 D5.1, D5.2 (row 023-08; card 3, row 023-99): one side of a proof
 * for its files, in one temporary checkout at the side's code version with
 * the side's test version copied in (`sideKeys`). Facts are gathered by
 * `sideFacts` and each file's state comes from `decide` through `proofWords`:
 * a stored result at its key is read when reusable, refused files stay
 * unknown, and files decided `to run` execute in that checkout through
 * 023-07's child (`runInChild` via `runFiles`). A run is stored only when
 * the checkout equals the side's expected tree after the install; its outcome
 * counts either way. Row 023-11 (D5.3, D5.4): a side under a condition, or
 * repeated, is never read from the store and never stored; a repository path
 * `--without` names is removed from its checkout.
 */

/** Where one file's side came from. */
export type SideFrom = "store" | "run" | null;

/** One file's side. */
export interface SideFile {
  readonly end: SideEnd;
  readonly from: SideFrom;
  /** A run's result is in the shared store at its key. */
  readonly stored: boolean;
  /** Why a run's result was not stored; `null` when it was, or nothing ran. */
  readonly notStored: string | null;
  /** Row 023-11 (D5.4): how many times this command ran it on this side. */
  readonly runs: number;
}

export interface SideAnswer {
  /** Each file's side, by `testFileId`. */
  readonly files: ReadonlyMap<string, SideFile>;
  /** The side's files: the named ones, or with `listed` as the checkout's runners list them. */
  readonly refs: readonly TestFileRef[];
  /** The checkout's whole time: make, install, key, what ran in it, remove. */
  readonly checkoutMs: number;
  /** How many files ran. */
  readonly ran: number;
  /** The first path the install changed in the checkout; `null` when none. */
  readonly changed: Changed | null;
}

export interface SideInput {
  readonly root: AbsolutePath;
  readonly own: WorktreeId;
  readonly side: Side;
  readonly files: readonly TestFileRef[];
  /** D5.2: the test-side files copied in beside the named ones. */
  readonly also: readonly RelativePath[];
  /** Each version's entries, and the named paths (`isTestSide`). */
  readonly tests: ReadonlyMap<RelativePath, Entry>;
  readonly code: ReadonlyMap<RelativePath, Entry>;
  readonly named: ReadonlySet<RelativePath>;
  /** Row 023-21 (seventh look B1): test-side paths the test version lacks, removed from the checkout. */
  readonly removed?: readonly RelativePath[];
  /** Row 023-21 (D5.2): the `--source` paths, product code whatever their names; passed to `missingImport`. */
  readonly source?: ReadonlySet<RelativePath>;
  readonly keying: KeyingOptions & CheckoutOptions;
  /** `CliIo.relaunch`, for the run's child. */
  readonly relaunch: readonly string[] | undefined;
  /** The command's environment as it started: the run's. */
  readonly env: NodeJS.ProcessEnv;
  /** `performance.now()` when the command's budget ends. */
  readonly deadline: number;
  readonly forward: (text: string) => void;
  /** The named files' projects are those the checkout's runners list (`sideKeys`' `listed`). */
  readonly listed?: boolean;
  /** Row 023-11 (D5.3): the side's conditions; with any, it always runs and stores nothing. */
  readonly conditions: Conditions;
  /** Row 023-11 (D5.4): each file runs up to this many times, to its first run that does not pass. */
  readonly repeat: number;
}

/** The install's own ceiling (row 023-16), when the budget left is longer. */
const INSTALL_TIMEOUT_MS = 300_000;

/** A side's checkout while it is open: its keyed files, and runs on request. */
export interface OpenSide {
  /** The files keyed in the checkout. */
  readonly keyed: readonly KeyedFile[];
  /**
   * D5.2 decided (the stop, the case): `refs` may run. The commit daemon's
   * green side asks for them now, before the red side runs (row 023-42);
   * a temporary checkout runs nothing until `run`.
   */
  admit(refs: readonly TestFileRef[]): Promise<void>;
  /** Runs those of `refs` that need a run, in this checkout, within the budget left. */
  run(refs: readonly TestFileRef[]): Promise<void>;
}

/**
 * D5.1, D5.2: the side's checkout, with `body` called while it is open
 * (after keying, before removal), then each file's side. Without `body`,
 * every file that needs a run runs (`runSide`). A file `body` leaves
 * undecided reads `not run (not needed)` (row 023-20, P7: never `not read` alone).
 */
export async function withSide<T>(
  input: SideInput,
  body: (open: OpenSide) => Promise<T>,
): Promise<SideAnswer & { readonly value: T | undefined }> {
  const { side } = input;
  const files = new Map<string, SideFile>();
  let ran = 0;
  let changed: Changed | null = null;
  let value: T | undefined;
  let keyedFiles: readonly KeyedFile[] = [];
  const missingByFile = new Map<string, RelativePath>();
  const needsByFile = new Map<string, RelativePath>();
  const started = performance.now();
  const conditioned = hasConditions(input.conditions);
  // D5.1, D5.3, D5.4: a side under a condition, or repeated, is never read from the store.
  const forced = forcedReason(input) !== null;
  const words = { commit: side.code };
  const beforeRemove: BeforeRemove = async (checkout, keyed, change) => {
    changed = change;
    keyedFiles = keyed;
    missingByFile.clear();
    needsByFile.clear();
    const needs = await needsOf({
      root: input.root,
      commit: side.code,
      tree: checkout.tree,
      copied: new Set([...input.named, ...input.also]),
    });
    for (const file of keyed) {
      if (!("key" in file.at)) continue;
      const id = testFileId(file.ref);
      const loads = file.at.loads ?? [];
      const missing = missingImport(loads, input.tests, input.code, input.named, input.source);
      if (missing !== null) missingByFile.set(id, missing);
      const needed = needs(file);
      if (needed !== null) needsByFile.set(id, needed);
    }
    const facts = sideFacts({
      commit: side.code,
      keyed,
      change,
      conditioned,
      forced,
      missingImport: missingByFile,
      needs: needsByFile,
    });
    const pending = new Map<string, KeyedFile>();
    for (const file of keyed) {
      const id = testFileId(file.ref);
      const state = decide(facts.side, facts.file(file.ref));
      if (state.state === "to run") pending.set(id, file);
      else files.set(id, proofWords(state, words));
    }
    const run = async (refs: readonly TestFileRef[]) => {
      const toRun = refs
        .map((ref) => pending.get(testFileId(ref)))
        .filter((f): f is KeyedFile => f !== undefined && !files.has(testFileId(f.ref)));
      if (toRun.length === 0) return;
      ran += await runFiles(input, checkout, toRun, change, files);
    };
    const open: OpenSide = {
      keyed,
      admit: async () => {},
      run,
    };
    value = await body(open);
  };
  const left = Math.max(1, input.deadline - performance.now());
  const listed = input.listed === true;
  const keys = await sideKeys({
    ...input.keying,
    root: input.root,
    code: side.code,
    tests: side.tests,
    files: input.files,
    also: input.also,
    listed,
    // Row 023-21: removed test-side paths leave the checkout and its expected tree, as hidden ones do.
    hidden: [...hiddenInRepository(input.conditions), ...(input.removed ?? [])],
    beforeRemove,
    installTimeoutMs: Math.min(INSTALL_TIMEOUT_MS, left),
  });
  const keyedRefs = keyedFiles.map((f) => f.ref);
  // Listed by the checkout: the keyed files, and a named path no runner there lists.
  const refs = listed ? [...keyedRefs, ...unlistedOf(input.files, keyedRefs)] : input.files;
  const after = sideFacts({
    commit: side.code,
    keyed: keyedFiles,
    keys,
    change: changed,
    conditioned,
    forced,
    missingImport: missingByFile,
    needs: needsByFile,
  });
  for (const ref of refs) {
    const id = testFileId(ref);
    if (files.has(id)) continue;
    files.set(id, proofWords(decide(after.side, after.file(ref)), words));
  }
  const checkoutMs = Math.round(performance.now() - started);
  return { files, refs, ran, changed, checkoutMs, value };
}

/** D5.1, D5.2: `input.files` on one side, read from the store or run. */
export async function runSide(input: SideInput): Promise<SideAnswer> {
  return withSide(input, (open) => open.run(open.keyed.map((f) => f.ref)));
}

/** The named files whose path no runner in the checkout listed, each as it was named. */
function unlistedOf(named: readonly TestFileRef[], keyed: readonly TestFileRef[]): TestFileRef[] {
  return named.filter((ref) => !keyed.some((k) => k.path === ref.path));
}
