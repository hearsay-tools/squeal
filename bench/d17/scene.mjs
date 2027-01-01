// Runs one scene file with one Squeal: `node scene.mjs <arm> <package> <file> <pair> <tag> <out.json>`, started by
// job.sh. `node scene.mjs tools <file>` prints the npm packages that the scene needs. README.md says how to write one.
// What makes the numbers worth nothing is found here for every scene, and rows.mjs says it in place of a result.
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { cpSync, existsSync, readFileSync, statfsSync } from "node:fs";
import { cpus } from "node:os";
import { basename, join, resolve } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { project, put } from "../runners/project.mjs";
import { now, sleep } from "../runners/side.mjs";
import { Agent } from "./agent.mjs";
import { Kit } from "./kit.mjs";

const TOOLS = { vitest: ["vitest@5.0.3"], jest: ["jest@30.2.0"], "node-test": [] };
const WAIT = 120_000;

/** Processor time stolen by other machines and all of it, in ticks since the start of this one. */
export function stolen(text) {
  const ticks = text.split("\n")[0].trim().split(/\s+/).slice(1, 9).map(Number);
  return { steal: ticks[7] ?? 0, all: ticks.reduce((a, b) => a + b, 0) };
}
const digest = (path) => createHash("sha256").update(readFileSync(path)).digest("hex");

/** What a scene gets as `s`: the agent, the project, the rows. */
class Scene {
  constructor({ arm, install, name, pair, tag, out, spec }) {
    const files = spec.files ?? 20;
    this.spec = spec;
    this.files = files;
    this.tag = tag;
    this.plan = project(spec.runner ?? "vitest", files, false);
    const named = arm === "stable" ? "stable" : "beta"; // two ways to call a hook, not two versions
    this.kit = new Kit({ arm: named, install, lane: `${name}-${arm}`, out, total: files });
    this.side = this.kit.side;
    this.cwd = this.kit.first;
    this.agent = new Agent(this.side, this.cwd);
    this.install = install;
    const machine = `${cpus()[0].model}, ${cpus().length} CPUs`;
    this.record = this.kit.record;
    const { messages } = this.agent;
    const least = Number.POSITIVE_INFINITY;
    Object.assign(this.record, { scene: name, arm, pair, tag, machine, messages, least });
    Object.assign(this.record, { rows: [], planted: [], peer: null });
    this.peerNode = process.env.SQUEAL_PEER_NODE;
    this.version = 0;
    this.others = [];
    this.last = stolen(readFileSync("/proc/stat", "utf8"));
  }

  room() {
    const { bavail, bsize } = statfsSync(this.cwd);
    this.record.least = Math.min(this.record.least, (bavail * bsize) / 2 ** 30);
  }

  /** One raw number, or yes and no. `null` says that the thing never came. Steal is counted since the row before. */
  row(name, value) {
    const at = stolen(readFileSync("/proc/stat", "utf8"));
    const steal = (100 * (at.steal - this.last.steal)) / Math.max(1, at.all - this.last.all);
    this.last = at;
    this.room();
    const shown = typeof value === "number" ? Math.round(value * 1000) / 1000 : value;
    const { scene, arm, pair, machine } = this.record;
    const more = { at: this.agent.time(), steal: Math.round(steal * 10) / 10, machine };
    this.record.rows.push({ scene, arm, pair, name, value: shown, ...more });
    this.kit.save();
    console.log(`${arm} ${pair}`, name, shown, `steal ${more.steal}%`);
  }

  /** A fault that the scene made on purpose, and whether it saw it. One that is not seen ends the run as worthless. */
  planted(what, seen, more = "") {
    this.record.planted.push({ what, seen: Boolean(seen), more: String(more).slice(0, 600) });
    this.kit.save();
  }

  note(text) {
    this.kit.note(text);
  }

  /** Writes a file that no agent wrote: for `write`, or for a program beside the agent. */
  put(path, text) {
    put(this.cwd, path, text);
  }

  /** Source file `i` as `[path, text]` for `agent.edit(...)`. Broken it fails test file `i`. New bytes each time. */
  module(i, broken = false) {
    return [this.plan.modulePath(i), this.plan.moduleText(i, broken, ++this.version)];
  }
  test(i) {
    return this.plan.testPath(i);
  }

  /** When the store got the first result of each test file after `since` (`Date.now()`): a Map of path to ms. */
  results(since) {
    const db = new DatabaseSync(join(this.cwd, ".git/squeal/store.sqlite"), { readOnly: true });
    try {
      const sql =
        "SELECT c.test_path AS path, min(r.recorded_at) AS at FROM results r JOIN checks c ON c.id = r.check_id WHERE r.recorded_at >= ? GROUP BY c.test_path";
      return new Map(
        db
          .prepare(sql)
          .all(since)
          .map((r) => [r.path, r.at - since]),
      );
    } finally {
      db.close();
    }
  }

  /** Another agent in a worktree of its own, with a session that has begun. */
  async another(name) {
    const cwd = join(this.cwd, "..", name);
    this.kit.git(this.cwd, "worktree", "add", "-q", "-b", name, cwd);
    if (existsSync(join(this.cwd, "node_modules")))
      cpSync(join(this.cwd, "node_modules"), join(cwd, "node_modules"), {
        recursive: true,
        verbatimSymlinks: true,
      });
    const agent = new Agent(this.side, cwd);
    await agent.start();
    await this.side.squeal(["start"], { cwd });
    this.others.push(agent);
    return agent;
  }

  counts() {
    return this.side.counts(this.cwd);
  }

  /** Looks every `every` ms until `look()` is true: the seconds it took, or null after `ms`. */
  async until(look, ms = WAIT, every = 250) {
    const from = now();
    while (now() - from < ms) {
      if (await look()) return (now() - from) / 1000;
      await sleep(every);
    }
    return null;
  }

  /** The scene's own question for the result of a test file, as the last check below asks it. */
  ask(path) {
    return this.spec.ask?.(path) ?? ["status", "--wait", WAIT, path];
  }

  /**
   * Breaks test file 0, which every version must see, and repairs it. A version that does not recover is a finding, so
   * that is a row. It proves nothing only when no version recovers: then the test failed for another reason.
   */
  async plant() {
    const path = this.test(0);
    await this.agent.edit(...this.module(0, true));
    const broken = await this.agent.squeal(...this.ask(path));
    const fails = broken.code === 1 && broken.text.includes("FAIL") && broken.text.includes(path);
    this.planted(`${path} broken`, fails, `exit ${broken.code} ${broken.text}`);
    await this.agent.edit(...this.module(0));
    const fixed = await this.agent.squeal(...this.ask(path));
    const passes = fixed.code === 0;
    if (!passes)
      this.note(`${path} does not pass after its repair: exit ${fixed.code} ${fixed.text}`);
    this.row("a planted fault repaired, until it passes", passes ? fixed.ms / 1000 : null);
  }

  /** Whether the program that answers is the package under test: the command, and every process that stays. */
  async answered() {
    const { code, text } = await this.side.squeal(["--version"], { cwd: this.cwd });
    const wanted = JSON.parse(
      readFileSync(join(this.install, this.side.name === "beta" ? "bundle.json" : "package.json")),
    );
    const faults = [];
    if (code !== 0 || !text.includes(wanted.version))
      faults.push(`squeal --version says ${text}, not ${wanted.version}`);
    const commit = /^[0-9a-f]{40}$/.test(this.tag);
    if (commit ? wanted.commit !== this.tag : !this.tag.endsWith(`v${wanted.version}`))
      faults.push(`the package is ${wanted.commit ?? wanted.version}, not ${this.tag}`);
    const own = digest(join(this.install, "bin/squeal"));
    let daemons = 0;
    for (const pid of this.kit.meter.pids()) {
      try {
        const line = readFileSync(`/proc/${pid}/cmdline`, "utf8").split("\0").join(" ");
        if (!/ (daemon|store|--serve-live(-inherited)?) /.test(`${line} `)) continue;
        daemons++;
        const same =
          this.side.name === "beta"
            ? digest(`/proc/${pid}/exe`) === own
            : line.includes(`${this.install}/`);
        if (!same) faults.push(`another program answers: ${line.slice(0, 200)}`);
      } catch {} // it ended meanwhile
    }
    if (daemons === 0) faults.push("no daemon of this package runs");
    this.record.version = { says: text, tag: this.tag, daemons, faults };
  }

  async run() {
    const { spec, kit, record, plan, agent } = this;
    plan.write(this.cwd);
    if (spec.config) {
      const config = { baseline: { onStart: "lookup-only" }, ...spec.config(this) };
      this.put("squeal.config.json", `${JSON.stringify(config, null, 2)}\n`);
    }
    await spec.write?.(this);
    const tools = spec.tools ?? TOOLS[spec.runner ?? "vitest"];
    kit.commit(plan.origin, tools.length > 0 ? "scene" : undefined);
    this.room();
    try {
      record.peer = execFileSync(this.peerNode, ["--version"], { encoding: "utf8" }).trim();
    } catch (error) {
      record.peer = `none: ${error.message.split("\n")[0]}`;
    }
    await agent.start();
    await this.side.squeal(["start"], { cwd: this.cwd });
    try {
      await spec.run(this);
      if (!spec.ownPlant) await this.plant();
      await this.answered();
      record.finished = true;
    } catch (error) {
      this.note(`error ${String(error.stack).slice(0, 1200)}`);
      record.error = String(error.message);
    }
    this.room();
    for (const one of [...this.others, agent]) {
      await one.end().catch(() => {});
      await this.side.squeal(["stop"], { cwd: one.cwd }).catch(() => {});
    }
    kit.meter.kill();
    kit.save();
  }
}

const [arm, install, file, pair, tag, out] = process.argv.slice(2);
if (process.argv[1] === import.meta.filename) {
  const load = async (path) => (await import(resolve(path))).default;
  if (arm === "tools") {
    const spec = await load(install);
    console.log((spec.tools ?? TOOLS[spec.runner ?? "vitest"]).join(" "));
  } else {
    const name = basename(file, ".mjs");
    await new Scene({
      arm,
      install,
      name,
      pair: Number(pair),
      tag,
      out,
      spec: await load(file),
    }).run();
    process.exit();
  }
}
