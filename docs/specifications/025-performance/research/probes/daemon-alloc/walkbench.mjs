// Throwaway (sandbox only): the /proc reads of one lowerWhile look at 0.1.735, copied from
// terminate.ts (childrenOf, lifeOf) and escaped.ts (#children, reapedFaults), timed with N idle
// node children (each a forked node process that started one `sleep` child, as a fork worker
// with a child of its own). The children sleep: no load. Two kinds of look:
//   carriers: childrenOf(self), statOf each child, /proc/self/stat (every look)
//   walk:     statOf(carrier) and below(carrier) for every carrier (each look in a carrier's
//             first second, then once a second)
// Usage: node walkbench.mjs <N>... [--looks 300]
import { fork, spawnSync } from "node:child_process";
import { readdirSync, readFileSync } from "node:fs";
const args = process.argv.slice(2);
if (args[0] === "--child") { const { spawn } = await import("node:child_process"); spawn("sleep", ["600"], { stdio: "ignore" }); setInterval(() => {}, 1e6); }
else {
  const looks = Number(args.includes("--looks") ? args[args.indexOf("--looks") + 1] : 300);
  const ns = args.filter((a, i) => /^\d+$/.test(a) && args[i - 1] !== "--looks").map(Number);
  const childrenOf = (pid) => { let tasks; try { tasks = readdirSync(`/proc/${pid}/task`); } catch { return []; }
    return tasks.flatMap((t) => { try { const x = readFileSync(`/proc/${pid}/task/${t}/children`, "latin1").trim(); return x === "" ? [] : x.split(" ").map(Number); } catch { return []; } }); };
  const statOf = (pid) => { let s; try { s = readFileSync(`/proc/${pid}/stat`, "latin1"); } catch { return null; } const f = s.slice(s.lastIndexOf(")") + 2).split(" "); return { pid, ppid: +f[1], pgrp: +f[2], start: +f[19], dying: (Number(f[6]) & 4) !== 0 }; };
  const below = (pid) => { const found = []; for (let q = childrenOf(pid), n = q.pop(); n !== undefined; n = q.pop()) { const e = statOf(n); if (e) found.push(e); q.push(...childrenOf(n)); } return found; };
  const reaped = (pid) => { const s = readFileSync(`/proc/${pid}/stat`, "latin1"); return Number(s.slice(s.lastIndexOf(")") + 2).split(" ")[8]); };
  const time = (fn) => { const ts = []; for (let i = 0; i < looks; i++) { const t = performance.now(); fn(); ts.push(performance.now() - t); } ts.sort((a, b) => a - b); return { median: +ts[ts.length >> 1].toFixed(3), p90: +ts[Math.floor(ts.length * 0.9)].toFixed(3), max: +ts.at(-1).toFixed(3) }; };
  const self = process.pid;
  for (const n of ns) {
    const kids = Array.from({ length: n }, () => fork(new URL(import.meta.url).pathname, ["--child"], { stdio: "ignore" }));
    await new Promise((r) => setTimeout(r, 1500));
    const selfThreads = readdirSync(`/proc/${self}/task`).length, kidThreads = readdirSync(`/proc/${kids[0].pid}/task`).length;
    const carriers = time(() => { for (const c of childrenOf(self)) statOf(c); reaped(self); });
    const walk = time(() => { for (const c of childrenOf(self)) { statOf(c); below(c); } });
    console.log(JSON.stringify({ n, selfThreads, childThreads: kidThreads, carriersLookMs: carriers, walkAllMs: walk }));
    for (const k of kids) k.kill("SIGKILL");
    spawnSync("pkill", ["-f", "^sleep 600$"]);
    await new Promise((r) => setTimeout(r, 500));
  }
}
