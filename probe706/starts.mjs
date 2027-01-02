// PROBE BRANCH ONLY (032-1413): how long `squeal start` takes in a known worktree, by turns on one machine.
// node starts.mjs <packages folder> <out folder> <rounds> <arm>...   The arm `stable` is 0.1.812.
// From outside alone: /proc, the sockets, and the daemon's own log. Nothing is traced, so nothing is slower for it.
import { execFileSync, spawn } from "node:child_process";
import { existsSync, mkdirSync, readdirSync, readFileSync, readlinkSync, rmSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { Side, sleep } from "../bench/runners/side.mjs";

const [packages, out, rounds, ...names] = process.argv.slice(2);
const { D17_PROJECT: source, D17_RESULTS: results } = process.env;
const quiet = { stdio: "ignore" };
const ms = (n) => Math.round(n);

/** Every live process of an arm: they alone have its HOME. */
class Processes {
  constructor(home) {
    this.home = `HOME=${home}\0`;
    this.seen = new Map();
  }
  look() {
    const live = [];
    for (const p of readdirSync("/proc")) {
      if (!/^\d+$/.test(p)) continue;
      try {
        if (!this.seen.get(p)) {
          // A process that has not begun its program yet still looks like its parent, so it is read again.
          const line = readFileSync(`/proc/${p}/cmdline`, "utf8").replaceAll("\0", " ").trim();
          const own = line !== "" && readFileSync(`/proc/${p}/environ`, "utf8").includes(this.home);
          const daemon = own && /--serve-live| daemon( |$)/.test(line) && !/ start( |$)/.test(line);
          if (!own) {
            if (Number(p) < process.pid) this.seen.set(p, { own: false });
            continue;
          }
          const of = { own, line, daemon, pid: p };
          if (daemon) this.seen.set(p, of);
          live.push(of);
        } else if (this.seen.get(p).own) {
          readFileSync(`/proc/${p}/stat`);
          live.push(this.seen.get(p));
        }
      } catch {
        this.seen.delete(p);
      }
    }
    return live;
  }
}

const cpu = (path) => {
  const text = readFileSync(path, "utf8");
  const rest = text.slice(text.lastIndexOf(")") + 2).split(" ").map(Number);
  return { name: text.slice(text.indexOf("(") + 1, text.lastIndexOf(")")), own: rest[11] + rest[12], with: rest[11] + rest[12] + rest[13] + rest[14] };
};

function threads(pid) {
  const all = {};
  try {
    for (const t of readdirSync(`/proc/${pid}/task`)) {
      const { name, own } = cpu(`/proc/${pid}/task/${t}/stat`);
      all[name] = (all[name] ?? 0) + own * 10;
    }
  } catch {
    // it ended
  }
  return all;
}

const opens = (pid, file) => {
  try {
    return readdirSync(`/proc/${pid}/fd`).some((fd) => {
      try {
        return readlinkSync(`/proc/${pid}/fd/${fd}`) === file;
      } catch {
        return false;
      }
    });
  } catch {
    return false;
  }
};

class Arm {
  constructor(name) {
    this.name = name;
    this.work = join(homedir(), "work", `starts-${name}`);
    rmSync(this.work, { recursive: true, force: true });
    mkdirSync(this.work, { recursive: true });
    this.side = new Side(name === "stable" ? "stable" : "beta", join(packages, name), this.work);
    this.root = join(this.work, "one");
    this.state = join(this.root, ".git/squeal");
    this.processes = new Processes(this.side.env.HOME);
  }

  async setUp() {
    execFileSync("git", ["clone", "-q", source, this.root], quiet);
    execFileSync("git", ["checkout", "-q", "-B", "one"], { cwd: this.root, ...quiet });
    execFileSync("pnpm", ["install", "--frozen-lockfile"], { cwd: this.root, ...quiet });
    await this.side.squeal(["start"], { cwd: this.root });
    await this.listed();
    await this.calm();
    await this.stop();
    // After the first listing: before it no result fits the worktree (032-1427).
    const taken = await this.side.squeal(["import", results], { cwd: this.root, ms: 600_000 });
    if (taken.code !== 0) throw new Error(`import: ${taken.text.slice(0, 300)}`);
  }

  async listed() {
    const sql =
      "SELECT count(k.key) AS keyed, count(*) AS n FROM test_file_keys k JOIN worktrees w ON w.id = k.worktree_id WHERE w.root = ?";
    for (let n = 0; n < 1200; n++) {
      try {
        const db = new DatabaseSync(join(this.state, "store.sqlite"), { readOnly: true, timeout: 20_000 });
        try {
          const row = db.prepare(sql).get(this.root);
          if (row.n > 2000 && row.keyed > 0.98 * row.n) return;
        } finally {
          db.close();
        }
      } catch {
        // not there yet, or locked
      }
      await sleep(500);
    }
    throw new Error(`${this.name}: never listed`);
  }

  spent() {
    let all = 0;
    for (const { pid } of this.processes.look()) {
      try {
        all += cpu(`/proc/${pid}/stat`).with;
      } catch {
        // it ended
      }
    }
    return all / 100;
  }

  /** Three times 3 s in which it uses next to nothing, so that no start begins with work of the one before. */
  async calm() {
    for (let n = 0, still = 0, last = this.spent(); n < 100 && still < 3; n++) {
      await sleep(3000);
      const next = this.spent();
      still = Math.abs(next - last) < 0.15 ? still + 1 : 0;
      last = next;
    }
  }

  async stop() {
    await this.side.squeal(["stop"], { cwd: this.root });
    for (let n = 0; n < 200 && this.processes.look().length > 0; n++) await sleep(100);
    const left = this.processes.look();
    if (left.length > 0) console.log(`note ${this.name}: still there after stop: ${left.map((p) => p.line.slice(0, 80)).join(" ; ")}`);
  }

  log(since) {
    const logs = join(this.state, "logs");
    if (!existsSync(logs)) return [];
    const lines = readdirSync(logs).flatMap((f) => readFileSync(join(logs, f), "utf8").split("\n"));
    return lines
      .map((line) => [Date.parse(line.slice(0, 24)) - since, line.replace(/^\S+ (\[\d+\] )?(squeal daemon: )?/, "")])
      .filter(([at]) => at >= 0)
      .sort(([a], [b]) => a - b);
  }

  async restart(round, perf) {
    await sleep(2000);
    let recorder = null;
    const data = join(out, `${this.name}.perf`);
    if (perf) {
      const args = ["perf", "record", "-q", "-a", "-F", "299", "-g", "-o", data];
      recorder = spawn("sudo", args, quiet);
      await sleep(2000);
    }
    const since = Date.now();
    const began = performance.now();
    const at = { process: null, store: null, listens: null };
    const store = join(this.state, "store.sqlite");
    const run = this.side.env.XDG_RUNTIME_DIR;
    const children = new Map();
    const samples = [];
    let daemon = null;
    let reply = null;
    let ended = null;
    const command = this.side.squeal(["start"], { cwd: this.root }).then((r) => {
      reply = r;
      ended = performance.now() - began;
    });
    while (reply === null) {
      const t = performance.now() - began;
      for (const p of this.processes.look()) {
        if (p.daemon) {
          at.process ??= t;
          daemon ??= p.pid;
          if (at.store === null && opens(p.pid, store)) at.store = t;
        } else if (!/ start( |$)/.test(p.line)) {
          const key = `${p.pid} ${p.line.slice(0, 110)}`;
          const child = children.get(key) ?? [t, t];
          children.set(key, [child[0], t]);
          if (at.store === null && opens(p.pid, store)) at.store = t;
        }
      }
      if (at.listens === null) {
        const sockets = readFileSync("/proc/net/unix", "utf8").split("\n");
        // The flag 00010000 is a socket that accepts.
        if (sockets.some((l) => l.split(/\s+/)[3] === "00010000" && (l.includes(run) || l.includes(this.work)))) at.listens = t;
      }
      if (daemon !== null) samples.push([t, threads(daemon)]);
      await sleep(10);
    }
    await command;
    if (recorder) {
      execFileSync("sudo", ["pkill", "-INT", "perf"]);
      await new Promise((end) => recorder.on("close", end));
    }
    const log = this.log(since);
    const registered = log.find(([, line]) => line.includes("the registration of the worktree, in all"))?.[0] ?? null;
    const row = { arm: this.name, round, took: ms(ended), code: reply.code, text: reply.text.slice(0, 160), registered };
    for (const [what, t] of Object.entries(at)) row[what] = t === null ? null : ms(t);
    row.log = log.filter(([t]) => t <= ended + 50);
    row.children = [...children].map(([key, [a, b]]) => [ms(a), ms(b), key]);
    const last = samples.at(-1)?.[1] ?? {};
    const then = registered === null ? {} : (samples.findLast(([t]) => t <= registered)?.[1] ?? {});
    row.before = then;
    row.after = Object.fromEntries(Object.entries(last).map(([name, n]) => [name, n - (then[name] ?? 0)]));
    writeFileSync(join(out, `starts-${this.name}-${round}.json`), JSON.stringify(row));
    const top = (all) => Object.entries(all).filter(([, n]) => n >= 50).sort(([, a], [, b]) => b - a).slice(0, 8).map(([n, t]) => `${n} ${t}`).join(", ");
    console.log(`START ${this.name} ${round} | took ${row.took} exit ${row.code} | process ${row.process} | store ${row.store} | listens ${row.listens} | registered ${registered} | said ${row.text.replaceAll("\n", " / ")}`);
    console.log(`  processor ms of the daemon's threads, until registered: ${top(then)}`);
    console.log(`  after it, until the command ended: ${top(row.after)}`);
    for (const [t, line] of row.log) console.log(`  log ${t}: ${line.slice(0, 200)}`);
    if (round <= 2) for (const [a, b, key] of row.children) console.log(`  process ${a} to ${b}: ${key}`);
    await this.calm();
    for (const [t, line] of this.log(since)) if (t > ended + 50 && /walks of test files/.test(line)) console.log(`  later ${t}: ${line.slice(0, 200)}`);
    await this.stop();
  }
}

const arms = names.map((name) => new Arm(name));
for (const arm of arms) {
  await arm.setUp();
  console.log(`note ${arm.name} is set up ${new Date().toISOString()}`);
}
const all = Number(rounds);
// The first restart of each is not counted: it is the first one after the marks were made.
for (let round = 0; round <= all; round++)
  for (let n = 0; n < arms.length; n++) await arms[(n + round) % arms.length].restart(round, false);
if (process.env.PERF)
  for (const arm of arms.filter((a) => process.env.PERF.split(" ").includes(a.name))) await arm.restart(99, true);
