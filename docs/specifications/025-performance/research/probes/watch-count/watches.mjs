// Throwaway, read-only: counts a process's inotify instances and watches from /proc/<pid>/fd and
// fdinfo, and classifies each watch by the inode it holds, found by walking <root> (and any extra
// directories) with lstat. A file watch is "covered" when its directory is watched too.
// Usage: node watches.mjs <pid> <root> [extra dir...]   (prints one JSON line)
import { lstatSync, readdirSync, readFileSync, readlinkSync } from "node:fs";
const [pid, root, ...extra] = process.argv.slice(2);
const fds = readdirSync(`/proc/${pid}/fd`);
const inst = fds.filter((fd) => { try { return readlinkSync(`/proc/${pid}/fd/${fd}`) === "anon_inode:inotify"; } catch { return false; } });
const watches = []; // { ino, dev }
for (const fd of inst) {
  for (const line of readFileSync(`/proc/${pid}/fdinfo/${fd}`, "utf8").split("\n")) {
    const m = /^inotify wd:\w+ ino:(\w+) sdev:(\w+)/.exec(line);
    if (m) watches.push({ ino: BigInt("0x" + m[1]), fd });
  }
}
const byIno = new Map(); // ino -> [{ path, kind }]
const walk = (dir) => {
  let list; try { list = readdirSync(dir, { withFileTypes: true }); } catch { return; }
  for (const e of list) {
    const p = `${dir}/${e.name}`;
    let st; try { st = lstatSync(p, { bigint: true }); } catch { continue; }
    const kind = st.isDirectory() ? "dir" : st.isSymbolicLink() ? "link" : "file";
    const at = byIno.get(st.ino) ?? []; at.push({ path: p, kind }); byIno.set(st.ino, at);
    if (kind === "dir") walk(p);
  }
};
for (const d of [root, ...extra]) {
  const st = lstatSync(d, { bigint: true }); byIno.set(st.ino, [{ path: d, kind: "dir" }]);
  walk(d);
}
const area = (p) => p.includes("/.git/") || p.endsWith("/.git") ? "git" : p.includes("/node_modules/") ? "node_modules"
  : p.startsWith(root + "/") || p === root ? "tree" : "outside";
const watchedDirs = new Set();
const counts = {}; let unknown = 0;
const found = watches.map((w) => byIno.get(w.ino)?.[0] ?? null);
for (const f of found) if (f?.kind === "dir") watchedDirs.add(f.path);
let covered = 0;
for (const f of found) {
  if (f === null) { unknown++; continue; }
  const k = `${f.kind}:${area(f.path)}`; counts[k] = (counts[k] ?? 0) + 1;
  if (f.kind === "file" && watchedDirs.has(f.path.slice(0, f.path.lastIndexOf("/")))) covered++;
}
// Directories below the root a per-directory watch would need: every directory not under node_modules or .git.
let treeDirs = 0;
for (const list of byIno.values()) for (const e of list) if (e.kind === "dir" && area(e.path) === "tree") treeDirs++;
const rss = Number(/VmRSS:\s+(\d+)/.exec(readFileSync(`/proc/${pid}/status`, "utf8"))[1]);
console.log(JSON.stringify({ pid: Number(pid), instances: inst.length, watches: watches.length, byKind: counts, unknown,
  filesCoveredByDirWatch: covered, treeDirsOnDisk: treeDirs, rssKiB: rss }));
