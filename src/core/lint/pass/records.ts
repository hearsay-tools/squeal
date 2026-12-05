import type { EpochMs, RelativePath, RevisionNumber, WorktreeId } from "../../types/common.js";
import type { CheckKey, FileHash } from "../../types/keys.js";
import type { LintTool } from "../../types/lint.js";
import type { LintMetaRepo } from "../store/types.js";
import type { KeyInputs } from "./keys.js";

/*
 * The lint pass's own facts per worktree, in the lint store's `meta` table
 * (017-03's notes: the schema stays v1), each under a `lint-` prefix. Each is JSON; one that does not
 * parse reads as absent, so the next pass keys again.
 *
 * Each tool's pass keeps its own (D11), under its scope (`lintScope`): the
 * worktree's id for ESLint, so ESLint's records are the release before's,
 * and `<id>:<tool>` for another tool. The keying record alone is the
 * worktree's, written by every tool's pass: a delivery's summary and the
 * D8 cut follow the last keying of any tool.
 */

/** The id a tool's pass keys its records under; ESLint's is the worktree's own. */
export const lintScope = (worktreeId: WorktreeId, tool: LintTool): string =>
  tool === "eslint" ? worktreeId : `${worktreeId}:${tool}`;

/** D7 step 2: the revision the pass last keyed at, and the environment it keyed with. */
export interface LintCursor {
  readonly revision: RevisionNumber;
  readonly environment: string;
}

/** D5: the program segment whole-program files were keyed at, and those files. */
export interface LintProgram {
  readonly segment: string;
  readonly files: readonly RelativePath[];
  /** The extensions ESLint lints beside the module ones: the segment holds their files' blobs. */
  readonly extensions: readonly string[];
}

/**
 * Row 019-21 (review 0.1.396 B2): the inputs the cursor's keys were made
 * of, written with the cursor, so a commit's report can tell a result made
 * under its own config from one made under a config left unstaged.
 * `environment` is the cursor's: a record beside another cursor (an older
 * daemon's keying) is no evidence.
 */
export interface LintInputs extends KeyInputs {
  readonly environment: string;
}

/**
 * D8: the last keying of every file, `first` or `config`, numbered. Its
 * files lint with no transition, so this is the only trace a delivery's
 * summary line can follow: a config keying whose keys all hit, or a nested
 * config's, moves no other record.
 */
export interface LintKeying {
  /** 1 for the worktree's first keying, one more at each after it. */
  readonly seq: number;
  readonly mode: "first" | "config";
  readonly revision: RevisionNumber;
  readonly at: EpochMs;
  /**
   * The worktree's newest transition id when it ran: a transition after it
   * was judged under the keying's config, one before it may not be (D8
   * Blocking).
   */
  readonly transition: number;
}

export const cursorKey = (worktreeId: WorktreeId) => `lint-cursor:${worktreeId}`;
export const keyingKey = (worktreeId: WorktreeId) => `lint-keying:${worktreeId}`;
/** Paths a first or config keying left pending: linted with no transition (D2's last row). */
export const quietKey = (worktreeId: WorktreeId) => `lint-quiet:${worktreeId}`;
/**
 * Row 017-37 (gh-238): quiet paths the revisions since their keying changed.
 * They lint as an edit's part, outside the background ceiling, and still
 * record no transition. Read with the quiet set: a path that left it is no
 * longer one of them.
 */
export const editedKey = (worktreeId: WorktreeId) => `lint-edited:${worktreeId}`;
export const programKey = (worktreeId: WorktreeId) => `lint-program:${worktreeId}`;
export const inputsKey = (worktreeId: WorktreeId) => `lint-inputs:${worktreeId}`;
/** Spec 019 D5 step 1 (row 019-22): paths a commit or request released for a tool held for a commit. */
export const releaseKey = (worktreeId: WorktreeId) => `lint-release:${worktreeId}`;
/**
 * Row 019-43 (lessons Round 3 P12, review 0.1.402 B1): the paths a commit
 * released, each at its blob, kept while the file is that blob. Their
 * results are news, as an edit's are (`commit-news.ts`).
 */
export const committedKey = (worktreeId: WorktreeId) => `lint-committed:${worktreeId}`;
/**
 * Row 019-43: present while a lint group at `commit` holds the tool, so
 * status reads which pending checks wait for a commit without the policy.
 * Row 019-45: or at `pause` or `stop`, with the group's moment (`moment.ts`).
 */
export const heldKey = (worktreeId: WorktreeId) => `lint-held:${worktreeId}`;
/**
 * Row 017-41 (gh-140): each path a part D3's guard ended once, at the key it
 * was linted at. It waits, `pending`, for one retry; a second timeout at
 * that key reads `unknown`. A result of any other kind drops it.
 */
export const timeoutsKey = (worktreeId: WorktreeId) => `lint-timeouts:${worktreeId}`;
/** D9: why the provider is off, for status (wave 2); absent while it is on. */
export const offKey = (worktreeId: WorktreeId) => `lint-off:${worktreeId}`;
/** D9: why the last keying failed, as a config that does not load; absent once one keys. */
export const failedKey = (worktreeId: WorktreeId) => `lint-failed:${worktreeId}`;
/** D9: how many keyings failed, one more at each, so each failed pass is told once (wave 2). */
export const failuresKey = (worktreeId: WorktreeId) => `lint-failures:${worktreeId}`;
/** D9: how many times lint went off, one more at each, so each is told once (wave 2). */
export const offsKey = (worktreeId: WorktreeId) => `lint-offs:${worktreeId}`;

function parse(text: string | null): unknown {
  if (text === null) return null;
  try {
    return JSON.parse(text);
  } catch {
    return null;
  }
}

export function readCursor(meta: LintMetaRepo, worktreeId: WorktreeId): LintCursor | null {
  const raw = parse(meta.get(cursorKey(worktreeId))) as Partial<LintCursor> | null;
  if (typeof raw?.revision !== "number" || typeof raw.environment !== "string") return null;
  return { revision: raw.revision, environment: raw.environment };
}

export function writeCursor(meta: LintMetaRepo, worktreeId: WorktreeId, cursor: LintCursor) {
  meta.set(cursorKey(worktreeId), JSON.stringify(cursor));
}

export function readInputs(meta: LintMetaRepo, worktreeId: WorktreeId): LintInputs | null {
  const raw = parse(meta.get(inputsKey(worktreeId))) as Partial<LintInputs> | null;
  const { environment, files, installed } = raw ?? {};
  if (typeof environment !== "string" || typeof installed !== "boolean") return null;
  if (!Array.isArray(files)) return null;
  const pairs: [RelativePath, FileHash | null][] = [];
  for (const entry of files as unknown[]) {
    if (!Array.isArray(entry) || entry.length !== 2) return null;
    const [path, blob] = entry as unknown[];
    if (typeof path !== "string" || (blob !== null && typeof blob !== "string")) return null;
    pairs.push([path, blob]);
  }
  return { environment, files: pairs, installed };
}

/** Writes the record when it changed: an edit's keying keeps it as it was. */
export function writeInputs(meta: LintMetaRepo, worktreeId: WorktreeId, inputs: LintInputs) {
  const { environment, files, installed } = inputs;
  writeReason(meta, inputsKey(worktreeId), JSON.stringify({ environment, files, installed }));
}

export function readKeying(meta: LintMetaRepo, worktreeId: WorktreeId): LintKeying | null {
  const raw = parse(meta.get(keyingKey(worktreeId))) as Partial<LintKeying> | null;
  const { seq, mode, revision, at, transition } = raw ?? {};
  const numbers = [seq, revision, at, transition];
  if (!numbers.every((n) => typeof n === "number")) return null;
  if (mode !== "first" && mode !== "config") return null;
  return { seq, mode, revision, at, transition } as LintKeying;
}

/** Records a first or config keying, numbered one after the last. */
export function writeKeying(
  meta: LintMetaRepo,
  worktreeId: WorktreeId,
  keying: Omit<LintKeying, "seq">,
): void {
  const seq = (readKeying(meta, worktreeId)?.seq ?? 0) + 1;
  meta.set(keyingKey(worktreeId), JSON.stringify({ seq, ...keying }));
}

/** Row 019-22's form of a release record: each path with the blob it is released at. */
export function readBlobs(meta: LintMetaRepo, key: string): Map<RelativePath, FileHash> {
  const raw = parse(meta.get(key));
  if (typeof raw !== "object" || raw === null || Array.isArray(raw)) return new Map();
  const entries = Object.entries(raw as Record<string, unknown>);
  return new Map(entries.filter((e): e is [string, string] => typeof e[1] === "string"));
}

/** Writes a release record, or deletes it when it holds no path. */
export function writeBlobs(
  meta: LintMetaRepo,
  key: string,
  blobs: ReadonlyMap<RelativePath, FileHash>,
): void {
  if (blobs.size === 0) meta.delete(key);
  else meta.set(key, JSON.stringify(Object.fromEntries(blobs)));
}

/**
 * A commit's path (row 019-43): its committed blob, and the keying
 * (`LintKeying.seq`) whose cut its result was last given a transition
 * after; 0 while it waits to lint or was never looked at.
 */
export interface CommittedPath {
  readonly blob: FileHash;
  readonly seq: number;
}

/** `lint-committed:<scope>`, each path as `[blob, seq]`; a bare blob reads with `seq` 0. */
export function readCommitted(meta: LintMetaRepo, scope: string): Map<RelativePath, CommittedPath> {
  const raw = parse(meta.get(committedKey(scope)));
  if (typeof raw !== "object" || raw === null || Array.isArray(raw)) return new Map();
  const paths = new Map<RelativePath, CommittedPath>();
  for (const [path, value] of Object.entries(raw as Record<string, unknown>)) {
    if (typeof value === "string") paths.set(path, { blob: value, seq: 0 });
    const [blob, seq] = Array.isArray(value) ? value : [];
    if (typeof blob === "string" && typeof seq === "number") paths.set(path, { blob, seq });
  }
  return paths;
}

/** Writes the commit's paths when they changed, or deletes the record when it holds none. */
export function writeCommitted(
  meta: LintMetaRepo,
  scope: string,
  paths: ReadonlyMap<RelativePath, CommittedPath>,
): void {
  const pairs = [...paths].map(([path, { blob, seq }]) => [path, [blob, seq]]);
  writeReason(
    meta,
    committedKey(scope),
    pairs.length === 0 ? null : JSON.stringify(Object.fromEntries(pairs)),
  );
}

/** Row 017-41: `timeoutsKey`'s paths, each at the key it timed out at. */
export function readTimeouts(meta: LintMetaRepo, scope: string): Map<RelativePath, CheckKey> {
  return readBlobs(meta, timeoutsKey(scope));
}

/** Writes the record when it changed, or deletes it when it holds no path. */
export function writeTimeouts(
  meta: LintMetaRepo,
  scope: string,
  paths: ReadonlyMap<RelativePath, CheckKey>,
): void {
  const sorted = [...paths].sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0));
  writeReason(
    meta,
    timeoutsKey(scope),
    sorted.length === 0 ? null : JSON.stringify(Object.fromEntries(sorted)),
  );
}

export function readQuiet(meta: LintMetaRepo, worktreeId: WorktreeId): Set<RelativePath> {
  return readPaths(meta, quietKey(worktreeId));
}

export function writeQuiet(
  meta: LintMetaRepo,
  worktreeId: WorktreeId,
  quiet: ReadonlySet<RelativePath>,
) {
  writePaths(meta, quietKey(worktreeId), quiet);
}

/** Row 017-37: the quiet paths an edit changed (`editedKey`), those still quiet only. */
export function readEdited(meta: LintMetaRepo, scope: string): Set<RelativePath> {
  const quiet = readQuiet(meta, scope);
  return new Set([...readPaths(meta, editedKey(scope))].filter((p) => quiet.has(p)));
}

export function writeEdited(meta: LintMetaRepo, scope: string, edited: ReadonlySet<RelativePath>) {
  writePaths(meta, editedKey(scope), edited);
}

function readPaths(meta: LintMetaRepo, key: string): Set<RelativePath> {
  const raw = parse(meta.get(key));
  return new Set(Array.isArray(raw) ? raw.filter((p) => typeof p === "string") : []);
}

function writePaths(meta: LintMetaRepo, key: string, paths: ReadonlySet<RelativePath>) {
  if (paths.size === 0) meta.delete(key);
  else meta.set(key, JSON.stringify([...paths].sort()));
}

export function readProgram(meta: LintMetaRepo, worktreeId: WorktreeId): LintProgram {
  const raw = parse(meta.get(programKey(worktreeId))) as Partial<LintProgram> | null;
  if (typeof raw?.segment !== "string" || !Array.isArray(raw.files)) {
    return { segment: "", files: [], extensions: [] };
  }
  const strings = (list: unknown) =>
    Array.isArray(list) ? list.filter((p): p is string => typeof p === "string") : [];
  return { segment: raw.segment, files: strings(raw.files), extensions: strings(raw.extensions) };
}

export function writeProgram(meta: LintMetaRepo, worktreeId: WorktreeId, program: LintProgram) {
  meta.set(
    programKey(worktreeId),
    JSON.stringify({
      ...program,
      files: [...program.files].sort(),
      extensions: [...program.extensions].sort(),
    }),
  );
}

/** The number under `key`; 0 when none is written or it does not parse. */
export function readCount(meta: LintMetaRepo, key: string): number {
  const value = parse(meta.get(key));
  return typeof value === "number" ? value : 0;
}

/** One more under `key`. */
export function countOne(meta: LintMetaRepo, key: string): void {
  meta.set(key, JSON.stringify(readCount(meta, key) + 1));
}

/** Row 019-43: a commit's paths need no provenance once lint runs at each edit again. */
export function forgetCommitted(meta: LintMetaRepo, scope: string): void {
  if (meta.get(committedKey(scope)) !== null) meta.delete(committedKey(scope));
}

/**
 * D11: a tool left `lint.tools`: its pass's records go, so its next pass is
 * a first keying. The counts stay: a consumer's mark compares with them.
 */
export function forgetRecords(meta: LintMetaRepo, scope: string): void {
  const keys = [
    cursorKey,
    quietKey,
    editedKey,
    programKey,
    inputsKey,
    offKey,
    failedKey,
    timeoutsKey,
  ];
  for (const key of [...keys, releaseKey, committedKey, heldKey]) meta.delete(key(scope));
}

/** D11: an off reason that says the tool is not installed (D3 step 1, D11 Discovery). */
export const isNotInstalled = (reason: string) => /^no (ESLint|oxlint) installed in /.test(reason);

/**
 * D9: why lint is off, or `null` once it is on; a new off reason counts one
 * more under `offsKey`, so a delivery tells it once. D11: another tool's
 * "not installed" is no notice: the surfaces leave it out while a tool
 * lints, and ESLint's reason is told when none does.
 */
export function writeOff(
  meta: LintMetaRepo,
  worktreeId: WorktreeId,
  reason: string | null,
  tool: LintTool = "eslint",
) {
  const key = offKey(worktreeId);
  const notice = tool === "eslint" || reason === null || !isNotInstalled(reason);
  if (reason !== null && meta.get(key) !== reason && notice) countOne(meta, offsKey(worktreeId));
  writeReason(meta, key, reason);
}

/** Writes a reason under `key`, or deletes it with `null`. */
export function writeReason(meta: LintMetaRepo, key: string, reason: string | null) {
  if (reason === null) meta.delete(key);
  else if (meta.get(key) !== reason) meta.set(key, reason);
}
