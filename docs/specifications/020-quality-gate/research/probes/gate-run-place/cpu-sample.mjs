// Throwaway probe (row gate-run-place, addendum "which squeal code"): reads
// /proc twice, <seconds> apart, and prints the CPU each role of Squeal process
// used between the two reads, in CPU seconds and in cores, with each process
// counted under its nearest Squeal ancestor's role (a daemon's runner host and
// its Vitest workers count as the daemon's). Also the daemons' main threads
// (`node-MainThread`) alone, and every other process as "not squeal".
// Reads /proc only: no signal, no message, no store. Prints no path or name.
// Usage: node cpu-sample.mjs <seconds> [<this-common-dir>]
import { readdirSync, readFileSync } from "node:fs";

const seconds = Number(process.argv[2] ?? 20);
const thisDir = process.argv[3] ?? null;
const HZ = 100;

function read() {
  const procs = new Map();
  for (const name of readdirSync("/proc")) {
    if (!/^\d+$/.test(name)) continue;
    try {
      const stat = readFileSync(`/proc/${name}/stat`, "utf8");
      const tail = stat.slice(stat.lastIndexOf(")") + 2).split(" ");
      const args = readFileSync(`/proc/${name}/cmdline`, "utf8").split("\0").filter(Boolean);
      let main = 0;
      try {
        for (const t of readdirSync(`/proc/${name}/task`)) {
          if (readFileSync(`/proc/${name}/task/${t}/comm`, "utf8").trim() !== "node-MainThread") continue;
          const s = readFileSync(`/proc/${name}/task/${t}/stat`, "utf8");
          const f = s.slice(s.lastIndexOf(")") + 2).split(" ");
          main += Number(f[11]) + Number(f[12]);
        }
      } catch {}
      procs.set(Number(name), { ppid: Number(tail[1]), ticks: Number(tail[11]) + Number(tail[12]), main, args });
    } catch {}
  }
  return procs;
}

function roleOf(args) {
  const line = args.join(" ");
  const at = (word) => args.includes(word);
  // The program and its first arguments name Squeal; an agent whose prompt mentions it does not count.
  const head = args.slice(0, 4).join(" ");
  if (!/squeal/.test(head) && !/dist\/cli\/index\.js/.test(head)) return null;
  const mine = thisDir !== null && line.includes(thisDir.replace(/\/\.git$/, "/"));
  if (at("daemon")) return mine ? "daemon (this repository)" : "daemon (another repository)";
  if (at("store-process")) return "code store process";
  if (at("runner-host")) return "runner host";
  if (at("remote-tunnel")) return "remote tunnel";
  if (at("code")) return args.includes("--base") ? "squeal code --base" : "squeal code (report)";
  if (at("proof")) return "squeal proof";
  if (at("status") && at("--at")) return "status --at (proof's or --run's child)";
  if (at("status")) return "squeal status";
  if (at("ps")) return "squeal ps";
  if (args[0] === "ssh: " + (args[0] ?? "").slice(5) && /squeal-ssh/.test(line)) return "remote ssh";
  if (/vitest/.test(head)) return "Vitest outside Squeal (a worktree's own run)";
  if (line.includes("/hooks/") || /dist\/[\w-]+\.mjs$/.test(args.at(-1) ?? "")) return "hook";
  return "other squeal";
}

const a = read();
await new Promise((r) => setTimeout(r, seconds * 1000));
const b = read();
const role = new Map();
const find = (pid, seen = 0) => {
  if (role.has(pid)) return role.get(pid);
  const p = b.get(pid) ?? a.get(pid);
  if (!p || seen > 50) return null;
  const own = roleOf(p.args);
  const up = p.ppid > 1 ? find(p.ppid, seen + 1) : null;
  const r = up ?? own;
  role.set(pid, r);
  return r;
};
const out = {};
const mainOut = {};
let total = 0;
for (const [pid, p] of b) {
  const before = a.get(pid);
  const used = (p.ticks - (before?.ticks ?? 0)) / HZ;
  if (used <= 0) continue;
  total += used;
  const r = find(pid) ?? "not squeal";
  const o = (out[r] ??= { cpuS: 0, processes: 0 });
  o.cpuS += used;
  o.processes++;
  if (roleOf(p.args)?.startsWith("daemon")) {
    const m = (p.main - (before?.main ?? 0)) / HZ;
    mainOut[r] = (mainOut[r] ?? 0) + m;
  }
}
const fmt = (s) => ({ cpuS: Math.round(s * 10) / 10, cores: Math.round((s / seconds) * 100) / 100 });
console.log(JSON.stringify({
  at: new Date().toISOString(),
  seconds,
  loadavg: readFileSync("/proc/loadavg", "utf8").split(" ").slice(0, 3).join(" "),
  totalCores: Math.round((total / seconds) * 100) / 100,
  byRole: Object.fromEntries(Object.entries(out).sort((x, y) => y[1].cpuS - x[1].cpuS).map(([k, v]) => [k, { ...fmt(v.cpuS), processes: v.processes }])),
  daemonMainThreads: Object.fromEntries(Object.entries(mainOut).map(([k, v]) => [k, fmt(v)])),
}, null, 1));
