import type { RelativePath } from "../../types/common.js";
import type { CheckKey, FileHash } from "../../types/keys.js";
import type { LintKnownState, LintResult, LintTransition } from "../../types/lint.js";
import { type Spoiled, spoiled } from "./held.js";
import { type JudgeAt, judgeResult, lintCheck, resultOf, unknownState } from "./judge.js";
import type { Keyer } from "./keyer.js";
import type { PartsContext } from "./parts.js";
import type { LintEnvironment, LintFileResult, LintRunReport } from "./provider.js";
import { lintScope, readTimeouts, writeTimeouts } from "./records.js";
import { movedOnDisk } from "./segment-disk.js";

/** What one part did. */
export interface LintedPart {
  readonly linted: number;
  readonly hits: number;
  readonly transitions: number;
  /** Why the provider turned itself off (D9), or `null`. */
  readonly off: string | null;
  /** The report named an input the keys did not hold: the next pass keys again (B3). */
  readonly grew: boolean;
  /** The worker held a miss's input at other bytes than its key: nothing was stored for it (wave 1.7 P2). */
  readonly spoiled: boolean;
  /** Row 017-41: files D3's guard ended for the first time at their key; still waiting, for the next part. */
  readonly retry: readonly RelativePath[];
}

/** A part's file at the bytes it is linted at; `key` is `null` for a feed file ESLint does not lint. */
export interface PartFile {
  readonly path: RelativePath;
  readonly text: string;
  readonly blob: FileHash;
  readonly key: CheckKey | null;
  /** D5: its key holds the program segment. */
  readonly wholeProgram: boolean;
}

/** A miss's answer: a result to store, or `unknown` with why (and whether D3's guard ended it). */
type Answer = LintResult | Extract<LintFileResult, { readonly unknown: string }>;

const NONE: LintedPart = {
  linted: 0,
  hits: 0,
  transitions: 0,
  off: null,
  grew: false,
  spoiled: false,
  retry: [],
};
const CLEAN: Spoiled = { spoiled: new Set(), unknown: new Map(), stuck: [] };

/**
 * One part. A file waiting to lint (`pending` or stale) whose key another
 * worktree linted since is a hit (goal 7); the misses and the part's feed
 * files go to the provider in one call. With `judged`, once every changed
 * program file is fed, each miss's result is stored at its key and judged;
 * a file it gives none for, or a call that throws, reads `unknown` with the
 * reason (D9). Without it the misses stay `pending` for a later part. A
 * feed file not waiting, or held for its group's moment, is fed only. A quiet file records no transition
 * (D2's last row) and leaves `quiet`, which the pass writes when its parts
 * end. One transaction writes the rest. On `LintOff` nothing is written and
 * the provider is closed. A report that names an input the keys did not
 * hold stores nothing for the files whose keys it moves, hits included:
 * they stay `pending` or stale for the next pass's keys (D5, review
 * 0.1.348 B3). So does a miss whose key holds a path the worker held at
 * other bytes after the call; one it read in a way it cannot hash reads
 * `unknown` (wave 1.7 P2). A miss D3's guard ended is left as it was, with
 * no transition, for a retry; at its second timeout at one key it reads
 * `unknown` (row 017-41, `timeoutsKey`).
 */
export async function lintFiles(
  ctx: PartsContext,
  keyer: Keyer,
  files: readonly PartFile[],
  judged: boolean,
  quiet: Set<RelativePath>,
): Promise<LintedPart> {
  const { store, worktreeId, tool } = ctx;
  const priors = new Map(
    store.states
      .list(worktreeId, { paths: files.map((f) => f.path), tool })
      .map((s) => [s.check.path, s]),
  );
  // A held path in the feed is fed only: it lints at its release (review 0.1.406 B1).
  const waiting = (f: PartFile) => {
    const prior = priors.get(f.path);
    if (f.key === null || ctx.held?.(f.path) === true) return false;
    return prior?.outcome === "pending" || prior?.stale === true;
  };
  const hits: [PartFile, LintResult][] = [];
  const misses: PartFile[] = [];
  for (const file of files.filter(waiting)) {
    const stored = store.results.get(lintCheck(file.path, tool), file.key as CheckKey);
    if (stored === null) misses.push(file);
    else hits.push([file, stored]);
  }
  const call = files.filter((f) => ctx.feed.has(f.path) || misses.includes(f));
  const asked = call.length === 0 ? null : await ask(ctx, keyer, call, misses);
  for (const file of call) ctx.feed.delete(file.path);
  if (asked !== null && "off" in asked) return { ...NONE, off: asked.off };
  const moved = (f: PartFile) =>
    asked?.grew.closure === true || (asked?.grew.program === true && f.wholeProgram);
  const bad = asked?.spoiled ?? CLEAN;
  const answers = judged && asked !== null ? kept(asked, misses, moved) : new Map();

  const at: JudgeAt = { worktreeId, tool, revision: ctx.latest, now: ctx.now() };
  const states: LintKnownState[] = [];
  const transitions: LintTransition[] = [];
  const judge = (file: PartFile, result: LintResult) => {
    const cause = quiet.has(file.path) ? "config" : "edit";
    const prior = priors.get(file.path) ?? null;
    const next = judgeResult(store.results, prior, result, file.blob, { ...at, cause });
    states.push(next.state);
    if (next.transition !== null) transitions.push(next.transition);
    quiet.delete(file.path);
  };
  const usable = hits.filter(([file]) => !moved(file));
  for (const [file, result] of usable) judge(file, result);
  const scope = lintScope(worktreeId, tool);
  const timeouts = readTimeouts(store.meta, scope);
  for (const [file] of usable) timeouts.delete(file.path);
  const { left, retry } = retried(timeouts, answers, misses);
  const stored: LintResult[] = [];
  for (const [path, answer] of left) {
    const file = misses.find((f) => f.path === path) as PartFile;
    if ("unknown" in answer) {
      states.push(unknownState(priors.get(path) ?? null, path, at, answer.unknown));
      continue;
    }
    // Judged before it is stored: the transition reads the result it was judged on.
    judge(file, answer);
    stored.push(answer);
  }
  store.transaction(() => {
    for (const result of stored) store.results.put(result, at.now);
    for (const [, result] of usable) store.results.use(result.check, result.key, at.now);
    store.states.upsertMany(states);
    store.transitions.append(transitions);
    writeTimeouts(store.meta, scope, timeouts);
  });
  const grew = asked?.grew.closure === true || asked?.grew.program === true;
  return {
    linted: left.size,
    hits: usable.length,
    transitions: transitions.length,
    off: null,
    grew,
    spoiled: bad.spoiled.size > 0,
    retry,
  };
}

/**
 * Row 017-41: `answers` less each miss D3's guard ended for the first time
 * at its key, which waits, as it was, for a retry. `timeouts` keeps that
 * key, and drops each other path answered: a second timeout at the same
 * key is left, to read `unknown`.
 */
function retried(
  timeouts: Map<RelativePath, CheckKey>,
  answers: ReadonlyMap<RelativePath, Answer>,
  misses: readonly PartFile[],
): { readonly left: Map<RelativePath, Answer>; readonly retry: RelativePath[] } {
  const left = new Map<RelativePath, Answer>();
  const retry: RelativePath[] = [];
  for (const [path, answer] of answers) {
    const key = misses.find((f) => f.path === path)?.key as CheckKey;
    if ("unknown" in answer && answer.timedOut === true && timeouts.get(path) !== key) {
      timeouts.set(path, key);
      retry.push(path);
      continue;
    }
    timeouts.delete(path);
    left.set(path, answer);
  }
  return { left, retry };
}

/**
 * The misses' answers a part stores: none whose key the report moved or
 * whose inputs the worker held at other bytes (P2); `unknown` for one whose
 * inputs it could not hash.
 */
function kept(
  asked: { readonly answers: ReadonlyMap<RelativePath, Answer>; readonly spoiled: Spoiled },
  misses: readonly PartFile[],
  moved: (file: PartFile) => boolean,
): Map<RelativePath, Answer> {
  const answers = new Map<RelativePath, Answer>();
  for (const [path, answer] of asked.answers) {
    const file = misses.find((f) => f.path === path) as PartFile;
    if (moved(file) || asked.spoiled.spoiled.has(path)) continue;
    const unknown = asked.spoiled.unknown.get(path);
    answers.set(path, unknown === undefined ? answer : { unknown });
  }
  return answers;
}

/**
 * The provider's lint of `call`: each miss's answer, whether the report
 * named a closure file or a program file the keys did not hold, and the
 * misses whose keys hold a path the worker held at other bytes. A call that
 * throws makes each miss `unknown` with its message (D9).
 */
async function ask(
  ctx: PartsContext,
  keyer: Keyer,
  call: readonly PartFile[],
  misses: readonly PartFile[],
): Promise<
  | {
      readonly answers: Map<RelativePath, Answer>;
      readonly grew: Grew;
      readonly spoiled: Spoiled;
    }
  | { readonly off: string }
> {
  let report: LintRunReport;
  try {
    const files = call.map(({ path, text, blob }) => ({ path, text, blob }));
    const given = await keyer.provider.lint(files);
    if ("off" in given) return ctx.session.turnOff(given.off, ctx.latest);
    report = given;
  } catch (error) {
    const reason = error instanceof Error ? error.message : String(error);
    const grew = { closure: false, program: false };
    const answers = new Map(misses.map((f) => [f.path, { unknown: reason }]));
    return { answers, grew, spoiled: CLEAN };
  }
  const env = ctx.session.observe(report);
  const grew = grown(keyer, env);
  const { snapshot } = keyer.basis;
  const keys = {
    closure: new Set([...snapshot.closure, ...snapshot.declaration.configFiles]),
    segment: (path: RelativePath) => keyer.holds(path),
    blobOf: keyer.inputBlobOf,
    settled: (path: RelativePath, blob: FileHash | null) => ctx.session.settled(path, blob),
  };
  const bad = await segmentChecked(ctx, keyer, report, misses, spoiled(env, keys, misses));
  ctx.session.stuck(bad.stuck);
  const version = keyer.basis.snapshot.declaration.toolVersion;
  const at = ctx.now();
  const answers = new Map<RelativePath, Answer>();
  for (const file of misses) {
    const given = report.results.get(file.path);
    if (given === undefined) answers.set(file.path, { unknown: "the provider gave no result" });
    else if ("unknown" in given) answers.set(file.path, given);
    else
      answers.set(
        file.path,
        resultOf(file.path, file.key as CheckKey, given.findings, version, at, ctx.tool),
      );
  }
  return { answers, grew, spoiled: bad };
}

/**
 * `bad` with every whole-program miss spoiled when the report names no
 * program and a file the segment holds moved on disk (`movedOnDisk`).
 */
async function segmentChecked(
  ctx: PartsContext,
  keyer: Keyer,
  report: LintRunReport,
  misses: readonly PartFile[],
  bad: Spoiled,
): Promise<Spoiled> {
  const whole = misses.filter((m) => m.wholeProgram).map((m) => m.path);
  if (report.program.length > 0 || whole.length === 0) return bad;
  const moved = await movedOnDisk(ctx.root, ctx.format, keyer.segmentFiles());
  return moved === null ? bad : { ...bad, spoiled: new Set([...bad.spoiled, ...whole]) };
}

/**
 * Which keys a report's inputs moved: every key for a closure file they did
 * not hold, a whole-program key for a program file the segment did not hold.
 */
interface Grew {
  readonly closure: boolean;
  readonly program: boolean;
}

function grown(keyer: Keyer, report: LintEnvironment): Grew {
  const closure = new Set(keyer.basis.snapshot.closure);
  return {
    closure: report.closure.some((p) => !closure.has(p)),
    program: report.program.some((p) => !keyer.holds(p)),
  };
}

/** D9: inputs the provider refused make the part's waiting files `unknown` with why; held ones wait. */
export function unknownPart(
  ctx: PartsContext,
  paths: readonly RelativePath[],
  reason: string,
): LintedPart {
  const { store, worktreeId, tool } = ctx;
  const at: JudgeAt = { worktreeId, tool, revision: ctx.latest, now: ctx.now() };
  const states = store.states
    .list(worktreeId, { paths, tool })
    .filter((s) => (s.outcome === "pending" || s.stale) && ctx.held?.(s.check.path) !== true)
    .map((s) => unknownState(s, s.check.path, at, reason));
  store.states.upsertMany(states);
  for (const path of paths) ctx.feed.delete(path);
  return NONE;
}
