// Squeal's runtime-input recorder (spec 001 D3, D4; task 001-132; research
// observed-runtime-inputs F1). Loaded as an `--import` of its `file:` URL
// through `NODE_OPTIONS`, a `--require` beside a project's own (task 001-390),
// in every Vitest worker and in every process and thread a test starts.
// CommonJS, so either loads it synchronously; it requires only Node built-ins.
//
// Records, per test file, the worktree paths a process reads, stats, lists,
// loads or executes, and the ones it writes: the `fs` calls (`fs.cjs`), the
// modules Node resolves (`module.registerHooks`), its own entry point, and the
// existing files named by a spawn's arguments. A failed resolve of a `file:` or
// relative specifier records the exact path it names as read, so the absent
// script enters the key (011-60). A path reached through a symlink
// is recorded with its target too, when the target is kept (task 001-135):
// the link's spelling and the bytes read both key the file. Never changes a
// call's arguments or result, except two. A promise of `open` or `mkdtemp` is the
// one after Node's own (`after` in `fs.cjs`). And the env of a child: at every
// valid spawn, sync or async, and every Worker, it puts itself into the child's
// `NODE_OPTIONS` and its settings into `SQUEAL_OBSERVE`, whatever env
// the caller passed (`env: {}` too), so grandchildren are recorded
// (`spawn.cjs`). Any error of its own is swallowed.
//
// Settings, `SQUEAL_OBSERVE`, JSON: `out` the directory written to, `root` the
// worktree, `skip` absolute prefixes never recorded (Squeal's and Vitest's temp
// directories), `file` the test file a child or thread works for, `started` true
// in a process the test file started and in its threads and descendants. A runner
// that runs several files in one process names the current one in
// `globalThis[Symbol.for("squeal.currentTestFile")]`, read first (spec 028 D3.2); a
// Vitest worker attributes by `__vitest_worker__.filepath`, a `SHARE_ENV` thread by
// its environment data. Kept only: paths under `root`, outside `node_modules`
// and `.git`, outside `skip`, while a test file is known.
//
// Batched: each new path waits in memory, and one append per event-loop turn
// that found any (and one at exit) writes them as a line
// `{"t":file,"f":[...],"l":[...],"r":[...],"w":[...],"d":[...]}` to
// `<out>/<pid>-<thread>.ndjson`: `f` read, stat'ed, loaded or executed, `l`
// listed, `r` listed with `recursive: true` (each also in `l`), `w` written, `d`
// loaded in a `started` process: its entry point and the modules Node resolved
// for it (each also in `f`), what puts the test file in `direct` (spec 016 D4,
// row 016-22). Its file reads are no import, so they stay `f` alone. `g` holds the
// worktree's `.git` when more than its presence or kind was asked for: its key says
// no more (032-787). A name below `.git` counts, and so does a link to it. `k` names the
// first such looks, `h` holds what `HEAD` said then (032-1021), `c` the hash of the
// `config` for a look at it, `e` what the ref file of the branch said. `u` names the first
// looks at anything else in the folder `.git`, which no key can hold. `n` holds
// what `mkdtemp` made (each also in `w`), and each path up to a part that holds what
// this process got from `randomUUID` (032-784), and each in `b` that a test named from the
// time (032-1424, `isTimed`). `b` holds, after the time and a space, a
// folder that a `mkdir` of the test's own process made and that was not there before
// (032-1308, `making`). `a` holds a name that was not there when
// Node looked for it, and is in `f` only if another read asked for it too. Not only at
// exit: Vitest stops a fork with SIGTERM and a thread with `terminate()`, and
// neither runs an exit hook. Also at once before a process or thread sends a
// message it can be stopped at (`process.send`, a thread's
// `MessagePort.postMessage`): a parent that stops it on that message, as Vitest
// does after a file's results, stops it before the next turn. Not before a
// main thread's port message, nor a thread's message to a Worker it started:
// neither stops the sender, and tsx's esbuild posts one per module (001-147).
//
// `v` marks a file that the test wrote before it asked for it, and a fresh folder removed
// around such ones (`proof`, 032-1136). `y` holds the time, the hash and the name of each such
// write, for who reads the file in another process (032-1196). `x` revokes both, even in a line
// already flushed.
// Not in Node's internal threads: a synchronous resolve hook in an async
// loader's hooks thread kills the process on Node 22 (003-30).
"use strict";
const { parse, stringify } = JSON;
const { now } = Date;
/** One clock for all processes of the machine, which a test's fake timers leave alone here. */
const nanoseconds = process.hrtime.bigint;
const { compare, from: bytesFrom } = Buffer;
const { toString: bufferText } = Buffer.prototype;
const { isUtf8 } = require("node:buffer");
const { isProxy, isUint8Array } = require("node:util").types;
const { createHash } = require("node:crypto");
const fs = require("node:fs");
const path = require("node:path");
const module_ = require("node:module");
const workerThreads = require("node:worker_threads");
const { fileURLToPath } = require("node:url");
const { watchRandom, wrapFs } = require("./fs.cjs");
const { threadFile, wrapChildren } = require("./spawn.cjs");

const VARIABLE = "SQUEAL_OBSERVE";
// Row 018-107: the settings of a `SHARE_ENV` thread whose process `squeal ci record` hid them
// from (`ci-runtime/children.cjs`), read only when the thread's env holds none; no daemon sets it.
const SHARED = "squeal.observe.settings";
const SELF = __filename;
/** The looks into `.git` that a test file's lines name. */
const LOOKS = 3;
/** Tools ask for them beside `config`, and a plain repository has none: that is part of its hash. */
const NOT_PLAIN = ["commondir", "config.worktree", "reftable/tables.list"];
/** Squeal's own runtimes, beside this file's folder. */
const OWN = path.dirname(__dirname) + path.sep;
const KINDS = [
  "f",
  "l",
  "r",
  "w",
  "d",
  "m",
  "g",
  "k",
  "h",
  "c",
  "e",
  "u",
  "n",
  "b",
  "a",
  "o",
  "p",
  "v",
  "y",
  "x",
];
/** The encodings of a read whose text `proof` compares with what the test wrote. */
const READ_AS = ["utf8", "utf-8", "hex", "base64", "base64url", "latin1", "utf16le"];
/** The length of one file that a test wrote, and of all, up to which `proof` keeps them. */
const OWN_ONE = 65_536;
const OWN_ALL = 1 << 20;
/** What a test can know of a folder that it did not make. */
const LOOK_KINDS = ["f", "l", "r", "d", "m", "a"];
/**
 * Spec 028 D3.2: the test file a runner's in-process sandbox works for now, set by that runner's
 * own code around each file (one process runs several files in turn), and read before any other.
 */
const CURRENT_FILE = Symbol.for("squeal.currentTestFile");
/** When that runner began with it (032-1424). */
const STARTED = Symbol.for("squeal.testFileStarted");

/**
 * Row 024-04 (spec 024 D4.4, review 0.1.600 B1): resolves a path's symlink target once per
 * multi-kind load (`f`, `m`, `d`) without retaining targets across separate observations,
 * filesystem mutations, or test files.
 */
function resolveOnce(realpath, abs) {
  let resolved = false;
  let value = null;
  return () => {
    if (!resolved) {
      resolved = true;
      try {
        value = realpath(abs);
      } catch {
        value = null;
      }
    }
    return value;
  };
}
module.exports = { resolveOnce };

function readSettings() {
  try {
    const main = workerThreads.isMainThread;
    const text = process.env[VARIABLE] ?? (main ? "" : workerThreads.getEnvironmentData(SHARED));
    const value = parse(typeof text === "string" ? text : "");
    if (typeof value.out !== "string" || typeof value.root !== "string") return null;
    return {
      out: value.out,
      root: value.root,
      skip: Array.isArray(value.skip) ? value.skip.filter((s) => typeof s === "string") : [],
      file: typeof value.file === "string" ? value.file : null,
      started: value.started === true,
    };
  } catch {
    return null;
  }
}

const settings = readSettings();
if (settings !== null && !workerThreads.isInternalThread && !globalThis.__squealObserve) {
  globalThis.__squealObserve = true;
  try {
    install(settings);
  } catch {
    // never the test's failure
  }
}

function install(settings) {
  const { appendFileSync, lstatSync, readdirSync, readFileSync, statSync } = fs;
  const realpath = fs.realpathSync.native;
  const realSetImmediate = setImmediate;
  const root = settings.root.endsWith(path.sep) ? settings.root : settings.root + path.sep;
  /** The worktree itself: a listing of it is an input, any other access to it is none. */
  const top = root.slice(0, -1);
  let realRoot = root;
  try {
    realRoot = realpath(root) + path.sep;
  } catch {
    // a root that is gone records nothing anyway
  }
  const withSep = (p) => (p.endsWith(path.sep) ? p : p + path.sep);
  let skip = [settings.out, ...settings.skip].map(withSep);
  const gitEntry = `${root}.git`;
  const gitDir = `${gitEntry}${path.sep}`;
  const nodeModules = `${path.sep}node_modules${path.sep}`;
  let outputs = 0;
  const outputIn = (out) =>
    path.join(
      out,
      `${process.pid}-${workerThreads.threadId}-${now().toString(36)}-${outputs++}.ndjson`,
    );
  let output = outputIn(settings.out);

  /**
   * test file -> { f, l, r, w, d }: every path seen, and the ones not written out yet. Beside
   * them `changed` and `looked` hold each path written or read, with the folders above it. A
   * `mkdir` only looks. `own` holds what the test wrote itself (`proof`), `cleared` what
   * only Node looked at, as it removed it for the test: the test learns nothing of that.
   * `touched`, `told` and `anew`: see `tells`. `shown`: each folder that the test listed with
   * what stood there before it.
   */
  const seen = new Map();
  const pending = new Map();
  /**
   * 032-1424. For whom the last call was, a test file or none, and when. Only a time after `since`
   * is surely one that the file took itself: an older one can come from who ran before it here and
   * keeps it for the next run. None is once the process or thread worked for another file, as two
   * files can share one. Jest's runtime tells it for its files (`STARTED`).
   */
  let last = { file: undefined, at: now() };
  let since = last.at;
  let scheduled = false;
  /** The call that `proof` follows now. */
  let proving = null;

  /** The file a Vitest worker, this process or this thread works for. */
  const ownFile = () => globalThis.__vitest_worker__?.filepath ?? settings.file ?? threadFile();
  const current = () => {
    const file = globalThis[CURRENT_FILE] ?? ownFile();
    if (file !== last.file)
      since = last.file == null ? Math.max(since, last.at) : Number.POSITIVE_INFINITY;
    last = { file, at: now() };
    return file;
  };

  /** Never by a `toString` that the test put there. */
  const bytesText = (p) => bufferText.call(p);

  /**
   * Does `p` name the folder that `path.resolve` makes of it? That takes `link/..` away, and the
   * system goes up from where the link leads (032-1329). Nothing that Node refuses either.
   */
  const isStraight = (p) => {
    // Other bytes name another folder than their text does.
    if (Buffer.isBuffer(p) && !isUtf8(p)) return false;
    const text = typeof p === "string" ? p : Buffer.isBuffer(p) ? bytesText(p) : fileURLToPath(p);
    if (text.includes("\0")) return false;
    const parts = text.split(path.sep);
    const up = parts.lastIndexOf("..");
    if (up === -1) return true;
    const head = parts.slice(0, up + 1).join(path.sep);
    return realpath(head) === realpath(path.resolve(head));
  };

  const toPath = (p) => {
    current();
    if (typeof p === "string") return path.resolve(p);
    if (p instanceof URL) return p.protocol === "file:" ? fileURLToPath(p) : null;
    if (Buffer.isBuffer(p)) return path.resolve(bytesText(p));
    return null;
  };

  const kept = (abs) =>
    abs === top ||
    (abs.startsWith(root) &&
      !abs.startsWith(gitDir) &&
      !abs.includes(nodeModules) &&
      !skip.some((prefix) => abs.startsWith(prefix) || `${abs}${path.sep}` === prefix));
  const plain = (p) => {
    const abs = toPath(p);
    return abs !== null && kept(abs) ? abs : null;
  };
  const scoped = (p) => {
    const abs = toPath(p);
    if (abs?.startsWith(gitDir)) usesGit(abs);
    return abs !== null && kept(abs) ? abs : null;
  };

  /** 032-1437. A path in `node_modules`, which no row names. It can hold a name, or be a link. */
  const unkept = (p) => {
    const abs = typeof p === "number" ? null : toPath(p);
    if (!abs?.startsWith(root) || !withSep(abs).includes(nodeModules)) return null;
    return skip.some((prefix) => withSep(abs).startsWith(prefix)) ? null : abs;
  };

  /** The call that a wrapper is about to record. */
  const calls = { name: "import", kind: "m" };
  const branched = new Set();
  const flush = () => {
    scheduled = false;
    if (pending.size === 0) return;
    let text = "";
    for (const [t, sets] of pending) {
      const line = { t };
      for (const kind of KINDS) if (sets[kind].length > 0) line[kind] = sets[kind];
      text += `${stringify(line)}\n`;
    }
    pending.clear();
    try {
      appendFileSync(output, text);
    } catch {
      // an output directory removed under a long-lived descendant
    }
  };

  /** What is known of `file`, from its first call on. */
  const knownOf = (file) => {
    let known = seen.get(file);
    if (known === undefined) {
      known = {
        f: new Set(),
        l: new Set(),
        r: new Set(),
        w: new Set(),
        d: new Set(),
        m: new Set(),
        g: new Set(),
        k: new Set(),
        h: new Set(),
        c: new Set(),
        e: new Set(),
        u: new Set(),
        n: new Set(),
        b: new Set(),
        a: new Set(),
        o: new Set(),
        p: new Set(),
        v: new Set(),
        y: new Set(),
        x: new Set(),
        changed: new Set(),
        looked: new Set(),
        own: new Map(),
        wrote: new Set(),
        cleared: new Set(),
        touched: new Set(),
        told: new Set(),
        anew: new Set(),
        shown: new Set(),
        mine: new Set(),
        around: new Set(),
        met: new Set(),
        looks: [],
        linked: false,
        loose: false,
      };
      seen.set(file, known);
    }
    return known;
  };
  const folders = function* (abs) {
    for (let up = abs; up.length >= top.length; up = path.dirname(up)) yield up;
  };
  const isAnew = (known, abs) => [...folders(abs)].some((up) => known.anew.has(up));
  /** Something was asked or done here, so the test can know what was there before. */
  const touch = (known, abs) => {
    if (isAnew(known, abs)) return;
    for (const up of folders(abs)) {
      if (known.touched.has(up)) return;
      known.touched.add(up);
    }
  };

  /**
   * 032-1324. A call on `abs` that `proof` does not follow ends it for that name and all below.
   * And whether a call succeeds can say what was there before, as does a removal or a
   * `wx`. So `proof` starts only with the first call of all on a file (`touched` has each other
   * one with the folders above it), and not below a folder that such a call was about (`told`):
   * it can have moved all that is in it. What the test removed or made itself is `anew`: later
   * calls on it, and below it, say nothing of what was there before.
   */
  const tells = (abs = top) => {
    const file = current();
    if (typeof file !== "string" || (proving !== null && isWithin(proving.abs, abs))) return;
    const known = knownOf(file);
    const names = new Set([abs]);
    // By its real name too: the call can go through a link, or spell it another way.
    for (const real of [
      () => realpath(abs),
      () => path.join(realpath(path.dirname(abs)), path.basename(abs)),
    ]) {
      try {
        const name = real();
        names.add(name.startsWith(realRoot) ? root + name.slice(realRoot.length) : name);
      } catch {
        // not there
      }
    }
    for (const name of names) {
      // After the write it can say what is there by now.
      for (const own of [...known.own.keys()]) if (isWithin(name, own)) disown(file, known, own);
      touch(known, name);
      if (!isAnew(known, name)) known.told.add(name);
    }
  };
  const isTold = (known, abs) =>
    known.touched.has(abs) || [...folders(abs)].some((up) => known.told.has(up));

  /** Adds `abs` under `file`; false when it was already there. */
  const add = (file, kind, abs) => {
    if (abs === top && !"lrp".includes(kind)) return false;
    const known = knownOf(file);
    if (!"pvyx".includes(kind)) {
      const nested = proving !== null && isWithin(proving.abs, abs);
      if (kind !== "w") {
        if (!nested || proving.kind !== "remove") known.cleared.delete(abs);
        else if (!asked(known, abs)) known.cleared.add(abs);
      }
      if (!nested) {
        if ((kind === "l" || kind === "r") && !isAnew(known, abs)) known.shown.add(abs);
        touch(known, abs);
        disown(file, known, abs);
        // A listing can have shown what was there before.
        for (const name of kind === "l" ? [...known.own.keys(), ...known.v] : [])
          if (path.dirname(name) === abs) disown(file, known, name);
      }
    }
    // A `mkdir` takes nothing away. It only tells whether something is there (032-1329).
    const changes = kind === "w" && !calls.name.startsWith("mkdir");
    const looks = kind === "w" || LOOK_KINDS.includes(kind);
    const at = changes ? known.changed : looks ? known.looked : null;
    for (let up = abs; at !== null && up.length > top.length && !at.has(up); up = path.dirname(up))
      at.add(up);
    if (known[kind].has(abs)) return false;
    known[kind].add(abs);
    let sets = pending.get(file);
    if (sets === undefined) {
      sets = Object.fromEntries(KINDS.map((each) => [each, []]));
      pending.set(file, sets);
    }
    sets[kind].push(abs);
    if (kind === "n") owns(file, known, abs);
    if (!scheduled) {
      scheduled = true;
      realSetImmediate(flush).unref();
    }
    return true;
  };

  /*
   * 032-1424. The next run finds a folder with a made-up name that this one leaves, and it does the
   * same as this one until a call tells it of that. So a run whose calls can tell it nothing may
   * leave the folder. `meets` gets each call that is not known to be harmless. `p` says that one of
   * them could tell: it looked at a folder that holds such a name (`around`), or made, wrote, moved
   * or linked anything outside such a folder (`loose`). That can hold the name, and the next run may
   * read it first. Names are compared as on a disk that takes `Out` for `out`.
   */
  const isIn = (names, abs) => {
    for (const up of folders(abs)) if (names.has(up.toLowerCase())) return true;
    return false;
  };
  const realOf = (abs) => {
    try {
      const real = realpath(abs);
      const isInside = `${real}${path.sep}`.startsWith(realRoot);
      return isInside ? path.join(top, real.slice(realRoot.length)) : real;
    } catch {
      return null;
    }
  };
  /**
   * 032-1424. Does this name hold a millisecond of this file's run? Other digits can stand before
   * it or after it (`${process.pid}${Date.now()}`). No later run makes such a name again, but another
   * process can have one by now: so it counts only for a folder that a `mkdir` of the test made new.
   * A whole second can be a time rounded to a second, a minute or a day, which comes again.
   */
  const isTimed = (abs) => {
    current();
    const start = globalThis[STARTED] ?? since;
    for (const [digits] of path.basename(abs).matchAll(/\d{13,}/g))
      for (const time of [Number(digits.slice(0, 13)), Number(digits.slice(-13))])
        if (time > start && time <= now() && time % 1000 !== 0) return true;
    return false;
  };
  /** The topmost folder that a `mkdir` of `abs` is about to make, if it has such a name. */
  const timedPart = (abs) => {
    if (!calls.name?.startsWith("mkdir") || !/\d{13}/.test(abs)) return null;
    let first = null;
    try {
      for (const up of folders(abs)) {
        if (lstatSync(up, { throwIfNoEntry: false })) break;
        first = up;
      }
    } catch {
      return null;
    }
    return first !== null && isTimed(first) ? first : null;
  };
  /** Does `abs` lie in a folder with a made-up name, and no link there leads out of it? */
  const isMine = (file, known, abs) => {
    const random = randomPart(file, abs, root.length) ?? timedPart(abs);
    if (random !== null) known.mine.add(random.toLowerCase());
    if (!isIn(known.mine, abs)) return false;
    if (!known.linked) return true;
    let up = abs;
    try {
      while (!lstatSync(up, { throwIfNoEntry: false })) {
        if (known.mine.has(up.toLowerCase())) return true;
        up = path.dirname(up);
      }
    } catch {
      return false;
    }
    // A link to nothing has none: who writes there writes somewhere else.
    const real = realOf(up);
    return real !== null && isIn(known.mine, real);
  };
  const judge = (file, known) => {
    if (known.around.size === 0) return;
    // Only now, as most tests make no such name: where each look led to.
    for (const abs of known.looks.splice(0)) {
      known.met.add(abs.toLowerCase());
      known.met.add((realOf(abs) ?? abs).toLowerCase());
    }
    if (known.loose || [...known.around].some((dir) => known.met.has(dir))) add(file, "p", top);
  };
  const owns = (file, known, abs) => {
    const isNested = isIn(known.mine, path.dirname(abs));
    known.mine.add(abs.toLowerCase());
    if (isNested) return;
    for (const up of folders(path.dirname(abs))) known.around.add(up.toLowerCase());
    judge(file, known);
  };
  const meets = (abs = top, changes = true, isNodes = () => false) => {
    const file = current();
    if (typeof file !== "string") return;
    const known = knownOf(file);
    if (known.loose || (!changes && known.met.has(abs)) || isNodes()) return;
    if (changes === "links") known.linked = true;
    if (isMine(file, known, abs)) return;
    if (changes || isIn(known.mine, abs)) known.loose = true;
    else {
      known.met.add(abs);
      known.looks.push(abs);
    }
    judge(file, known);
  };

  const isThere = (abs) => {
    try {
      return statSync(abs, { throwIfNoEntry: false });
    } catch {
      return undefined;
    }
  };
  const isFile = (abs) => lstatSync(abs).isFile();
  const textOf = (abs) => {
    try {
      return readFileSync(abs, "utf8").trim();
    } catch {
      return "none";
    }
  };
  /** What the worktree's `HEAD` says now, `none` where there is none to read. */
  const headNow = () => {
    let dir = gitEntry;
    try {
      dir = path.resolve(top, /^gitdir:\s*(.+?)\s*$/m.exec(readFileSync(gitEntry, "utf8"))[1]);
    } catch {
      // a folder
    }
    return textOf(path.join(dir, "HEAD"));
  };
  /** The hash of `.git/config`, `none` without one, `other` in a repository that is not plain. */
  const configNow = () => {
    if (NOT_PLAIN.some((name) => isThere(gitDir + name))) return "other";
    try {
      return createHash("sha1")
        .update(readFileSync(`${gitDir}config`))
        .digest("hex");
    } catch {
      return "none";
    }
  };
  /**
   * What a key can hold of this look: `h` what `HEAD` says, `c` also the `config`, `e` also the
   * ref file of the branch. Null: nothing, as for a listing, a write or any other name.
   */
  const heldBy = (abs) => {
    // Nothing is below a file, and the key has its text.
    if (!isThere(gitEntry)?.isDirectory()) return "h";
    if (!"fs".includes(calls.kind) || calls.name.startsWith("cp")) return null;
    const name = abs === gitEntry ? "HEAD" : abs.slice(gitDir.length).split(path.sep).join("/");
    if (name === "HEAD") return "h";
    if (name === "config" || (NOT_PLAIN.includes(name) && !isThere(abs))) return "c";
    return name.startsWith("refs/heads/") && headNow() === `ref: ${name}` ? "e" : null;
  };
  /**
   * The current file used more of `.git` than its kind: `abs`, which is it or below it. The
   * first few say what the call was, for the text that tells why no result was saved.
   */
  const usesGit = (abs, held = heldBy(abs)) => {
    const file = current();
    if (typeof file !== "string") return;
    add(file, "g", gitEntry);
    const { k, u } = seen.get(file);
    const name = ` ${path.relative(top, abs).split(path.sep).join("/")}`;
    // Node calls `openSync` in its own `readFileSync`: name a path once.
    const has = (looks) => [...looks].some((look) => look.endsWith(name));
    if (held === null && u.size < LOOKS && !has(u)) add(file, "u", calls.name + name);
    if (has(k) || (held === null && k.size >= LOOKS)) return;
    add(file, "k", calls.name + name);
    add(file, "h", headNow());
    if (held === "c") add(file, "c", configNow());
    if (held === "e") add(file, "e", textOf(abs));
  };

  /** The same for what a link leads to. Later looks through it go unseen, so no key holds the folder. */
  const linksToGit = (target) => {
    if (!`${target}${path.sep}`.startsWith(gitDir)) return;
    if (target === gitEntry && isThere(target)?.isDirectory()) usesGit(target, null);
    else usesGit(target);
  };

  const randomPart = watchRandom(current);
  const addRandom = (file, abs) => {
    const made = randomPart(file, abs, root.length);
    if (made !== null) add(file, "n", made);
  };

  /**
   * Records `p` under each of `kinds`, resolving any symlink target at most once for the call.
   * `asked`: whether it is there and its kind, nothing more.
   */
  const recordKinds = (kinds, p, real = false, asked = false) => {
    try {
      const file = current();
      if (typeof file !== "string") return;
      const abs = scoped(p);
      if (abs === null) return;
      if (abs === gitEntry && !asked) usesGit(abs);
      const added = [];
      for (const kind of kinds) if (add(file, kind, abs)) added.push(kind);
      if (added.length === 0) return;
      if (real) return file;
      addRandom(file, abs);
      let target = resolveOnce(realpath, abs)();
      if (target === null) return file;
      if (realRoot !== root && `${target}${path.sep}`.startsWith(realRoot)) {
        target = path.join(top, target.slice(realRoot.length));
      }
      // Asked through a link too: a later read through it adds nothing new and would go unseen.
      if (target !== abs) linksToGit(target);
      if (target !== abs && kept(target)) {
        for (const kind of added) add(file, kind, target);
      }
      return file;
    } catch {
      // never the test's failure
    }
  };

  /**
   * 032-1424. `cp` of a folder, also of one behind a link, brings each name and each byte in it, and
   * Node asks for them below `fs`. So each folder in it counts as listed here, and each file as
   * read. A `filter` would make Node ask by `fs`, but by another way, with its own errors and
   * slower. What the run made itself is no input, if the copy does not follow a link in it.
   */
  const copies = (from, follows) => {
    const file = current();
    if (typeof file !== "string") return;
    const known = knownOf(file);
    if (!follows && isMine(file, known, from)) return;
    if (!follows && isAnew(known, from)) return meets(from);
    const above = new Set();
    const walk = (dir, isReal) => {
      const real = realpath(dir);
      if (above.has(real)) return;
      above.add(real);
      recordKinds(["l"], dir, isReal);
      meets(dir, false);
      for (const entry of readdirSync(dir, { withFileTypes: true })) {
        const abs = path.join(dir, entry.name);
        if (!kept(abs)) continue;
        const isLink = entry.isSymbolicLink();
        if (abs === gitEntry) recordKinds(["f"], abs);
        else if (isLink ? follows && isThere(abs)?.isDirectory() : entry.isDirectory())
          walk(abs, isReal && !isLink);
        else recordKinds(["f"], abs, isReal && !isLink);
      }
      above.delete(real);
    };
    try {
      walk(from, withSep(realpath(from)) === realRoot + withSep(from).slice(root.length));
    } catch {
      // Not all of it is known.
      meets();
    }
  };

  /**
   * 032-1424. What a `rename` takes away the test can read at its new place. So it is read and
   * written, each file in a folder too, and a run that puts it back has no result: its key would
   * hold neither names nor bytes. Not what the run wrote before.
   */
  const moves = (abs) => {
    const file = current();
    if (typeof file !== "string" || seen.get(file)?.changed.has(abs)) return;
    recordKinds(["f"], abs);
    if (lstatSync(abs).isDirectory()) copies(abs, false);
  };

  /**
   * A long-lived process that runs several batches, each for its own run, starts each batch
   * here: what is waiting goes to the batch before, every path is new again, and with `nextOut`
   * the records go to that folder, and children get it in `SQUEAL_OBSERVE`, both the one
   * `spawn.cjs` writes from `settings` and this process's own; `nextSkip` replaces `skip` when
   * given.
   */
  globalThis[Symbol.for("squeal.observeReset")] = (nextOut, nextSkip) => {
    flush();
    last = { file: undefined, at: now() };
    since = last.at;
    seen.clear();
    branched.clear();
    if (typeof nextOut !== "string" || nextOut === "") return;
    if (Array.isArray(nextSkip)) settings.skip = nextSkip.filter((s) => typeof s === "string");
    settings.out = nextOut;
    skip = [nextOut, ...settings.skip].map(withSep);
    output = outputIn(nextOut);
    // What a child inherits names the same folder: `spawn.cjs` leaves another folder's settings alone.
    process.env[VARIABLE] = stringify(settings);
  };

  /** The file that a call wrote whole, or undefined if that is not surely so. */
  const wholeOf = ({ 1: data, 2: encoding }) => {
    if (![undefined, "utf8", "utf-8"].includes(encoding)) return;
    // Other bytes than U+FFFD can read back as it.
    const text = typeof data === "string" && data.length <= OWN_ONE && !data.includes("\uFFFD");
    if (text) return bytesFrom(data);
    if (isUint8Array(data) && data.length <= OWN_ONE) return bytesFrom(data);
  };
  /**
   * The encoding in which a read with these options gives a file, null for its bytes. Undefined if
   * it can be another one, or if the read can also write (`flag`).
   */
  const encodingOf = (options) => {
    let encoding = options ?? null;
    if (encoding !== null && typeof encoding === "object") {
      if (isProxy(options) || Object.getPrototypeOf(options) !== Object.prototype) return;
      const own = Object.getOwnPropertyDescriptors(options);
      if (own.flag && own.flag.value !== "r") return;
      if (own.encoding && !("value" in own.encoding)) return;
      encoding = own.encoding?.value ?? null;
    }
    return encoding === null || READ_AS.includes(encoding) ? encoding : undefined;
  };
  /** Does what a read gave in `encoding` say exactly `bytes`? */
  const isSame = (value, bytes, encoding) =>
    encoding === null
      ? isUint8Array(value) && compare(value, bytes) === 0
      : encoding !== undefined && value === bufferText.call(bytes, encoding);
  /** Does `rmSync` with these options say the same whether anything was there or not? */
  const isForced = (options) => isSet(options, "force");
  const isSet = (options, name) => {
    if (options === null || typeof options !== "object" || isProxy(options)) return false;
    return Object.getOwnPropertyDescriptor(options, name)?.value === true;
  };
  /**
   * Are these options all that they seem to be? Node copies the enumerable ones, and calls the
   * test for a getter and for a proxy. Jest's tests have another `Object.prototype`.
   */
  const isBare = (options) => {
    if (options === null || typeof options !== "object") return true;
    if (isProxy(options)) return false;
    const proto = Object.getPrototypeOf(options);
    if (proto !== null && proto !== Object.prototype) {
      if (isProxy(proto) || Object.getPrototypeOf(proto) !== null) return false;
      if (!Object.hasOwn(proto, "isPrototypeOf")) return false;
    }
    const own = Object.getOwnPropertyDescriptors(options);
    return Reflect.ownKeys(own).every((name) => "value" in own[name] && own[name].enumerable);
  };
  /** Does the call with `p` go to `abs` itself, and not through a link? */
  const isPlain = (p, abs) => {
    const real = path.dirname(realRoot + abs.slice(root.length));
    return realpath(path.dirname(abs)) === real && isStraight(p);
  };
  const isWithin = (abs, name) => name === abs || name.startsWith(withSep(abs));
  const asked = (known, abs) =>
    !known.cleared.has(abs) && LOOK_KINDS.some((kind) => known[kind].has(abs));
  const isListed = (known, dir) => known.l.has(dir) && !known.cleared.has(dir);
  const disown = (file, known, abs) => {
    if (known.own.delete(abs)) known.told.add(abs);
    if (known.v.has(abs) || known.wrote.has(abs)) add(file, "x", abs);
  };
  /** The test's own process has just written these bytes whole, or removed the file. */
  const wrote = (file, known, abs, bytes) => {
    known.wrote.add(abs);
    const hash = bytes ? createHash("sha1").update(bytes).digest("hex") : "-";
    add(file, "y", `${nanoseconds()} ${hash} ${abs}`);
  };

  /**
   * 032-1136, 032-1324. The test's own process wrote this file whole before any other call on it
   * (`tells`), so what was there before says nothing to the test. Each later read or look is compared with what
   * it wrote: a change by anybody else takes the proof away for good (`x`), and so does a call
   * that is not followed here. `v` tells of the proof, without any bytes.
   *
   * Records `abs` for the call `kind` with `args`. May return an observer of that call: `later`
   * once a promise goes on beside the test, `end` with whether it succeeded and its result.
   * `blind` says of a removal that the test learns nothing by what Node looks at for it, and
   * `quiet` that it does not hear either whether anything was there.
   */
  const proof = (kind, abs, args) => {
    const file = current();
    const before = seen.get(file);
    const own = before?.own;
    const names = [];
    if (kind === "remove") {
      for (const name of own?.keys() ?? []) if (isWithin(abs, name)) names.push(name);
    } else if (own?.has(abs)) names.push(abs);
    const first = kind === "write" && !(before && (asked(before, abs) || isTold(before, abs)));
    const ends = kind === "remove" && before?.fresh === abs;
    // Also at the end of a removal that goes on beside the test. Node itself can have looked.
    const isClean = () =>
      ends &&
      !(before.f.has(abs) && !before.cleared.has(abs)) &&
      ![abs, path.dirname(abs)].some((dir) => isListed(before, dir));
    const clean = isClean();
    const free = typeof file === "string" && !settings.started && !branched.has(file);
    const follows = free && proving === null && (names.length > 0 || first || kind === "remove");
    // Node's own functions call others of `fs` that are wrapped too.
    if (follows) proving = { abs, kind };
    recordKinds([kind === "read" || kind === "look" ? "f" : "w"], abs, false, kind === "look");
    const known = seen.get(file);
    if (kind === "created" && known) {
      known.anew.add(abs);
      if (free) known.fresh = abs;
    }
    if (!follows || known === undefined) {
      if (follows) proving = null;
      else if (kind === "write" || kind === "remove") tells(abs);
      return;
    }
    const encoding = kind === "read" ? encodingOf(args[1]) : undefined;
    const quiet = kind === "remove" && isForced(args[1]);
    const bare = kind !== "remove" || isBare(args[1]);
    // What the test does while Node reads its options is its own.
    if (!bare) proving = null;
    /**
     * 032-1380. Whatever stood there is removed, and before and beside that the test asked
     * nothing of it: not of the folder, of a name in it or of the names beside it, here or in a
     * process that it started. Or the test made all of it itself.
     */
    const isBlind = () => {
      if (kind !== "remove" || branched.has(file) || !bare) return false;
      if (!isSet(args[1], "recursive")) return false;
      if (isAnew(known, abs)) return true;
      const above = [...folders(path.dirname(abs))];
      const isShown = known.shown.has(above[0]) || above.some((up) => known.r.has(up));
      return quiet && !isShown && !isTold(known, abs);
    };
    let blind = isBlind();
    try {
      blind &&= isPlain(args[0], abs);
    } catch {
      blind = false;
    }
    if (kind === "write" && names.length === 0) names.push(abs);
    // Until it ended nobody knows what the file holds.
    const data = kind === "write" ? wholeOf(args) : undefined;
    const open = new Map();
    if (kind === "write" || kind === "remove") {
      for (const name of names) {
        open.set(name, {});
        known.own.set(name, open.get(name));
      }
    }
    const holds = (result) => {
      if (!isPlain(args[0], abs)) return;
      if (isListed(known, path.dirname(abs))) return;
      const now = known.own.get(abs);
      if (kind === "write") {
        let all = data?.length;
        for (const { bytes } of known.own.values()) all += bytes?.length ?? 0;
        if (now !== open.get(abs) || !(all <= OWN_ALL) || !isFile(abs)) return;
        // Else the write changed another name as well.
        if (lstatSync(abs).nlink !== 1) return;
        now.bytes = data;
        return true;
      }
      if (kind === "look" && now?.gone) return !isThere(abs);
      if (now?.bytes === undefined || !isFile(abs)) return;
      const same =
        kind === "read"
          ? isSame(result, now.bytes, encoding)
          : compare(readFileSync(abs), now.bytes) === 0;
      if (!same) return;
      add(file, "v", abs);
      return true;
    };
    return {
      blind,
      quiet,
      later: () => {
        proving = null;
      },
      end: (worked, result) => {
        // What the test saw of the folder is an input, also if nothing else asked for it. Node's
        // own looks would have said so, and the native `rmSync` has none.
        const saw = kind === "remove" && [...known.shown].some((name) => isWithin(abs, name));
        if (saw || (blind && !(worked && isBlind()))) {
          proving = null;
          for (const each of ["f", "l"]) add(file, each, abs);
        }
        proving = { abs, kind };
        try {
          if (worked && !branched.has(file)) {
            if (kind === "remove") {
              for (const name of names) {
                if (known.own.get(name) === open.get(name)) known.own.get(name).gone = true;
                if (known.wrote.has(name)) wrote(file, known, name);
              }
              if (clean && isClean() && names.some((name) => known.v.has(name)))
                add(file, "v", abs);
              if (ends) known.fresh = null;
              if (!quiet) touch(known, abs);
              known.anew.add(abs);
              return;
            }
            if (holds(result)) {
              if (kind === "write") wrote(file, known, abs, data);
              return;
            }
          }
        } catch {
          // no proof
        } finally {
          proving = null;
        }
        for (const name of names) disown(file, known, name);
        if (kind === "write" || kind === "remove") tells(abs);
      },
    };
  };

  /** Node deletes `p` within the removal of a folder, which says all that there is to say of it. */
  const removed = (p) => {
    const before = proving;
    try {
      proving = { abs: toPath(p), kind: "remove" };
      recordKinds(["w"], p);
    } finally {
      proving = before;
    }
  };

  /**
   * 032-1308. Before a `mkdir` of `abs`: what to call with its result once it succeeded. A folder
   * that it made held nothing before, so what the run finds there is its own, whatever its
   * name. Not one that this file changed before: what it removed can be what it saw. Nor one
   * that it looked at before it started a process, which can have removed it unseen. What a
   * process or thread of the test makes is not told apart from what stood there.
   */
  const making = (abs, bare, p) => {
    const file = current();
    if (typeof file !== "string" || settings.started || !isStraight(p)) return;
    const known = seen.get(file);
    const clean = [];
    for (let at = abs; at.length > top.length; at = path.dirname(at)) {
      if (known?.changed.has(at) || (branched.has(file) && known?.looked.has(at))) break;
      clean.push(at);
      if (bare) break;
    }
    if (clean.length === 0) return;
    const cwd = path.resolve(".");
    return (result) => {
      // A name is the first folder made, in the spelling of the call. None can also mean
      // that with `recursive` all of them stood there.
      if (typeof result !== "string" && !bare) return;
      const first = typeof result === "string" ? path.resolve(cwd, result) : abs;
      // Not through a link, which can lead to a folder of another name.
      if (realpath(abs) !== realRoot + abs.slice(root.length)) return;
      for (const at of clean) {
        if (at === first || at.startsWith(withSep(first))) add(file, "b", `${now()} ${at}`);
      }
      if (!clean.includes(first)) return;
      knownOf(file).anew.add(first);
      if (isTimed(first)) add(file, "n", first);
    };
  };

  /** Records `p`, and the kept target of any symlink on its way; `real` when it is one already. */
  const record = (kind, p, real = false) => {
    if (kind === "s") recordKinds(["f"], p, real, true);
    else recordKinds(kind === "g" ? [] : [kind], p, real);
  };

  /** A module load or the entry point: in a process the test file started, `d` too. */
  const load = (p, real = false) => {
    Object.assign(calls, { name: "import", kind: "m" });
    recordKinds(settings.started ? ["f", "m", "d"] : ["f", "m"], p, real);
  };

  /** A module from outside the worktree, by its real path (032-880). Its packages have a key. */
  const outside = (abs) => {
    if (abs.startsWith(root) || abs.startsWith(realRoot) || abs.startsWith(OWN)) return;
    const file = current();
    if (typeof file === "string" && !abs.includes(nodeModules)) add(file, "o", abs);
  };

  const Worker = workerThreads.Worker; // before `wrapChildren` replaces it
  wrapFs({
    scoped,
    unkept,
    record,
    proof,
    removed,
    making,
    tells,
    meets,
    moves,
    copies,
    plain,
    calls,
  });
  // A worker may stop without an output line. Do not rely on the absence of one.
  const starting = () => {
    const file = current();
    if (typeof file === "string") {
      branched.add(file);
      // So nobody knows what it looked at.
      add(file, "p", top);
      seen.get(file)?.own.clear();
      const known = seen.get(file);
      for (const path of known ? [...known.v, ...known.wrote] : []) add(file, "x", path);
    }
    return file;
  };
  wrapChildren({
    current: starting,
    record,
    scoped,
    calls,
    self: SELF,
    variable: VARIABLE,
    settings,
  });

  module_.syncBuiltinESMExports();

  /** The exact path a `file:` or relative specifier names; null for a bare one (011-60). */
  const named = (specifier, parentURL) => {
    if (typeof specifier !== "string") return null;
    if (specifier.startsWith("file:")) return new URL(specifier);
    if (!/^\.{0,2}\//.test(specifier)) return null;
    if (typeof parentURL === "string" && parentURL.startsWith("file:")) {
      return new URL(specifier, parentURL);
    }
    // a missing entry point under a `--require` resolves with no parent URL
    return path.isAbsolute(specifier) ? specifier : null;
  };
  const withoutQuery = (url) => new URL(url.href.replace(/[?#].*$/, ""));

  /**
   * Row 032-886: for a folder that `specifier` names, its `package.json` says which file is
   * loaded, and `box.js` beside `box/` would be loaded in its place. Node asks for them without
   * an `fs` call. There or not, they are reads. `loaded` is a URL's path. One that is not there
   * is an `a`, and beside a folder that `mkdtemp` named its name is as random (`n`).
   */
  const folder = (specifier, parentURL, loaded) => {
    if (typeof specifier !== "string" || !/^(\.{0,2}\/|\.\.?$|file:)/.test(specifier)) return;
    const last = specifier.slice(specifier.lastIndexOf("/") + 1);
    const dots = /^\.\.?$/.test(last);
    const target = named(dots ? `${specifier}/` : specifier, parentURL);
    if (target === null) return;
    // Nearly every load names its file by its path. The file's name alone does not prove
    // that: `main` of `box/` can be `nested/box.js`.
    const asks = target instanceof URL ? target.pathname : target;
    if (loaded.startsWith(asks) && /^(\.(js|json|node))?$/.test(loaded.slice(asks.length))) return;
    const asked = path.resolve(target instanceof URL ? fileURLToPath(target) : target);
    if (statSync(asked, { throwIfNoEntry: false })?.isDirectory() !== true) return;
    const beside = last !== "" && !dots ? [".js", ".json", ".node"].map((e) => asked + e) : [];
    const file = current();
    const random = seen.get(file)?.n.has(asked) === true;
    for (const name of [path.join(asked, "package.json"), ...beside]) {
      let kind = "f";
      try {
        if (statSync(name, { throwIfNoEntry: false }) === undefined) kind = "a";
      } catch {
        // a link that nobody can follow: Node goes on to the next name too
      }
      record(kind, name);
      if (random) add(file, "n", name);
    }
  };

  if (typeof module_.registerHooks === "function") {
    module_.registerHooks({
      resolve(specifier, context, nextResolve) {
        let resolved;
        try {
          resolved = nextResolve(specifier, context);
        } catch (error) {
          // A missing target is kept as read, absent, so creating it re-keys the file. It is no
          // module loaded, so not `m` or `d`. No candidate is guessed: a bare specifier names no path.
          try {
            const target = named(specifier, context?.parentURL);
            if (target !== null) record("f", target instanceof URL ? withoutQuery(target) : target);
          } catch {
            // never the test's failure
          }
          throw error;
        }
        if (typeof resolved?.url === "string" && resolved.url.startsWith("file:")) {
          try {
            // Node resolves through symlinks already
            const loaded = withoutQuery(new URL(resolved.url));
            load(loaded, true);
            folder(specifier, context?.parentURL, loaded.pathname);
            outside(fileURLToPath(loaded));
          } catch {
            // never the test's failure
          }
        }
        return resolved;
      },
    });
  }

  // The entry point of a child `node script.mjs`; a thread's argv is its parent's. Under `-e` or
  // `-p` there is none: `argv[1]` is the first argument, often JSON or another worktree's path (001-261).
  const evaluated = process.execArgv.some((arg) => /^(-[a-z]*[ep]|--eval|--print)(=|$)/.test(arg));
  if (workerThreads.isMainThread && !evaluated && typeof process.argv[1] === "string") {
    load(process.argv[1]);
  }

  process.on("exit", flush);
  // Before a message the sender can be stopped at: `process.send`, and a thread's port message,
  // unless it goes to a Worker this thread started. A main thread is stopped by no thread, and
  // a message to its own Worker stops no sender: esbuild posts one per `transformSync` (001-147).
  const wrap = (target, name, around) => {
    const original = target?.[name];
    if (typeof original !== "function") return;
    const wrapped = function (...args) {
      return around(() => original.apply(this, args));
    };
    Object.defineProperties(wrapped, Object.getOwnPropertyDescriptors(original));
    target[name] = wrapped;
  };
  const flushFirst = (call) => {
    try {
      flush();
    } catch {
      // never the test's failure
    }
    return call();
  };
  if (!workerThreads.isMainThread) {
    // `Worker.prototype.postMessage` posts through a `MessagePort`
    let toWorker = 0;
    wrap(Worker?.prototype, "postMessage", (call) => {
      toWorker++;
      try {
        return call();
      } finally {
        toWorker--;
      }
    });
    wrap(workerThreads.MessagePort?.prototype, "postMessage", (call) =>
      toWorker > 0 ? call() : flushFirst(call),
    );
  }
  wrap(process, "send", flushFirst);
}
