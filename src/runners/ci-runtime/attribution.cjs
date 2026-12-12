// Which test file a process that withholds every path runs under (row 018-110,
// review 0.1.805 B1 and S1). `ci record` names that file; the withholding
// itself never depends on it (`children.cjs` withholds first, whatever this
// finds).
//
// A Vitest test worker knows its file (`__vitest_worker__.filepath`); a
// process it starts does not. Nothing goes into a child's environment for
// this: a shell or any program outside Node would see it. The record lives in
// the recording's own evidence directory (`out`, which the evidence never
// records and `readRecorded` reads only `*.ndjson` of), so it is this
// recording's alone: an outer recording's, or a value in the CI job's
// environment, is never read. A test worker thread writes, as JSON
// `{ file, start }`:
//
// - `who-sync-<pid>-<thread>.json` while it waits in a sync spawn, removed when
//   the call returns: the child and all below it run under `file` meanwhile;
// - `who-child-<child pid>.json` once an async spawn has started its child;
// - `who-thread-<pid>-<thread id>.json` once a Worker of it has a thread id.
//
// `start` is the start time of the process the record names, from
// `/proc/<pid>/stat`, so a pid used again never matches an old record. A
// process looks up its file by walking its own thread and process, then each
// parent, by `/proc`: the outermost record found wins, so a Vitest run a test
// starts names that test. Two threads of one parent waiting in sync spawns
// with different files tell nothing (`undefined`). Without `/proc` (any
// platform but Linux) there is no record and no walk: the file is unknown.
"use strict";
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
    return { spawning: () => () => {}, spawned: none, started: none, thread: none, above: none };
  }
  const thread = workerThreads.threadId;
  const at = (name) => path.join(out, `${PREFIX}${name}.json`);
  const put = (name, file, start) => {
    try {
      own.writeFileSync(at(name), JSON.stringify({ file, start }));
    } catch {}
  };
  /** The file of record `name` when it names `start`; `undefined` otherwise. */
  const read = (name, start) => {
    try {
      const value = JSON.parse(own.readFileSync(at(name)));
      return value?.start === start && typeof value.file === "string" ? value.file : undefined;
    } catch {
      return undefined;
    }
  };
  /** The one file every thread of `pid` waiting in a sync spawn names; `undefined` for none or two. */
  const waiting = (pid, start) => {
    let names;
    try {
      names = own.readdirSync(out).filter((n) => n.startsWith(`${PREFIX}sync-${pid}-`));
    } catch {
      return undefined;
    }
    const files = new Set(names.map((n) => read(n.slice(PREFIX.length, -5), start)));
    files.delete(undefined);
    return files.size === 1 ? [...files][0] : undefined;
  };
  return {
    /** Before a sync spawn from a test worker running `file`; returns its end, which removes the record. */
    spawning: (file) => {
      const name = `sync-${process.pid}-${thread}`;
      put(name, file, self.start);
      return () => own.rmSync(at(name));
    },
    /** After an async spawn from a test worker running `file`: its child `pid` runs under it. */
    spawned: (pid, file) => {
      const child = typeof pid === "number" ? statOf(pid) : null;
      if (child !== null) put(`child-${pid}`, file, child.start);
    },
    /** After a test worker running `file` started a Worker with thread id `id`. */
    started: (id, file) => {
      if (typeof id === "number") put(`thread-${process.pid}-${id}`, file, self.start);
    },
    /** The file a record names for this thread, a Worker a test worker started; `undefined` none. */
    thread: () => (thread === 0 ? undefined : read(`thread-${process.pid}-${thread}`, self.start)),
    /** The outermost test file a record names for this thread, its process or a parent; `undefined` none. */
    above: () => {
      let found = thread === 0 ? undefined : read(`thread-${process.pid}-${thread}`, self.start);
      let pid = process.pid;
      let stat = self;
      for (let hops = 0; hops < DEPTH && stat !== null && pid > 1; hops += 1) {
        found = read(`child-${pid}`, stat.start) ?? found;
        const parent = statOf(stat.ppid);
        if (parent === null) break;
        found = waiting(stat.ppid, parent.start) ?? found;
        pid = stat.ppid;
        stat = parent;
      }
      return found;
    },
  };
}

module.exports = { createAttribution };
