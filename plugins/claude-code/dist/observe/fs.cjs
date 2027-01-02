// The recorder's `fs` wrappers (`recorder.cjs`; spec 001 D4; tasks 001-132,
// 001-135). Classifies what a call does, not the permission it asks for: an
// open that can read is a read; an open is a write only when it truncates or
// creates; a descriptor or FileHandle is a write when something writes,
// appends or truncates through it (review wave 12d, B3). Each wrapper records,
// then calls the original with the caller's own arguments.
"use strict";
const crypto = require("node:crypto");
const fs = require("node:fs");
const path = require("node:path");
const { isProxy } = require("node:util").types;

const { O_RDONLY, O_WRONLY, O_RDWR, O_CREAT, O_TRUNC, O_APPEND, O_EXCL } = fs.constants;
const O_ACCMODE = 3;
const R = O_RDONLY;
const RW = O_RDWR;
const W = O_TRUNC | O_CREAT | O_WRONLY;
const WP = O_TRUNC | O_CREAT | O_RDWR;
const A = O_APPEND | O_CREAT | O_WRONLY;
const AP = O_APPEND | O_CREAT | O_RDWR;
/** Node's string flags as open(2) flags (`stringToFlags`); `x` only adds O_EXCL. */
const FLAGS = {
  r: R,
  rs: R,
  sr: R,
  "r+": RW,
  "rs+": RW,
  "sr+": RW,
  w: W,
  wx: W | O_EXCL,
  xw: W | O_EXCL,
  "w+": WP,
  "wx+": WP | O_EXCL,
  "xw+": WP | O_EXCL,
  a: A,
  ax: A | O_EXCL,
  xa: A | O_EXCL,
  as: A,
  sa: A,
  "a+": AP,
  "ax+": AP | O_EXCL,
  "xa+": AP | O_EXCL,
  "as+": AP,
  "sa+": AP,
};

/**
 * What the caller gets for its promise `result`, once `see` has had its value.
 * Never `result` with a handler beside it: that marks its rejection as handled,
 * and a test that forgets an `await` on a failing call passes (row 032-590).
 * The promise after it fails as it does, for its owner alone to handle.
 */
const after = (result, see, fail) =>
  typeof result?.then === "function"
    ? result.then(
        (value) => {
          see(value);
          return value;
        },
        fail &&
          ((error) => {
            fail();
            throw error;
          }),
      )
    : result;

/** The file of the code that called `called`, over other wrappers, or undefined if nobody can tell. */
const callerOf = (called) => {
  // Only where both can be put back as they were.
  const before = ["prepareStackTrace", "stackTraceLimit"].map((name) => [
    name,
    Object.getOwnPropertyDescriptor(Error, name),
  ]);
  const isSafe = ({ 1: own }) =>
    own === undefined || ("value" in own && own.writable && own.configurable);
  if (!Object.isExtensible(Error) || !before.every(isSafe)) return undefined;
  try {
    const at = {};
    Error.prepareStackTrace = (_, sites) => sites;
    Error.stackTraceLimit = 4;
    Error.captureStackTrace(at, called);
    return at.stack.map((site) => site.getFileName()).find((name) => name !== __filename);
  } catch {
    return undefined;
  } finally {
    for (const [name, own] of before) {
      // Neither throws: that would be a failure of the test.
      if (own) Reflect.defineProperty(Error, name, own);
      else Reflect.deleteProperty(Error, name);
    }
  }
};
/**
 * Does a function of `fs` call `called`, as `realpath` and `cp` call `stat`? Then the test does not
 * get the result. It does from the rest of Node: `promisify(fs.stat)`.
 */
const isInner = (called) => /^node:(fs$|internal\/fs\/)/.test(callerOf(called));

/**
 * 032-1424. The looks that tell a test nothing of what an earlier run left beside a folder with a
 * made-up name: the row has the path, or the bytes of a file, and a folder has no more to say.
 */
const PLAIN_LOOKS = new Set(
  [
    "access",
    "copyFile",
    "createReadStream",
    "exists",
    "openAsBlob",
    "readFile",
    "realpath",
  ].flatMap((name) => [name, `${name}Sync`]),
);
/** With a `filter` Node walks the folder by `fs` itself, and only what that lets pass is an input. */
const isFiltered = (options) => typeof options?.filter === "function";
/** Does this `cp` leave links as they are? With `dereference` it shows what they lead to. */
const keepsLinks = (options) =>
  options === undefined ||
  typeof options === "function" ||
  (options !== null &&
    typeof options === "object" &&
    !isProxy(options) &&
    !("dereference" in options));
/** Of the other functions, those that are about their first path alone. */
const ONE_PATH = /^(l?ch(mod|own)|l?utimes|readlink)(Sync)?$/;

/** The functions that `wrapFs` has, or that ask nothing of a path. */
const handled = new Map();
const SILENT = /^([A-Z_]|f(chmod|chown|datasync|sync|utimes)(Sync)?$|readv?(Sync)?$|unwatchFile$)/;

const replace = (target, name, make) => {
  const original = target?.[name];
  if (typeof original !== "function") return;
  if (!handled.has(target)) handled.set(target, new Set());
  handled.get(target).add(name);
  const wrapped = make(original);
  Object.defineProperties(wrapped, Object.getOwnPropertyDescriptors(original));
  target[name] = wrapped;
};

/**
 * Wraps `fs` and `fs.promises` for `api`: `scoped(p)` the absolute path of a
 * recordable `p`, or `null`; `record(kind, abs)` with kind `f` read, `s` asked
 * whether it is there or of what kind (an `f` that did not see the content),
 * `l` listed, `r` listed with `recursive: true` (also `l`), `w` written, `n` a
 * folder with a name that the system made up (also `w`). `proof`, when
 * present, records a call on one file with its arguments, and may return an observer of it.
 * `making`, when present, gets the folder that a `mkdir` is about to make and whether it is
 * surely without `recursive` and the path as the test wrote it, and may return an observer of
 * its result.
 * `tells`, when present, gets each path of a call that can say what was there before, or none for
 * all paths. `meets`, when present, gets each path of a call that is not known to be harmless
 * beside a folder with a made-up name, whether it can leave something behind (`"links"`: also a link), and a question
 * whether Node itself made the call (032-1424). `plain` is `scoped` without any record of the look. `removed`, when present, gets
 * each path that Node's own removal of a folder deletes.
 * `unkept`, when present, gives the absolute path of a `p` in `node_modules`, or `null`.
 * `moves`, when present, gets each path that a `rename` takes away.
 * `copies`, when present, gets each folder that a `cp` copies, and whether that follows links.
 * `calls`, when present, gets the name of the function being recorded, and the kind.
 */
function wrapFs(api) {
  const { lstatSync, statSync } = fs;
  const { calls = {} } = api;
  const promises = fs.promises;
  /** Descriptors and FileHandles opened on a recordable path. */
  const fds = new Map();
  const handles = new WeakMap();
  const pathOf = (p) => {
    if (typeof p === "number") return fds.get(p) ?? null;
    if (p !== null && typeof p === "object" && handles.has(p)) return handles.get(p);
    return api.scoped(p);
  };
  const isFolder = (abs) => {
    try {
      return lstatSync(abs).isDirectory();
    } catch {
      return false;
    }
  };
  /** Also where a link leads to: `link/` names the folder itself. */
  const leadsToFolder = (abs) => {
    try {
      return statSync(abs).isDirectory();
    } catch {
      return false;
    }
  };
  /** 032-1424: only what is surely harmless is not told to `meets`. */
  const meet =
    api.meets &&
    ((kind, abs, args) => {
      const { name, called } = calls;
      if (kind === "w") {
        if (name.startsWith("mkdtemp")) return;
        // One that stands is not made. Each other call makes something, or fails next time.
        if (name.startsWith("mkdir") && isFolder(abs)) return;
        return api.meets(abs, /^(cp|rename)/.test(name) ? "links" : true);
      }
      if (kind === "n" || PLAIN_LOOKS.has(name)) return;
      // `copies` tells it, folder by folder, or Node does, by `fs`.
      if (name.startsWith("cp") && api.plain(abs) !== null && leadsToFolder(abs)) return;
      const isNodes = /stat(Sync)?$/.test(name) ? () => isInner(called) : undefined;
      api.meets(abs, name.startsWith("cp") && !keepsLinks(args[2]), isNodes);
    });
  const record = (kind, p, proof, args) => {
    try {
      const abs = pathOf(p);
      // No row names it, and it can show a name all the same.
      const met = abs ?? api.unkept?.(p) ?? null;
      if (met !== null) meet?.(kind, met, args);
      if (abs === null) return;
      if (kind === "i") return;
      if (proof && api.proof) return api.proof(proof, abs, args);
      // A copy reads a folder with all that is in it.
      if (kind === "w" ? !calls.name?.startsWith("mk") : /^c(opy|p)/.test(calls.name)) {
        api.tells?.(abs);
      }
      if (kind === "w" && p === args?.[0] && calls.name?.startsWith("rename")) api.moves?.(abs);
      api.record(kind, abs);
      if (
        kind === "f" &&
        calls.name?.startsWith("cp") &&
        !isFiltered(args[2]) &&
        leadsToFolder(abs)
      )
        api.copies?.(abs, !keepsLinks(args[2]));
    } catch {
      // never the test's failure
    }
  };

  const wrap = (target, name, kind, index = 0, proof) =>
    replace(
      target,
      name,
      (original) =>
        function called(...args) {
          Object.assign(calls, { name, kind, called });
          // More than whether it is there: its mode can be somebody else's (032-1324).
          const asksMore = proof === "look" && args[1] != null && args[1] !== 0;
          const seen = record(kind, args[index], !asksMore && proof, args);
          if (!seen) return original.apply(this, args);
          let result;
          try {
            result = original.apply(this, args);
          } catch (error) {
            seen.end(false);
            throw error;
          }
          if (target === promises) {
            seen.later();
            return after(
              result,
              (value) => seen.end(true, value),
              () => seen.end(false),
            );
          }
          seen.end(true, result);
          return result;
        },
    );
  /** A listing, and a recursive one when its options say so (task 001-139). */
  const list = (target, name) =>
    replace(
      target,
      name,
      (original) =>
        function (...args) {
          Object.assign(calls, { name, kind: "l" });
          record("l", args[0]);
          const options = args[1];
          if (options !== null && typeof options === "object" && options.recursive === true) {
            record("r", args[0]);
          }
          return original.apply(this, args);
        },
    );
  const forget = (target, name) =>
    replace(
      target,
      name,
      (original) =>
        function (...args) {
          if (typeof args[0] === "number") fds.delete(args[0]);
          return original.apply(this, args);
        },
    );

  /** The flags of an open(2); `undefined` for some that Node rejects. */
  const flagsOf = (flags) =>
    flags == null || typeof flags === "function"
      ? R
      : typeof flags === "number"
        ? flags
        : FLAGS[flags];
  /** Records what opening `abs` with `flags` does. */
  const opening = (abs, flags) => {
    const f = flagsOf(flags);
    if (typeof f !== "number") return;
    if ((f & O_ACCMODE) !== O_WRONLY) api.record("f", abs);
    const creates = (f & O_CREAT) !== 0 && lstatSync(abs, { throwIfNoEntry: false }) === undefined;
    if ((f & O_TRUNC) !== 0 || creates) api.record("w", abs);
  };
  let handlesWrapped = false;
  const track = (opened, abs) => {
    if (typeof opened === "number") fds.set(opened, abs);
    else if (opened !== null && typeof opened === "object") {
      handles.set(opened, abs);
      if (!handlesWrapped) {
        handlesWrapped = true;
        wrapHandles(Object.getPrototypeOf(opened));
      }
    }
  };
  const wrapHandles = (proto) => {
    for (const name of [
      "write",
      "writev",
      "writeFile",
      "appendFile",
      "truncate",
      "createWriteStream",
    ]) {
      replace(
        proto,
        name,
        (original) =>
          function (...args) {
            Object.assign(calls, { name, kind: "w" });
            record("w", this);
            return original.apply(this, args);
          },
      );
    }
    wrapFstat(proto, "stat", (handle) => handle);
  };
  /** Opening it was recorded. This tells more of a folder than that it is there. */
  const wrapFstat = (target, name, of) =>
    replace(
      target,
      name,
      (original) =>
        function called(...args) {
          Object.assign(calls, { name, kind: "i", called });
          record("i", of(this, args));
          return original.apply(this, args);
        },
    );
  const wrapOpen = (target, name) =>
    replace(
      target,
      name,
      (original) =>
        function (p, ...rest) {
          let abs = null;
          const reads = ((flagsOf(rest[0]) ?? W) & (O_ACCMODE | O_CREAT | O_TRUNC)) === O_RDONLY;
          Object.assign(calls, { name, kind: reads ? "f" : "w" });
          try {
            abs = api.scoped(p);
            const unkept = abs === null ? api.unkept?.(p) : null;
            if (unkept) api.meets?.(unkept, !reads);
            if (abs !== null) {
              api.tells?.(abs);
              if (!reads) api.meets?.(abs, true);
              opening(abs, rest[0]);
            }
          } catch {
            abs = null;
          }
          if (abs === null) return original.call(this, p, ...rest);
          if (target === promises) {
            return after(original.call(this, p, ...rest), (handle) => {
              try {
                track(handle, abs);
              } catch {
                // never the test's failure
              }
            });
          }
          if (name === "openSync") {
            const fd = original.call(this, p, ...rest);
            track(fd, abs);
            return fd;
          }
          const at = rest.length - 1;
          const callback = rest[at];
          if (typeof callback === "function") {
            rest[at] = function (...results) {
              if (!results[0]) track(results[1], abs);
              return callback.apply(this, results);
            };
          }
          return original.call(this, p, ...rest);
        },
    );

  const made = (dir) => {
    Object.assign(calls, { name: "mkdtemp", kind: "w" });
    record("w", dir, "created");
    record("n", dir);
  };
  /**
   * `mkdtemp` creates the directory it returns, so that path is written, as
   * `mkdir`'s is: what the test reads below it is its own scratch (016 D4,
   * the written-directory bound). Sync, callback and promise forms.
   */
  const wrapCreate = (target, name) =>
    replace(
      target,
      name,
      (original) =>
        function (...args) {
          if (target === promises) {
            return after(original.apply(this, args), made);
          }
          if (name === "mkdtempSync") {
            const dir = original.apply(this, args);
            made(dir);
            return dir;
          }
          const at = args.length - 1;
          const callback = args[at];
          if (typeof callback === "function") {
            args[at] = function (...results) {
              if (!results[0]) made(results[1]);
              return callback.apply(this, results);
            };
          }
          return original.apply(this, args);
        },
    );

  /** Tells the result of a call that succeeded to its observer. */
  const tell = (result, observer) => {
    try {
      observer?.(result);
    } catch {
      // A recorder failure cannot turn a successful call into a throw.
    }
  };

  /**
   * `mkdir` writes; whether it made the folder, only its result tells (032-1308). The options are
   * the test's: a look at them can run its code.
   */
  const wrapMkdir = (name) =>
    replace(
      fs,
      name,
      (original) =>
        function (...args) {
          Object.assign(calls, { name, kind: "w" });
          let made;
          try {
            const abs = api.scoped(args[0]);
            const bare = args[1] === null || typeof args[1] !== "object";
            if (abs !== null) made = api.making?.(abs, bare, args[0]);
          } catch {
            // never the test's failure
          }
          record("w", args[0]);
          const see = (result) => tell(result, made);
          const at = args.length - 1;
          const callback = args[at];
          if (made && name === "mkdir" && typeof callback === "function") {
            args[at] = function (...results) {
              if (!results[0]) see(results[1]);
              return callback.apply(this, results);
            };
          }
          const result = original.apply(this, args);
          if (name === "mkdirSync") see(result);
          return result;
        },
    );

  /**
   * 032-1329. The same of a promise, by the one after it (`after`). That one comes a turn
   * later, which a test can see only of a call that Node refuses at once. So Node's own promise
   * where the arguments are not surely good, or only the test's code can tell.
   */
  const isGood = (options) => {
    if (options === undefined || options === null) return true;
    if (typeof options !== "object") return false;
    // Step by step, as a look at a name further up can run code too.
    for (let at = options; at !== null; at = Object.getPrototypeOf(at)) {
      if (isProxy(at)) return false;
      for (const [name, type] of Object.entries({ recursive: "boolean", mode: "number" })) {
        const own = Object.getOwnPropertyDescriptor(at, name);
        if (own === undefined) continue;
        if (at !== options || !("value" in own)) return false;
        const { value } = own;
        if (value === undefined) continue;
        if (typeof value !== type || (type === "number" && value !== value >>> 0)) return false;
      }
    }
    return true;
  };
  const wrapMkdirPromise = () =>
    replace(
      promises,
      "mkdir",
      (original) =>
        function (...args) {
          Object.assign(calls, { name: "mkdir", kind: "w" });
          let made;
          try {
            const abs = api.scoped(args[0]);
            if (abs !== null && isGood(args[1])) {
              made = api.making?.(abs, args[1] == null, args[0]);
            }
          } catch {
            // never the test's failure
          }
          record("w", args[0]);
          const result = original.apply(this, args);
          return made ? after(result, (value) => tell(value, made)) : result;
        },
    );

  /**
   * 032-1380. Node removes a folder by the public functions of `fs`: for the callback and the
   * promise form always, for `rmSync` before Node 24. What they see there, Node sees and not the
   * test. So if the test learns nothing by the removal (`blind`), no look of these is recorded,
   * and what goes is written (`removed`). Any other one is recorded like a removal by the test.
   */
  const removals = new Set();
  /** Node looks at the path of a removal by another file, before `rm` returns. */
  let starting = false;
  const placeOf = (p) => {
    try {
      return api.plain(p);
    } catch {
      return null;
    }
  };
  const wrapRemoval = (target, name) =>
    replace(
      target,
      name,
      (original) =>
        function (...args) {
          Object.assign(calls, { name, kind: "w" });
          const seen = record("w", args[0], "remove", args);
          const going = { abs: placeOf(args[0]), blind: seen?.blind === true };
          // Nothing is recorded of it, so Node's own promise, which is a turn earlier.
          if (going.abs === null) return original.apply(this, args);
          const end = (worked) => {
            removals.delete(going);
            seen?.end(worked);
          };
          const at = args.length - 1;
          const callback = args[at];
          if (target !== promises && name === "rm" && typeof callback === "function") {
            args[at] = function (...results) {
              end(!results[0]);
              return callback.apply(this, results);
            };
          }
          removals.add(going);
          let result;
          try {
            starting = going.blind && seen.quiet;
            result = original.apply(this, args);
          } catch (error) {
            end(false);
            throw error;
          } finally {
            starting = false;
          }
          if (name === "rmSync") end(true);
          else seen?.later();
          if (target !== promises) return result;
          return after(
            result,
            () => end(true),
            () => end(false),
          );
        },
    );
  /** Is this path only in removals that the test learns nothing by? */
  const isBlind = (p) => {
    const abs = removals.size === 0 ? null : placeOf(p);
    if (abs === null) return false;
    const around = [...removals].filter(
      (each) => each.abs !== null && `${abs}${path.sep}`.startsWith(`${each.abs}${path.sep}`),
    );
    return around.length > 0 && around.every((each) => each.blind);
  };
  /** Does Node's own removal call `called` for `p`, and not the test beside it? */
  const isRemoval = (called, p) => {
    if (!isBlind(p)) return false;
    const by = callerOf(called);
    return by === "node:internal/fs/rimraf" || (starting && by === "node:internal/fs/utils");
  };
  const plain = ["lstat", "readdir", "rmdir", "unlink"]
    .flatMap((name) => [name, `${name}Sync`])
    .map((name) => [name, fs[name]]);

  wrapMkdirPromise();
  wrapMkdir("mkdir");
  wrapMkdir("mkdirSync");
  for (const target of [fs, promises]) {
    // Not of a call that gives its result to a callback.
    const proves = (name, kind) => (target === promises || name.endsWith("Sync")) && kind;
    for (const name of ["mkdtemp", "mkdtempSync"]) wrapCreate(target, name);
    for (const name of ["readFile", "readFileSync", "createReadStream"])
      wrap(target, name, "f", 0, name !== "createReadStream" && proves(name, "read"));
    for (const name of ["stat", "lstat", "exists", "access"]) {
      const looks = !name.endsWith("stat");
      for (const each of [name, `${name}Sync`]) {
        wrap(target, each, "s", 0, looks && proves(each, "look"));
      }
    }
    for (const name of ["realpath", "realpathSync"]) wrap(target, name, "f");
    for (const name of ["readdir", "readdirSync", "opendir", "opendirSync"]) list(target, name);
    for (const name of ["writeFile", "writeFileSync", "appendFile", "appendFileSync"]) {
      wrap(target, name, "w", 0, name.startsWith("write") && proves(name, "write"));
    }
    wrap(target, "openAsBlob", "f");
    wrap(target, "createWriteStream", "w");
    for (const name of ["rm", "rmSync"]) wrapRemoval(target, name);
    for (const name of ["unlink", "unlinkSync"]) wrap(target, name, "w", 0, proves(name, "remove"));
    for (const name of ["rmdir", "rmdirSync", "truncate", "truncateSync"]) wrap(target, name, "w");
    for (const name of ["copyFile", "copyFileSync", "cp", "cpSync"]) {
      wrap(target, name, "f", 0);
      wrap(target, name, "w", 1);
    }
    // a rename's source is gone afterwards: both ends are written
    for (const name of ["rename", "renameSync"]) {
      wrap(target, name, "w", 0);
      wrap(target, name, "w", 1);
    }
    for (const name of ["open", "openSync"]) wrapOpen(target, name);
  }
  // what is written through a descriptor
  for (const name of ["write", "writeSync", "writev", "writevSync", "ftruncate", "ftruncateSync"]) {
    wrap(fs, name, "w");
  }
  for (const name of ["fstat", "fstatSync"]) wrapFstat(fs, name, (_, args) => args[0]);
  for (const name of ["close", "closeSync"]) forget(fs, name);
  for (const [name, original] of plain) {
    replace(
      fs,
      name,
      (recorded) =>
        function called(...args) {
          if (!isRemoval(called, args[0])) return recorded.apply(this, args);
          if (/^(rmdir|unlink)/.test(name)) api.removed?.(args[0]);
          return original.apply(this, args);
        },
    );
  }
  if (api.tells) wrapOthers(api);
}

/** What is not known here can say anything of the paths that it gets, also in a later Node. */
function wrapOthers(api) {
  /** 032-1424: these are harmless only in a folder of the test's own, whose names they get. */
  const meet = (name, args, called) => {
    if (isInner(called)) return;
    // Where a link leads to, nothing changes. A second name of a file counts there.
    const own = ONE_PATH.test(name)
      ? args.slice(0, 1)
      : /^(sym)?link(Sync)?$/.test(name)
        ? args.slice(name.startsWith("sym") ? 1 : 0, 2)
        : [];
    const paths = own.map((p) => (typeof p === "string" ? api.plain(p) : null));
    if (paths.length === 0 || paths.includes(null)) api.meets();
    else for (const abs of paths) api.meets(abs, name.includes("link") ? "links" : true);
  };
  const tell = (name, args, called) => {
    try {
      if (api.meets) meet(name, args, called);
      // A pattern names no folder.
      if (name.startsWith("glob")) return api.tells();
      for (const each of args) {
        const isPath = typeof each === "string" || each instanceof URL || Buffer.isBuffer(each);
        const abs = isPath ? api.plain(each) : null;
        if (abs === null) continue;
        api.tells(abs);
      }
    } catch {
      // never the test's failure
    }
  };
  for (const target of [fs, fs.promises]) {
    for (const [name, { value }] of Object.entries(Object.getOwnPropertyDescriptors(target))) {
      if (typeof value !== "function" || SILENT.test(name) || handled.get(target)?.has(name))
        continue;
      replace(
        target,
        name,
        (original) =>
          function called(...args) {
            tell(name, args, called);
            return original.apply(this, args);
          },
      );
    }
  }
}

/** Beyond it a new value is not known as random, so its paths are inputs. */
const VALUES = 10_000;

/**
 * Row 032-784: which paths hold a value that a test file got from `crypto.randomUUID` in this
 * process. No later run asks for such a path. To another file of the same worker it is a name like
 * any other (032-1220), so `current` names the file that runs. A fixed name that only looks like one
 * comes from elsewhere, as does what a mock of `randomUUID` returns. The first eight characters are
 * enough (`randomUUID().slice(0, 8)`). Gives `abs` up to the first random part of `file` after
 * `from`, or null.
 */
function watchRandom(current) {
  const known = new Map();
  for (const target of [crypto, Object.getPrototypeOf(crypto.webcrypto)]) {
    replace(
      target,
      "randomUUID",
      (original) =>
        function (...args) {
          const value = original.apply(this, args);
          if (known.size < VALUES) known.set(value.slice(0, 8), current());
          return value;
        },
    );
  }
  return (file, abs, from) => {
    if (known.size === 0) return null;
    for (const { 0: text, index } of abs
      .toLowerCase()
      .slice(from)
      .matchAll(/[0-9a-f]{8,}/g)) {
      if (known.get(text.slice(0, 8)) !== file) continue;
      const end = abs.indexOf(path.sep, from + index);
      return end === -1 ? abs : abs.slice(0, end);
    }
    return null;
  };
}

module.exports = { watchRandom, wrapFs };
