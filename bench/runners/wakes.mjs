// What the daemon of one work folder costs between two moments: wake-ups and processor ms of the threads that own a worktree, and of the whole process.
import { readdirSync, readFileSync } from "node:fs";
const read = (p) => { try { return readFileSync(p, "utf8"); } catch { return ""; } };
export function sample(work) {
  const all = { ms: 0, owners: new Map() };
  for (const pid of readdirSync("/proc").filter((n) => /^\d+$/.test(n))) {
    if (!read(`/proc/${pid}/environ`).includes(work)) continue;
    let tasks = []; try { tasks = readdirSync(`/proc/${pid}/task`); } catch { continue; }
    const owners = tasks.filter((t) => read(`/proc/${pid}/task/${t}/comm`).startsWith("engine-")); if (!owners.length) continue;
    const stat = read(`/proc/${pid}/stat`).split(") ")[1].split(" "); all.ms += 10 * (Number(stat[11]) + Number(stat[12]));
    for (const t of owners) { const dir = `/proc/${pid}/task/${t}`; all.owners.set(t, { wakes: Number(/^voluntary_ctxt_switches:\s*(\d+)/m.exec(read(`${dir}/status`))?.[1]), ms: Number(read(`${dir}/schedstat`).split(" ")[0]) / 1e6 }); }
  }
  return all;
}
export function cost(a, b) {
  const sum = (k) => Math.round([...b.owners].reduce((n, [t, o]) => n + o[k] - (a.owners.get(t)?.[k] ?? 0), 0));
  return { owners: b.owners.size, wakes: sum("wakes"), ownerMs: sum("ms"), daemonMs: b.ms - a.ms };
}
