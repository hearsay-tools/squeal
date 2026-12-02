// Throwaway (sandbox only): every 2 s until <stop-file> exists, every process whose environment
// carries SQUEAL_DAEMON_CHILD (a test process Squeal started, or what it started) and each of its
// threads with its nice value (/proc/<pid>/task/<tid>/stat field 19). Prints, at the end, how many
// distinct threads and processes were seen at nice below 10, by thread name, with the longest
// time one was seen so. Read-only on /proc. Usage: node threads.mjs <stop-file>
import { existsSync, readdirSync, readFileSync } from "node:fs";
const stop = process.argv[2];
const seen = new Map(); // pid:tid -> { comm, low: first/last seen below 10, ok }
let samples = 0;
const stat = (p) => { const s = readFileSync(p, "latin1"); const c = s.slice(s.indexOf("(") + 1, s.lastIndexOf(")")); const f = s.slice(s.lastIndexOf(")") + 2).split(" "); return { comm: c, nice: Number(f[16]), start: f[19] }; };
while (!existsSync(stop)) {
  samples++;
  for (const pid of readdirSync("/proc").filter((n) => /^\d+$/.test(n))) {
    let env; try { env = readFileSync(`/proc/${pid}/environ`, "latin1"); } catch { continue; }
    if (!env.includes("SQUEAL_DAEMON_CHILD=")) continue;
    let tids; try { tids = readdirSync(`/proc/${pid}/task`); } catch { continue; }
    let pstart; try { pstart = stat(`/proc/${pid}/stat`).start; } catch { continue; }
    for (const tid of tids) {
      let s; try { s = stat(`/proc/${pid}/task/${tid}/stat`); } catch { continue; }
      const k = `${pid}:${pstart}:${tid}`; const now = Date.now();
      const e = seen.get(k) ?? { comm: s.comm, main: tid === pid, first: now, lowFirst: null, lowLast: null };
      if (s.nice < 10) { e.lowFirst ??= now; e.lowLast = now; }
      seen.set(k, e);
    }
  }
  await new Promise((r) => setTimeout(r, 2000));
}
const out = { samples, threads: seen.size, procs: new Set([...seen.keys()].map((k) => k.split(":").slice(0, 2).join(":"))).size, belowTen: {} };
for (const e of seen.values()) if (e.lowFirst !== null) {
  const b = out.belowTen[(e.main ? "main:" : "thread:") + e.comm.replace(/\d+$/, "N")] ??= { n: 0, longestSeenMs: 0 };
  b.n++; b.longestSeenMs = Math.max(b.longestSeenMs, e.lowLast - e.lowFirst);
}
out.mainBelowTen = Object.entries(out.belowTen).filter(([k]) => k.startsWith("main:")).reduce((a, [, v]) => a + v.n, 0);
console.log(JSON.stringify(out));
