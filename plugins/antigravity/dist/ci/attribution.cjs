// Which test file a process that withholds every path runs under (row 018-110,
// reviews 0.1.805 B1, S1 and 0.1.805-r2 B2). `ci record` names that file; the
// withholding itself never depends on it (`children.cjs` withholds whatever
// this finds).
//
// A Vitest test worker knows its file (`__vitest_worker__.filepath`); a
// process it starts does not. Nothing goes into a child's environment for
// this: a shell or any program outside Node would see it. The records live in
// the recording's own evidence directory (`out`, which the evidence never
// records and `readRecorded` reads only `*.ndjson` of), so they are this
// recording's alone: an outer recording's, or a value in the CI job's
// environment, is never read. Every hooked thread that starts a child writes,
// as JSON, with `file` its test file or `null` when it runs none:
//
// - `who-child-<child pid>.json`, `{ file, start }`, once an async spawn has
//   started its child: the child itself is the key, so it names the thread
//   that started it, and no other thread's record stands in for it;
// - `who-pending-<pid>-<thread>.json`, `{ start }`, from just before that
//   spawn until its child's record is written;
// - `who-sync-<pid>-<thread>.json`, `{ file, start }`, while it waits in a sync
//   spawn, removed when the call returns: Node gives no pid before the child
//   ends, so the child has no record of its own;
// - `who-thread-<pid>-<thread id>.json`, `{ file, start }`, once a Worker of a
//   test worker has a thread id.
//
// `start` is the start time of the process the record names, from
// `/proc/<pid>/stat`, so a pid used again never matches an old record. A
// process looks up its file by walking its own thread and process, then each
// parent, by `/proc`; the outermost file found wins, so a Vitest run a test
// starts names that test. A process with its own record has its starter's
// file. One without is a sync spawn's child only when its parent has exactly
// one thread waiting in a sync spawn and none starting an async one: two
// threads of a process share its pid, so anything else would guess, and the
// file is unknown (`undefined`). Without `/proc` (any platform but Linux)
// there is no record and no walk: the file is unknown.
"use strict";
const { parse, stringify } = JSON;
const path = require("node:path");
const workerThreads = require("node:worker_threads");
const own = require("./own-fs.cjs");

const PREFIX = "who-";
/** Parents the walk reads at most: a chain deeper than this is no recorded command's. */
const DEPTH = 64;

/** `pid`'s parent and start time, from `/proc/<pid>/stat`; `null` when unreadable. */
function statOf(pid) {
  try {
    const text = own.readFileSync(`/proc/${pid}/stat`);
    // `comm` is in parentheses and may hold any byte: the fields start after the last `)`.
    const fields = text.slice(text.lastIndexOf(")") + 2).split(" ");
    const ppid = Number(fields[1]);
    const start = fields[19];
    return Number.isInteger(ppid) && typeof start === "string" ? { ppid, start } : null;
  } catch {
    return null;
  }
}

/** The record attribution for the recording whose evidence goes to `out`; a no-op without `/proc`. */
function createAttribution(out) {
  const self = process.platform === "linux" ? statOf(process.pid) : null;
  if (self === null || typeof out !== "string") {
    const none = () => undefined;
    return {
      spawning: () => () => {},
      starting: () => () => {},
      started: none,
      thread: none,
      above: none,
    };
  }
  const thread = workerThreads.threadId;
  const at = (name) => path.join(out, `${PREFIX}${name}.json`);
  const put = (name, value) => {
    try {
      own.writeFileSync(at(name), stringify(value));
    } catch {}
  };
  const remove = (name) => {
    try {
      own.rmSync(at(name));
    } catch {}
  };
  /** Record `name` when it names `start`: `{ file }`, `file` a test file or `null`; `undefined` none. */
  const read = (name, start) => {
    try {
      const value = parse(own.readFileSync(at(name)));
      if (value?.start !== start) return undefined;
      return typeof value.file === "string" || value.file === null
        ? { file: value.file }
        : undefined;
    } catch {
      return undefined;
    }
  };
  /**
   * The record of the one thread of `pid` waiting in a sync spawn, when no
   * thread of it is starting an async one; `undefined` otherwise.
   */
  const soleSync = (pid, start) => {
    let names;
    try {
      names = own.readdirSync(out);
    } catch {
      return undefined;
    }
    const mine = (kind) =>
      names
        .filter((n) => n.startsWith(`${PREFIX}${kind}-${pid}-`) && n.endsWith(".json"))
        .map((n) => n.slice(PREFIX.length, -5));
    const pending = mine("pending").filter((n) => {
      try {
        return parse(own.readFileSync(at(n)))?.start === start;
      } catch {
        return false;
      }
    });
    if (pending.length > 0) return undefined;
    const waiting = mine("sync").flatMap((n) => read(n, start) ?? []);
    return waiting.length === 1 ? waiting[0] : undefined;
  };
  /**
   * The record of who started process `pid` (`stat` its own), child of
   * `ppid` (`parent` its stat): its own record, else its parent's one sync
   * spawn. Read again after the parent's records: a child's record is
   * written before its pending record goes, so a record missed at first is
   * there by the time no pending one is seen.
   */
  const starterOf = (pid, stat, ppid, parent) => {
    const direct = read(`child-${pid}`, stat.start);
    if (direct !== undefined || parent === null) return direct;
    const inferred = soleSync(ppid, parent.start);
    return read(`child-${pid}`, stat.start) ?? inferred;
  };
  return {
    /** Before a sync spawn from a thread running `file` (`null`: none); returns its end, which removes the record. */
    spawning: (file) => {
      const name = `sync-${process.pid}-${thread}`;
      put(name, { file, start: self.start });
      return () => remove(name);
    },
    /**
     * Around an async spawn from a thread running `file` (`null`: none):
     * returns its end, given the child's pid, which records the child and
     * then removes the pending record.
     */
    starting: (file) => {
      const name = `pending-${process.pid}-${thread}`;
      put(name, { start: self.start });
      return (pid) => {
        const child = typeof pid === "number" ? statOf(pid) : null;
        if (child !== null) put(`child-${pid}`, { file, start: child.start });
        remove(name);
      };
    },
    /** After a test worker running `file` started a Worker with thread id `id`. */
    started: (id, file) => {
      if (typeof id === "number") put(`thread-${process.pid}-${id}`, { file, start: self.start });
    },
    /** The file a record names for this thread, a Worker a test worker started; `undefined` none. */
    thread: () =>
      thread === 0
        ? undefined
        : (read(`thread-${process.pid}-${thread}`, self.start)?.file ?? undefined),
    /** The outermost test file a record names for this thread, its process or a parent; `undefined` none. */
    above: () => {
      let found =
        thread === 0
          ? undefined
          : (read(`thread-${process.pid}-${thread}`, self.start)?.file ?? undefined);
      let pid = process.pid;
      let stat = self;
      for (let hops = 0; hops < DEPTH && stat !== null && pid > 1; hops += 1) {
        const parent = statOf(stat.ppid);
        found = starterOf(pid, stat, stat.ppid, parent)?.file ?? found;
        if (parent === null) break;
        pid = stat.ppid;
        stat = parent;
      }
      return found;
    },
  };
}

module.exports = { createAttribution };
