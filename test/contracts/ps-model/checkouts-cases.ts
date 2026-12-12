import { chmodSync, mkdirSync, mkdtempSync, realpathSync, symlinkSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { worktreeIdOfRealPath } from "../../../src/core/fs/git-layout.js";
import { readCheckouts } from "../../../src/core/ps/checkouts.js";
import type { PsPlaces } from "../../../src/core/ps/model.js";
import { placesUnder } from "../../ps/fixture-stores.js";
import { type Entry, removeTree } from "../ps-source/tree.js";
import { put, stringify } from "./host.js";
import { withPidNamespace } from "./host-proc.js";
import { readTree } from "./tree.js";

/*
 * Row 032-20: the temporary checkouts `squeal ps` lists (`checkouts.ts`,
 * spec 023 D6). Each case builds a fixture under a temp directory: a
 * repository's common dir `repo/.git` with checkouts in its git folder, a
 * cache root `cache/squeal/checkouts` with a folder named for that
 * repository and one of another, a home whose `.cache` holds one more, and
 * the worktree admin folders a commit worktree's identity check reads.
 * Markers name owners whose liveness comes from a fake `process.kill`
 * (`signals`), never the host's processes, and `XDG_CACHE_HOME` is the
 * case's own value (`null`: unset), never the environment's. The host's PID
 * namespace is the case's `pidNamespace`, served for `/proc/self/ns/pid`
 * (`host-proc.ts`), never the host's: an owner with a start time and the
 * namespace `pid:[1]`, another one, is `unknown` without a signal. The home's
 * cache folder is `.cache`, or `Library/Caches` on macOS (`cacheHome`,
 * `location.ts`), written `home/$CACHE` in the line. `collation` is the
 * folders' order under `localeCompare`, groups of the paths that compare
 * equal, for the Rust replay's collation. The output is the checkouts, or
 * the message `readCheckouts` threw, and the pids signal 0 went to, in
 * numeric order.
 */

/**
 * Which pids answer signal 0, which refuse it with `EPERM`, and which with
 * `EINVAL`; others are `ESRCH`. A pid that is no 32-bit integer gets Node's
 * `ERR_INVALID_ARG_TYPE` and no signal.
 */
export interface Signals {
  readonly live: readonly number[];
  readonly eperm: readonly number[];
  readonly other: readonly number[];
}

/** Replaces `process.kill` with one that answers by `signals` and records each pid in `sent`; returns the restore. */
export function fakeKill(signals: Signals, sent: number[]): () => void {
  const real = process.kill;
  process.kill = ((pid: number, signal?: string | number): true => {
    if (signal !== 0) throw new Error(`the golden sends signal 0 only, not ${String(signal)}`);
    // Node's own check, before any signal: a pid that is no 32-bit integer is refused.
    if (pid !== (pid | 0))
      throw Object.assign(new TypeError(`pid ${pid}`), { code: "ERR_INVALID_ARG_TYPE" });
    sent.push(pid);
    if (signals.live.includes(pid)) return true;
    const code = signals.eperm.includes(pid)
      ? "EPERM"
      : signals.other.includes(pid)
        ? "EINVAL"
        : "ESRCH";
    throw Object.assign(new Error(`kill ${code}`), { code });
  }) as typeof process.kill;
  return () => {
    process.kill = real;
  };
}

const SIGNALS: Signals = { live: [101], eperm: [303], other: [404] };

/** The host's PID namespace while a case runs. */
const PID_NAMESPACE = "pid:[4026531836]";

/** The home's cache folder on this platform (`cacheHome`, `location.ts`). */
const HOME_CACHE = process.platform === "darwin" ? join("Library", "Caches") : ".cache";

const lease = (pid: unknown, more: object = {}): object => ({
  pid,
  startTime: null,
  pidNamespace: null,
  ...more,
});

/** A marker's text: version 1, `owner`, and what `more` adds or replaces. */
function marker(commonDir: string, owner: object, more: object = {}): string {
  return `${JSON.stringify({ v: 1, owner, commit: "c0", commonDir, createdAt: 1_000, ...more })}\n`;
}

/**
 * A commit worktree at `<dir>/commit-<commit>-<fp>` of `commonDir`, its
 * `.git` naming `worktrees/<admin>` and that folder naming the tree back,
 * locked by `squeal`: one that passes the identity check unless `spoil`
 * changes a part.
 */
function commitWorktree(
  dir: string,
  commonDir: string,
  name: { commit: string; fp: string; admin: string },
  owner: object,
  spoil: {
    folder?: string;
    dotGit?: string | null;
    back?: string;
    locked?: string | null;
    more?: object;
  } = {},
): void {
  const folder = join(dir, spoil.folder ?? `commit-${name.commit}-${name.fp}`);
  const tree = join(folder, "tree");
  const admin = join(commonDir, "worktrees", name.admin);
  put(
    folder,
    "marker.json",
    marker(commonDir, owner, { commit: name.commit, fingerprint: name.fp, ...spoil.more }),
  );
  mkdirSync(tree, { recursive: true });
  if (spoil.dotGit !== null) put(tree, ".git", spoil.dotGit ?? `gitdir: ${admin}\n`);
  put(admin, "gitdir", spoil.back ?? `${join(tree, ".git")}\n`);
  if (spoil.locked !== null) put(admin, "locked", spoil.locked ?? "squeal\n");
}

/** The fixture every case but the bare one reads; its paths, relative to the base. */
function mainFixture(base: string): void {
  const repo = join(base, "repo", ".git");
  const git = join(repo, "squeal", "checkouts");
  const cache = join(base, "cache", "squeal", "checkouts");
  const own = join(cache, worktreeIdOfRealPath(repo));
  const others = join(cache, "zz-other");
  const dead = lease(201);

  // The git folder's checkouts: temporary ones, then commit worktrees.
  put(git, "tmp-live/marker.json", marker(repo, lease(101)));
  mkdirSync(join(git, "tmp-live", "tree"));
  put(
    git,
    "tmp-dead/marker.json",
    marker(repo, dead, { group: lease(201), installed: true, createdAt: 2_500.5 }),
  );
  put(git, "tmp-denied/marker.json", marker(repo, lease(303)));
  put(git, "tmp-odd-error/marker.json", marker(repo, lease(404)));
  put(
    git,
    "tmp-other-namespace/marker.json",
    marker(repo, lease(201, { startTime: 5, pidNamespace: "pid:[1]" })),
  );
  put(git, "tmp-start-only/marker.json", marker(repo, lease(201, { startTime: 5 })));
  mkdirSync(join(git, "no-marker"));
  put(git, "bad-json/marker.json", "{");
  put(git, "wrong-version/marker.json", marker(repo, dead, { v: 2 }));
  put(git, "pid-not-number/marker.json", marker(repo, lease("201")));
  put(git, "commit-not-text/marker.json", marker(repo, dead, { commit: 7 }));
  put(git, "marker-a-list/marker.json", "[1]\n");
  put(git, "stray-file", "not a checkout\n");
  symlinkSync("tmp-dead", join(git, "linked-folder"));
  put(git, "unreadable-folder/marker.json", marker(repo, dead));
  chmodSync(join(git, "unreadable-folder"), 0);

  commitWorktree(git, repo, { commit: "c1", fp: "fp1", admin: "wt1" }, dead);
  commitWorktree(git, repo, { commit: "c12", fp: "live", admin: "wt12" }, lease(201), {
    more: { daemon: lease(101) },
  });
  put(
    git,
    "commit-c2-fp2/marker.json",
    marker(repo, lease(101), { commit: "c2", fingerprint: "fp2", daemon: lease(203) }),
  );
  put(git, "commit-c4-fp4/marker.json", marker(repo, dead, { commit: "c4", fingerprint: "fp4" }));
  put(git, "commit-c4-fp4/tree", "a file, not a tree\n");
  put(git, "commit-c5-fp5/marker.json", marker(repo, dead, { commit: "c5", fingerprint: "fp5" }));
  symlinkSync(join(git, "commit-c1-fp1", "tree"), join(git, "commit-c5-fp5", "tree"));
  commitWorktree(git, repo, { commit: "c6", fp: "fp6", admin: "wt6" }, dead, {
    folder: "commit-misnamed",
  });
  commitWorktree(git, repo, { commit: "c7", fp: "fp7", admin: "wt7" }, dead, { dotGit: null });
  commitWorktree(git, repo, { commit: "c8", fp: "fp8", admin: "wt8" }, dead, {
    dotGit: "not a gitdir line\n",
  });
  commitWorktree(git, repo, { commit: "c9", fp: "fp9", admin: "wt9" }, dead, {
    dotGit: `gitdir: ${join(base, "other", ".git", "worktrees", "wt9")}\n`,
  });
  put(join(base, "other", ".git", "worktrees", "wt9"), "locked", "squeal\n");
  commitWorktree(git, repo, { commit: "c10", fp: "fp10", admin: "wt10" }, dead, {
    back: `${join(git, "commit-c1-fp1", "tree", ".git")}\n`,
  });
  commitWorktree(git, repo, { commit: "c11", fp: "fp11", admin: "wt11" }, dead, { locked: null });
  commitWorktree(git, repo, { commit: "c13", fp: "fp13", admin: "wt13" }, dead, {
    locked: "user\n",
  });
  commitWorktree(git, repo, { commit: "c14", fp: "fp14", admin: "wt14" }, dead, {
    dotGit: `gitdir: ${join(repo, "worktrees", "gone")}\n`,
  });
  // A common dir with a doubled slash: `dirname` keeps one of them in the command.
  commitWorktree(git, `${base}/repo//.git`, { commit: "cd", fp: "fpd", admin: "wtd" }, dead);
  put(git, "tmp-pid-fraction/marker.json", marker(repo, lease(4.5)));
  put(git, "tmp-pid-negative/marker.json", marker(repo, lease(-1)));
  put(git, "tmp-pid-exponent/marker.json", marker(repo, lease(1e21)));
  // A common dir with a lone surrogate that `join` normalizes away: it passes, and `cd` keeps it.
  commitWorktree(
    git,
    `${base}/x\uD800/../repo/.git`,
    { commit: "cs", fp: "fps", admin: "wts" },
    dead,
  );
  put(git, "owner-not-object/marker.json", marker(repo, dead, { owner: 5 }));
  put(git, "created-at-text/marker.json", marker(repo, dead, { createdAt: "1000" }));
  put(git, "common-dir-null/marker.json", marker(repo, dead, { commonDir: null }));
  put(git, "tmp-bad-daemon/marker.json", marker(repo, dead, { daemon: lease("101") }));
  put(git, "tmp-fingerprint-number/marker.json", marker(repo, dead, { fingerprint: 5 }));
  // Relative paths both ways, CRLF and a line before `gitdir:`.
  commitWorktree(git, repo, { commit: "c15", fp: "fp15", admin: "wt15" }, dead, {
    dotGit: "# made by hand\r\ngitdir:   ../../../../worktrees/wt15/  \r\n",
    back: "../../squeal/checkouts/commit-c15-fp15/tree/.git\n",
    locked: " squeal \n\n",
  });

  // The cache: the repository's own folder, and another repository's.
  commitWorktree(own, repo, { commit: "c3", fp: "fp3", admin: "wt3" }, dead);
  put(own, "tmp-cache/marker.json", marker(repo, dead, { createdAt: -7 }));
  // Under a folder not named for its repository: the identity check refuses the location.
  commitWorktree(others, repo, { commit: "c16", fp: "fp16", admin: "wt16" }, dead);
  put(others, "tmp spaced/marker.json", marker(join(base, "it's other", ".git"), dead));
  put(
    others,
    "tmp-surrogate/marker.json",
    '{"v":1,"owner":{"pid":201},"commit":"\\udc00c","commonDir":"/srv/\\ud800/.git","createdAt":3}\n',
  );

  // The home's cache, read when `XDG_CACHE_HOME` is unset, empty or relative.
  const home = join(base, "home", HOME_CACHE, "squeal", "checkouts", "home-repo");
  put(home, "tmp-home/marker.json", marker(repo, dead));
}

/**
 * Review wave-3b B3: `listCheckouts` sorts the folders by `localeCompare`,
 * stably, so folders it finds equal keep the order `readdirSync` gives
 * them, their names' byte order, and the order of the directories they lie
 * in. Two repository folders of the cache root whose names compare equal
 * hold one checkout each; `names` are the checkouts of a third, `r`.
 */
function equalNamesFixture(names: readonly string[], dirs: readonly string[]) {
  return (base: string): void => {
    const root = join(base, "roots");
    for (const name of names) mkdirSync(join(root, "r", name), { recursive: true });
    for (const name of dirs) mkdirSync(join(root, name, "c"), { recursive: true });
  };
}

/**
 * Canonically equivalent names (NFC `é` and `e` with U+0301; U+00C5, `A`
 * with U+030A and U+212B). A file system that folds them, as macOS's
 * does, cannot hold this fixture.
 */
const equivalentFixture = equalNamesFixture(
  ["tmp-\u212b", "tmp-\u00e9", "tmp-A\u030a", "tmp-e\u0301", "tmp-\u00c5"],
  ["r-\u00e9", "r-e\u0301"],
);

/**
 * Names that differ by a variation selector, which collation ignores:
 * U+FE00 sorts before U+E0100 by bytes and after it by UTF-16 code units,
 * so only byte order gives `readdirSync`'s.
 */
const ignorableFixture = equalNamesFixture(
  ["tmp-x\u{e0100}", "tmp-x", "tmp-x\ufe00"],
  ["r-y\u{e0100}", "r-y\ufe00"],
);

/** A bare repository whose commit worktree lies in its git folder; no cache. */
function bareFixture(base: string): void {
  const bare = join(base, "bare.git");
  const git = join(bare, "squeal", "checkouts");
  commitWorktree(git, bare, { commit: "cb", fp: "fpb", admin: "wtb" }, lease(201));
  put(git, "tmp-bare/marker.json", marker(bare, lease(201)));
}

interface CheckoutsCase {
  readonly name: string;
  readonly build: (base: string) => void;
  readonly places: (base: string) => Partial<PsPlaces>;
  readonly repo: boolean;
  /** `XDG_CACHE_HOME` while the case runs; `null`: unset. */
  readonly xdg: (base: string) => string | null;
}

const inRepo = (base: string): Partial<PsPlaces> => ({ commonDir: join(base, "repo", ".git") });
const cacheRoot = (base: string): string => join(base, "cache", "squeal", "checkouts");
const unset = (): null => null;

const CASES: readonly CheckoutsCase[] = [
  {
    name: "all-checkouts",
    build: mainFixture,
    places: (b) => ({ ...inRepo(b), checkoutsRoot: cacheRoot(b) }),
    repo: false,
    xdg: unset,
  },
  {
    name: "repo-only",
    build: mainFixture,
    places: (b) => ({ ...inRepo(b), checkoutsRoot: cacheRoot(b) }),
    repo: true,
    xdg: unset,
  },
  {
    name: "xdg-cache-home",
    build: mainFixture,
    places: inRepo,
    repo: true,
    xdg: (b) => join(b, "cache"),
  },
  {
    name: "xdg-relative-falls-to-home",
    build: mainFixture,
    places: inRepo,
    repo: false,
    xdg: () => "cache",
  },
  {
    name: "xdg-empty-falls-to-home",
    build: mainFixture,
    places: inRepo,
    repo: false,
    xdg: () => "",
  },
  { name: "xdg-unset", build: mainFixture, places: inRepo, repo: false, xdg: unset },
  {
    name: "outside-a-repository",
    build: mainFixture,
    places: (b) => ({ checkoutsRoot: cacheRoot(b) }),
    repo: false,
    xdg: unset,
  },
  {
    name: "outside-a-repository-repo-only",
    build: mainFixture,
    places: (b) => ({ checkoutsRoot: cacheRoot(b) }),
    repo: true,
    xdg: unset,
  },
  {
    name: "bare-repository-no-cache",
    build: bareFixture,
    places: (b) => ({ commonDir: join(b, "bare.git"), checkoutsRoot: join(b, "missing") }),
    repo: false,
    xdg: unset,
  },
  {
    name: "canonically-equivalent-folders",
    build: equivalentFixture,
    places: (b) => ({ checkoutsRoot: join(b, "roots") }),
    repo: false,
    xdg: unset,
  },
  {
    name: "ignorable-variation-folders",
    build: ignorableFixture,
    places: (b) => ({ checkoutsRoot: join(b, "roots") }),
    repo: false,
    xdg: unset,
  },
  {
    name: "cache-root-a-file",
    build: (b) => put(b, "cache-file", "not a folder\n"),
    places: (b) => ({ checkoutsRoot: join(b, "cache-file") }),
    repo: false,
    xdg: unset,
  },
  {
    name: "cache-root-unreadable",
    build: (b) => {
      put(b, "closed/repo-dir/tmp/marker.json", "{}\n");
      chmodSync(join(b, "closed"), 0);
    },
    places: (b) => ({ checkoutsRoot: join(b, "closed") }),
    repo: false,
    xdg: unset,
  },
  {
    name: "cache-repository-folder-unreadable",
    build: (b) => {
      put(b, "roots/a-open/tmp/marker.json", "{}\n");
      put(b, "roots/b-closed/tmp/marker.json", "{}\n");
      chmodSync(join(b, "roots", "b-closed"), 0);
    },
    places: (b) => ({ checkoutsRoot: join(b, "roots") }),
    repo: false,
    xdg: unset,
  },
];

/**
 * `text` with the temp directory `$FIXTURE`, the worktree id of `repo/.git`
 * `$ID(repo/.git)` and the home's cache folder `home/$CACHE`.
 */
function placeheld(text: string, base: string): string {
  const id = worktreeIdOfRealPath(join(base, "repo", ".git"));
  return text
    .replaceAll(join(base, "home", HOME_CACHE), "$FIXTURE/home/$CACHE")
    .replaceAll(base, "$FIXTURE")
    .replaceAll(id, "$ID(repo/.git)");
}

/**
 * The tree with the home's cache folder written `home/$CACHE`, without the
 * folders between `home` and it (macOS's `home/Library`): the same line on
 * every platform.
 */
function portableTree(tree: readonly Entry[]): Entry[] {
  const cache = `home/${HOME_CACHE}`;
  return tree
    .filter((e) => !(e.path.startsWith("home/") && cache.startsWith(`${e.path}/`)))
    .map((e) =>
      e.path === cache || e.path.startsWith(`${cache}/`)
        ? { ...e, path: `home/$CACHE${e.path.slice(cache.length)}` }
        : e,
    );
}

/**
 * Every folder of the tree, absolute, in `localeCompare` order: groups of
 * the ones that compare equal (review wave-3b B3).
 */
function collationOf(base: string, tree: readonly Entry[]): string[][] {
  const folders = tree.filter((e) => e.type === "dir").map((e) => join(base, e.path));
  folders.sort((a, b) => a.localeCompare(b));
  const groups: string[][] = [];
  for (const folder of folders) {
    const last = groups.at(-1);
    if (last !== undefined && (last[0] as string).localeCompare(folder) === 0) last.push(folder);
    else groups.push([folder]);
  }
  return groups;
}

function checkoutsLine(c: CheckoutsCase): object {
  const base = realpathSync(mkdtempSync(join(tmpdir(), "squeal-ps-checkouts-")));
  const saved = process.env.XDG_CACHE_HOME;
  try {
    c.build(base);
    const places: PsPlaces = { ...placesUnder(base), ...c.places(base) };
    const xdg = c.xdg(base);
    if (xdg === null) delete process.env.XDG_CACHE_HOME;
    else process.env.XDG_CACHE_HOME = xdg;
    const sent: number[] = [];
    const restore = fakeKill(SIGNALS, sent);
    let result: object;
    try {
      result = { checkouts: withPidNamespace(PID_NAMESPACE, () => readCheckouts(places, c.repo)) };
    } catch (error) {
      result = { error: error instanceof Error ? error.message : String(error) };
    } finally {
      restore();
    }
    const tree = readTree(base);
    const input = {
      tree: portableTree(tree),
      places: { ...places, uid: "self" },
      repo: c.repo,
      xdgCacheHome: xdg,
      signals: SIGNALS,
      pidNamespace: PID_NAMESPACE,
      collation: collationOf(base, tree),
    };
    const output = { ...result, signalled: sent.sort((a, b) => a - b) };
    const line = stringify({ kind: "checkouts", name: c.name, input, output });
    const parsed = JSON.parse(placeheld(line, base)) as { input: { tree: { path: string }[] } };
    // Parents first, and an order that does not hang on the run's worktree id.
    parsed.input.tree.sort((a, b) => (a.path < b.path ? -1 : a.path > b.path ? 1 : 0));
    return parsed;
  } finally {
    if (saved === undefined) delete process.env.XDG_CACHE_HOME;
    else process.env.XDG_CACHE_HOME = saved;
    removeTree(base);
  }
}

export function checkoutLines(): object[] {
  return CASES.map(checkoutsLine);
}
