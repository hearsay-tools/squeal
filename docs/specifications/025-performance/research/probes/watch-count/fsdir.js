// Throwaway prototype, injected into the 0.1.733 bundle by patch.mjs (variant "fsdir"); not product code.
// One fs.watch() per directory, none per file: inotify reports a directory's entries by name, so a
// file needs no watch of its own. The algorithm is Node v26.13.0's lib/internal/fs/recursive_watch.js
// (MIT; commit 2ec0f9ac60 "watch directories, not files", PR nodejs/node#65486) ported to user land
// so it runs on Node 22.19 too, with four changes for Squeal:
//   - symbolic links are listed, never followed (chokidar's followSymlinks: false; LinkedWatches
//     watches link targets);
//   - the ignore predicate is Squeal's chokidar Filter (spec exclusions, nested repositories);
//   - a refused watch (ENOSPC, EMFILE) is reported to onError, as chokidar reports it, and the scan
//     goes on;
//   - update() changes the exclusions in place (forget the newly excluded, scan the no longer
//     excluded) instead of replacing the watcher, and a directory whose inode changed under a known
//     name is watched again.
const __wcFs = process.getBuiltinModule("node:fs");
const __WC_GONE = new Set(["ENOENT", "ENOTDIR"]);
const __WC_LIMIT = new Set(["ENOSPC", "EMFILE"]);

class __WcDirWatcher {
  constructor(root, filter, listener) {
    this.root = root;
    this.filter = filter;
    this.listener = listener;
    this.closed = false;
    this.entries = new Set(); // every known path below the root
    this.watchers = new Map(); // directory -> { w, ino }
  }
  start() { this.scanFolder(this.root, true); }
  close() {
    this.closed = true;
    for (const { w } of this.watchers.values()) w.close();
    this.watchers.clear();
    this.entries.clear();
  }
  hint(path, kind) { if (!this.closed) this.listener.onHints([{ path, kind }]); }
  ignored(path) { return path !== this.root && this.filter.ignored(path); }
  forget(file) {
    const own = this.watchers.get(file);
    if (own !== undefined) { own.w.close(); this.watchers.delete(file); }
    this.entries.delete(file);
    const prefix = file + "/";
    for (const entry of this.entries) {
      if (!entry.startsWith(prefix)) continue;
      this.entries.delete(entry);
      const child = this.watchers.get(entry);
      if (child !== undefined) { child.w.close(); this.watchers.delete(entry); }
    }
  }
  /** true: watched; false: gone; "refused": the system refused the watch (reported). */
  watch(dir, ino) {
    if (this.closed) return false;
    const have = this.watchers.get(dir);
    if (have !== undefined) {
      if (ino === undefined || have.ino === ino) return true;
      have.w.close(); // the name now holds another directory: its old watch follows the old inode
      this.watchers.delete(dir);
    }
    let w;
    try {
      w = __wcFs.watch(dir, { persistent: true }, (_event, name) => this.onFolderEvent(dir, name));
    } catch (error) {
      if (__WC_GONE.has(error.code)) return false;
      this.listener.onError(error);
      return __WC_LIMIT.has(error.code) ? "refused" : false;
    }
    w.on("error", (error) => this.listener.onError(error));
    this.watchers.set(dir, { w, ino });
    return true;
  }
  // The watch first, then the listing: an entry made after the listing is reported by the watch.
  scanFolder(folder, initial, ino) {
    if (ino === undefined) ino = __wcFs.lstatSync(folder, { throwIfNoEntry: false })?.ino;
    if (this.watch(folder, ino) === false) { this.forget(folder); return; }
    let list;
    try {
      list = __wcFs.readdirSync(folder, { withFileTypes: true });
    } catch (error) {
      if (__WC_GONE.has(error.code)) {
        if (!initial) this.hint(folder, "unlink");
        this.forget(folder);
      } else this.listener.onError(error);
      return;
    }
    for (const entry of list) {
      if (this.closed) return;
      const file = folder + "/" + entry.name;
      if (!this.entries.has(file) && !this.ignored(file)) this.addEntry(file, entry, initial);
    }
  }
  addEntry(file, entry, initial, ino) {
    this.entries.add(file);
    if (!initial) this.hint(file, "add");
    if (entry.isDirectory()) this.scanFolder(file, initial, ino);
  }
  onFolderEvent(folder, name) {
    if (this.closed) return;
    if (name == null) { // no name: rescan the folder
      if (__wcFs.lstatSync(folder, { throwIfNoEntry: false }) === undefined) {
        this.hint(folder, "unlink");
        this.forget(folder);
      } else this.scanFolder(folder, false);
      return;
    }
    const file = folder + "/" + name;
    if (!this.entries.has(file)) {
      if (this.ignored(file)) return;
      const st = __wcFs.lstatSync(file, { throwIfNoEntry: false });
      if (st !== undefined) this.addEntry(file, st, false, st.ino);
      return;
    }
    const st = __wcFs.lstatSync(file, { throwIfNoEntry: false });
    if (st === undefined) { this.hint(file, "unlink"); this.forget(file); }
    else if (st.isDirectory()) { this.hint(file, "change"); this.scanFolder(file, false, st.ino); }
    else this.hint(file, "change");
  }
  exclude(paths) { for (const p of paths) this.forget(p); }
  include(paths) {
    for (const p of paths) {
      const st = __wcFs.lstatSync(p, { throwIfNoEntry: false });
      if (st !== undefined && !this.entries.has(p) && !this.ignored(p)) this.addEntry(p, st, true, st.ino);
    }
  }
}

/** Extra files: the parent directory's watch, filtered to their names (survives a rename-over save). */
function __wcExtraWatches(files, listener) {
  const byDir = new Map();
  for (const f of files) {
    const dir = f.slice(0, f.lastIndexOf("/")) || "/";
    byDir.set(dir, [...(byDir.get(dir) ?? []), f]);
  }
  const ws = [];
  for (const [dir, list] of byDir) {
    try {
      const w = __wcFs.watch(dir, { persistent: true }, (_e, name) => {
        const hit = list.find((f) => f === dir + "/" + name);
        if (hit) listener.onHints([{ path: hit, kind: "change" }]);
      });
      w.on("error", (e) => listener.onError(e));
      ws.push(w);
    } catch (error) { if (!__WC_GONE.has(error.code)) listener.onError(error); }
  }
  return ws;
}

const __wcFsdirBackend = {
  name: "fsdir",
  async watch(spec, listener) {
    let current = spec;
    const filter = new Filter(spec);
    const tree = new __WcDirWatcher(spec.root, filter, listener);
    tree.start();
    let extras = __wcExtraWatches(spec.extraFiles, listener);
    return {
      async update(next) {
        const before = current;
        current = next;
        filter.set(next);
        tree.exclude(next.excluded.filter((p) => !before.excluded.includes(p)));
        tree.include(before.excluded.filter((p) => !next.excluded.includes(p)));
        if (next.extraFiles.join("\n") !== before.extraFiles.join("\n")) {
          for (const w of extras) w.close();
          extras = __wcExtraWatches(next.extraFiles, listener);
        }
      },
      async close() {
        tree.close();
        for (const w of extras) w.close();
      },
    };
  },
};
