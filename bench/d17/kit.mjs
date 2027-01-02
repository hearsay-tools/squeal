// What every measured run shares: its clone with two worktrees, its Squeal, its meter and its record.
// An arm is `stable`, `beta`, or `control`, which is stable a second time. Every cell is a list of numbers.
import { execFileSync } from "node:child_process";
import { cpSync, mkdirSync, rmSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { now, sleep } from "../runners/side.mjs";
import { Meter } from "./meter.mjs";
import { MeteredSide } from "./side.mjs";

export const LONG = 1_500_000;
export const seconds = (from) => (now() - from) / 1000;
const round = (n) => Math.round(n * 1000) / 1000;

/** Whether a text for the agent says that something broke, or that it is good again. */
export const said = (text, broken) => (broken ? /FAIL/ : /recovered|PASS/).test(text);

export class Kit {
  /** `total` is the number of test files. */
  constructor({ arm, install, lane, out, total }) {
    const work = join(homedir(), "work", `${lane}-${arm}`);
    rmSync(work, { recursive: true, force: true });
    this.first = join(work, "one");
    this.second = join(work, "two");
    mkdirSync(this.first, { recursive: true });
    this.meter = new Meter(process.env.D17_CGROUP, `${lane}-${arm}-${process.pid}`);
    this.side = new MeteredSide(arm === "stable" ? "stable" : "beta", install, work, this.meter);
    this.total = total;
    this.out = out;
    this.label = `${arm} ${lane}`;
    this.record = { arm, lane, files: total, cells: {}, wrong: [], notes: [] };
    this.record.answers = [];
    this.record.hooks = this.side.hooks;
  }

  save() {
    writeFileSync(this.out, `${JSON.stringify(this.record)}\n`);
  }

  /** Docker runs a container outside of our cgroup, so a container job has times only. */
  cell(name, value) {
    if (this.record.lane.startsWith("docker-") && /^(processor|memory)/.test(name)) return;
    this.record.cells[name] ??= [];
    this.record.cells[name].push(value === null ? null : round(value));
    this.save();
    console.log(this.label, name, value === null ? "-" : round(value));
  }

  /** A result that is not what the edit did. It stands above every time in the table. */
  wrong(what, more = "") {
    this.record.wrong.push(`${what} ${more}`.trim().replace(/\s+/g, " ").slice(0, 300));
    this.save();
    console.log("WRONG", this.label, what, more);
  }

  note(text) {
    this.record.notes.push(text);
    console.log("note", this.label, text);
  }

  /** When Squeal stored the first result of a test file after `since`, in ms after it. Both versions have this table. */
  recorded(testPath, since) {
    const db = new DatabaseSync(join(this.first, ".git/squeal/store.sqlite"), { readOnly: true });
    try {
      const sql =
        "SELECT min(r.recorded_at) AS at FROM results r JOIN checks c ON c.id = r.check_id WHERE c.test_path = ? AND r.recorded_at >= ?";
      const { at } = db.prepare(sql).get(testPath, since);
      return at === null ? null : at - since;
    } catch (error) {
      this.note(`no time of a result: ${error.message}`);
      return null;
    } finally {
      db.close();
    }
  }

  git(cwd, ...args) {
    return execFileSync("git", args, { cwd, env: this.side.env, stdio: "pipe" });
  }

  /** Commits what is written in the first worktree, makes the second and gives both the packages of `deps`. */
  commit(origin, deps) {
    const { first, second } = this;
    this.git(first, "init", "-qb", "main");
    this.git(first, "remote", "add", "origin", origin);
    this.git(first, "add", "-A");
    this.git(first, "commit", "-qm", "project");
    this.git(first, "worktree", "add", "-qb", "two", second);
    if (!deps) return;
    for (const cwd of [first, second])
      cpSync(join(homedir(), "deps", deps, "node_modules"), join(cwd, "node_modules"), {
        recursive: true,
        verbatimSymlinks: true,
      });
  }

  /** Test files that run or wait now, or null without an answer. */
  async open(cwd) {
    const { json } = await this.side.status(cwd);
    if (!json?.testFileCounts) return null;
    const { running = 0, queued = 0 } = json.testFilesByPhase ?? {};
    return running + queued + (json.testFileCounts.pending ?? 0);
  }

  /** Until nothing runs or waits, asked once a second. */
  async quiet(cwd, limit = LONG) {
    const from = now();
    while (now() - from < limit) {
      if ((await this.open(cwd)) === 0) return true;
      await sleep(1000);
    }
    this.note("never came to rest");
    return false;
  }

  /** Asks for every result: whether each file has one and only `failing` of them fail, and when the answer came. */
  async all(cwd, failing, what) {
    const ask = ["run", "--all", "--wait", String(LONG)];
    const reply = await this.side.squeal(ask, { cwd, ms: LONG + 60_000 });
    const answered = now();
    let counts = null;
    // The command can answer before the last result, as after a test that wrote a file. Then the time is that of
    // the first look that finds them all.
    for (let tries = 0; now() - answered < 300_000; tries++) {
      const looked = now();
      counts = await this.side.counts(cwd);
      if (counts?.passing === this.total - failing && counts.failing === failing) {
        if (tries === 0) return { ok: true, ended: answered };
        this.note(`${what}: \`run --all --wait\` answered ${round(seconds(answered))} s too early`);
        return { ok: true, ended: looked };
      }
      await sleep(250);
    }
    const seen = `exit ${reply.code} ${JSON.stringify(counts)}`;
    this.wrong(`${what}: not every file has its right result`, seen);
    const { text } = await this.side.squeal(["status", "--full"], { cwd });
    this.note(`then \`status --full\`: ${text.slice(0, 4000)}`);
    return { ok: false, ended: null };
  }

  /** Starts Squeal as a session does and waits for every result. */
  async begin(cwd, what) {
    const used = this.meter.seconds();
    const from = now();
    await this.side.start(cwd);
    this.cell(`hook session start, ${what}, ms`, this.side.took);
    await this.side.squeal(["start"], { cwd });
    const { ok, ended } = await this.all(cwd, 0, what);
    this.cell(`${what}, all results`, ok ? (ended - from) / 1000 : null);
    this.cell(`processor seconds, ${what}`, this.meter.seconds() - used);
    return ok;
  }

  /** Back to the committed text, whose results are known. */
  async restore() {
    this.git(this.first, "checkout", "-q", "--", ".");
    await this.side.toolCall("Bash", "x", this.first);
  }

  /** Runs `session` with the memory watched, and ends every process whatever happens. */
  async measure(session) {
    const watch = this.meter.watch();
    try {
      await session();
      const highest = this.meter.samples.reduce((a, b) => Math.max(a, b), 0);
      this.cell("memory, highest, MiB", highest / 2 ** 20);
      this.record.finished = true;
    } catch (error) {
      this.note(`error ${String(error.stack).slice(0, 800)}`);
    }
    watch.stop();
    for (const cwd of [this.second, this.first])
      await this.side.squeal(["stop"], { cwd }).catch(() => {});
    this.record.left = this.meter.kill();
    this.save();
  }

  /** A minute in which nobody does anything. */
  async rest(ms = 60_000) {
    const { meter } = this;
    const before = meter.look().daemon;
    const used = meter.seconds();
    const from = meter.samples.length;
    await sleep(ms);
    this.cell("processor seconds in a minute at rest", meter.seconds() - used);
    this.note(`daemon alone at rest ${round(meter.look().daemon - before)} s`);
    const at = meter.samples.slice(from).sort((a, b) => a - b);
    this.cell("memory at rest, MiB", at[at.length >> 1] / 2 ** 20);
  }
}
