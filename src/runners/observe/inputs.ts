import { createHash } from "node:crypto";
import { existsSync, readFileSync, statSync } from "node:fs";
import { dirname, join, sep } from "node:path";
import { compare } from "../../core/fs/compare.js";
import { gitDirOf } from "../../core/fs/git-layout.js";
import type { WorktreePaths } from "../../core/fs/worktree-paths.js";
import { testFileId } from "../../core/keys/reverse-index.js";
import type { AbsolutePath, RelativePath } from "../../core/types/common.js";
import type { TestFileRef } from "../../core/types/keys.js";
import type { ObservedInputs } from "../../core/types/runner.js";
import { outsideOf } from "./outside.js";
import { type RecordedFile, withFolders } from "./read.js";

/**
 * What each of `completed` was observed to read (spec 001 D3, D4), from the
 * recorder's files: project paths outside `node_modules`, a path the run
 * wrote left out, a directory that was only stat'ed or opened left out (its
 * content is no file to hash) except the worktree's `.git`, keyed by kind,
 * and a listed directory kept as a listing, a recursive one among
 * `recursive` too. `written` names the directories the run wrote, created
 * (`mkdtemp` too) or removed that hold a kept path or listing, for the core's
 * written-directory bound (spec 016 D4), `temporary` those that
 * `mkdtemp` named, or whose name holds a value of `randomUUID`, kept paths
 * among them (032-784), `unshown` that no listing which is in no field can have shown one of
 * these (032-1424), `made` those that a `mkdir` made new and that no other test file
 * of the run used (032-1308). `direct` names the kept paths a
 * process the test file started loaded, which put the file in `direct`
 * (spec 016 D4, row 016-22). `rewritten` names the paths the run read and
 * also wrote, which `paths` leaves out, whatever stands there after the run,
 * for the core to key the ones git tracks as files (row 023-47), `unlisted`
 * the directories of them whose names the run did not ask for (032-784).
 * `verifiedScratch` narrows `rewritten` to a matching read after a write
 * below a written folder, or the removed `mkdtemp` folder around one (032-1136).
 * `absent` names the kept paths that were not there when a load looked for them, and that
 * nothing else asked for (032-886).
 * `outside` names the modules loaded from outside the worktree (032-880).
 * `gitKind` says that `.git` was asked for its presence or kind alone (032-787),
 * `gitLook` what else was asked of it or of a name below it (032-872), and the `HEAD`
 * that stood there (032-1021).
 * Files of two projects at one path share their observations: the recorder
 * attributes by path.
 */
export function observedInputs(
  recorded: ReadonlyMap<AbsolutePath, RecordedFile>,
  completed: readonly TestFileRef[],
  paths: WorktreePaths,
): ObservedInputs[] {
  const out: ObservedInputs[] = [];
  const git = paths.toAbsolute(".git");
  let now: ReturnType<typeof repositoryNow> | undefined;
  const directories = new Map<AbsolutePath, boolean>();
  const isDirectory = (abs: AbsolutePath) => {
    let known = directories.get(abs);
    if (known === undefined) {
      try {
        known = statSync(abs, { throwIfNoEntry: false })?.isDirectory() === true;
      } catch {
        known = false; // a link that nobody can follow
      }
      directories.set(abs, known);
    }
    return known;
  };
  const used = new Map<AbsolutePath, Set<string>>();
  /** 032-1308: of what `testFile` made new, the folders that no other test file wrote or read. */
  const madeAlone = (testFile: TestFileRef): Set<AbsolutePath> => {
    const own = paths.toAbsolute(testFile.path);
    const made = recorded.get(own)?.made;
    // Two projects ran it, and one record holds what both did.
    if (!made || completed.filter((each) => each.path === testFile.path).length > 1)
      return new Set();
    const alone = new Set(made);
    for (const [file, entry] of recorded) {
      if (file === own) continue;
      let folders = used.get(file);
      if (folders === undefined) {
        folders = new Set();
        for (const each of [entry.written, entry.paths, entry.listed, entry.missed])
          withFolders(folders, each);
        used.set(file, folders);
      }
      for (const folder of alone) if (folders.has(folder)) alone.delete(folder);
    }
    return alone;
  };
  for (const testFile of completed) {
    const entry = recorded.get(paths.toAbsolute(testFile.path));
    if (entry === undefined) continue;
    const relative = (set: Iterable<AbsolutePath>, keep: (abs: AbsolutePath) => boolean) => {
      const kept = new Set<RelativePath>();
      for (const abs of set) {
        if (entry.written.has(abs) || !paths.isProjectFile(abs) || !keep(abs)) continue;
        const path = paths.toRelative(abs);
        if (path !== null) kept.add(path);
      }
      return [...kept].sort(compare);
    };
    // The worktree's `.git` keys by its kind, a directory too (task 001-262).
    const asked = new Set([...entry.paths, ...entry.missed]);
    const read = relative(asked, (abs) => abs === git || !isDirectory(abs));
    // Row 032-910: the worktree itself is a listing too, `""`, though it is no project file.
    // Never a recursive one: `.git` is below it, and a tree with that in it gets no result.
    const top = entry.listed.has(paths.root) ? [""] : [];
    const listed = [...top, ...relative(entry.listed, () => true)];
    const recursive = relative(entry.recursive, () => true);
    const rewritten = rewrittenOf(asked, entry.written, paths);
    const outside = outsideOf(entry.outside, paths);
    // Also of a name that the run only wrote and read back (032-1220).
    const named = [...read, ...listed, ...rewritten];
    // Row 032-872: a name below `.git` is a look into it, also when nothing asked for `.git`
    // itself. A command that got only that name (`rsync --exclude .git`) may never look.
    const looked =
      entry.used.has(git) &&
      (named.concat(recursive).includes(".git" as RelativePath) ||
        [...entry.looks].some((look) => look.includes(" .git/")));
    if (named.length + outside.length > 0 || looked) {
      const written = writtenAbove([...read, ...listed], entry.written, paths);
      const among = (set: ReadonlySet<AbsolutePath>) =>
        [
          ...new Set([
            ...writtenAbove(named, set, paths),
            ...named.filter((path) => set.has(paths.toAbsolute(path))),
          ]),
        ].sort(compare);
      const temporary = among(entry.temporary);
      const unshown = temporary.length > 0 && isUnshown(temporary, entry, paths);
      const made = among(madeAlone(testFile));
      // A folder that `mkdtemp` named has to be gone, with what the run wrote there.
      const proven = (abs: AbsolutePath): boolean =>
        entry.verified?.has(abs) === true &&
        !entry.missed.has(abs) &&
        !entry.modules.has(abs) &&
        [...entry.temporary].every((top) => !abs.startsWith(`${top}${sep}`) || proven(top));
      const verifiedScratch =
        entry.recursive.size > 0 ? [] : rewritten.filter((path) => proven(paths.toAbsolute(path)));
      const direct = read.filter((path) => entry.direct.has(paths.toAbsolute(path)));
      const modules = read.filter((path) => entry.modules.has(paths.toAbsolute(path)));
      // A listing of a directory the run wrote is in no other field.
      const unlisted = rewritten.filter((path) => {
        const abs = paths.toAbsolute(path);
        return isDirectory(abs) && !entry.listed.has(abs) && !entry.recursive.has(abs);
      });
      if (looked) now ??= repositoryNow(paths.root);
      const absent = read.filter((path) => !entry.paths.has(paths.toAbsolute(path)));
      out.push({
        testFile,
        paths: read,
        directories: listed,
        ...(recursive.length > 0 ? { recursive } : {}),
        ...(written.length > 0 ? { written } : {}),
        ...(temporary.length > 0 ? { temporary } : {}),
        ...(unshown ? { unshown } : {}),
        ...(made.length > 0 ? { made } : {}),
        ...(absent.length > 0 ? { absent } : {}),
        ...(rewritten.length > 0 ? { rewritten } : {}),
        ...(verifiedScratch.length > 0 ? { verifiedScratch } : {}),
        ...(unlisted.length > 0 ? { unlisted } : {}),
        ...(direct.length > 0 ? { direct } : {}),
        ...(modules.length > 0 ? { modules } : {}),
        ...(read.includes(".git") && !looked ? { gitKind: true } : {}),
        ...(now !== undefined && looked ? { gitLook: gitLookOf(entry, now) } : {}),
        ...(outside.length > 0 ? { outside } : {}),
      });
    }
  }
  return out;
}

/** Each value with what it is after the run, so one that moved has two. */
function gitLookOf(entry: RecordedFile, now: ReturnType<typeof repositoryNow>) {
  const { configs, commits, unheld } = entry;
  return {
    looks: [...entry.looks].slice(0, 3),
    heads: [...new Set([...entry.heads, now.head])],
    ...(configs.size > 0 ? { configs: [...new Set([...configs, now.config])] } : {}),
    ...(commits.size > 0 ? { commits: [...new Set([...commits, now.commit])] } : {}),
    ...(unheld.size > 0 ? { unheld: [...unheld] } : {}),
  };
}

/** What the worktree's repository says, as `recorder.cjs` reads it at a look. */
function repositoryNow(root: AbsolutePath) {
  const read = (name: string): Buffer | null => {
    try {
      const dir = gitDirOf(root);
      return dir === null ? null : readFileSync(join(dir, name));
    } catch {
      return null;
    }
  };
  const text = (name: string) => read(name)?.toString("utf8").trim() ?? "none";
  const head = text("HEAD");
  const plain = !["commondir", "config.worktree", "reftable/tables.list"].some((name) =>
    existsSync(join(root, ".git", name)),
  );
  const config = read("config");
  return {
    head,
    config: !plain
      ? "other"
      : config === null
        ? "none"
        : createHash("sha1").update(config).digest("hex"),
    commit: head.startsWith("ref: ") ? text(head.slice("ref: ".length)) : "none",
  };
}

/**
 * Row 023-47: the project paths a run both `read` and wrote, created or
 * removed, worktree-relative and sorted. Whether the read came before the
 * write is not in this field, nor what kind the path was when read: a file the
 * run read, removed and replaced with a directory is a directory now (review
 * 0.1.598 B1), so what stands there after the run decides nothing. The core
 * keys the ones git tracks as files; a directory the run stat'ed and wrote
 * is none, a listing is not here.
 */
function rewrittenOf(
  read: ReadonlySet<AbsolutePath>,
  written: ReadonlySet<AbsolutePath>,
  paths: WorktreePaths,
): RelativePath[] {
  const out = new Set<RelativePath>();
  for (const abs of read) {
    if (!written.has(abs) || !paths.isProjectFile(abs)) continue;
    const path = paths.toRelative(abs);
    if (path !== null) out.add(path);
  }
  return [...out].sort(compare);
}

/**
 * Is there nothing that can have shown the run a name beside one of `temporary`, and that the row
 * leaves out (032-1424)? That is a listing of a folder above it that the run also wrote, and each
 * of `shown`. On a disk that takes `Out` for `out` both names are one folder.
 */
function isUnshown(
  temporary: readonly RelativePath[],
  entry: RecordedFile,
  paths: WorktreePaths,
): boolean {
  const hidden = new Set<string>();
  for (const dir of entry.listed) if (entry.written.has(dir)) hidden.add(dir.toLowerCase());
  for (const dir of entry.shown) hidden.add(dir.toLowerCase());
  if (hidden.size === 0) return true;
  const own = new Set(temporary.map((path) => paths.toAbsolute(path).toLowerCase()));
  for (const path of own) {
    const above: string[] = [];
    for (let dir = dirname(path); dir !== dirname(dir); dir = dirname(dir)) above.push(dir);
    // What lies in a folder of the run's own says nothing of another run.
    if (!above.some((dir) => own.has(dir)) && above.some((dir) => hidden.has(dir))) return false;
  }
  return true;
}

/**
 * The paths of `written` that are directories above one of `kept`,
 * worktree-relative and sorted: what the core's written-directory bound
 * reads (spec 016 D4).
 */
export function writtenAbove(
  kept: readonly RelativePath[],
  written: ReadonlySet<AbsolutePath>,
  paths: WorktreePaths,
): RelativePath[] {
  if (written.size === 0) return [];
  const root = paths.toAbsolute("");
  const out = new Set<RelativePath>();
  for (const path of kept) {
    for (let dir = dirname(paths.toAbsolute(path)); dir.length > root.length; dir = dirname(dir)) {
      if (!written.has(dir)) continue;
      const relative = paths.toRelative(dir);
      if (relative !== null) out.add(relative);
    }
  }
  return [...out].sort(compare);
}

/**
 * A warm-up's reads (task 001-312, with spec 005): `observed` with an empty
 * entry for each of `completed` it lacks, so every file the recorder
 * watched is named and a file without one was not observed.
 */
export function readsOfEvery(
  observed: readonly ObservedInputs[],
  completed: readonly TestFileRef[],
): ObservedInputs[] {
  const named = new Set(observed.map((o) => testFileId(o.testFile)));
  const empty = completed
    .filter((testFile) => !named.has(testFileId(testFile)))
    .map((testFile) => ({ testFile, paths: [], directories: [] }));
  return [...observed, ...empty];
}
