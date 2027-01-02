// What worktrees cost at rest, by minute, process and thread. A: every session has only begun. B: one edit in the
// first worktree. C: each session had a prompt and a turn end. 30 worktrees, 6 files in each of 1,000 folders. (032-1429)
import { readdirSync, readFileSync } from "node:fs";
import { sleep } from "../../runners/side.mjs";
import { processSeconds } from "../meter.mjs";
import { fill } from "./looks.mjs";

const read = (path) => {
  try {
    return readFileSync(path, "utf8");
  } catch {
    return "";
  }
};
const role = (line) =>
  / (store|store-process) /.test(line)
    ? "store"
    : / (daemon|--serve-live(-inherited)?) /.test(line)
      ? "daemon"
      : / hook |hooks\//.test(line)
        ? "hook that waits"
        : /vitest|\.mjs|\.js|node/.test(line)
          ? "node"
          : "other";

class Look {
  constructor(s) {
    this.s = s;
    this.last = new Map();
    this.sum = new Map();
    this.seen = new Set();
  }
  add(key, name, now) {
    const before = this.last.get(key) ?? 0;
    this.last.set(key, now);
    this.sum.set(name, (this.sum.get(name) ?? 0) + now - before);
  }
  take() {
    for (const pid of this.s.kit.meter.pids()) {
      const line = `${read(`/proc/${pid}/cmdline`).split("\0").join(" ")} `;
      const kind = role(line);
      if (!this.seen.has(kind)) {
        this.seen.add(kind);
        this.s.note(`${kind}: ${line.slice(0, 200)}`);
      }
      this.add(pid, kind, processSeconds(read(`/proc/${pid}/stat`)));
      if (kind !== "daemon" && kind !== "store") continue;
      let tasks = [];
      try {
        tasks = readdirSync(`/proc/${pid}/task`);
      } catch {}
      for (const tid of tasks) {
        const stat = read(`/proc/${pid}/task/${tid}/stat`);
        if (stat) this.add(`t${tid}`, `${kind} thread ${read(`/proc/${pid}/task/${tid}/comm`).trim()}`, processSeconds(stat));
      }
    }
    const all = new Map(this.sum);
    all.set("all", this.s.kit.meter.seconds());
    return all;
  }
}

/** One row for each half minute and kind, with what was used in it. */
async function timeline(s, look, what, halves) {
  let before = look.take();
  let quiet = null;
  let still = 0;
  let last = before.get("all");
  for (let n = 0; n < halves; n++) {
    const end = Date.now() + 30_000;
    while (Date.now() < end) {
      await sleep(Math.min(1000, Math.max(0, end - Date.now())));
      const all = s.kit.meter.seconds();
      still = all - last < 0.1 ? still + 1 : 0;
      last = all;
      if (still === 5 && quiet === null) quiet = n * 30 + 30 - (end - Date.now()) / 1000;
    }
    const now = look.take();
    for (const [name, value] of now) {
      const used = value - (before.get(name) ?? 0);
      if (used >= 0.02 || name === "all") s.row(`${what} | ${name} | ${(n + 1) * 30}`, used);
    }
    before = now;
  }
  s.row(`${what} | first 5 s under 10 % of a processor, after s`, quiet ?? -1);
}

export const scene = (worktrees, folders, more = {}) => ({
  files: 60,
  write(s) {
    more.write?.(s);
    fill(s, folders, 6);
  },
  async run(s) {
    const { agent } = s;
    await agent.squeal("run", "--all", "--wait", 300_000);
    const agents = [agent];
    const began = Date.now();
    for (let n = 1; n < worktrees; n++) agents.push(await s.another(`w${n}`));
    s.row("the sessions begin within, s", (Date.now() - began) / 1000);
    const look = new Look(s);
    const halves = more.halves ?? 24;
    if (more.onlyTurn) {
      for (const one of agents) await one.prompt();
      return timeline(s, look, "D in a turn", halves);
    }
    more.phase?.(s, "A");
    await timeline(s, look, "A begun", halves);
    more.phase?.(s, "B");
    await agent.edit(...s.module(3));
    await timeline(s, look, "B one edit", 8);
    more.phase?.(s, "C");
    for (const one of agents) {
      await one.prompt();
      await one.stop();
    }
    await timeline(s, look, "C turn ended", halves);
    if (more.turn) {
      for (const one of agents) await one.prompt();
      await timeline(s, look, "D in a turn", 8);
    }
    more.end?.(s);
  },
});
export default scene(30, 1000);
