import { execFileSync, spawnSync } from "node:child_process";
import { chmodSync, existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { onTestFinished } from "vitest";
import type { DaemonSuite } from "../daemon/helpers.js";
import { type MockGuest, ProxmoxMock } from "../runner-host/remote/providers/proxmox-api-mock.js";
import { remoteSshdMissing, type Sshd, startSshd } from "./remote-sshd.js";
import { type RemoteWorld, remoteFixture } from "./spec-026-remote-fixture.js";

/*
 * Spec 029 row 029-08 (D9, D10.3): what the Proxmox end-to-end tests
 * share. The control plane is the row 029-06 mock (`ProxmoxMock`, HTTPS
 * with a leaf for `pve2` only, trusted by CA and `serverName`). A guest
 * reports an address in TEST-NET-1 (`192.0.2.N`, RFC 5737), because D7.2
 * discards every loopback address a guest reports. The `ssh` first on PATH
 * logs each call and sends `192.0.2.N` to the loopback `sshd` on
 * `127.0.0.N` (`-o HostName`, `-p`), so the provider's own target and SSH
 * flags reach a real `sshd` unchanged. Each `sshd` runs every login in one
 * HOME: one guest, whichever address it answers on.
 */

/** The network the mock's guests report addresses in. */
export const GUEST_NET = "192.0.2";

/** A Vitest file that needs the worktree's Git history: a `remote.needsRepository` file. */
export const GIT_TEST = [
  'import { execFileSync } from "node:child_process";',
  'import { expect, it } from "vitest";',
  'it("reads HEAD", () => {',
  '  expect(execFileSync("git", ["rev-parse", "HEAD"], { encoding: "utf8" })).toMatch(/^[0-9a-f]{40}\\n$/);',
  "});",
  "",
].join("\n");

/** The template the mock serves: a QEMU VM outside the token's pool. */
export const TEMPLATE = 9000;

/** The clone calls the provider made on the template. */
export const CLONE = new RegExp(`^/nodes/pve2/qemu/${TEMPLATE}/clone$`);

/** Why this machine cannot run the Proxmox world, or `undefined`. */
export function proxmoxWorldMissing(): string | undefined {
  if (spawnSync("sh", ["-c", "command -v openssl"]).status !== 0) return "no openssl";
  return remoteSshdMissing();
}

/** A mock Proxmox VE API with one QEMU template; closed when the test ends. */
export async function pveMock(dir: string): Promise<ProxmoxMock> {
  mkdirSync(dir, { recursive: true });
  const mock = await ProxmoxMock.start({ dir });
  onTestFinished(() => mock.close());
  mock.addTemplate(TEMPLATE, "qemu", "ubuntu-2404-squeal");
  return mock;
}

/** This machine's login: the `sshUser` the guests are reached as. */
export const LOGIN = execFileSync("id", ["-un"], { encoding: "utf8" }).trim();

/**
 * `providerConfig` of a `proxmox` pool on `mock`: CA and `serverName`
 * trust, QEMU linked clones, hibernate, and `more`.
 */
export function proxmoxConfig(
  mock: ProxmoxMock,
  more: Record<string, unknown> = {},
): Record<string, unknown> {
  return {
    apiUrl: mock.url,
    pveNode: mock.node,
    tokenId: mock.tokenId,
    tls: { caFile: mock.certificates.caFile, serverName: mock.certificates.serverName },
    guestType: "qemu",
    template: TEMPLATE,
    pool: mock.pool,
    sshUser: LOGIN,
    node: process.execPath,
    cache: ".squeal-remote",
    ...more,
  };
}

/** The guests the mock's clones made, templates left out. */
export function clonesOf(mock: ProxmoxMock): MockGuest[] {
  return [...mock.guests.values()].filter((g) => !g.template);
}

/** The mock's calls of `method` whose path matches `path`. */
export function callsTo(mock: ProxmoxMock, method: string, path: RegExp) {
  return mock.requests.filter((r) => r.method === method && path.test(r.path));
}

export interface GuestSshd {
  /** The `sshd` on `127.0.0.N`, by N. */
  readonly sshds: ReadonlyMap<number, Sshd>;
  /** The private key every `sshd` accepts: the pool's `sshKeyPath`. */
  readonly key: string;
  /** A directory to put first on PATH. */
  readonly bin: string;
  /** The `ssh` argument lists run so far, oldest first. */
  argv(): string[][];
}

/**
 * One loopback `sshd` per N of `hosts` on `127.0.0.N`, all logging in at
 * `home` and taking the first one's key, and an `ssh` that sends
 * `<user>@192.0.2.N` to it. A stopped `sshd` is an address the guest
 * no longer answers on.
 */
export async function guestSshd(
  dir: string,
  home: string,
  hosts: readonly number[],
): Promise<GuestSshd> {
  const sshds = new Map<number, Sshd>();
  for (const n of hosts) {
    const sshd = await startSshd(join(dir, `sshd-${n}`), home, { listen: [`127.0.0.${n}`] });
    sshds.set(n, sshd);
    onTestFinished(() => sshd.stop());
  }
  const first = sshds.get(hosts[0] ?? 1);
  if (first === undefined) throw new Error("guestSshd: no host");
  const pub = readFileSync(`${first.key}.pub`);
  for (const n of hosts.slice(1)) {
    writeFileSync(join(dir, `sshd-${n}`, "authorized_keys"), pub);
  }
  const ssh = execFileSync("sh", ["-c", "command -v ssh"], { encoding: "utf8" }).trim();
  const bin = join(dir, "bin");
  const log = join(dir, "ssh.jsonl");
  mkdirSync(bin, { recursive: true });
  const routes = [...sshds].map(
    ([n, sshd]) => `  *@${GUEST_NET}.${n}) route="-p ${sshd.port} -o HostName=127.0.0.${n}" ;;`,
  );
  writeFileSync(
    join(bin, "ssh"),
    [
      "#!/bin/sh",
      `${JSON.stringify(process.execPath)} -e 'require("fs").appendFileSync(process.argv[1], JSON.stringify(process.argv.slice(2)) + "\\n")' ${JSON.stringify(log)} "$@"`,
      'route=""',
      'for arg in "$@"; do case "$arg" in',
      ...routes,
      "esac; done",
      `exec ${JSON.stringify(ssh)} -F /dev/null -o User=${LOGIN} $route "$@"`,
      "",
    ].join("\n"),
  );
  chmodSync(join(bin, "ssh"), 0o755);
  return {
    sshds,
    key: first.key,
    bin,
    argv: () =>
      existsSync(log)
        ? readFileSync(log, "utf8")
            .split("\n")
            .filter((line) => line !== "")
            .map((line) => JSON.parse(line) as string[])
        : [],
  };
}

/** The `ssh` calls of `argv` to `<user>@<address>`. */
export function sshCallsTo(argv: readonly string[][], address: string): string[][] {
  return argv.filter((args) => args.some((a) => a === `${LOGIN}@${address}`));
}

/** The variables that would send the daemon's API calls or `ssh` through a proxy. */
const PROXY = ["NO_PROXY", "no_proxy", "https_proxy", "http_proxy", "HTTPS_PROXY", "HTTP_PROXY"];

export interface ProxmoxWorld extends RemoteWorld {
  readonly mock: ProxmoxMock;
  readonly guests: GuestSshd;
  /** Writes the user's `remote.json`: a `proxmox` lane for this repository with `entry`. */
  lane(entry?: Record<string, unknown>): void;
}

/**
 * A remote fixture (`remoteFixture`, with `extra` config and `files`) whose
 * lane is `proxmox` on a mock API, its guest a loopback `sshd` on each of
 * `127.0.0.1` and `127.0.0.2` (guest addresses `192.0.2.1` and `.2`).
 */
export async function proxmoxWorld(
  suite: DaemonSuite,
  extra: Record<string, unknown> = {},
  files: Record<string, string> = {},
): Promise<ProxmoxWorld> {
  const world = remoteFixture(suite, extra, files);
  const { repo } = world;
  const dir = join(repo.runtimeDir, "proxmox");
  const mock = await pveMock(join(dir, "pve"));
  mock.defaultIp = `${GUEST_NET}.1`;
  const guests = await guestSshd(dir, world.home, [1, 2]);
  for (const name of PROXY) delete repo.env[name];
  Object.assign(repo.env, {
    PATH: `${guests.bin}:${repo.env.PATH ?? ""}`,
    ...mock.env(),
  });
  const lane = (entry: Record<string, unknown> = {}) =>
    world.remote({
      provider: "proxmox",
      providerConfig: proxmoxConfig(mock, { sshKeyPath: guests.key }),
      lanes: "all",
      runners: "all",
      whenLost: "not-run",
      diskCheck: { maxWriteMs: 5_000, onSlowDisk: "warn" },
      ...entry,
    });
  lane();
  return { ...world, mock, guests, lane };
}

/** Removes the proxy variables from `env` and adds the mock's token secret. */
export function withMockSecret(env: NodeJS.ProcessEnv, mock: ProxmoxMock): void {
  for (const name of PROXY) delete env[name];
  Object.assign(env, mock.env());
}
