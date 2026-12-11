// Whether this process holds a file open (spec 018 D9; row 018-107 (a)).
// Closing any descriptor of a file drops every POSIX lock the process holds
// on it, SQLite's included, whichever descriptor took the lock. So the
// evidence (`evidence.cjs`) never opens and closes a file the process
// already holds open: it asks here first, and only when it must read the
// file, since a hash it already has for the file's stat needs no open.
// Every such read asks, the module loader's and a whole-file read's too: the
// hook reads before the call it hooks, which may never open the file
// (review 0.1.803 B2).
//
// The check lists the process's descriptors (`/proc/self/fd` on Linux,
// `/dev/fd` elsewhere) and compares each one's device and inode with the
// file's, by `fstat` of the descriptor number: no path is resolved and
// nothing is opened but the listing. A process where neither lists answers
// "held", so the read cancels its path and the file is never certified.
// Windows has no such locks: nothing is held there.
"use strict";

const LISTINGS = process.platform === "linux" ? ["/proc/self/fd"] : ["/dev/fd", "/proc/self/fd"];

/**
 * `held(stat)` for `original` (`readdirSync`, `fstatSync` as they were before
 * any wrapper): whether a descriptor of this process names the file of `stat`.
 */
function heldCheck(original) {
  if (process.platform === "win32") return () => false;
  return (stat) => {
    for (const dir of LISTINGS) {
      let names;
      try {
        names = original.readdirSync(dir);
      } catch {
        continue;
      }
      for (const name of names) {
        try {
          const open = original.fstatSync(Number(name));
          if (open.ino === stat.ino && open.dev === stat.dev) return true;
        } catch {}
      }
      return false;
    }
    return true;
  };
}

module.exports = { heldCheck };
