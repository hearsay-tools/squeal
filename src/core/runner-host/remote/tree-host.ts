import { createHash } from "node:crypto";
import { existsSync, readFileSync, statSync } from "node:fs";
import {
  chmod,
  lstat,
  mkdir,
  readdir,
  readFile,
  readlink,
  realpath,
  rename,
  rm,
  symlink,
  writeFile,
} from "node:fs/promises";
import { basename, dirname, join } from "node:path";
import { installedDependenciesFingerprint } from "../../keys/environment.js";
import { HostEnds } from "../protocol.js";
import type { ManagerTools } from "./package-manager.js";
import { runSetup, type SetupAnswer } from "./remote-setup.js";
import { materializeFromGit } from "./tree-git.js";
import { installTree, LOCKFILES } from "./tree-install.js";
import { hostRuns, locked } from "./tree-lock.js";
import {
  handOver,
  holds,
  markDirty,
  readOwner as readTreeOwner,
  sweepDirty,
  type TreeHold,
  type TreeOwner,
} from "./tree-owner.js";
import {
  type HostCore,
  type InstallAnswer,
  insideRoot,
  LOG_BYTES,
  type TreeAnswer,
  type TreeEntry,
  type TreeWrite,
  treeBlob,
  unpackFiles,
  type WireLog,
} from "./tree-wire.js";

/*
 * Spec 021 D10 (row 021-13): the host's side of a remote tree. A host
 * started with `--tree` owns its root: a directory under the remote cache,
 * one per local worktree, which only the daemon's messages change. It
 * writes nothing outside the root, removes only what it wrote (its record,
 * `files.json` beside the root), and installs the project's dependencies
 * from the lockfile when the lockfile's blob differs from its last install
 * or that install changed since (`tree-install.ts`).
 * A local host has no tree and refuses these messages: it never writes into
 * a worktree.
 *
 * Spec 026 D8.1 (row 026-11): several hosts may share a tree, as a slow
 * lane's beside the runner's own. Each keeps its runs' logs under its own
 * process id and removes only its own ended runs' and those of a host no
 * longer running. A file's or the record's next copy is written under a
 * name of this host's own before it replaces the old one, and one host at
 * a time installs (`install.lock`, taken over from a host that died, and
 * removed only by the host that holds it: review 0.1.617 B2).
 *
 * Spec 026 D16.4 (row 026-47): the first `tree` request names its owner,
 * the claimant worktree; another owner's leftovers go first (`tree-owner.ts`),
 * the record keeps only what is on disk as it says, and a hand-over that
 * removed a path drops the install's record, so the install runs again.
 *
 * Spec 030 D4 (row 030-02): a `squeal exec` marks the tree `dirty` before its
 * command (`markDirty`) and sweeps it after (`sweepDirty`); a crashed one is
 * swept at the same owner's next attach. Both keep the install's record:
 * `tree-install.ts` installs again only when the dependencies changed.
 */

/** What the host answers of its tree. */
export interface TreeHost {
  readonly root: string;
  /** D16.4: with `owner`, the leftovers of another owner go first. */
  tree(entries: readonly TreeEntry[], owner?: TreeOwner): Promise<TreeAnswer>;
  write(write: TreeWrite): Promise<void>;
  blobs(paths: readonly string[]): Promise<Record<string, string | null>>;
  install(): Promise<InstallAnswer>;
  /**
   * Spec 026 D13.1 (row 026-35): the tree's script at `path`, run unless its
   * content's mark is in the machine's `<remote cache>/squeal/setup`.
   */
  setup(path: string): Promise<SetupAnswer>;
  /** A directory of this host for run `runId`'s logs (spec 021 D6: the host makes its own). */
  runDir(runId: string): Promise<string>;
  /** The files of a run's `runDir`, to send back with its report. */
  logs(dir: string): Promise<WireLog[]>;
  /**
   * Row 026-38 (#304): the paths of `paths` that no sync wrote here, by
   * this host's record and the one on disk, which a host beside it writes too.
   */
  unsynced(paths: readonly string[]): string[];
  /**
   * Row 026-113 (spec 026 D28.3): the paths of `paths` that are not a
   * regular file at their own path inside the root: missing, a directory, a
   * symlink, or a path that leaves the root, as `RuntimeFiles` judges them here.
   */
  unmade(paths: readonly string[]): Promise<string[]>;
  /** The paths of `expected` whose blob id here differs (spec 021 D11). */
  differing(expected: Readonly<Record<string, string | null>>): Promise<string[]>;
  /** This process's environment inputs, the variables of `allowlist` among them (D11). */
  coreEnvironment(allowlist: readonly string[]): Promise<HostCore>;
  /** Row 026-96: whether this host still holds its tree (true when `tree` was called without an owner). */
  held(): boolean;
  /** Spec 030 D4.1: records `dirty` in `owner.json` before a `squeal exec` runs. Needs an owner's hold. */
  markDirty(): Promise<void>;
  /**
   * Spec 030 D4.3: removes what a `squeal exec` left beside the synced files,
   * re-reads the record against disk, keeps the install's record, and clears `dirty`.
   */
  sweepDirty(): Promise<{ readonly deleted: number }>;
  /** Spec 030 D3.4: the `PATH` the host's runs see, the tree's Node and manager first once installed. */
  envPath(): string;
}

/** Row 026-96: the error a host throws once another worktree took its tree. */
export function treeTakenError(root: string): HostEnds {
  const current = readTreeOwner(join(dirname(root), "owner.json"));
  return new HostEnds(
    `runner host: its tree was handed to another worktree since it attached (owner.json names ${current ?? "a hand-over in progress"})`,
  );
}

/**
 * `configNow` of the recorder (`src/runners/observe/recorder.cjs`), for this tree: a test
 * that reads the settings there must find what its key has. Setup and install can write them.
 */
function gitSettings(root: string): Pick<HostCore, "gitSettings"> {
  const git = join(root, ".git");
  if (!statSync(git, { throwIfNoEntry: false })?.isDirectory()) return {};
  const notPlain = ["commondir", "config.worktree", "reftable/tables.list"];
  if (notPlain.some((name) => existsSync(join(git, name)))) return { gitSettings: "other" };
  try {
    const text = readFileSync(join(git, "config"));
    return { gitSettings: createHash("sha1").update(text).digest("hex") };
  } catch {
    return { gitSettings: "none" };
  }
}

/** The host's record of the files it wrote: path to blob id and mode. */
type Held = Record<string, { blob: string; mode?: "x" | "link" }>;

/**
 * The tree of a host whose root is `root`, its records in the directory
 * around it. `output` takes the install's output: the host's stderr, never
 * its protocol channel. The install runs with `env`, and each install sets
 * `env.PATH` to its own, so the runs this host starts find the tree's Node
 * and its `pnpm` or `yarn` (row 026-25). By default `env` is this process's.
 * `tools` install a missing manager; by default this process's Node and npm.
 */
export function createTreeHost(
  root: string,
  output: (text: string) => void,
  env: NodeJS.ProcessEnv = process.env,
  tools?: ManagerTools,
): TreeHost {
  const state = dirname(root);
  const recordPath = join(state, "files.json");
  const installedPath = join(state, "installed.json");
  const files: Held = readJson(recordPath) ?? {};
  /** Row 026-96: the hold from `tree(..., owner)`, checked before writes, installs, setups and runs. */
  let hold: TreeHold | null = null;
  const held = () => hold === null || holds(root, hold);
  const requireHeld = () => {
    if (!held()) throw treeTakenError(root);
  };
  /** Spec 030 D4: an exec's mark lives in the owner's record, so it needs the hold `tree` took. */
  const requireOwner = (): TreeHold => {
    requireHeld();
    if (hold === null)
      throw new Error("runner host: a squeal exec needs a tree attached with its owner");
    return hold;
  };
  /** This host's runs whose logs are not yet read. */
  const running = new Set<string>();
  const mine = `${process.pid}-`;
  /** A name no other host on the tree writes, for a file's next copy. */
  let parts = 0;
  const part = (at: string) => `${at}.${process.pid}-${++parts}.squeal-part`;
  const save = async () => {
    const next = part(recordPath);
    await writeFile(next, JSON.stringify(files));
    await rename(next, recordPath);
  };

  /** `path` inside the root, refusing a path that leaves it, also through a link. */
  const place = async (path: string): Promise<string> => {
    if (!insideRoot(path))
      throw new Error(`runner host: the path ${JSON.stringify(path)} leaves the root`);
    const at = join(root, path);
    await mkdir(dirname(at), { recursive: true });
    const realRoot = await realpath(root);
    const parent = await realpath(dirname(at));
    if (parent !== realRoot && !parent.startsWith(`${realRoot}/`)) {
      throw new Error(`runner host: the path ${path} leads outside the root through a link`);
    }
    return at;
  };

  /** Replaces this host's cached record in-place from a reconciled shared snapshot. */
  const replaceFiles = (next: Held) => {
    for (const key of Object.keys(files)) delete files[key];
    Object.assign(files, next);
  };

  /**
   * Reconciles `target` against `given` and disk blobs: keeps an entry only
   * while `given` names it and its bytes on disk still match the recorded blob.
   */
  const reconcile = async (target: Held, given: ReadonlySet<string>) => {
    for (const [path, held] of Object.entries(target)) {
      if (!given.has(path) || (await blobOf(join(root, path))) !== held.blob) delete target[path];
    }
  };

  const remove = async (path: string) => {
    if (files[path] === undefined) return;
    delete files[path];
    if (insideRoot(path)) await rm(join(root, path), { force: true, recursive: true });
  };

  const writeEntry = async (file: TreeEntry, bytes: Buffer) => {
    const at = await place(file.path);
    await rm(at, { force: true, recursive: true });
    if (file.mode === "link") await symlink(bytes.toString("utf8"), at);
    else {
      const next = part(join(dirname(at), `.${basename(at)}`));
      await writeFile(next, bytes);
      await chmod(next, file.mode === "x" ? 0o755 : 0o644);
      await rename(next, at);
    }
    files[file.path] = {
      blob: file.blob,
      ...(file.mode === undefined ? {} : { mode: file.mode }),
    };
  };

  return {
    root,
    async tree(entries, owner) {
      const given = new Set(entries.map((entry) => entry.path));
      if (owner !== undefined) {
        // Under `owner.lock`, before the record says the sweep is done: a crash sweeps again.
        const handed = await handOver(root, owner, given, hostRuns, async (swept) => {
          const shared: Held = { ...files, ...(readJson(recordPath) ?? {}) };
          await reconcile(shared, given);
          replaceFiles(shared);
          // Spec 030 D4.4: an exec's sweep (`cleaned`) keeps the install; another owner's does not.
          if (swept.switched && swept.deleted > 0) await rm(installedPath, { force: true });
          await save();
        });
        hold = handed.hold;
        // Review 0.1.775: a sibling host constructed before a clean-up must read the reconciled record.
        if (!handed.switched && !handed.cleaned) {
          const saved = readJson(recordPath);
          if (saved !== null) replaceFiles(saved);
        }
      }
      for (const path of Object.keys(files)) if (!given.has(path)) await remove(path);
      const need: TreeEntry[] = [];
      for (const entry of entries) {
        const held = files[entry.path];
        const same = held?.blob === entry.blob && held.mode === entry.mode;
        if (!same || !(await present(join(root, entry.path)))) need.push(entry);
      }
      const materialized = await materializeFromGit(root, need, writeEntry);
      const missing = need
        .filter((entry) => !materialized.has(entry.path))
        .map((entry) => entry.path);
      await save();
      return { missing };
    },
    async write(write) {
      requireHeld();
      for (const { file, bytes } of await unpackFiles(write)) {
        if (treeBlob(bytes) !== file.blob) {
          throw new Error(`runner host: the bytes of ${file.path} do not match their blob id`);
        }
        await writeEntry(file, bytes);
      }
      for (const path of write.removed) await remove(path);
      await save();
    },
    async blobs(paths) {
      const answer: Record<string, string | null> = {};
      for (const path of paths)
        answer[path] = insideRoot(path) ? await blobOf(join(root, path)) : null;
      return answer;
    },
    async install() {
      requireHeld();
      const locks = Object.fromEntries(
        LOCKFILES.flatMap((name) => (files[name] === undefined ? [] : [[name, files[name].blob]])),
      );
      const keepModules = Object.keys(files).some((path) => path.startsWith("node_modules/"));
      return locked(join(state, "install.lock"), () =>
        installTree({
          root,
          record: installedPath,
          locks,
          keepModules,
          output,
          env,
          ...(tools === undefined ? {} : { tools }),
          onPath: (path) => {
            if (path !== undefined) env.PATH = path;
          },
        }),
      );
    },
    async setup(path) {
      requireHeld();
      // The root is `<cache>/squeal/trees/<key>/root`: the marks are the machine's, beside the trees.
      const marks = join(dirname(dirname(state)), "setup");
      return runSetup({ root, path, marks, env, output, locked });
    },
    async runDir(runId) {
      const runs = join(state, "runs");
      await mkdir(runs, { recursive: true });
      // The daemon keeps its own copy of an ended run's logs; another host's live run keeps its own.
      for (const old of await readdir(runs)) {
        const ended = old.startsWith(mine) ? !running.has(join(runs, old)) : !hostRuns(old);
        if (ended) await rm(join(runs, old), { recursive: true, force: true });
      }
      const dir = join(runs, `${mine}${runId.replace(/[^A-Za-z0-9_.-]/g, "_")}`);
      // Row 026-23: running before it exists, so a concurrent run's sweep never takes it.
      running.add(dir);
      await mkdir(dir, { recursive: true }).catch((error: unknown) => {
        running.delete(dir);
        throw error;
      });
      return dir;
    },
    unsynced(paths) {
      const saved = readJson(recordPath) ?? {};
      return paths.filter((path) => files[path] === undefined && saved[path] === undefined);
    },
    async unmade(paths) {
      const unmade: string[] = [];
      for (const path of paths) {
        if (!insideRoot(path) || !(await regularFile(join(root, path)))) unmade.push(path);
      }
      return unmade;
    },
    async differing(expected) {
      const differ: string[] = [];
      for (const [path, blob] of Object.entries(expected)) {
        const here = insideRoot(path) ? await blobOf(join(root, path)) : null;
        if (here !== blob) differ.push(path);
      }
      return differ;
    },
    async coreEnvironment(allowlist) {
      const env: Record<string, string> = {};
      for (const name of allowlist) {
        const value = process.env[name];
        if (value !== undefined) env[name] = value;
      }
      return {
        nodeVersion: process.version,
        platform: process.platform,
        arch: process.arch,
        installedDependencies: await installedDependenciesFingerprint(root, root),
        env,
        ...gitSettings(root),
      };
    },
    async logs(dir) {
      running.delete(dir);
      const logs: WireLog[] = [];
      let left = LOG_BYTES;
      for (const entry of await readdir(dir, { withFileTypes: true, recursive: true })) {
        if (!entry.isFile() || left <= 0) continue;
        const at = join(entry.parentPath, entry.name);
        const bytes = await readFile(at);
        // A log past what is left keeps its end, where a failure is.
        const kept = bytes.byteLength > left ? bytes.subarray(bytes.byteLength - left) : bytes;
        left -= kept.byteLength;
        logs.push({ name: at.slice(dir.length + 1), data: kept.toString("base64") });
      }
      return logs;
    },
    held,
    async markDirty() {
      if (!(await markDirty(root, requireOwner()))) throw treeTakenError(root);
    },
    async sweepDirty() {
      const owned = requireOwner();
      // Review 0.1.775 B1: snapshot, sweep, reconcile and save the merged shared record inside `owner.lock`.
      let shared: Held = {};
      let synced = new Set<string>();
      const swept = await sweepDirty(
        root,
        owned,
        () => {
          shared = { ...files, ...(readJson(recordPath) ?? {}) };
          synced = new Set(Object.keys(shared));
          return synced;
        },
        async () => {
          await reconcile(shared, synced);
          replaceFiles(shared);
          await save();
        },
      );
      if (swept === null) throw treeTakenError(root);
      return swept;
    },
    envPath: () => env.PATH ?? "",
  };
}

async function present(at: string): Promise<boolean> {
  try {
    await lstat(at);
    return true;
  } catch {
    return false;
  }
}

/** Whether `at` is a regular file at its own path, not a link to one. */
async function regularFile(at: string): Promise<boolean> {
  try {
    return (await lstat(at)).isFile();
  } catch {
    return false;
  }
}

/** The blob id of what is at `at` now, a link's of its target; `null` when nothing. */
async function blobOf(at: string): Promise<string | null> {
  try {
    const stat = await lstat(at);
    if (stat.isSymbolicLink()) return treeBlob(Buffer.from(await readlink(at), "utf8"));
    return stat.isFile() ? treeBlob(await readFile(at)) : null;
  } catch {
    return null;
  }
}

function readJson(path: string): Held | null {
  try {
    return JSON.parse(readFileSync(path, "utf8")) as Held;
  } catch {
    return null;
  }
}
