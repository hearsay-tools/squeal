import { appendFileSync, existsSync, readFileSync, renameSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { repositoryTreeDir } from "../../src/core/runner-host/remote/connect.js";
import { readMachines } from "../../src/core/runner-host/remote/machines-store.js";
import { daemonSuite, diagnose, type FixtureRepo, stopProcess } from "../daemon/helpers.js";
import { git } from "../hash/git-repo.js";
import { buildPluginDist } from "./spec-026-build.js";
import { cliIn, served as servedIn } from "./spec-026-remote-fixture.js";
import { CACHE } from "./spec-026-slice1-fixture.js";
import { poolOf, slice2World } from "./spec-026-slice2-fixture.js";
import {
  CLONE,
  callsTo,
  clonesOf,
  GIT_TEST,
  GUEST_NET,
  LOGIN,
  proxmoxConfig,
  proxmoxWorld,
  proxmoxWorldMissing,
  pveMock,
  sshCallsTo,
  withMockSecret,
} from "./spec-029-proxmox-fixture.js";

/*
 * Spec 029 row 029-08 (D3, D7, D9, D10.3): the plugin's bundled CLI and
 * daemon against a mock Proxmox VE API over verified HTTPS (CA and
 * `serverName`) and a real loopback `sshd` as the guest
 * (`spec-029-proxmox-fixture.ts`). Dormant until the first edit, which
 * clones, configures, starts and reaches a guest, bootstraps Node and
 * `.git`, and runs there; `squeal remote sleep` hibernates it; the guest
 * comes back on another address, and the next edit wakes it there with no
 * new clone; a removed worktree's guest is stopped and purged by `squeal
 * remote prune`. The guest's addresses are `192.0.2.1` and `.2`, since
 * D7.2 discards loopback addresses: the test's `ssh` sends them to the
 * `sshd` on `127.0.0.1` and `127.0.0.2`, and the first is stopped before
 * the wake, so only the new address answers.
 *
 * D9 stacked pools: `local -> proxmox -> agent37` (spec 026 D18 to D21)
 * over the Slice 2 world (`slice2World`, whose fake `ssh` makes each host
 * a directory), with the Proxmox mock beside its Agent37 mock.
 */

const suite = daemonSuite({}, buildPluginDist);
const served = (repo: FixtureRepo) => servedIn(suite, repo);
const cli = (repo: FixtureRepo, ...args: string[]) => cliIn(suite, repo, ...args);

const OLD = `${GUEST_NET}.1`;
const NEW = `${GUEST_NET}.2`;

const MISSING = proxmoxWorldMissing();

describe.skipIf(MISSING !== undefined)(
  "spec 029 Proxmox end to end on a mock API and a loopback sshd (row 029-08)",
  { timeout: 600_000 },
  () => {
    it("clones on the first edit, runs there, hibernates, wakes at a new address, and is pruned", async () => {
      const world = await proxmoxWorld(
        suite,
        { remote: { needsRepository: ["test/git.test.ts"] } },
        { "test/git.test.ts": GIT_TEST },
      );
      const { repo, mock, guests } = world;
      const daemon = await served(repo);
      const why = () => diagnose(repo, daemon);
      expect(mock.requests, "dormant until an edit").toEqual([]);
      expect(daemon.stderr()).toContain("proxmox dormant: starts on first code edit");

      // The first edit: a linked clone, its key and login, started, reached, bootstrapped.
      appendFileSync(
        join(repo.root, "src/math.ts"),
        "\nexport const twice = (a: number) => a * 2;\n",
      );
      const first = await cli(repo, "status", "--wait", "180000", "src/math.ts");
      expect(first.out, why()).toMatch(/1 test file, each with a current result/);
      const all = await cli(repo, "run", "--all", "--wait", "180000");
      expect(all.code, `${all.out}\n${why()}`).toBe(0);
      expect(callsTo(mock, "POST", CLONE), "one clone").toHaveLength(1);
      const [guest, ...others] = clonesOf(mock);
      expect(others).toEqual([]);
      if (guest === undefined) throw new Error(why());
      const id = `proxmox:pve2:qemu:${guest.vmid}`;
      expect(guest.pool).toBe(mock.pool);
      expect(guest.status).toBe("running");
      expect(guest.config.description).toContain(`squeal-managed: id=${id}`);
      expect(guest.config).toMatchObject({ ciuser: LOGIN, tags: "squeal" });
      expect(decodeURIComponent(String(guest.config.sshkeys))).toBe(
        readFileSync(`${guests.key}.pub`, "utf8").trim(),
      );
      expect(new Set(mock.requests.map((r) => r.authorization))).toEqual(
        new Set([`PVEAPIToken=${mock.tokenId}=${mock.secret}`]),
      );
      expect(daemon.stderr()).toContain(`Proxmox guest ${id} cloned from template 9000 (linked)`);
      expect(daemon.stderr()).toMatch(new RegExp(`Proxmox guest ${id}: git history sent at`));
      // Spec 026 D16.1: the repository's tree on the guest, at the worktree's commit.
      const remoteRoot = join(world.home, repositoryTreeDir(".squeal-remote", repo.root), "root");
      expect(git(remoteRoot, ["rev-parse", "HEAD"])).toBe(git(repo.root, ["rev-parse", "HEAD"]));

      // D7.3: the provider's own SSH flags reach a real `ssh`, to the guest's address.
      const [record] = readMachines(repo.env).machines;
      const knownHostsPath = String((record?.state as { knownHostsPath?: string })?.knownHostsPath);
      const knownHosts = `UserKnownHostsFile=${knownHostsPath}`;
      const toOld = sshCallsTo(guests.argv(), OLD);
      expect(toOld.length, why()).toBeGreaterThan(0);
      for (const flag of [
        "StrictHostKeyChecking=accept-new",
        knownHosts,
        "ServerAliveInterval=15",
        "ServerAliveCountMax=3",
      ]) {
        expect(
          toOld.every((args) => args.includes(flag)),
          flag,
        ).toBe(true);
      }
      expect(readFileSync(knownHostsPath, "utf8")).toMatch(/ssh-ed25519/);

      // D9: status, ps and remote list name the guest, with no vendor-specific CLI.
      const status = (await cli(repo, "status")).out;
      expect(status).toMatch(/Known failures: 0; all 7 test files current/);
      expect(status).toMatch(
        new RegExp(`^Remote: proxmox ${id}: awake; .*; planning remote; `, "m"),
      );
      const ps = (await cli(repo, "ps", "--repo")).out;
      expect(ps, ps).toMatch(
        new RegExp(`^ +host vitest +\\d+ +remote proxmox .* ${id}, awake$`, "m"),
      );
      const list = (await cli(repo, "remote", "list")).out;
      expect(list, list).toMatch(new RegExp(`^ +${id} +proxmox +awake +${repo.root} `, "m"));

      // Asleep: hibernated to disk through the API.
      const asleep = await cli(repo, "remote", "sleep", repo.root);
      expect(asleep.code, asleep.out).toBe(0);
      const suspend = callsTo(mock, "POST", new RegExp(`/qemu/${guest.vmid}/status/suspend$`));
      expect(suspend.map((r) => r.form.todisk)).toEqual(["1"]);
      expect(guest.status).toBe("stopped");
      expect(guest.config.lock).toBe("suspended");

      // Back on another address: only the new one answers.
      guest.ip = NEW;
      guests.sshds.get(1)?.stop();
      appendFileSync(
        join(repo.root, "src/math.ts"),
        "\nexport const thrice = (a: number) => a * 3;\n",
      );
      const woke = await cli(repo, "status", "--wait", "180000", "src/math.ts");
      expect(woke.out, why()).toMatch(/1 test file, each with a current result/);
      expect(guest.status).toBe("running");
      const starts = callsTo(mock, "POST", new RegExp(`/qemu/${guest.vmid}/status/start$`));
      expect(starts, "started at the clone and at the wake").toHaveLength(2);
      expect(callsTo(mock, "POST", CLONE), "woken, not cloned again").toHaveLength(1);
      expect(sshCallsTo(guests.argv(), NEW).length, why()).toBeGreaterThan(0);
      // D3.2: the move is logged, and the registry names the new address.
      expect(daemon.stderr(), why()).toContain(
        `remote machine ${id} woke at ${LOGIN}@${NEW} (was ${LOGIN}@${OLD})`,
      );
      const moved = readMachines(repo.env).machines.find((m) => m.id === id);
      expect(moved?.destination, JSON.stringify(moved)).toBe(`${LOGIN}@${NEW}`);
      expect(moved?.sshArgs).toContain(knownHosts);

      // Prune: the removed worktree's guest stopped and purged, its host keys forgotten.
      await stopProcess(daemon);
      world.lane({ keep: 0 });
      renameSync(repo.root, `${repo.root}-gone`);
      let pruned: Awaited<ReturnType<typeof cli>>;
      try {
        pruned = await cli({ ...repo, root: repo.runtimeDir }, "remote", "prune");
      } finally {
        renameSync(`${repo.root}-gone`, repo.root);
      }
      expect(pruned.out).toContain(`released ${id} (proxmox) of removed worktree`);
      const deleted = callsTo(mock, "DELETE", new RegExp(`^/nodes/pve2/qemu/${guest.vmid}$`));
      expect(deleted.map((r) => r.query)).toEqual([{ purge: "1" }]);
      const stopped = callsTo(mock, "POST", new RegExp(`/qemu/${guest.vmid}/status/stop$`));
      expect(stopped, "stopped once, before the purge").toHaveLength(1);
      expect(mock.requests.indexOf(stopped[0] as (typeof stopped)[0])).toBeLessThan(
        mock.requests.indexOf(deleted[0] as (typeof deleted)[0]),
      );
      const unreferenced = mock.requests.filter(
        (r) => "destroy-unreferenced-disks" in r.query || "destroy-unreferenced-disks" in r.form,
      );
      expect(unreferenced).toEqual([]);
      expect(mock.guests.has(guest.vmid), "gone from the mock").toBe(false);
      expect(existsSync(knownHostsPath), "known_hosts removed").toBe(false);
      expect(readMachines(repo.env).machines).toEqual([]);
    });

    it("under the default lookup-only, the waking first edit runs its file and leaves the rest unrun (row 026-95)", async () => {
      const world = await proxmoxWorld(
        suite,
        { baseline: { onStart: "lookup-only" }, remote: { needsRepository: ["test/git.test.ts"] } },
        { "test/git.test.ts": GIT_TEST },
      );
      const { repo, mock } = world;
      const daemon = await served(repo);
      const why = () => diagnose(repo, daemon);
      expect(mock.requests, "dormant until an edit").toEqual([]);

      // Review 0.1.708 B1: the edit that wakes the guest runs its file, with no `squeal run`.
      edit(repo, "export const twice = (a: number) => a * 2;");
      const first = await cli(repo, "status", "--wait", "180000", "src/math.ts");
      expect(first.code, `${first.out}\n${why()}`).toBe(0);
      expect(first.out, why()).toMatch(/1 test file, each with a current result/);
      expect(callsTo(mock, "POST", CLONE), "the edit cloned the guest").toHaveLength(1);
      // A file the edit does not reach stays lookup-only: never run, nothing queued it.
      const unreached = await cli(repo, "status", "test/git.test.ts");
      expect(unreached.out, why()).not.toMatch(/each with a current result/);
      expect(unreached.out, why()).toMatch(
        /never run at its inputs, nothing queued it \(the baseline is lookup-only\): test\/git\.test\.ts/,
      );

      // Prune, as above: the guest stopped and purged.
      const [guest] = clonesOf(mock);
      if (guest === undefined) throw new Error(why());
      const id = `proxmox:pve2:qemu:${guest.vmid}`;
      await stopProcess(daemon);
      world.lane({ keep: 0 });
      renameSync(repo.root, `${repo.root}-gone`);
      let pruned: Awaited<ReturnType<typeof cli>>;
      try {
        pruned = await cli({ ...repo, root: repo.runtimeDir }, "remote", "prune");
      } finally {
        renameSync(`${repo.root}-gone`, repo.root);
      }
      expect(pruned.out).toContain(`released ${id} (proxmox) of removed worktree`);
      expect(mock.guests.has(guest.vmid), "gone from the mock").toBe(false);
      expect(readMachines(repo.env).machines).toEqual([]);
    });
  },
);

const edit = (repo: FixtureRepo, line: string) =>
  appendFileSync(join(repo.root, "src/math.ts"), `\n${line}\n`);

describe("spec 029 stacked pools local -> proxmox -> agent37 (row 029-08)", {
  timeout: 600_000,
}, () => {
  it("spills over each full pool in turn, clones once, and hands the slept guest to a waiting worktree", async () => {
    const world = await slice2World(suite);
    const mock = await pveMock(join(world.repo.runtimeDir, "pve"));
    mock.defaultIp = `${GUEST_NET}.10`;
    withMockSecret(world.repo.env, mock);
    const proxmox = {
      ...world.cloud({ maxLeases: 1 }),
      provider: "proxmox",
      providerConfig: proxmoxConfig(mock, { sshUser: "dev", cache: CACHE, bootstrap: "tree-sync" }),
    };
    world.stack(
      {
        local: { provider: "local", maxLeases: 1 },
        proxmox,
        agent37: world.cloud({ maxLeases: 2 }),
      },
      ["local", "proxmox", "agent37"],
    );
    const [a, b, c, d, e] = [
      world.repo,
      ...["b", "c", "d", "e"].map((name) => world.worktree(`wt-${name}`)),
    ] as [FixtureRepo, FixtureRepo, FixtureRepo, FixtureRepo, FixtureRepo];
    const daemons = new Map<FixtureRepo, Awaited<ReturnType<typeof served>>>();
    const why = () => [...daemons].map(([repo, daemon]) => diagnose(repo, daemon)).join("\n");
    // One at a time: a daemon's first test work takes a lease, so each binds before the next starts.
    const bound = async (repo: FixtureRepo, name: string) => {
      daemons.set(repo, await served(repo));
      edit(repo, `export const ${name} = (n: number) => n;`);
      const ran = await cli(repo, "status", "--wait", "180000", "src/math.ts");
      expect(ran.out, why()).toMatch(/each with a current result/);
      return (await poolOf(suite, repo)).remotePool;
    };
    expect(await bound(a, "first")).toBe("local");
    expect(await bound(b, "second")).toBe("proxmox");
    expect((await cli(b, "status")).out, why()).toMatch(
      /^Remote: pool proxmox: proxmox proxmox:pve2:qemu:100: awake; .*\(passed local full 1\/1\)$/m,
    );
    expect(await bound(c, "third")).toBe("agent37");
    expect((await cli(c, "status")).out, why()).toMatch(
      /^Remote: pool agent37: agent37 agent37:eu:vm:\S+: awake; .*\(passed local full 1\/1; proxmox full 1\/1\)$/m,
    );
    expect(await bound(d, "fourth")).toBe("agent37");
    expect(callsTo(mock, "POST", CLONE), "one guest under maxLeases 1").toHaveLength(1);
    expect(clonesOf(mock).map((g) => g.vmid)).toEqual([100]);
    expect(world.sshTo(`${GUEST_NET}.10`), "the guest was reached").toBeGreaterThan(0);

    // Every pool full: under the default whenFull ("wait") the fifth worktree waits, unbound.
    daemons.set(e, await served(e));
    edit(e, "export const fifth = (n: number) => n;");
    const waiting = await cli(e, "status", "--wait", "60000", "src/math.ts");
    expect(waiting.out, why()).toMatch(
      /waiting for a lease \(local 1\/1, proxmox 1\/1, agent37 2\/2\)/,
    );
    const list = (await cli(a, "remote", "list")).out;
    const lines = list.split("\n");
    const at = (text: string) => lines.findIndex((line) => line.startsWith(text));
    expect(at("pool local (local): leased 1 / 1"), list).toBeGreaterThan(0);
    expect(at("pool proxmox (proxmox): leased 1 / 1"), list).toBeGreaterThan(at("pool local "));
    expect(at("pool agent37 (agent37): leased 2 / 2"), list).toBeGreaterThan(at("pool proxmox "));
    const proxmoxRows = lines.slice(at("pool proxmox "), at("pool agent37 ")).join("\n");
    expect(proxmoxRows).toMatch(new RegExp(`^  slot 0  ${b.root} `, "m"));
    expect(proxmoxRows).toMatch(
      new RegExp(`^  proxmox:pve2:qemu:100  proxmox  awake  ${b.root} `, "m"),
    );

    // The proxmox holder exits: its guest hibernates, its lease frees, and the waiting worktree binds it.
    await stopProcess(daemons.get(b) as Awaited<ReturnType<typeof served>>);
    daemons.delete(b);
    const suspend = callsTo(mock, "POST", /\/qemu\/100\/status\/suspend$/);
    expect(
      suspend.map((r) => r.form.todisk),
      why(),
    ).toEqual(["1"]);
    await expect
      .poll(async () => (await poolOf(suite, e)).remotePool, { timeout: 120_000, interval: 500 })
      .toBe("proxmox");
    const woke = await cli(e, "status", "--wait", "180000", "src/math.ts");
    expect(woke.out, why()).toMatch(/each with a current result/);
    expect(daemons.get(e)?.stderr()).toContain(
      "Proxmox guest proxmox:pve2:qemu:100 reused (stopped before)",
    );
    expect(callsTo(mock, "POST", CLONE), "the slept guest reused, not cloned again").toHaveLength(
      1,
    );
    expect(mock.guests.get(100)?.status).toBe("running");
    expect(
      world
        .slots()
        .map((s) => [s.pool, s.worktreeId])
        .sort(),
      JSON.stringify(world.slots()),
    ).toEqual(
      [
        ["agent37", c.worktreeId],
        ["agent37", d.worktreeId],
        ["local", a.worktreeId],
        ["proxmox", e.worktreeId],
      ].sort(),
    );
  });
});
