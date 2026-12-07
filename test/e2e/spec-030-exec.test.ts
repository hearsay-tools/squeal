import { appendFileSync, existsSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { describe, expect, it } from "vitest";
import { daemonSuite, diagnose, readNotes } from "../daemon/helpers.js";
import { remoteSshdMissing } from "./remote-sshd.js";
import { buildPluginDist } from "./spec-026-build.js";
import { served as servedIn } from "./spec-026-remote-fixture.js";
import {
  cliProcess,
  cliRun,
  execMarks,
  holdsOf,
  ownerOf,
  PROBE,
  permitHolders,
  remoteState,
  sshdWorld,
  storeWrites,
  until,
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
  },
);
