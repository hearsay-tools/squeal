import { createHash } from "node:crypto";
import { mkdir, writeFile } from "node:fs/promises";
import { hostname } from "node:os";
import { basename, dirname, join } from "node:path";
import { TEST_NICE } from "../../daemon/low-priority.js";
import { worktreeIdOfRealPath } from "../../fs/git-layout.js";
import type { ObjectFormat } from "../../hash/blob.js";
import type { AbsolutePath } from "../../types/common.js";
import type { RequiredCommands } from "../../types/policy.js";
import type { InvalidatedPath, RunnerAdapter, RunReport } from "../../types/runner.js";
import { channelOf, type HostChannel, type RunnerHostLaunch } from "../channel.js";
import type { HostAdapterOptions, HostPolicy, HostRunner } from "../protocol.js";
import { type HostDeadlines, type HostRequests, startHostProxy } from "../proxy.js";
import type { AdmitAnswer, AdmitAsk } from "./admission.js";
import { bundleDir, ensureBundle, type RemotePlaces, readBundle } from "./bundle.js";
import { type CommandsThere, commandsThere, sshLook } from "./commands-there.js";
import { SETUP_MS, type SetupAnswer, setupRefusal } from "./remote-setup.js";
import type { RemoteRunner } from "./settings.js";
import { type SshTarget, shellQuote, spawnSsh, sshFailure, sshRun } from "./ssh.js";
import { treeEntries, treePathsFor, writesFor } from "./tree.js";
import { LOCKFILES } from "./tree-install.js";
import type { TreeOwner } from "./tree-owner.js";
import {
  HOST_PROVIDER,
  type HostCore,
  type InstallAnswer,
  insideRoot,
  type RemoteRunOptions,
  type RemoteRunReply,
  type TreeAnswer,
} from "./tree-wire.js";

/*
 * Spec 021 D9, D10, D14 (row 021-13): a runner host on a remote, started
 * through the user's `ssh`. First connect: the daemon's own bundle is copied
 * when the remote lacks it (D14); the host starts from it over the
 * worktree's tree, a directory of its own under the remote cache; the daemon
 * sends the files the host lacks, and the host installs from the lockfile
 * (D10). Then each revision's changed files ride on `invalidate`, and a run's
 * logs come back with its report.
 *
 * Spec 021 D19.1 (row 021-23): before the host starts, the commands the
 * project's tests need are looked for on the remote's `PATH`, which the
 * host's runs get; a missing one refuses the remote, named, before its tree
 * is sent. Spec 026 D13.2 (row 026-36): a command only a glob's files need
 * refuses nothing; the host answers what it found of each command, and the
 * lane routes from that (`commands-there.ts`, `lane-commands.ts`). Review
 * 0.1.656 B1: with `remote.setup`, the look waits for the script, which
 * may install them: tree, setup, look, install, host.
 *
 * Spec 026 D8.2 (row 026-11): node:test's and pytest's temp and cache
 * directories are this machine's paths; a remote host gets directories of
 * its tree's own instead (`<tree>/tmp`, `<tree>/cache/<name>`), made before
 * it starts, so no local path reaches a remote process.
 *
 * Spec 026 D9 (row 026-13): under `coverage: "remote"` the host keeps
 * coverage on as the policy says: Vitest loads the provider of the host's
 * own bundle (`HOST_PROVIDER`) and writes payloads to `<tree>/tmp/coverage`;
 * each run asks for its records in the worktree's object format, and its
 * reply carries them to the lane, which keeps them only once the run is
 * proven. Under `"off"`, 021 D12 stands: coverage is stripped.
 *
 * Spec 026 D13.1 (row 026-35): with `setup`, the project's `remote.setup`,
 * the host runs that script of its tree once the tree has arrived and
 * before the install, unless the machine's mark says this content already
 * ran there. A failure refuses the remote with its exit code and the last
 * lines of its output. The script is in no key: it reaches the host here,
 * never through the policy or the environment.
 */

/** How long each remote step may take beyond the host's own deadlines. */
export interface RemoteDeadlines {
  /** Checking or copying the bundle: one `ssh` each. */
  readonly sshMs: number;
  /** An install from the lockfile. */
  readonly installMs: number;
  /** The `setup` request: the script's own bound, `SETUP_MS`, and a minute for the reply. */
  readonly setupMs: number;
}

export const REMOTE_DEADLINES: RemoteDeadlines = {
  sshMs: 120_000,
  installMs: 1_800_000,
  setupMs: SETUP_MS + 60_000,
};

/**
 * A remote host's own deadlines beside `HOST_DEADLINES` (spec 021 D13):
 * nothing but them notices a hung remote, so a run must show it is alive
 * every few seconds, and other calls answer within two minutes.
 */
export const REMOTE_HOST_DEADLINES: Partial<HostDeadlines> = { aliveMs: 30_000, callMs: 120_000 };

/** A started remote host: its adapter, and what the lane asks it beside. */
export interface RemoteHost {
  readonly adapter: RunnerAdapter;
  /** Its environment inputs, the variables of `allowlist` among them (spec 021 D11). */
  coreEnvironment(allowlist: readonly string[]): Promise<HostCore>;
  /** The blob id of each path in the host's tree; `null`: absent. */
  blobs(paths: readonly string[]): Promise<Readonly<Record<string, string | null>>>;
  /** One look at the remote machine's permit pool (spec 021 D18, row 021-21). */
  admit(ask: AdmitAsk): Promise<AdmitAnswer>;
  /**
   * The install from the lockfile, when the host's last one no longer
   * stands: another lockfile, or an install changed since (row 021-24).
   */
  install(): Promise<InstallAnswer>;
  /** Node on the remote, as the check before the start saw it. */
  readonly node: string;
  /**
   * Row 026-27: `git --version` on the remote, as the same check saw it;
   * `null`: no Git there; absent: not reported (a host over a test channel).
   */
  readonly gitVersion?: string | null;
  /** Spec 026 D13.2: what the connect found of each command `requires.commands` names. Absent: none looked for. */
  readonly commands?: CommandsThere;
}

export interface RemoteHostOptions {
  readonly target: SshTarget;
  readonly places: RemotePlaces;
  /** The daemon's launch: its CLI names the bundle that is copied. */
  readonly launch: RunnerHostLaunch;
  readonly version: string;
  /** The local worktree's root. */
  readonly root: AbsolutePath;
  /** Spec 026 D6.4: a remote serves `REMOTE_RUNNERS` only (Jest since spec 028 D7.4). */
  readonly runner: RemoteRunner;
  readonly options: HostAdapterOptions;
  readonly policy: () => HostPolicy;
  readonly note?: (text: string) => void;
  readonly optimizer?: (projects: readonly string[]) => void;
  /** One line per step of the first connect, for the daemon's log. */
  readonly log?: (text: string) => void;
  readonly deadlines?: Partial<HostDeadlines & RemoteDeadlines>;
  /** Spec 021 D19.1, 026 D13.2: `requires.commands`, looked for on the remote at each connect. Absent: none. */
  readonly commands?: RequiredCommands;
  /** Spec 026 D13.1: `remote.setup`, the repository-relative script run before the install. Absent: none. */
  readonly setup?: string | null;
  /**
   * Spec 026 D11: the machine's disk check, after the Node check and before
   * the host starts; rejects to refuse the machine. Absent: none.
   */
  readonly diskCheck?: () => Promise<void>;
  /** Spec 026 D9: `"remote"` maps coverage on the host; absent or `"off"`, 021 D12 strips it. */
  readonly coverage?: "off" | "remote";
  /** Spec 026 D9: the worktree's object format, the blob ids of remote records. Absent: none asked for. */
  readonly coverageFormat?: ObjectFormat;
  /**
   * Spec 026 D16.1: the tree is the machine's only one, one per repository
   * (`places.tree` set), so the others there go at a new owner's first
   * attach. `startRemoteHost` sets it from `places`; never for a slot's
   * tree (D22), whose siblings are other slots in use. Absent: false.
   */
  readonly soleTree?: boolean;
}

/** A connect the remote refuses, as for a missing command (D19.1): the lane names it a refusal, not a loss. */
export class RemoteRefusal extends Error {}

/**
 * The remote tree directory of the worktree at `root` on the machine at
 * `places`: the one its provider chose (`places.tree`, one per repository
 * on a shareable machine, spec 026 D16.1), else one per local worktree.
 * `connect.ts` and the agent37 bootstrap both decide by this function.
 */
export function treeDir(places: RemotePlaces, root: AbsolutePath): string {
  if (places.tree !== undefined) return places.tree;
  const key = createHash("sha256").update(`${hostname()}\0${root}`).digest("hex").slice(0, 16);
  return `${places.cache}/squeal/trees/${key}`;
}

/** D16.1, D16.2: the SHA-256 of `repositoryKey`, hex; its first 16 name the tree, its first 8 a new instance. */
export function repositoryHash(repositoryKey: string): string {
  return createHash("sha256").update(repositoryKey).digest("hex");
}

/** D16.1: the one tree of the repository `repositoryKey` on a shareable machine whose cache is `cache`. */
export function repositoryTreeDir(cache: string, repositoryKey: string): string {
  return `${cache}/squeal/trees/repo-${repositoryHash(repositoryKey).slice(0, 16)}`;
}

/**
 * Spec 026 D22 (row 026-55): the tree of lease `slotIndex` of an `ssh`
 * pool with `maxLeases`, one per slot of the repository `repositoryKey`.
 * Its siblings are other slots in use, so it is never a sole tree (D16.1).
 */
export function slotTreeDir(cache: string, repositoryKey: string, slotIndex: number): string {
  return `${repositoryTreeDir(cache, repositoryKey)}-slot-${slotIndex}`;
}

/** D22: whether the tree directory `tree` is a slot's (`slotTreeDir`). */
export function isSlotTree(tree: string): boolean {
  return /\/repo-[0-9a-f]{16}-slot-\d+$/.test(tree);
}

/** D16.1, D22: a provider's tree is the machine's only one, unless it is a slot's. */
export function soleTree(places: RemotePlaces): boolean {
  return places.tree !== undefined && !isSlotTree(places.tree);
}

/** The remote command that runs the host from the copied bundle over the tree at `tree`. */
export function hostCommand(
  places: RemotePlaces,
  version: string,
  cli: string,
  tree: string,
  runner: HostRunner,
  nice: number,
): string {
  const base = [
    shellQuote(places.node),
    "--disable-warning=ExperimentalWarning",
    shellQuote(`${bundleDir(places, version)}/${cli}`),
    "runner-host",
    shellQuote(`${tree}/root`),
    "--runner",
    runner,
    "--tree",
    ...(nice > 0 ? ["--nice", String(nice)] : []),
  ].join(" ");
  if (nice <= 0) return `exec ${base}`;
  return `if command -v nice >/dev/null 2>&1; then exec nice -n ${nice} ${base}; else exec ${base}; fi`;
}

/**
 * The adapter of a host on `options.target` over the worktree's tree; the
 * first connect copies what the remote lacks. Rejects with the step that
 * failed: no bundle to copy, ssh, the copy, the install, or the start.
 */
export async function startRemoteHost(options: RemoteHostOptions): Promise<RemoteHost> {
  const deadlines = { ...REMOTE_DEADLINES, ...options.deadlines };
  const log = options.log ?? (() => {});
  const { target, places, root } = options;
  const bundle = readBundle(options.launch.cli);
  if (bundle === null) {
    throw new Error(
      `a remote lane needs Squeal's bundle to copy; this daemon runs from ${options.launch.cli}`,
    );
  }
  const ensured = await ensureBundle({
    target,
    places,
    version: options.version,
    bundle,
    deadlineMs: deadlines.sshMs,
  });
  log(
    `${target.destination}: Node ${ensured.check.node}; Squeal ${options.version} ${ensured.copied ? "copied" : "present"}`,
  );
  await options.diskCheck?.();
  let looked: CommandsThere | undefined;
  const look = async () => {
    const answer = await commandsThere(
      options.commands ?? [],
      sshLook(target, places, deadlines.sshMs),
    );
    if ("refusal" in answer) throw new RemoteRefusal(answer.refusal);
    looked = answer;
  };
  // Review 0.1.656 B1: with `setup`, the commands are looked for on the machine it prepared.
  const setup = options.setup ?? null;
  if (setup === null) await look();
  const tree = treeDir(places, root);
  const command = hostCommand(
    places,
    options.version,
    bundle.cli,
    tree,
    options.runner,
    options.launch.nice ?? TEST_NICE,
  );
  const mapped = options.coverage === "remote" && options.options.coverage !== undefined;
  const adapterOptions =
    options.options.process === undefined && !mapped
      ? options.options
      : remoteAdapterOptions(
          options.options,
          await remoteTreeDir(target, tree, deadlines.sshMs),
          options.coverage,
        );
  const host = await remoteHostOver(
    channelOf(spawnSsh(target, command)),
    ensured.check.node,
    { ...options, options: adapterOptions, soleTree: soleTree(places) },
    setup === null ? undefined : look,
  );
  const git = ensured.check.git;
  return {
    ...host,
    ...(git === undefined ? {} : { gitVersion: git }),
    ...(looked === undefined ? {} : { commands: looked }),
  };
}

/**
 * Spec 026 D8.2: the remote tree directory `tree` as an absolute path
 * there, with its `tmp` and `cache` made. Throws when the remote cannot.
 */
export async function remoteTreeDir(
  target: SshTarget,
  tree: string,
  deadlineMs: number,
): Promise<string> {
  const q = shellQuote(tree);
  const made = await sshRun(target, `mkdir -p ${q}/tmp/coverage ${q}/cache && cd ${q} && pwd -P`, {
    deadlineMs,
  });
  const what = `could not make ${tree}/tmp and ${tree}/cache on ${target.destination}`;
  if (made.code !== 0) throw new Error(sshFailure(what, made));
  const dir = made.stdout.trim();
  if (!dir.startsWith("/")) throw new Error(`${what}: pwd printed ${JSON.stringify(dir)}`);
  return dir;
}

/**
 * `options` as a remote host over the tree at the absolute `tree` takes
 * them (D8.2): node:test's, pytest's and Jest's temp directory is
 * `<tree>/tmp`, pytest's and Jest's cache directory `<tree>/cache/<its last
 * name here>`. D9: under
 * `coverage: "remote"`, Vitest's provider is the host's own and its
 * payloads go to `<tree>/tmp/coverage`.
 */
export function remoteAdapterOptions(
  options: HostAdapterOptions,
  tree: string,
  coverage: "off" | "remote" = "off",
): HostAdapterOptions {
  const vitest =
    coverage === "remote" && options.coverage !== undefined
      ? { coverage: { provider: HOST_PROVIDER, tempDir: `${tree}/tmp/coverage` } }
      : {};
  const data = options.process;
  if (data === undefined) return "coverage" in vitest ? { ...options, ...vitest } : options;
  const { tempDir: _here, cacheDir, ...kept } = data;
  return {
    ...options,
    ...vitest,
    process: {
      ...kept,
      tempDir: `${tree}/tmp`,
      ...(cacheDir === undefined ? {} : { cacheDir: `${tree}/cache/${basename(cacheDir)}` }),
    },
  };
}

/** Spec 021 D12: `options` without coverage, Vitest's, node:test's and Jest's. */
function withoutCoverage(options: HostAdapterOptions): HostAdapterOptions {
  const { coverage: _off, process: data, ...rest } = options;
  if (data === undefined) return rest;
  const { coverage: _none, ...kept } = data;
  return { ...rest, process: kept };
}

/**
 * The remote host on `channel`: its tree brought to the worktree's, its
 * install, its start; then each revision's files on `invalidate`.
 * `prepared` runs after the setup and before the install (review 0.1.656
 * B1); it rejects to refuse the remote. Exported for tests, which serve a
 * host in their own process.
 */
export async function remoteHostOver(
  channel: HostChannel,
  node: string,
  options: Omit<RemoteHostOptions, "places" | "launch">,
  prepared?: () => Promise<void>,
): Promise<RemoteHost> {
  const hostDeadlines = { ...REMOTE_HOST_DEADLINES, ...options.deadlines };
  const deadlines = { ...REMOTE_DEADLINES, ...hostDeadlines };
  const callMs = deadlines.callMs ?? 300_000;
  const log = options.log ?? (() => {});
  const { target, root } = options;
  let requests: HostRequests | null = null;
  const install = (on: HostRequests) => installTree(on, target, deadlines.installMs, log);
  // Spec 021 D12: coverage stays off on a remote lane, unless D9 maps it there.
  const mapped = options.coverage === "remote";
  const adapterOptions = mapped ? options.options : withoutCoverage(options.options);
  const adapter = await startHostProxy({
    channel,
    runner: options.runner,
    version: options.version,
    options: adapterOptions,
    policy: mapped
      ? options.policy
      : () => ({ ...options.policy(), coverage: false, coverageChildren: false }),
    ...(options.note === undefined ? {} : { note: options.note }),
    ...(options.optimizer === undefined ? {} : { optimizer: options.optimizer }),
    deadlines: hostDeadlines,
    prepare: async (on) => {
      requests = on;
      await prepareTree(on, { ...options, callMs, deadlines }, prepared);
    },
    invalidateWith: async (paths) => {
      const on = requests;
      const changed = paths.filter((p) => p.kind !== "touch").map((p) => p.path);
      if (on === null || changed.length === 0) {
        if (on !== null) log(`${target.destination}: ${invalidateLine(paths, [])}`);
        return undefined;
      }
      const writes = await writesFor(root, changed, await treePathsFor(root, changed));
      // Row 011-493 (026 D8.3, amended 2026-12-06): each remote invalidation, for the daemon's log.
      log(`${target.destination}: ${invalidateLine(paths, writes)}`);
      const lockfile = changed.some((path) =>
        (LOCKFILES as readonly string[]).includes(basename(path)),
      );
      if (writes.length === 1 && !lockfile) return writes[0];
      for (const write of writes) await on.request("write", [write], callMs);
      if (lockfile) await install(on);
      return undefined;
    },
  });
  const started = (): HostRequests => {
    if (requests === null) throw new Error("the remote host has not started");
    return requests;
  };
  return {
    adapter: withLogs(adapter, mapped ? options.coverageFormat : undefined),
    node,
    coreEnvironment: async (allowlist) =>
      (await started().request("coreEnvironment", [allowlist], callMs)) as HostCore,
    blobs: async (paths) =>
      (await started().request("blobs", [paths], callMs)) as Record<string, string | null>,
    admit: async (ask) => (await started().request("admit", [ask], callMs)) as AdmitAnswer,
    install: () => install(started()),
  };
}

/** What `prepareTree` needs of a host's options. */
export interface TreePrepareOptions {
  readonly target: SshTarget;
  readonly root: AbsolutePath;
  readonly log?: (text: string) => void;
  readonly setup?: string | null;
  readonly soleTree?: boolean;
  readonly callMs: number;
  readonly deadlines: Pick<RemoteDeadlines, "installMs" | "setupMs">;
}

/**
 * Spec 021 D10, 026 D13.1, D16.4: a host's tree brought to the worktree's
 * as its owner, then `remote.setup`, then `prepared` (review 0.1.656 B1),
 * then the install. Before any `start`; spec 030 D3.1: a `squeal exec`
 * channel takes the same steps and starts no runner.
 */
export async function prepareTree(
  on: HostRequests,
  options: TreePrepareOptions,
  prepared?: () => Promise<void>,
): Promise<InstallAnswer> {
  const { target, root, callMs, deadlines } = options;
  const log = options.log ?? (() => {});
  const entries = await treeEntries(root);
  // D16.4: the claimant names itself; another owner's leftovers go before anything lists or runs.
  const owner: TreeOwner = {
    worktreeId: worktreeIdOfRealPath(root),
    ...(options.soleTree === true ? { sole: true } : {}),
  };
  const { missing } = (await on.request("tree", [entries, owner], callMs)) as TreeAnswer;
  const paths = new Set(entries.map((entry) => entry.path));
  let bytes = 0;
  let wire = 0;
  for (const write of await writesFor(root, missing, paths)) {
    await on.request("write", [write], callMs);
    bytes += write.files.reduce((sum, file) => sum + file.size, 0);
    wire += write.gzip.length;
  }
  log(
    `${target.destination}: tree of ${entries.length} files, ${missing.length} sent (${mib(bytes)}, ${mib(wire)} on the wire)`,
  );
  if (options.setup != null) await setupTree(on, options.setup, target, deadlines.setupMs, log);
  await prepared?.();
  return installTree(on, target, deadlines.installMs, log);
}

/** The install from the lockfile, its line in the daemon's log. */
async function installTree(
  on: HostRequests,
  target: SshTarget,
  installMs: number,
  log: (text: string) => void,
): Promise<InstallAnswer> {
  const done = (await on.request("install", [], installMs)) as InstallAnswer;
  if (done.again === true) {
    log(
      `${target.destination}: installed again with ${done.command}: the install changed since it was made there`,
    );
  } else if (done.ran) log(`${target.destination}: installed with ${done.command}`);
  return done;
}

/** D13.1: a failing script refuses the remote; its output goes to the daemon's log either way. */
async function setupTree(
  on: HostRequests,
  path: string,
  target: SshTarget,
  setupMs: number,
  log: (text: string) => void,
): Promise<void> {
  const done = (await on.request("setup", [path], setupMs)) as SetupAnswer;
  const output = done.output.trimEnd();
  if (done.ran || done.failed !== undefined) {
    const how = done.failed ?? "exit code 0";
    log(
      `${target.destination}: remote.setup ${path} ran (${how})${output === "" ? "" : `:\n${output}`}`,
    );
  }
  if (done.failed !== undefined)
    throw new RemoteRefusal(setupRefusal(path, target.destination, done));
}

/**
 * Row 011-493: `invalidate of 2 paths (add test/a.test.ts, change src/b.ts), 1 file written
 * (0.0 MiB)`; past 10 paths, the first 10 and how many more.
 */
export function invalidateLine(
  paths: readonly InvalidatedPath[],
  writes: readonly { readonly files: readonly { readonly size: number }[] }[],
): string {
  const shown = paths.slice(0, 10).map((p) => `${p.kind} ${p.path}`);
  if (paths.length > 10) shown.push(`${paths.length - 10} more`);
  const files = writes.reduce((sum, write) => sum + write.files.length, 0);
  const bytes = writes.reduce(
    (sum, write) => sum + write.files.reduce((n, file) => n + file.size, 0),
    0,
  );
  const s = (n: number) => (n === 1 ? "" : "s");
  return `invalidate of ${paths.length} path${s(paths.length)} (${shown.join(", ")}), ${files} file${s(files)} written (${mib(bytes)})`;
}

/** `bytes` in MiB, one decimal. */
function mib(bytes: number): string {
  return `${(bytes / 1_048_576).toFixed(1)} MiB`;
}

/**
 * `adapter` whose runs' reports carry their logs: written into the run's
 * own `logDir`. D9: with `coverageFormat`, each run asks for its records.
 */
function withLogs(adapter: RunnerAdapter, coverageFormat?: ObjectFormat): RunnerAdapter {
  const run = adapter.run.bind(adapter);
  const asked: RemoteRunOptions = coverageFormat === undefined ? {} : { coverageFormat };
  adapter.run = async (testFiles, options) => {
    const report = (await run(testFiles, { ...options, ...asked })) as RunReport & RemoteRunReply;
    const { logs, ...rest } = report;
    // `refused`, `proof` and `coverage` stay: the lane reads them (spec 021 D11, 026 D9).
    for (const log of logs ?? []) {
      if (!insideRoot(log.name)) continue;
      const at = join(options.logDir, log.name);
      await mkdir(dirname(at), { recursive: true }).catch(() => {});
      await writeFile(at, Buffer.from(log.data, "base64")).catch(() => {});
    }
    return rest;
  };
  return adapter;
}
