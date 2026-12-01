// Throwaway probe: samples every Squeal daemon (and the shared store processes) every 500 ms.
// Per daemon: process CPU (all threads), main-thread CPU, RSS, VmHWM; CPU of its local
// descendants (HOME not the fake remote's) and of its remote ones (fake remote's HOME).
// Usage: node sampler.mjs <out.jsonl> <stop-file>
import { appendFileSync, existsSync, readdirSync, readFileSync } from "node:fs";
const [out, stop] = process.argv.slice(2);
const TICK = 100;
const read = (p) => { try { return readFileSync(p, "utf8"); } catch { return null; } };
const statOf = (p) => {
  const s = read(p); if (s === null) return null;
  const f = s.slice(s.lastIndexOf(")") + 2).split(" ");
  return { ppid: Number(f[1]), cpu: (Number(f[11]) + Number(f[12])) / TICK };
};
const kids = new Map(); // pid -> {cpu, root, remote}
function sample() {
  const procs = new Map();
  for (const name of readdirSync("/proc")) {
    if (!/^\d+$/.test(name)) continue;
    const st = statOf(`/proc/${name}/stat`); if (st === null) continue;
    const cmd = (read(`/proc/${name}/cmdline`) ?? "").split("\0");
    procs.set(Number(name), { ...st, cmd });
  }
  const daemons = {};
  const shared = {};
  for (const [pid, p] of procs) {
    const i = p.cmd.indexOf("daemon");
    if (i > 0 && p.cmd.some((a) => a.endsWith("squeal.mjs")) && p.cmd[i + 1]?.startsWith(process.env.ROOTS ?? "/home/user/proj/")) {
      const main = statOf(`/proc/${pid}/task/${pid}/stat`);
      const status = read(`/proc/${pid}/status`) ?? "";
      const kb = (k) => Number((new RegExp(`${k}:\\s+(\\d+)`).exec(status) ?? [0, 0])[1]);
      daemons[pid] = { root: p.cmd[i + 1], cpu: p.cpu, main: main?.cpu ?? null, rss: kb("VmRSS"), hwm: kb("VmHWM"), threads: kb("Threads") };
    } else if (p.cmd.some((a) => /store-(writer|relay)\.mjs$/.test(a))) {
      shared[pid] = { cmd: p.cmd.find((a) => a.endsWith(".mjs")).split("/").pop(), cpu: p.cpu };
    }
  }
  for (const [pid, p] of procs) {
    if (daemons[pid]) continue;
    let q = p.ppid, d = null;
    for (let n = 0; n < 50 && q > 1; n++) { if (daemons[q]) { d = q; break; } q = procs.get(q)?.ppid ?? 0; }
    if (d === null) continue;
    const env = read(`/proc/${pid}/environ`) ?? "";
    const remote = env.includes("HOME=/home/user/p/fake/home");
    kids.set(pid, { cpu: p.cpu, daemon: d, remote, cmd: p.cmd.slice(0, 3).join(" ").slice(0, 120) });
  }
  const local = {}, remote = {};
  for (const k of kids.values()) {
    const bag = k.remote ? remote : local;
    bag[k.daemon] = (bag[k.daemon] ?? 0) + k.cpu;
  }
  appendFileSync(out, JSON.stringify({ t: Date.now(), daemons, shared, local, remote }) + "\n");
}
const timer = setInterval(() => { sample(); if (existsSync(stop)) { clearInterval(timer); appendFileSync(out + ".kids", JSON.stringify([...kids])); } }, 500);
