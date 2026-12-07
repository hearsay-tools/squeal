import { appendFileSync, existsSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { describe, expect, it } from "vitest";
import { pidNamespace } from "../../src/core/delivery/harness-process.js";
import { holderGone } from "../../src/core/scheduler/command-hold.js";
import type { CommandHoldEntry } from "../../src/core/scheduler/hold-rows.js";
import { daemonSuite, delay, diagnose, readNotes, stopProcess } from "../daemon/helpers.js";
import { remoteSshdMissing } from "./remote-sshd.js";
import { buildPluginDist } from "./spec-026-build.js";
import { served as servedIn } from "./spec-026-remote-fixture.js";
import {
  alive,
  cliProcess,
  cliRun,
  execMarks,
  flagsOn,
  heldEntry,
  holdsOf,
  hostSlots,
  longExec,
  ownerOf,
  PROBE,
  permitHolders,
  psOf,
  remoteState,
  sshdWorld,
  storeWrites,
  until,
  waitLoop,
} from "./spec-030-exec-fixture.js";

/*
 * Spec 030 row 030-07 (Testing 2): `squeal exec` end to end, with the
 * plugin's bundled CLI built from this worktree as daemon and CLI. The
 * remote cases run over a real loopback `sshd` (`startSshd`), the `ssh`
 * provider's static host: the daemon's shared connection prepares the
 * tree, the command's own `ssh` runs it there, `exec-end` sweeps it.
 */

const suite = daemonSuite({}, buildPluginDist);
const SSHD_MISSING = remoteSshdMissing();
const served = (repo: Parameters<typeof servedIn>[1]) => servedIn(suite, repo);

describe.skipIf(SSHD_MISSING !== undefined)(
  "spec 030 squeal exec over a loopback sshd (row 030-07)",
  { timeout: 300_000 },
  () => {
    it("runs there with the install's PATH first, passes output and codes, writes no result, takes no permit, sweeps after", async () => {
      const world = await sshdWorld(suite);
      const { repo } = world;
      const spawned = await served(repo);
      const why = () => diagnose(repo, spawned);
      const settled = await cliRun(suite, repo, "run", "--all", "--wait", "120000");
      expect(settled.code, `${settled.stdout}${settled.stderr}\n${why()}`).toBe(0);
      const before = storeWrites(repo);
      // The fixture has no lockfile, so nothing installs there: the install's record is
      // seeded, as a past install left it, for the sweep to keep (D4.4).
      const state = remoteState(world.home);
      const installed = `${JSON.stringify({ locks: {}, modules: false })}\n`;
      writeFileSync(join(state, "installed.json"), installed);
      const installedAt = statSync(join(state, "installed.json")).mtimeMs;

      const script = [
        PROBE,
        'echo "PATH=$PATH"',
        "pwd",
        "echo to-stderr >&2",
        "echo left > leftover.txt",
        'until [ -e "$HOME/go" ]; do sleep 0.1; done',
      ].join("; ");
      const running = cliProcess(suite, repo, "exec", "--", "sh", "-c", script);
      await until(() => running.stdout().split("\n").length > 3, 60_000, "the command's pwd");
      // D2.2: while it runs there, it holds no host permit and writes no mark here.
      expect(execMarks(repo)).toEqual([]);
      expect(permitHolders(repo, 64)).not.toContain(running.child.pid);
      // D4.1: the tree is marked dirty before the command runs; the hold is the daemon's still.
      expect(ownerOf(state)).toMatchObject({ dirty: true });
      writeFileSync(join(world.home, "go"), "");
      const ok = {
        code: (await running.exited).code,
        stdout: running.stdout(),
        stderr: running.stderr(),
      };
      expect(ok.code, `${ok.stderr}\n${why()}`).toBe(0);
      const [probe, path, treeRoot] = ok.stdout.split("\n");
      expect(probe).toBe(`probe at ${join(world.installBin, PROBE)}`);
      expect(path?.startsWith(`PATH=${world.installBin}:`), path).toBe(true);
      expect(ok.stderr).toMatch(
        /^squeal exec: running `sh -c .*` on remote machine 127\.0\.0\.1 \(Node v[\d.]+, \w+\); validation is on hold at most until \d\d:\d\d:\d\d \(3 h\); output is not recorded; Squeal's stored results are unchanged\nto-stderr\n$/,
      );
      expect(ok.stderr).not.toMatch(/host permit/);
      expect(dirname(treeRoot ?? "")).toBe(state);

      const failed = await cliRun(suite, repo, "exec", "--", "sh", "-c", "echo seven; exit 7");
      expect({ code: failed.code, stdout: failed.stdout }).toEqual({ code: 7, stdout: "seven\n" });

      // No result, run or revision; no local permit, mark or hold left.
      expect(storeWrites(repo)).toEqual(before);
      expect(execMarks(repo)).toEqual([]);
      expect(holdsOf(repo)).toEqual([]);
      // D4.3: swept at exec-end, dirty cleared, the install kept.
      expect(existsSync(join(treeRoot ?? "", "leftover.txt"))).toBe(false);
      expect(ownerOf(state)).not.toHaveProperty("dirty");
      expect(readFileSync(join(state, "installed.json"), "utf8")).toBe(installed);
      expect(statSync(join(state, "installed.json")).mtimeMs).toBe(installedAt);
      expect(
        Object.keys(JSON.parse(readFileSync(join(state, "files.json"), "utf8"))),
      ).not.toContain("leftover.txt");

      // The next validation pass there runs clean: no unsynced refusal.
      appendFileSync(
        join(repo.root, "src/math.ts"),
        "\nexport const twice = (a: number) => a * 2;\n",
      );
      const edit = await cliRun(suite, repo, "status", "--wait", "120000", "src/math.ts");
      expect(edit.stdout, why()).toMatch(
        /no known failures; 1 test file, each with a current result/,
      );
      expect(readNotes(repo).join("\n")).not.toMatch(/unsynced/);
      expect(storeWrites(repo).runs).toBeGreaterThan(before.runs);
    });

    it("keeps the hold while ssh lives after the wrapper's SIGKILL, prunes it once ssh dies, and the next attach sweeps", async () => {
      const world = await sshdWorld(suite);
      const { repo } = world;
      const spawned = await served(repo);
      const why = () => diagnose(repo, spawned);
      const settled = await cliRun(suite, repo, "run", "--all", "--wait", "120000");
      expect(settled.code, `${settled.stdout}${settled.stderr}\n${why()}`).toBe(0);
      const state = remoteState(world.home);
      const root = join(state, "root");
      const installed = `${JSON.stringify({ locks: {}, modules: false })}\n`;
      writeFileSync(join(state, "installed.json"), installed);

      const { run } = longExec(suite, world, "residue.txt");
      await until(() => existsSync(join(root, "residue.txt")), 60_000, "the residue there");
      const entry = await heldEntry(repo);
      const wrapper = entry.wrapper?.pid ?? -1;
      const ssh = entry.child?.pid ?? -1;
      expect(entry).toMatchObject({ placement: "remote", remoteMachineId: "127.0.0.1" });
      expect(wrapper).toBe(run.child.pid);

      // D6.1: ps lists it remote, with no local costs, and flags neither process.
      const ps = await psOf(suite, repo);
      const listed = ps.heldCommands?.find((held) => held.wrapperPid === wrapper);
      expect(listed, JSON.stringify(ps.heldCommands)).toMatchObject({
        placement: "remote",
        remoteMachineId: "127.0.0.1",
        pid: ssh,
        cpuPct: null,
        privateBytes: null,
        permitIndex: null,
      });
      expect(flagsOn(ps, [wrapper, ssh], repo)).toEqual([]);

      // The wrapper alone dies: its ssh still runs the command, so the hold stays past two heartbeats.
      process.kill(wrapper, "SIGKILL");
      await run.exited;
      await delay(12_000);
      expect(alive(ssh)).toBe(true);
      const kept = holdsOf(repo);
      expect(kept.map((held) => held.token)).toEqual([entry.token]);
      expect(holderGone(kept[0] as CommandHoldEntry, pidNamespace())).toBe(false);
      expect(spawned.stderr()).not.toContain("its hold ended");

      // Then ssh dies too: the daemon's heartbeat prunes the hold and frees the machine; dirty stays.
      process.kill(ssh, "SIGKILL");
      await until(() => holdsOf(repo).length === 0, 30_000, "the hold pruned");
      await until(
        () =>
          spawned.stderr().includes("its hold ended; its tree is left dirty for the next attach"),
        30_000,
        "the busy lane freed",
      );
      expect(ownerOf(state)).toMatchObject({ dirty: true });
      expect(existsSync(join(root, "residue.txt"))).toBe(true);

      // The next validation pass runs clean, and the next attach sweeps: residue gone, install kept.
      appendFileSync(
        join(repo.root, "src/math.ts"),
        "\nexport const twice = (a: number) => a * 2;\n",
      );
      const edit = await cliRun(suite, repo, "status", "--wait", "120000", "src/math.ts");
      expect(edit.stdout, why()).toMatch(
        /no known failures; 1 test file, each with a current result/,
      );
      const next = await cliRun(suite, repo, "exec", "--", "sh", "-c", "ls");
      expect(next.code, `${next.stderr}\n${why()}`).toBe(0);
      expect(next.stdout).not.toContain("residue.txt");
      expect(existsSync(join(root, "residue.txt"))).toBe(false);
      expect(ownerOf(state)).not.toHaveProperty("dirty");
      expect(readFileSync(join(state, "installed.json"), "utf8")).toBe(installed);
      expect(
        Object.keys(JSON.parse(readFileSync(join(state, "files.json"), "utf8"))),
      ).not.toContain("residue.txt");
      expect(readNotes(repo).join("\n")).not.toMatch(/unsynced/);
    });

    it("squeal start keeps a live remote hold, and a second exec meanwhile is refused, not run here", async () => {
      const world = await sshdWorld(suite);
      const { repo } = world;
      const spawned = await served(repo);
      const why = () => diagnose(repo, spawned);
      const settled = await cliRun(suite, repo, "run", "--all", "--wait", "120000");
      expect(settled.code, `${settled.stdout}${settled.stderr}\n${why()}`).toBe(0);
      const root = join(remoteState(world.home), "root");

      const first = longExec(suite, world, "first.txt");
      await until(() => existsSync(join(root, "first.txt")), 60_000, "the first command there");
      const entry = await heldEntry(repo);

      // D7.3: start keeps the hold of a remote command that still runs.
      const start = await cliRun(suite, repo, "start");
      expect(start.code, `${start.stdout}${start.stderr}`).toBe(0);
      expect(`${start.stdout}${start.stderr}`).toContain(
        `Kept the hold for \`${entry.command}\` (pid ${entry.child?.pid}): it runs on remote machine 127.0.0.1; validation resumes when it exits`,
      );
      expect(holdsOf(repo).map((held) => held.token)).toContain(entry.token);
      // The daemon it asked to resume reads the kept hold and stays on hold.
      const status = await cliRun(suite, repo, "status", "--json");
      expect(JSON.parse(status.stdout).holds, status.stdout).toEqual([
        expect.objectContaining({ cause: "command", command: entry.command, placement: "remote" }),
      ]);

      // One exec owns the tree at a time: the second is refused at once, naming squeal hold.
      const started = performance.now();
      const second = await cliRun(
        suite,
        repo,
        "exec",
        "--",
        "sh",
        "-c",
        "echo second > second.txt",
      );
      expect(second.code, second.stderr).toBe(125);
      expect(performance.now() - started).toBeLessThan(15_000);
      expect(second.stderr).toMatch(
        /did not start: another squeal exec \(.*\) is already running on the remote tree; run `squeal hold -- sh -c echo second > second\.txt` to run it here on hold\n$/,
      );
      expect(second.stderr).not.toMatch(/ here \(|host permit/);
      expect(existsSync(join(repo.root, "second.txt"))).toBe(false);
      expect(existsSync(join(root, "second.txt"))).toBe(false);
      expect(existsSync(join(root, "first.txt"))).toBe(true);
      expect(ownerOf(dirname(root))).toMatchObject({ dirty: true });
      expect(holdsOf(repo).map((held) => held.token)).toEqual([entry.token]);

      // The first ends as it would: code 0, swept, the hold gone.
      first.stop();
      expect((await first.run.exited).code, first.run.stderr()).toBe(0);
      expect(existsSync(join(root, "first.txt"))).toBe(false);
      expect(holdsOf(repo)).toEqual([]);
    });

    it("with its daemon stopped, refuses under whenLost not-run with no ssh, and runs here with 1 permit under local", async () => {
      const world = await sshdWorld(suite);
      const { repo } = world;
      hostSlots(repo, 4);
      await stopProcess(await served(repo));
      const calls = world.sshCalls().length;

      const refused = await cliRun(suite, repo, "exec", "--", "true");
      expect(refused).toEqual({
        code: 125,
        stdout: "",
        stderr:
          'squeal exec: `true` did not start: no Squeal daemon serves this worktree, and the remote stack\'s whenLost is "not-run"; run `squeal hold -- true` to run it here on hold\n',
      });
      expect(world.sshCalls()).toHaveLength(calls);
      expect(holdsOf(repo)).toEqual([]);
      expect(execMarks(repo)).toEqual([]);

      world.lane({ whenLost: "local" });
      const stopAt = join(repo.runtimeDir, "local.stop");
      const run = cliProcess(
        suite,
        repo,
        "exec",
        "--",
        "sh",
        "-c",
        `pwd; ${waitLoop(stopAt, repo.runtimeDir)}; exit 3`,
      );
      await until(() => run.stdout() !== "", 30_000, "the local command's pwd");
      expect(run.stdout()).toBe(`${repo.root}\n`);
      expect(execMarks(repo)).toHaveLength(1);
      expect(permitHolders(repo, 4)).toEqual([run.child.pid]);
      expect(holdsOf(repo)).toEqual([
        expect.objectContaining({ placement: "local", command: expect.stringMatching(/^sh -c /) }),
      ]);
      writeFileSync(stopAt, "");
      expect((await run.exited).code).toBe(3);
      expect(run.stderr()).toMatch(
        /^squeal exec: running `sh -c .*` here \(not on the remote: no Squeal daemon serves this worktree\) with host permit \d of 4; validation is on hold at most until \d\d:\d\d:\d\d \(3 h\); output is not recorded; Squeal's stored results are unchanged/,
      );
      expect(world.sshCalls()).toHaveLength(calls);
      expect(holdsOf(repo)).toEqual([]);
      expect(execMarks(repo)).toEqual([]);
      expect(permitHolders(repo, 4)).toEqual([]);
    });
  },
);

/** A Node script that appends `start <i> <ms>`, waits `ms`, then `end <i> <ms>` to `log`. */
const BRIEF = [
  'const { appendFileSync } = require("node:fs");',
  "const [log, i, ms] = process.argv.slice(1);",
  'const at = (kind) => appendFileSync(log, kind + " " + i + " " + Date.now() + "\\n");',
  'at("start");',
  'setTimeout(() => at("end"), Number(ms));',
].join(" ");

/** The most commands of `log` that ran at once, and how many started before the first ended. */
function burstOf(log: string): { readonly peak: number; readonly first: number } {
  const events = readFileSync(log, "utf8")
    .split("\n")
    .filter(Boolean)
    .map((line) => line.split(" "))
    .map(([kind, , at]) => ({ step: kind === "start" ? 1 : -1, at: Number(at) }))
    // At one instant an end comes before a start: they did not overlap.
    .sort((a, b) => a.at - b.at || a.step - b.step);
  let now = 0;
  let peak = 0;
  for (const { step } of events) {
    now += step;
    peak = Math.max(peak, now);
  }
  const firstEnd = events.findIndex((event) => event.step === -1);
  return { peak, first: firstEnd === -1 ? events.length : firstEnd };
}

describe("spec 030 local squeal exec and squeal hold (row 030-07)", { timeout: 300_000 }, () => {
  it("throttles 8 commands started at once by the initial assumed cores, and leaves no permit or mark", async () => {
    const repo = suite.fixture();
    hostSlots(repo, 4);
    const spawned = await served(repo);
    const settled = await cliRun(suite, repo, "status", "--wait", "120000");
    expect(settled.code, `${settled.stdout}\n${diagnose(repo, spawned)}`).toBe(0);
    const log = join(repo.runtimeDir, "burst.log");
    writeFileSync(log, "");

    const runs = Array.from({ length: 8 }, (_, i) =>
      cliProcess(
        suite,
        repo,
        i % 2 === 0 ? "exec" : "hold",
        "--",
        process.execPath,
        "-e",
        BRIEF,
        log,
        String(i),
        "500",
      ),
    );
    const codes = await Promise.all(runs.map(async (run) => (await run.exited).code));
    const stderr = runs.map((run) => run.stderr()).join("");
    expect(codes, stderr).toEqual([0, 0, 0, 0, 0, 0, 0, 0]);
    const { peak, first } = burstOf(log);
    const why = readFileSync(log, "utf8");
    // D5.3: each unmeasured mark states floor(4 / 2) = 2 cores, so the gate admits 2 at first,
    // where the 4 permits alone would admit 4; the others wait, and say so.
    expect(first, why).toBeLessThanOrEqual(2);
    expect(peak, why).toBeGreaterThan(0);
    expect(peak, why).toBeLessThanOrEqual(4);
    expect(stderr).toMatch(/waiting for a host permit: \d+ of 4 cores marked busy/);
    expect(execMarks(repo)).toEqual([]);
    expect(permitHolders(repo, 4)).toEqual([]);
    expect(holdsOf(repo)).toEqual([]);
  });

  it("lists a local held command in squeal ps with its permit and bound, and flags none of it", async () => {
    const repo = suite.fixture();
    hostSlots(repo, 4);
    await served(repo);
    const stopAt = join(repo.runtimeDir, "hold.stop");
    const run = cliProcess(
      suite,
      repo,
      "hold",
      "--",
      "sh",
      "-c",
      waitLoop(stopAt, repo.runtimeDir),
    );
    const entry = await heldEntry(repo);
    await until(() => execMarks(repo).length === 1, 30_000, "the command's mark");
    const ps = await psOf(suite, repo);
    const listed = ps.heldCommands?.find((held) => held.wrapperPid === run.child.pid);
    expect(listed, JSON.stringify(ps.heldCommands)).toMatchObject({
      root: repo.root,
      placement: "local",
      remoteMachineId: null,
      pid: entry.child?.pid,
      permitIndex: expect.any(Number),
      remainingMs: expect.any(Number),
    });
    expect(listed?.remainingMs).toBeGreaterThan(0);
    expect(flagsOn(ps, [run.child.pid ?? -1, entry.child?.pid ?? -1], repo)).toEqual([]);
    writeFileSync(stopAt, "");
    expect((await run.exited).code).toBe(0);
    expect(execMarks(repo)).toEqual([]);
    expect(permitHolders(repo, 4)).toEqual([]);
  });
});
