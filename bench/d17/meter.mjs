// What one side costs, counted by the kernel: every process that the side starts is in a cgroup of its own.
// `cpu.stat` keeps the processor time of ended processes too, however short they lived.
import { appendFileSync, existsSync, mkdirSync, readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";

const read = (path) => {
  try {
    return readFileSync(path, "utf8");
  } catch {
    return ""; // the process ended meanwhile
  }
};

/** The anonymous memory of a process in bytes, from the text of its /proc status. */
export const anonymous = (status) => Number(/^RssAnon:\s+(\d+) kB/m.exec(status)?.[1] ?? 0) * 1024;

/** Processor seconds of a whole process from its /proc stat line: its ended threads count too. */
export function processSeconds(stat, ticks = 100) {
  const fields = stat.slice(stat.lastIndexOf(")") + 2).split(" ");
  return fields.length > 12 ? (Number(fields[11]) + Number(fields[12])) / ticks : 0;
}

export class Meter {
  /** `base` is a cgroup folder that this user owns (job.sh); the harness itself is in `base`/harness. */
  constructor(base, name) {
    this.home = join(base, "harness");
    this.dir = join(base, name);
    mkdirSync(this.dir);
    this.samples = [];
  }

  /** Runs `start`, which must start its child before it returns: a child stays in the cgroup of its parent. */
  inside(start) {
    const move = (dir) => appendFileSync(join(dir, "cgroup.procs"), String(process.pid));
    move(this.dir);
    try {
      return start();
    } finally {
      move(this.home);
    }
  }

  /** Processor seconds of everything that ever ran in the cgroup. */
  seconds() {
    const used = /^usage_usec (\d+)/m.exec(readFileSync(join(this.dir, "cpu.stat"), "utf8"));
    return Number(used[1]) / 1e6;
  }

  pids(dir = this.dir) {
    const below = readdirSync(dir, { withFileTypes: true }).filter((e) => e.isDirectory());
    const own = read(join(dir, "cgroup.procs")).split("\n").filter(Boolean);
    return [...own, ...below.flatMap((e) => this.pids(join(dir, e.name)))];
  }

  /** Anonymous bytes of all its processes now, and the processor seconds of Squeal's own long-lived ones. */
  look() {
    let bytes = 0;
    let daemon = 0;
    for (const pid of this.pids()) {
      bytes += anonymous(read(`/proc/${pid}/status`));
      const line = `${read(`/proc/${pid}/cmdline`).split("\0").join(" ")} `;
      if (/ (daemon|store|--serve-live(-inherited)?) /.test(line))
        daemon += processSeconds(read(`/proc/${pid}/stat`));
    }
    return { bytes, daemon };
  }

  /** Samples the memory twice a second until `stop`. */
  watch() {
    const timer = setInterval(() => this.samples.push(this.look().bytes), 500);
    return { stop: () => clearInterval(timer) };
  }

  /** Ends every process that is left and says how many there were. */
  kill() {
    const left = this.pids().length;
    if (left > 0 && existsSync(join(this.dir, "cgroup.kill")))
      appendFileSync(join(this.dir, "cgroup.kill"), "1");
    return left;
  }
}
