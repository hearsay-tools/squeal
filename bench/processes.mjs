// Linux only. One snapshot per tick, never add independently sampled process peaks.
import { execFileSync } from "node:child_process";
import { readdirSync, readFileSync, readlinkSync } from "node:fs";
import { resolve } from "node:path";

const conf = (name) => Number(execFileSync("getconf", [name], { encoding: "utf8" }));
let hz, page;
// null means exited. An unreadable or malformed stat is unknown (undefined).
export function procStat(pid, dir = "/proc") {
  hz ??= conf("CLK_TCK");
  page ??= conf("PAGESIZE");
  try {
    const raw = readFileSync(`${dir}/${pid}/stat`, "utf8");
    const end = raw.lastIndexOf(") ");
    if (end < 0 || !raw.startsWith(`${pid} (`)) return undefined;
    const rest = raw
      .slice(end + 2)
      .trim()
      .split(/\s+/);
    if (rest[0] === "Z") return null;
    const f = (n) => Number(rest[n - 3]);
    if (![4, 14, 15, 16, 17, 22, 24].every((n) => Number.isSafeInteger(f(n)))) return undefined;
    return {
      pid,
      ppid: f(4),
      startTicks: f(22),
      ownCpuS: (f(14) + f(15)) / hz,
      childCpuS: (f(16) + f(17)) / hz,
      rssBytes: f(24) * page,
    };
  } catch (e) {
    return e.code === "ENOENT" || e.code === "ESRCH" ? null : undefined;
  }
}
export function sameProcess(a, b) {
  return (
    !!a && !!b && a.pid === b.pid && Number.isFinite(a.startTicks) && a.startTicks === b.startTicks
  );
}
export function rollup(text) {
  const rss = /^Rss:\s+(\d+) kB$/m.exec(text),
    pss = /^Pss:\s+(\d+) kB$/m.exec(text);
  return rss && pss ? { rss: Number(rss[1]) * 1024, pss: Number(pss[1]) * 1024 } : null;
}
function memory(p, dir) {
  try {
    const values = rollup(readFileSync(`${dir}/${p.pid}/smaps_rollup`, "utf8"));
    return sameProcess(p, procStat(p.pid, dir)) ? values : null;
  } catch {
    return null;
  }
}
export function role({ exe, argv }, scope) {
  if (scope.bin) {
    return exe === scope.bin &&
      ["--serve-live-inherited", "--serve-live"].includes(argv[1]) &&
      argv[2] === scope.common
      ? "daemon"
      : null;
  }
  if (exe !== scope.node) return null;
  const i = argv.findIndex((s, i) => i > 0 && s.startsWith("/") && resolve(s) === scope.bundle);
  if (i < 0) return null;
  if (argv[i + 1] === "daemon" && scope.roots.includes(argv[i + 2])) return "daemon";
  if (argv[i + 1] === "store-process" && argv[i + 2] === scope.common && argv[i + 3] === "--store")
    return "store";
  return null;
}
export function allPids(dir = "/proc") {
  return readdirSync(dir)
    .filter((s) => /^\d+$/.test(s))
    .map(Number);
}
function inspect(pid, dir = "/proc") {
  const p = procStat(pid, dir);
  if (!p) return null;
  try {
    const exe = readlinkSync(`${dir}/${pid}/exe`);
    const argv = readFileSync(`${dir}/${pid}/cmdline`, "utf8").split("\0");
    return sameProcess(p, procStat(pid, dir)) ? { ...p, exe, argv } : null;
  } catch {
    return null;
  }
}
export function owners(scope) {
  return allPids()
    .map((pid) => inspect(pid))
    .filter((p) => p && role(p, scope));
}
// Only detached store processes belonging to this cell may need a signal after stop.
export function endStores(scope) {
  for (const p of owners(scope)) {
    const now = inspect(p.pid);
    if (sameProcess(p, now) && role(now, scope) === "store") {
      try {
        process.kill(p.pid, "SIGTERM");
      } catch (e) {
        if (e.code !== "ESRCH") throw e;
      }
    }
  }
}
const identity = (p) => `${p.pid}:${p.startTicks}`;
export function attribute(rows, scope, pins = new Map()) {
  const tagged = new Map();
  for (const p of rows) {
    const type = role(p, scope);
    if (type) tagged.set(p.pid, { ...p, type });
    else if (pins.has(identity(p))) tagged.set(p.pid, { ...p, type: pins.get(identity(p)) });
    else if (scope.roots.includes(p.argv[3]) && p.argv[1] === scope.session)
      tagged.set(p.pid, { ...p, type: "driver" });
    else if (
      p.pid !== scope.load &&
      p.ppid === process.pid &&
      (p.exe === scope.bin || p.exe === scope.node)
    )
      tagged.set(p.pid, { ...p, type: "foreground" });
  }
  for (let changed = true; changed; ) {
    changed = false;
    for (const p of rows) {
      const parent = tagged.get(p.ppid);
      if (!parent || tagged.has(p.pid) || p.startTicks < parent.startTicks) continue;
      const type = ["driver", "foreground"].includes(parent.type) ? "foreground" : "child";
      tagged.set(p.pid, { ...p, type });
      changed = true;
    }
  }
  return [...tagged.values()].filter((p) => p.type !== "driver");
}
export function total(rows) {
  if (!rows.length || rows.some((p) => !p.memory)) return null;
  return rows.reduce((a, p) => ({ pss: a.pss + p.memory.pss, rss: a.rss + p.memory.rss }), {
    pss: 0,
    rss: 0,
  });
}
export function summarizeMemory(samples, roots, peak = false) {
  const known = samples.filter((s) => s.clone);
  const summary = { samples: samples.length, gaps: samples.length - known.length };
  for (const key of ["pss", "rss"]) {
    const xs = known.map((s) => s.clone[key]);
    const bytes = !xs.length
      ? null
      : peak
        ? Math.max(...xs)
        : xs.reduce((a, b) => a + b) / xs.length;
    summary[key] = bytes;
    summary[`${key}PerRoot`] = bytes === null ? null : bytes / roots;
  }
  return summary;
}
// Group live children under the same owner across reparenting. A waited
// child's CPU moves to its parent, so retain maxima only at the tree root.
// A detached store which never had a sampled parent keeps its own clock.
export function cloneClock() {
  const tree = new Map(),
    peak = new Map();
  return (rows) => {
    const byPid = new Map(rows.map((p) => [p.pid, p])),
      totals = new Map();
    function owner(p) {
      const id = identity(p);
      if (!tree.has(id)) {
        const parent = byPid.get(p.ppid);
        tree.set(id, parent && parent.startTicks <= p.startTicks ? owner(parent) : id);
      }
      return tree.get(id);
    }
    for (const p of rows) {
      const key = owner(p);
      totals.set(key, (totals.get(key) ?? 0) + p.ownCpuS + p.childCpuS);
    }
    for (const [key, value] of totals) peak.set(key, Math.max(peak.get(key) ?? 0, value));
    return [...peak.values()].reduce((a, b) => a + b, 0);
  };
}
function gap(tick, id, type) {
  tick.gaps.push(id);
  tick.byRole[type] = null;
  if (type !== "foreground") tick.clone = null;
}
export function monitor(scope, now, dir = "/proc") {
  const clock = cloneClock();
  const lifetime = new Map(),
    pins = new Map(),
    samples = [];
  let last = new Set(),
    cpu = 0;
  function sample() {
    const at = now();
    const rows = attribute(
      allPids(dir)
        .map((pid) => inspect(pid, dir))
        .filter(Boolean),
      scope,
      pins,
    );
    const ids = new Set();
    for (const p of rows) {
      const id = identity(p);
      ids.add(id);
      pins.set(id, p.type);
      if (!lifetime.has(id))
        lifetime.set(id, {
          pid: p.pid,
          startTicks: p.startTicks,
          parent: p.ppid,
          exe: p.exe,
          type: p.type,
          first: at,
          exit: null,
        });
      const record = lifetime.get(id);
      record.last = at;
      record.exit = null;
      record.ownCpuS = p.ownCpuS;
      p.memory = memory(p, dir);
    }

    const clone = rows.filter((p) => p.type !== "foreground");
    cpu = clock(clone);
    const byRole = Object.fromEntries(
      ["daemon", "child", "store", "foreground"].map((type) => [
        type,
        total(rows.filter((p) => p.type === type)),
      ]),
    );
    const tick = {
      at,
      spanMs: now() - at,
      clone: total(clone),
      byRole,
      cpu,
      ids: [...ids],
      gaps: rows.filter((p) => !p.memory).map(identity),
    };
    for (const id of last) {
      if (ids.has(id)) continue;
      const p = lifetime.get(id);
      // A missed inspection alone does not establish exit or PID reuse.
      const current = procStat(p.pid, dir);
      if (current === null || (current && !sameProcess(p, current))) {
        p.exit = at;
        pins.delete(id);
      } else {
        ids.add(id);
        gap(tick, id, p.type);
      }
    }
    last = ids;
    samples.push(tick);
    return tick;
  }
  return {
    samples,
    lifetime,
    sample,
    missingHost(pid) {
      if (procStat(pid, dir) !== null) gap(samples.at(-1), `${pid}:unknown`, "child");
    },
    cpu: () => cpu,
    alive: () => [...last].map((id) => lifetime.get(id)),
  };
}
