import { chmodSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { createServer, type IncomingMessage, type ServerResponse } from "node:http";
import type { AddressInfo, Socket } from "node:net";
import { dirname, join } from "node:path";
import { onTestFinished } from "vitest";
import { readMachines } from "../../src/core/runner-host/remote/machines-store.js";
import type { MachineRecord } from "../../src/core/runner-host/remote/provider.js";
import { remoteSettingsPath } from "../../src/core/runner-host/remote/settings.js";
import { isSlot } from "../../src/core/runner-host/remote/slot-lease.js";
import type { DaemonSuite, FixtureRepo } from "../daemon/helpers.js";
import { git } from "../hash/git-repo.js";
import { cliIn } from "./spec-026-remote-fixture.js";
import { CACHE, ORIGIN, type Slice1World, slice1World } from "./spec-026-slice1-fixture.js";

/*
 * Spec 026 row 026-56 (Slice 2, Part 4, D18 to D24): what the Slice 2
 * end-to-end tests share. The Slice 1 world (`slice1World`: the mock
 * Agent37 API and a fake `ssh` whose every host is a directory of this
 * machine) with a stacked `remote.json`: named pools and the fixture's
 * repository entry as a `stack`. Two more stand-ins: a second Agent37 API
 * that answers 503 to every call (a provider out of capacity), and hosts
 * whose `ssh` connect times out as ssh's own `ConnectTimeout` reports it
 * (exit 255). Nothing reaches the network, the real HOME or a credential.
 */

/** The lifecycle disk check of the Slice 1 world: a limit a slow sandbox disk stays under. */
const DISK = { maxWriteMs: 5_000, onSlowDisk: "warn" } as const;

export interface Slice2World extends Slice1World {
  /** An Agent37 API whose every answer is `503 no_capacity`: its calls so far. */
  readonly busy: { readonly url: string; readonly calls: string[] };
  /** Writes `remote.json`: `pools`, and the fixture's entry `{ stack, ...entry }`. */
  stack(
    pools: Record<string, Record<string, unknown>>,
    stack: readonly string[],
    entry?: Record<string, unknown>,
  ): void;
  /** An `agent37` pool on the mock API (`apiBaseUrl` overrides it), with `more`. */
  cloud(more?: Record<string, unknown>, apiBaseUrl?: string): Record<string, unknown>;
  /** An `ssh` pool on the fake host `host`, with `more`. */
  lan(host: string, more?: Record<string, unknown>): Record<string, unknown>;
  /** From now on, `ssh` to a host matching the shell glob `pattern` times out at connect. */
  unreachable(pattern: string): void;
  /** The `ssh` calls to `host` so far. */
  sshTo(host: string): number;
  /** The registry's slot records (D19.2). */
  slots(): readonly MachineRecord[];
  /** The registry's machine records, slot records left out. */
  machinesOnly(): readonly MachineRecord[];
}

/**
 * The Slice 1 world (`slice1World`) with a stacked `remote.json` written
 * through `stack`; until then the entry is Slice 1's agent37 lane. `files`
 * are added to the fixture repository.
 */
export async function slice2World(
  suite: DaemonSuite,
  files: Record<string, string> = {},
): Promise<Slice2World> {
  const world = await slice1World(suite, {}, files);
  const dir = dirname(world.hosts);
  timingOut(dir);
  const busy = await busyApi();
  onTestFinished(() => busy.close());
  const write = (value: unknown) => {
    const path = remoteSettingsPath(world.repo.env);
    mkdirSync(dirname(path), { recursive: true });
    writeFileSync(path, JSON.stringify(value));
  };
  const remote = {
    node: process.execPath,
    lanes: "all",
    runners: "all",
    whenLost: "not-run",
    diskCheck: DISK,
  };
  return {
    ...world,
    busy,
    stack: (pools, stack, entry = {}) =>
      write({ pools, repositories: { [ORIGIN]: { stack, ...entry } } }),
    cloud: (more = {}, apiBaseUrl = world.api.url) => ({
      provider: "agent37",
      providerConfig: { apiBaseUrl, node: process.execPath, cache: CACHE, bootstrap: "tree-sync" },
      ...remote,
      ...more,
    }),
    lan: (host, more = {}) => ({ target: `dev@${host}`, cache: CACHE, ...remote, ...more }),
    unreachable: (pattern) => writeFileSync(join(dir, "unreachable"), pattern),
    sshTo: (host) => world.ssh().filter((argv) => argv.some((a) => a.endsWith(`@${host}`))).length,
    slots: () => readMachines(world.repo.env).machines.filter(isSlot),
    machinesOnly: () => readMachines(world.repo.env).machines.filter((m) => !isSlot(m)),
  };
}

/**
 * Puts a step before the Slice 1 fake `ssh` (`<dir>/bin-by-host/ssh`): a
 * host matching the glob in `<dir>/unreachable` answers as an `ssh` whose
 * `ConnectTimeout` passed, on stderr and with exit code 255, as a host
 * that is off or out of the network would.
 */
function timingOut(dir: string): void {
  const ssh = join(dir, "bin-by-host", "ssh");
  const lines = readFileSync(ssh, "utf8").split("\n");
  const marker = join(dir, "unreachable");
  const check = [
    `pattern=$(cat ${JSON.stringify(marker)} 2>/dev/null)`,
    'for arg in "$@"; do case "$arg" in *@*) host=$(printf %s "$arg" | sed "s/.*@//"); break ;; esac; done',
    'if [ -n "$pattern" ]; then case "$host" in $pattern)',
    '  sleep 1; echo "ssh: connect to host $host port 22: Connection timed out" >&2; exit 255 ;;',
    "esac; fi",
  ];
  writeFileSync(ssh, [lines[0], lines[1], ...check, ...lines.slice(2)].join("\n"));
  chmodSync(ssh, 0o755);
}

/** An HTTP server on 127.0.0.1 that answers every call `503 no_capacity`, recording `METHOD path`. */
async function busyApi(): Promise<{ url: string; calls: string[]; close(): Promise<void> }> {
  const calls: string[] = [];
  const sockets = new Set<Socket>();
  const server = createServer((request: IncomingMessage, response: ServerResponse) => {
    request.resume();
    request.on("end", () => {
      calls.push(`${request.method ?? ""} ${request.url ?? ""}`);
      response
        .writeHead(503, { "Content-Type": "application/json", "Retry-After": "60" })
        .end(JSON.stringify({ error: { code: "no_capacity", message: "No capacity in eu now." } }));
    });
  });
  server.on("connection", (socket: Socket) => sockets.add(socket));
  await new Promise<void>((resolve) => server.listen(0, "127.0.0.1", resolve));
  const { port } = server.address() as AddressInfo;
  return {
    url: `http://127.0.0.1:${port}`,
    calls,
    close: () =>
      new Promise((resolve) => {
        for (const socket of sockets) socket.destroy();
        server.close(() => resolve());
      }),
  };
}

/** `status --json`'s `remotePool` and `remoteState` in `repo` (D23.1). */
export async function poolOf(
  suite: DaemonSuite,
  repo: FixtureRepo,
): Promise<{ remotePool?: string | null; remoteState?: string; remote?: string }> {
  const out = (await cliIn(suite, repo, "status", "--json")).stdout;
  return JSON.parse(out) as { remotePool?: string | null; remoteState?: string; remote?: string };
}

/** Merges `more` into the fixture's `squeal.config.json` and commits it with `files`. */
export function configure(
  repo: FixtureRepo,
  more: Record<string, unknown>,
  files: Record<string, string> = {},
): void {
  const config = join(repo.root, "squeal.config.json");
  const value = JSON.parse(readFileSync(config, "utf8")) as Record<string, unknown>;
  writeFileSync(config, `${JSON.stringify({ ...value, ...more })}\n`);
  for (const [path, text] of Object.entries(files)) {
    mkdirSync(dirname(join(repo.root, path)), { recursive: true });
    writeFileSync(join(repo.root, path), text, { mode: 0o755 });
  }
  git(repo.root, ["add", "-A"]);
  git(repo.root, ["commit", "-qm", "configure"]);
}
