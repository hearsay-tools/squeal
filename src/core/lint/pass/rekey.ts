import { extname } from "node:path";
import { setImmediate as nextTurn } from "node:timers/promises";
import type { EpochMs, RelativePath, RevisionNumber, WorktreeId } from "../../types/common.js";
import type { CheckKey } from "../../types/keys.js";
import type { LintCheckId, LintKnownState, LintTool, LintTransition } from "../../types/lint.js";
import type { Policy } from "../../types/policy.js";
import type { LintStore } from "../store/types.js";
import { grownByLint } from "./grown.js";
import {
  type JudgeAt,
  judgeRemoved,
  judgeResult,
  lintCheck,
  pendingState,
  unknownState,
} from "./judge.js";
import { type Keyed, type Keyer, YIELD_EVERY } from "./keyer.js";
import { environmentOf, holdsBlob, keyInputs, offeredSet, selectedSet } from "./keys.js";
import type { LintFileInputs } from "./provider.js";
import {
  countOne,
  failedKey,
  failuresKey,
  type LintCursor,
  type LintProgram,
  lintScope,
  readCursor,
  readEdited,
  readProgram,
  readQuiet,
  readTimeouts,
  writeCursor,
  writeEdited,
  writeInputs,
  writeKeying,
  writeProgram,
  writeQuiet,
  writeReason,
  writeTimeouts,
} from "./records.js";
import { isConfigOf } from "./refresh.js";
import type { LintPassReport, LintSource } from "./types.js";

export interface RekeyContext {
  readonly worktreeId: WorktreeId;
  /** The pass's tool (D11): it keys only that tool's checks, under its records' scope. */
  readonly tool: LintTool;
  readonly store: LintStore;
  readonly source: LintSource;
  readonly lint: Policy["lint"];
  readonly now: () => EpochMs;
  /** Row 019-35: called after the keying's transaction, its record. */
  readonly recorded: () => void;
  /** Row 017-29: the closure paths a lint call read first (`ProviderSession.readByLint`). */
  readonly readByLint: ReadonlySet<RelativePath>;
  /**
   * Row 011-302, as amended by row 017-36 (issue #274 F3.6): told `true`
   * once the provider's inputs settled, around the keying's work on the
   * main thread, and `false` after it. Never while the provider's child
   * processes or worker run.
   */
  readonly onKeying?: ((keying: boolean) => void) | undefined;
}

/** What a keying did, and what its parts take first. */
export interface Rekeyed extends Pick<LintPassReport, "mode" | "keyed" | "hits" | "stale"> {
  readonly transitions: number;
  /** D7 step 4: the revision's changed files; at a first pass, the latest revision's. */
  readonly first: ReadonlySet<RelativePath>;
  /** The changed program files, fed to the next lint call (017-04's contract). */
  readonly feed: readonly RelativePath[];
}

/** What a keying reads before it asks the provider. */
interface Plan {
  readonly mode: LintPassReport["mode"];
  readonly environment: string;
  readonly states: ReadonlyMap<RelativePath, LintKnownState>;
  readonly changed: readonly RelativePath[];
  /** The paths keyed again, sorted. */
  readonly candidates: readonly RelativePath[];
  readonly at: JudgeAt;
}

/**
 * Spec 017 D7 steps 1 to 3 at `latest`. With no cursor (`first`) or a
 * moved environment (`config`), every included file is keyed and none
 * records a transition (D2's last row, 015 D5's first count); else the
 * files the revisions since the cursor changed (`edit`). An environment
 * that moved only by closure files a lint call read first keys as an edit
 * (row 017-29, `grownByLint`). Each key is looked
 * up: a hit is the file's state with no lint, a miss reads `pending`. When
 * the program segment moved, every other whole-program file reads `stale`
 * with its outcome kept, keyed when it lints (D5). One transaction writes
 * it all with the cursor; `null` when nothing was due. Inputs the provider
 * refuses (D9) make the keyed files `unknown` and keep the cursor, so the
 * next pass keys them again.
 */
export async function rekey(
  ctx: RekeyContext,
  keyer: Keyer,
  latest: RevisionNumber,
): Promise<Rekeyed | null> {
  const scope = lintScope(ctx.worktreeId, ctx.tool);
  const program = readProgram(ctx.store.meta, scope);
  const plan =
    planOf(ctx, keyer, latest, readCursor(ctx.store.meta, scope)) ??
    programMoved(ctx, keyer, latest, program);
  if (plan === null) return null;
  let asked: Awaited<ReturnType<typeof inputsOf>>;
  try {
    asked = await inputsOf(ctx, keyer, plan, program.extensions);
  } catch (error) {
    failKeying(ctx, plan, error);
    return null;
  }
  ctx.onKeying?.(true);
  try {
    return await keyAsked(ctx, keyer, latest, plan, program, asked);
  } finally {
    ctx.onKeying?.(false);
  }
}

/** D7 steps 2 and 3 once the provider gave its inputs: the keys, their states, one transaction. */
async function keyAsked(
  ctx: RekeyContext,
  keyer: Keyer,
  latest: RevisionNumber,
  plan: Plan,
  program: LintProgram,
  asked: Awaited<ReturnType<typeof inputsOf>>,
): Promise<Rekeyed> {
  const { store, worktreeId, source } = ctx;
  const scope = lintScope(worktreeId, ctx.tool);
  const { mode, candidates } = plan;
  keyer.setExtensions(asked.extensions);
  const keys = await keyer.keys([...asked.inputs.keys()]);
  const whole = new Set(mode === "edit" ? program.files : []);
  for (const path of candidates) {
    if (keys.get(path)?.wholeProgram === true) whole.add(path);
    else whole.delete(path);
  }
  const segment = whole.size === 0 ? "" : keyer.segment;
  const taken = new Set(candidates);
  const others =
    mode === "edit" && segment !== program.segment ? [...whole].filter((p) => !taken.has(p)) : [];

  const writes = await judgeAll(ctx, plan, keys);
  const stale = staleOthers(statesOf(ctx, others), others, writes);
  store.transaction(() => {
    writes.commit(ctx, plan.at);
    writeCursor(store.meta, scope, { revision: latest, environment: plan.environment });
    // 019-21: what the cursor's keys were made of, for a commit's report.
    const inputs = keyInputs(keyer.basis, keyer.inputBlobOf);
    writeInputs(store.meta, scope, { environment: plan.environment, ...inputs });
    // D8: a delivery's summary follows this record once the keying's quiet files are linted.
    if (mode !== "edit") {
      const transition = store.transitions.lastId(worktreeId);
      writeKeying(store.meta, worktreeId, { mode, revision: latest, at: plan.at.now, transition });
    }
    writeProgram(store.meta, scope, {
      segment,
      files: [...whole],
      extensions: [...asked.extensions],
    });
    writeReason(store.meta, failedKey(scope), null);
  });
  ctx.recorded();
  const programFiles = new Set(keyer.basis.snapshot.program);
  return {
    mode,
    keyed: keys.size,
    hits: writes.hits,
    stale,
    transitions: writes.transitions.length,
    first: new Set(mode === "edit" ? plan.changed : source.changedPaths(latest - 1, latest)),
    // A new instance keeps the worker's TypeScript service: a config keying feeds them too.
    feed: plan.changed.filter((p) => programFiles.has(p) && keyer.blobOf(p)),
  };
}

/** The keying due at `latest`, or `null` when the cursor and its environment are current. */
function planOf(
  ctx: RekeyContext,
  keyer: Keyer,
  latest: RevisionNumber,
  cursor: LintCursor | null,
): Plan | null {
  const { worktreeId, source } = ctx;
  const environment = environmentOf(keyer.basis, ctx.lint, keyer.inputBlobOf);
  const changed =
    cursor === null || cursor.revision === latest
      ? []
      : source.changedPaths(cursor.revision, latest);
  // A nested config moves the computed config of every file below it: all re-key.
  const isConfig = isConfigOf(ctx.tool);
  const same = cursor?.environment === environment;
  const kept = same || (cursor !== null && grownByLint(ctx, keyer, cursor));
  const mode = cursor === null ? "first" : kept && !changed.some(isConfig) ? "edit" : "config";
  // A grown environment is written even with no revision since the cursor.
  if (mode === "edit" && same && cursor?.revision === latest) return null;
  // An edit reads the states of its own paths only: a pass per edit stays off the whole set.
  const states = statesOf(ctx, mode === "edit" ? changed : undefined);
  const all = mode === "edit" ? changed : [...source.files().map((f) => f.path), ...states.keys()];
  return {
    mode,
    environment,
    states,
    changed,
    candidates: [...new Set(all)].sort(),
    at: { worktreeId, tool: ctx.tool, revision: latest, now: ctx.now() },
  };
}

/**
 * An edit keying with no revision since the cursor, when the program
 * segment moved anyway: a lint report grew the program (017-04's contract),
 * and the whole-program files read `stale` (D5).
 */
function programMoved(
  ctx: RekeyContext,
  keyer: Keyer,
  latest: RevisionNumber,
  program: LintProgram,
): Plan | null {
  if (program.files.length === 0 || keyer.segment === program.segment) return null;
  const { worktreeId } = ctx;
  return {
    mode: "edit",
    environment: environmentOf(keyer.basis, ctx.lint, keyer.inputBlobOf),
    states: new Map(),
    changed: [],
    candidates: [],
    at: { worktreeId, tool: ctx.tool, revision: latest, now: ctx.now() },
  };
}

/** A worktree's states by path: of `paths`, or every one. */
function statesOf(
  ctx: RekeyContext,
  paths: readonly RelativePath[] | undefined,
): Map<RelativePath, LintKnownState> {
  if (paths?.length === 0) return new Map();
  const filter = paths === undefined ? { tool: ctx.tool } : { paths, tool: ctx.tool };
  return new Map(ctx.store.states.list(ctx.worktreeId, filter).map((s) => [s.check.path, s]));
}

/**
 * The inputs of the candidates Squeal checks, and the extensions ESLint
 * lints beside the module ones: an edit's add to those `known`, a first or
 * config keying's are learned again. A candidate the policy leaves out
 * whose extension is not known yet is offered too, only to learn whether
 * ESLint lints it: the segment holds every listed file of such an
 * extension, whatever the policy says (D5, review 0.1.348 B1). Rejects as
 * the provider does (D9).
 */
async function inputsOf(
  ctx: RekeyContext,
  keyer: Keyer,
  plan: Plan,
  known: readonly string[],
): Promise<{ inputs: Map<RelativePath, LintFileInputs>; extensions: Set<string> }> {
  const offered = plan.candidates.filter(offeredSet(ctx.source.ignored()));
  const selected = selectedSet(ctx.lint);
  const extensions = new Set(plan.mode === "edit" ? known : []);
  const picked = offered.filter(selected);
  // Issue #274 F3.2: the files offered only to learn their extension go in the same call.
  const extra = offered.filter((p) => !selected(p) && !holdsBlob(p, extensions));
  const all = await keyer.inputs([...picked, ...extra]);
  for (const path of all.keys()) if (!holdsBlob(path, extensions)) extensions.add(extname(path));
  const inputs = new Map<RelativePath, LintFileInputs>();
  for (const path of picked) {
    const given = all.get(path);
    if (given !== undefined) inputs.set(path, given);
  }
  return { inputs, extensions };
}

/** D9: the provider refused the inputs; each candidate with a state reads `unknown` with why. */
function failKeying(ctx: RekeyContext, plan: Plan, error: unknown): void {
  const reason = error instanceof Error ? error.message : String(error);
  const unknown = plan.candidates.flatMap((path) => {
    const prior = plan.states.get(path);
    return prior === undefined ? [] : [unknownState(prior, path, plan.at, reason)];
  });
  const scope = lintScope(ctx.worktreeId, ctx.tool);
  ctx.store.transaction(() => {
    ctx.store.states.upsertMany(unknown);
    writeReason(ctx.store.meta, failedKey(scope), reason);
    // Wave 2: each failed pass is one more, so each is told once while the failure lasts.
    countOne(ctx.store.meta, failuresKey(scope));
  });
  ctx.recorded();
}

/** The writes of one keying, made in one transaction with its cursor. */
class Writes {
  readonly states: LintKnownState[] = [];
  readonly removed: LintCheckId[] = [];
  readonly transitions: LintTransition[] = [];
  readonly used: [LintCheckId, CheckKey][] = [];
  /** Row 017-41 (review 0.1.762 B2): each miss at its key; a timeout entry at another key is dropped. */
  readonly missed = new Map<RelativePath, CheckKey>();
  /** Paths removed or resolved from a stored result: their timeout entries are dropped. */
  readonly settled = new Set<RelativePath>();
  hits = 0;

  constructor(
    readonly quiet: Set<RelativePath>,
    /** Row 017-37: the quiet paths an edit changed since their keying. */
    readonly edited: Set<RelativePath>,
  ) {}

  commit(ctx: RekeyContext, at: JudgeAt): void {
    const { store, worktreeId } = ctx;
    store.states.removeMany(worktreeId, this.removed);
    store.states.upsertMany(this.states);
    store.transitions.append(this.transitions);
    for (const [check, key] of this.used) store.results.use(check, key, at.now);
    const scope = lintScope(worktreeId, ctx.tool);
    writeQuiet(store.meta, scope, this.quiet);
    writeEdited(store.meta, scope, this.edited);
    this.#pruneTimeouts(ctx, scope);
  }

  /**
   * Row 017-41 (review 0.1.762 B2): a timeout entry lives as long as its
   * check's retry. A removed or excluded check, one a stored result
   * resolved, or one keyed at another key than the timed-out one has none
   * left; a miss at the timed-out key keeps it, for its retry.
   */
  #pruneTimeouts(ctx: RekeyContext, scope: string): void {
    if (this.settled.size === 0 && this.missed.size === 0) return;
    const timeouts = readTimeouts(ctx.store.meta, scope);
    if (timeouts.size === 0) return;
    let dropped = false;
    for (const [path, key] of timeouts) {
      const missed = this.missed.get(path);
      if (this.settled.has(path) || (missed !== undefined && missed !== key)) {
        timeouts.delete(path);
        dropped = true;
      }
    }
    if (dropped) writeTimeouts(ctx.store.meta, scope, timeouts);
  }
}

/**
 * Each candidate's next state: removed when ESLint no longer lints it or it
 * is gone, judged on a hit, `pending` on a miss. A first or config keying's
 * misses join the quiet set, and so record no transition when they lint.
 * A quiet miss the revisions since the cursor changed is also edited (row
 * 017-37): it lints as an edit's part, still quiet.
 */
async function judgeAll(
  ctx: RekeyContext,
  plan: Plan,
  keys: ReadonlyMap<RelativePath, Keyed>,
): Promise<Writes> {
  const { store, worktreeId } = ctx;
  const edit = plan.mode === "edit";
  const scope = lintScope(worktreeId, ctx.tool);
  const writes = new Writes(
    edit ? readQuiet(store.meta, scope) : new Set(),
    edit ? readEdited(store.meta, scope) : new Set(),
  );
  let count = 0;
  for (const path of plan.candidates) {
    // Issue #274 F3.5: no read here joins a transaction, so the event loop may run between them.
    if (++count % YIELD_EVERY === 0) await nextTurn();
    const prior = plan.states.get(path) ?? null;
    const keyed = keys.get(path);
    const cause = edit && !writes.quiet.has(path) ? "edit" : "config";
    if (keyed === undefined) {
      if (prior === null) continue;
      // D2: deleted or excluded while `fail` is resolved once; quietly in a config keying.
      const removal = cause === "edit" ? judgeRemoved(store.results, prior, plan.at) : null;
      if (removal !== null) writes.transitions.push(removal);
      writes.removed.push(prior.check);
      writes.settled.add(path);
      writes.quiet.delete(path);
      continue;
    }
    const result = store.results.get(lintCheck(path, ctx.tool), keyed.key);
    if (result === null) {
      writes.states.push(pendingState(prior, path, plan.at));
      writes.missed.set(path, keyed.key);
      if (!edit) writes.quiet.add(path);
      continue;
    }
    const judged = judgeResult(store.results, prior, result, keyed.blob, { ...plan.at, cause });
    writes.states.push(judged.state);
    if (judged.transition !== null) writes.transitions.push(judged.transition);
    writes.used.push([result.check, result.key]);
    writes.settled.add(path);
    writes.quiet.delete(path);
    writes.hits++;
  }
  for (const path of plan.changed) if (writes.quiet.has(path)) writes.edited.add(path);
  for (const path of writes.edited) if (!writes.quiet.has(path)) writes.edited.delete(path);
  return writes;
}

/** D5: whole-program files the edit did not change read `stale`, outcome kept; how many newly. */
function staleOthers(
  states: ReadonlyMap<RelativePath, LintKnownState>,
  others: readonly RelativePath[],
  writes: Writes,
): number {
  let stale = 0;
  for (const path of others) {
    const prior = states.get(path);
    if (prior === undefined || prior.stale || prior.outcome === "pending") continue;
    writes.states.push({ ...prior, stale: true });
    stale++;
  }
  return stale;
}
