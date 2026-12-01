// Throwaway (question 2): Node's own fs.watch(root, { recursive: true }) on Linux, at the Node that
// runs this script. Counts its inotify watches, setup wall and CPU time and memory, then checks two
// cases on <root>/docs/probe/a.md: an editor's atomic save (temp file renamed over it) followed by an
// in-place write, which the per-file watcher of Node 22 is known to lose (spec 001 research).
// `ignore` (Node >= 24.22 / 26.9): node_modules and .git left out, as Squeal's spec would.
// Usage: node recursive.mjs <root> [ignore]   (prints one JSON line)
import { appendFileSync, readdirSync, readFileSync, readlinkSync, renameSync, writeFileSync } from "node:fs";
const [root, mode] = process.argv.slice(2);
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const events = [];
const rss0 = process.memoryUsage.rss();
const c0 = process.cpuUsage(); const t0 = performance.now();
const opts = { recursive: true };
if (mode === "ignore") opts.ignore = (p) => /(^|\/)(node_modules|\.git)(\/|$)/.test(p);
const count = () => {
  let watches = 0, instances = 0;
  for (const fd of readdirSync("/proc/self/fd")) {
    let l; try { l = readlinkSync(`/proc/self/fd/${fd}`); } catch { continue; }
    if (l !== "anon_inode:inotify") continue;
    instances++;
    watches += readFileSync(`/proc/self/fdinfo/${fd}`, "utf8").split("\n").filter((x) => x.startsWith("inotify wd:")).length;
  }
  return { watches, instances };
};
let w;
try {
  w = watch(root, opts, (ev, f) => events.push({ at: performance.now(), ev, f: String(f) }));
} catch (error) {
  // Node 22 emits a refused watch as 'error' during the scan, before a listener can be attached.
  console.log(JSON.stringify({ node: process.version, mode: mode ?? "plain", failed: error.code ?? String(error),
    afterMs: Math.round(performance.now() - t0), ...count(), eventsBeforeFailure: events.length }));
  process.exit(0);
}
w.on("error", (e) => events.push({ at: performance.now(), ev: "error", f: e.code }));
const setupMs = performance.now() - t0; const cpu = process.cpuUsage(c0);
await sleep(3000);
const initialEvents = events.length;
const { watches, instances } = count();
const rel = "docs/probe/a.md", abs = `${root}/${rel}`, tmp = `${root}/docs/probe/.a.md.tmp.9999`;
const seen = (from) => events.filter((e) => e.at >= from && e.f === rel).length;
let t = performance.now();
writeFileSync(tmp, readFileSync(abs, "utf8") + "\natomic\n"); renameSync(tmp, abs);
await sleep(1000); const atomic = seen(t);
t = performance.now(); appendFileSync(abs, "\nafter\n");
await sleep(1000); const writeAfterAtomic = seen(t);
w.close();
console.log(JSON.stringify({ node: process.version, mode: mode ?? "plain", setupMs: +setupMs.toFixed(0),
  cpuMs: Math.round((cpu.user + cpu.system) / 1000), rssDeltaMB: Math.round((process.memoryUsage.rss() - rss0) / 1048576),
  instances, watches, initialEvents, atomicEvents: atomic, writeAfterAtomicEvents: writeAfterAtomic }));
import { watch } from "node:fs";
