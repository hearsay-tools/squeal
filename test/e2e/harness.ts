import { execFileSync } from "node:child_process";
import {
  cpSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  realpathSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { dirname, join } from "node:path";
import { afterAll, afterEach, beforeAll, type TestContext } from "vitest";
import { requestDaemon } from "../../src/core/daemon/client.js";
import { socketPathFor } from "../../src/core/daemon/paths.js";
import { worktreeIdFor } from "../../src/core/fs/git-layout.js";
import type { PingResponse } from "../../src/core/types/daemon.js";
import type { StatusSnapshot } from "../../src/core/types/status.js";
import { REPO_ROOT } from "../../src/harness/build.js";
import { type BundleRun, runNode } from "../harness/bundle-helpers.js";
import { RUN_MISSING, runMissingConfig } from "../helpers/baseline.js";
import type { PythonVersion } from "../helpers/pytest-env.js";
import { removeScratch } from "../helpers/scratch.js";
import { squealArgv } from "../helpers/squeal-bin.js";
import { quietPoint } from "./agree.js";
import {
  type AntigravityHook,
  antigravityEnvironment,
  runAntigravity,
} from "./antigravity-plugin.js";
import { FixtureCli } from "./fixture-cli.js";
import { fixtureInstall, type Install, type InstallKind, uvSync } from "./install.js";
import {
  codexEnvironment,
  copyPlugin,
  type HookName,
  type Plugin,
  selectCodexRuntime,
} from "./plugins.js";
import { DEMO, MATH, RATES, SLOW, SOURCE_PATH, type Source, STRINGS } from "./sources.js";
import { metric, type RunRow, readRuns, registeredSessions, until } from "./support.js";

/*
 * Spec 001 Testing, end to end, and review wave 3 "Inputs for wave 4": the
 * plugin as a marketplace install copies it (the tracked files of
 * `plugins/<name>` under /tmp, no `node_modules` above it), a fixture
 * repository with its own Vitest, hook bundles driven by recorded hook JSON,
 * daemons spawned by those bundles from the shipped CLI, and no `SQUEAL_CLI`
 * anywhere: the hooks get PATH, HOME and private XDG runtime, config and
 * state directories only (review 0.1.658 B5).
 * The worktree's tracked files are what runs, not HEAD's (002-24): Squeal
 * keys these files by worktree content, so a result always belongs to what
 * ran; untracked files still do not ship, as a marketplace install would not
 * have them. Build before trusting a local result. Spec 002 runs every scenario for the Codex plugin too, each
 * hook as its harness runs it (`plugins.ts`), on this worktree's Codex
 * runtime, not the plugin's frozen seed (row 019-31, `codexSeed`). Spec 024
 * runs them for Antigravity too, its daemons from the version copies in its
 * `PLUGIN_DATA`, which cleanup stops and kills as well (`FixtureCli`, `kept`).
 */

const FIXTURE = join(REPO_ROOT, "test/fixtures/e2e");
const SMALL = join(REPO_ROOT, "test/fixtures/pytest/small");
const TMPFS = "/dev/shm";
/** Spec 001 D9: every hook has `timeout: 2`. */
export const HOOK_BUDGET_MS = 2_000;
const DAEMON_WAIT_MS = 45_000;
/** The integration test's budget (`test/integration/node-test.test.ts`): node:test runs a process per file. */
const SETTLE_WAIT_MS = 120_000;

/** The recorded hook JSON's session is the default consumer; this is a second one. */
export const OTHER_SESSION = "0d7c5b1e-3f0a-4b8e-9a51-2c6e8f4d7a90";

export interface Hooked extends BundleRun {
  /**
   * additionalContext, permissionDecisionReason, a block, deny or continue reason, or
   * Antigravity's injected system message; `null` when the hook printed nothing.
   */
  readonly text: string | null;
  readonly json: HookJson | null;
}

interface HookJson {
  /** Claude Code's and Codex's Stop `block`; Antigravity's PreToolUse `deny` and Stop `continue`. */
  readonly decision?: string;
  readonly reason?: string;
  /** Antigravity's SessionStart and PreInvocation text (spec 024 D3). */
  readonly injectSteps?: readonly {
    readonly systemMessage?: { readonly systemMessage?: string };
  }[];
  readonly hookSpecificOutput?: {
    readonly additionalContext?: string;
    readonly permissionDecision?: string;
    readonly permissionDecisionReason?: string;
  };
}

export interface FixtureOptions {
  /** Written as `squeal.config.json`: an object as JSON, a string verbatim. Default `{}`. */
  readonly policy?: object | string;
  /** Adds `test/slow.test.ts`, which takes `SLOW_MS` per run. */
  readonly slow?: boolean;
  /** A directory under `test/fixtures/e2e` copied over the repository, after the others. */
  readonly overlay?: string;
  /** Files written by `writeAt` before the first commit, by repository path, such as a built artifact. */
  readonly files?: Readonly<Record<string, string>>;
  /**
   * Edits `squeal.config.json` before the first commit, after `policy` or
   * `squeal init` wrote it: a node:test fixture marks a project slow this way.
   */
  readonly amendPolicy?: (policy: Record<string, unknown>) => object;
  /**
   * Leaves `squeal.config.json`'s `baseline` as `policy`, `squeal init` or
   * `squeal setup` wrote it, so the start is the shipped default's,
   * `lookup-only` (row 011-159). Without it these scenarios wait for the
   * start to run every file: a `policy` with no `baseline` key gets
   * `runMissingConfig`'s, and `RUN_MISSING` replaces the shipped `baseline`
   * that `squeal init` writes with every default key (`squeal setup` through it).
   */
  readonly shippedBaseline?: boolean;
  /**
   * Builds the fixture, its store included, on tmpfs (`/dev/shm`) when the
   * host has one, else under /tmp as always. For a test that times hooks
   * against `HOOK_BUDGET_MS` (task 001-331): every write a hook makes pays
   * an fsync, and on a disk the host shares that sync waits for its journal
   * commit, measured at 350 ms per hook and up to 3.5 s on one, while the
   * rest of the hook stayed under 600 ms.
   */
  readonly tmpfs?: boolean;
  /** The Python a `pytest` suite's fixture syncs its environments on; default 3.13. */
  readonly python?: PythonVersion;
  /**
   * Codex: leaves the plugin's data folder without a runtime, so the
   * adapter bootstraps and runs the plugin's frozen seed, as on a fresh
   * install (spec 002 D8). Without it the fixture installs and selects this
   * worktree's `plugins/codex-runtime`, so the hooks, the CLI and the daemon
   * are the release under test (row 019-31). Only a test of the seed sets it.
   */
  readonly codexSeed?: boolean;
}

interface BuildOptions extends FixtureOptions {
  /**
   * The install is the node:test workspace's, and the fixture adds
   * `test/fixtures/e2e/node-test`, shaped like `test/fixtures/node-test/reference`;
   * `squeal.config.json` is then written by the shipped CLI's `squeal init`
   * from its scripts, and `policy` is unused.
   */
  readonly nodeTest?: boolean;
  /**
   * Spec 007: the fixture adds `test/fixtures/pytest/small` as `python/small`
   * and `test/fixtures/e2e/pytest`, syncs both projects on `python` and has
   * the shipped CLI's `squeal setup` write `squeal.config.json`, seeding them;
   * `policy` is unused.
   */
  readonly pytest?: boolean;
}

const git = (cwd: string, args: readonly string[]) =>
  execFileSync("git", args, { cwd, stdio: "pipe", encoding: "utf8" });

/** One fixture: a plugin copy, a repository, its worktrees and their daemons. */
export class E2E {
  readonly plugin: string;
  readonly main: string;
  readonly cliIdentity: FixtureCli;
  readonly #env: Readonly<Record<string, string>>;
  #edits = 0;
  /** Linked worktrees `addWorktree` made, stopped at cleanup. */
  readonly #worktrees: string[] = [];
  /** Set by `keep`: cleanup stops the daemons but leaves `base` for a failure's evidence. */
  #kept = false;
  /** The Python of a pytest fixture's environments. */
  #python: PythonVersion = "3.13";

  private constructor(
    readonly kind: Plugin,
    readonly base: string,
    readonly runtime: string,
    readonly install: string,
  ) {
    this.plugin = join(base, "plugin");
    this.main = join(base, "repo");
    this.#env = {
      XDG_RUNTIME_DIR: runtime,
      // Review 0.1.658 B5: the fixture's daemons never read the user's remote config or registry.
      XDG_CONFIG_HOME: join(base, "user", "config"),
      XDG_STATE_HOME: join(base, "user", "state"),
      ...(kind.name === "codex" ? codexEnvironment(this.plugin) : {}),
      ...(kind.name === "antigravity" ? antigravityEnvironment(this.plugin) : {}),
    };
    // Antigravity's daemons run from the version copy a hook keeps in PLUGIN_DATA (024 D1).
    const layout = kind.name === "antigravity" ? "kept" : "runtime";
    this.cliIdentity = new FixtureCli(this.plugin, this.#env.PLUGIN_DATA, layout);
  }

  static create(kind: Plugin, install: string, options: BuildOptions = {}): E2E {
    // Under /tmp: the OS temp dir can sit inside a checkout that has node_modules.
    const under = options.tmpfs === true && existsSync(TMPFS) ? TMPFS : "/tmp";
    const base = realpathSync(mkdtempSync(join(under, "squeal-e2e-")));
    const e2e = new E2E(kind, base, realpathSync(mkdtempSync("/tmp/sq-")), install);
    try {
      e2e.#build(options);
    } catch (error) {
      rmSync(base, { recursive: true, force: true });
      rmSync(e2e.runtime, { recursive: true, force: true });
      throw error;
    }
    return e2e;
  }

  /** The plugin copy; Codex's with this worktree's runtime selected, unless `seed` (row 019-31). */
  #copyPlugin(seed: boolean): void {
    copyPlugin(this.kind.name, this.plugin);
    if (this.kind.name !== "codex" || seed) return;
    selectCodexRuntime(this.plugin, (dest) => copyPlugin("codex-runtime", dest));
  }

  #build(options: BuildOptions): void {
    this.#copyPlugin(options.codexSeed === true);
    this.#python = options.python ?? this.#python;
    const repo = this.main;
    this.#layFiles(repo, options);
    this.#copyInstall(repo, true);
    git(repo, ["init", "-q", "-b", "main"]);
    this.#writePolicy(repo, options);
    git(repo, ["add", "-A"]);
    git(repo, ["-c", "user.email=t@t", "-c", "user.name=t", "commit", "-qm", "fixture"]);
  }

  /** The repository's files before its install: the project, the parts `options` adds, its sources. */
  #layFiles(repo: string, options: BuildOptions): void {
    const nodeTest = options.nodeTest === true;
    const pytest = options.pytest === true;
    cpSync(join(FIXTURE, "project"), repo, { recursive: true });
    execFileSync("mv", [join(repo, "_gitignore"), join(repo, ".gitignore")]);
    if (options.slow === true) cpSync(join(FIXTURE, "slow"), repo, { recursive: true });
    if (nodeTest) cpSync(join(FIXTURE, "node-test"), repo, { recursive: true });
    if (pytest) {
      cpSync(SMALL, join(repo, "python/small"), { recursive: true });
      // Its README describes the fixture; setup would read it as the repository's own.
      const readme = join(FIXTURE, "pytest/README.md");
      cpSync(join(FIXTURE, "pytest"), repo, { recursive: true, filter: (src) => src !== readme });
    }
    if (options.overlay !== undefined) {
      cpSync(join(FIXTURE, options.overlay), repo, { recursive: true });
    }
    this.write(repo, "math", MATH());
    this.write(repo, "strings", STRINGS());
    if (options.slow === true) this.write(repo, "slow", SLOW());
    if (nodeTest) this.write(repo, "demo", DEMO());
    if (pytest) this.write(repo, "rates", RATES());
    for (const [path, body] of Object.entries(options.files ?? {})) this.writeAt(repo, path, body);
  }

  /**
   * `squeal.config.json`: the shipped CLI's `squeal init` or `squeal setup`
   * writes it for a node:test or pytest fixture, else `policy` is; then the
   * baseline unless `shippedBaseline`, and `amendPolicy`.
   */
  #writePolicy(repo: string, options: BuildOptions): void {
    const nodeTest = options.nodeTest === true;
    const pytest = options.pytest === true;
    if (nodeTest) {
      // Spec 003 D1: the configuration a user gets, seeded from the packages' scripts.
      this.#runCli(repo, this.kind.init, process.env.HOME ?? "");
    } else if (pytest) {
      // Spec 007 D1: the projects a user gets from setup, seeded from the tracked files.
      this.syncPython(repo);
      git(repo, ["add", "-A"]);
      const args = ["setup", "--yes", "--harness", this.kind.name, "--no-trust", "--no-warmup"];
      // A HOME of its own: setup reads the harnesses' user config and may start `codex`.
      this.#runCli(repo, args, this.#home);
    }
    const file = join(repo, "squeal.config.json");
    const amend = (edit: (policy: Record<string, unknown>) => object) => {
      const policy = JSON.parse(readFileSync(file, "utf8")) as Record<string, unknown>;
      writeFileSync(file, `${JSON.stringify(edit(policy), null, 2)}\n`);
    };
    const runMissing = options.shippedBaseline !== true;
    if (!nodeTest && !pytest) {
      const policy = options.policy ?? {};
      const text = typeof policy === "string" ? policy : `${JSON.stringify(policy, null, 2)}\n`;
      writeFileSync(file, runMissing ? runMissingConfig(text) : text);
    } else if (runMissing) {
      amend((policy) => ({ ...policy, ...RUN_MISSING }));
    }
    if (options.amendPolicy !== undefined) amend(options.amendPolicy);
  }

  /** The shipped CLI with `args` in `repo`, synchronously, with the fixture's env and HOME `home`. */
  #runCli(repo: string, args: readonly string[], home: string): void {
    const [command, ...prefix] = squealArgv(this.#cliPath, [
      "--disable-warning=ExperimentalWarning",
    ]);
    execFileSync(command, [...prefix, ...args], {
      cwd: repo,
      stdio: "pipe",
      env: { PATH: process.env.PATH ?? "", HOME: home, ...this.#env },
    });
  }

  get #cliPath(): string {
    return this.cliIdentity.path;
  }

  /** An empty HOME for the CLI where it reads user config, as on a fresh machine. */
  get #home(): string {
    const home = join(this.base, "home");
    mkdirSync(home, { recursive: true });
    return home;
  }

  /** `uv sync` of the pytest fixture's projects in `root`, as a user syncs a worktree (spec 007 D2). */
  syncPython(root: string): void {
    uvSync(root, this.#python);
  }

  /** package.json, its lockfile and node_modules from the cached install, as `npm install` leaves them. */
  #copyInstall(root: string, manifests: boolean): void {
    if (manifests) {
      for (const file of ["package.json", "package-lock.json"]) {
        cpSync(join(this.install, file), join(root, file));
      }
    }
    execFileSync("cp", ["-a", join(this.install, "node_modules"), join(root, "node_modules")]);
  }

  /** `git worktree add`, then the same install the main worktree has, as a user would run it. */
  addWorktree(name = "wt2"): string {
    const root = join(this.base, name);
    git(this.main, ["worktree", "add", "-q", "-b", name, root]);
    this.#worktrees.push(root);
    this.#copyInstall(root, false);
    return realpathSync(root);
  }

  /** Writes the source `file` with a fresh counter comment, so its content is new to the store. */
  write(root: string, file: Source, body: string): void {
    this.writeAt(root, SOURCE_PATH[file], body);
  }

  /** Writes `body` at the repository path `path` with a fresh counter comment, as `write` does. */
  writeAt(root: string, path: string, body: string): void {
    const at = join(root, path);
    mkdirSync(dirname(at), { recursive: true });
    const comment = path.endsWith(".py") ? "#" : "//";
    writeFileSync(at, `${comment} edit ${this.#edits++}\n${body}`);
  }

  /**
   * Runs a hook the way the plugin's harness does, fed the recorded input with `cwd` set to
   * `root`; `env` is added to the fixture's for this hook and a daemon it spawns.
   */
  async hook(
    name: HookName,
    root: string,
    overrides: object = {},
    env: Readonly<Record<string, string>> = {},
  ): Promise<Hooked> {
    const run = await this.kind.run(this.plugin, name, root, overrides, { ...this.#env, ...env });
    return this.#hooked(name, run);
  }

  /**
   * `hook` for the events only Antigravity has (`AntigravityHook`): the
   * user turn's first PreInvocation and the waiting Stop entry (spec 024 D3).
   */
  async antigravityHook(
    name: AntigravityHook,
    root: string,
    overrides: object = {},
    env: Readonly<Record<string, string>> = {},
  ): Promise<Hooked> {
    if (this.kind.name !== "antigravity") throw new Error(`${name} is Antigravity's only`);
    const run = await runAntigravity(this.plugin, name, root, overrides, { ...this.#env, ...env });
    return this.#hooked(name, run);
  }

  #hooked(name: string, run: BundleRun): Hooked {
    const json = run.stdout === "" ? null : (JSON.parse(run.stdout) as HookJson);
    const out = json?.hookSpecificOutput;
    const text =
      out?.additionalContext ??
      out?.permissionDecisionReason ??
      json?.injectSteps?.[0]?.systemMessage?.systemMessage ??
      json?.reason ??
      null;
    metric({
      plugin: this.kind.name,
      hook: name,
      ms: Math.round(run.ms),
      delivered: text !== null,
    });
    return { ...run, json, text };
  }

  /** The fixture's hook environment: XDG_RUNTIME_DIR, and the plugin's data folder and HOME. */
  get env(): Readonly<Record<string, string>> {
    return this.#env;
  }

  /** The shipped CLI, as `bin/squeal` runs it. */
  cli(
    root: string,
    args: readonly string[],
    env: Readonly<Record<string, string>> = {},
  ): Promise<BundleRun> {
    return runNode(
      ["--disable-warning=ExperimentalWarning", this.#cliPath, ...args],
      "",
      { ...this.#env, ...env },
      root,
    );
  }

  /** `squeal status --json` from the shipped CLI; throws when status is unavailable. */
  async status(root: string): Promise<StatusSnapshot> {
    const run = await this.cli(root, ["status", "--json"]);
    const status = JSON.parse(run.stdout) as StatusSnapshot | { available: false; message: string };
    if (!status.available) throw new Error(`status unavailable: ${status.message}`);
    return status;
  }

  async ping(root: string): Promise<PingResponse | null> {
    const socket = socketPathFor(worktreeIdFor(root), this.#env);
    const response = await requestDaemon(socket, { type: "ping" }, 1_000).catch(() => null);
    return response?.ok === true && response.type === "ping" ? response : null;
  }

  /**
   * Asks `root`'s daemon for a reconciliation pass now, as `squeal status --wait` does, so a
   * change no watched file shows (a new `.venv`) is found without the 30 s interval's pass
   * (row 010-39). The answer follows the pass; the work it queues is `settle`'s to wait for.
   */
  async reconcile(root: string): Promise<void> {
    const socket = socketPathFor(worktreeIdFor(root), this.#env);
    const response = await requestDaemon(socket, { type: "sync" }, 30_000);
    if (response.ok !== true || response.type !== "sync") {
      throw new Error(`the sync request failed: ${JSON.stringify(response)}`);
    }
  }

  /** Waits for a daemon in `phase: ready`; with `not`, for one with another pid. */
  daemonReady(root: string, not?: number): Promise<PingResponse> {
    return until(`a ready daemon in ${root}`, DAEMON_WAIT_MS, async () => {
      const ping = await this.ping(root);
      return ping?.phase === "ready" && ping.pid !== not ? ping : null;
    });
  }

  /**
   * Waits until status has nothing pending (`quietPoint`: no check and no test file with an
   * open run, review 0.1.537 S1), a daemon validating, a revision
   * after `after` (when given) and `accept` holds. The runner part of a
   * revision counts as pending (001 D2): a node:test observed-only path
   * re-keys its test file only in the refinement, as the integration test
   * found under load.
   */
  settle(
    root: string,
    what: string,
    accept: (s: StatusSnapshot) => boolean = () => true,
    after = -1,
  ): Promise<StatusSnapshot> {
    return this.#settle(root, what, accept, after, false);
  }

  /**
   * `settle` for the fast tier alone (spec 004 D2): slow files may stay
   * pending, as they do while a consumer is in a turn.
   */
  settleFast(
    root: string,
    what: string,
    accept: (s: StatusSnapshot) => boolean = () => true,
    after = -1,
  ): Promise<StatusSnapshot> {
    return this.#settle(root, what, accept, after, true);
  }

  #settle(
    root: string,
    what: string,
    accept: (s: StatusSnapshot) => boolean,
    after: number,
    fastOnly: boolean,
  ): Promise<StatusSnapshot> {
    return until(what, SETTLE_WAIT_MS, async () => {
      const s = await this.status(root);
      return s.revision > after && quietPoint(s, fastOnly) && accept(s) ? s : null;
    });
  }

  /** Writes the source `file` and waits for the revision it makes to settle. */
  async edit(
    root: string,
    file: Source,
    body: string,
    accept?: (s: StatusSnapshot) => boolean,
  ): Promise<StatusSnapshot> {
    const before = (await this.status(root)).revision;
    const started = performance.now();
    this.write(root, file, body);
    const what = `the edit of ${SOURCE_PATH[file]} to settle`;
    const settled = await this.settle(root, what, accept, before);
    metric({ plugin: this.kind.name, settle: file, ms: Math.round(performance.now() - started) });
    return settled;
  }

  /** Runs of one worktree, oldest first, read straight from the shared store. */
  runs(root: string): RunRow[] {
    return readRuns(join(this.main, ".git/squeal/store.sqlite"), worktreeIdFor(root));
  }

  /** Leaves this fixture's directory in place at cleanup (task 001-337); returns it. */
  keep(): string {
    this.#kept = true;
    return this.base;
  }

  /**
   * Ends every session still registered with the plugin's SessionEnd, as its
   * harness would, so no daemon keeps a consumer (Antigravity has none, spec
   * 024 D2: its call is a no-op); then `squeal stop` in every
   * worktree, SIGKILL for any daemon of this plugin copy still alive, and the
   * fixture removed whatever failed before (lessons, defect 24: a fixture
   * daemon outlived its suite by 10 hours). Daemons a hook spawned meanwhile
   * are killed after the removal, and one that escapes exits on its root.
   */
  async cleanup(): Promise<void> {
    try {
      const sessions = registeredSessions(join(this.main, ".git/squeal/store.sqlite"));
      for (const session_id of sessions) {
        await this.hook("session-end", this.main, { session_id }).catch(() => null);
      }
      const roots = [this.main, ...this.#worktrees].filter((r) => existsSync(r));
      await Promise.all(roots.map((root) => this.cli(root, ["stop"]).catch(() => null)));
      this.#killDaemons();
    } finally {
      // Each once what still writes there has ended (row 011-431).
      if (!this.#kept) removeScratch(this.base);
      removeScratch(this.runtime);
      this.#killDaemons();
    }
  }

  #killDaemons(): void {
    for (const pid of this.cliIdentity.pids("daemon")) {
      try {
        process.kill(pid, "SIGKILL");
      } catch {
        // Gone between the listing and the kill.
      }
    }
  }
}

/**
 * Registers the suite's install and cleanup; returns a fixture factory that
 * skips the test, with the reason, when the install cannot be made (fails it
 * on CI). Every
 * fixture of a `node-test` suite is the node:test workspace, of a `pytest`
 * suite the pytest projects beside Vitest (`BuildOptions`).
 */
export function e2eSuite(
  kind: InstallKind = "vitest",
): (ctx: TestContext, plugin: Plugin, options?: FixtureOptions) => E2E {
  let install: Install = { ok: false, reason: "the install did not run" };
  const fixtures: E2E[] = [];
  beforeAll(async () => {
    install = await fixtureInstall(kind);
  }, 400_000);
  const clis: FixtureCli[] = [];
  afterEach(async () => {
    const done = fixtures.splice(0);
    clis.push(...done.map((f) => f.cliIdentity));
    await Promise.all(done.map((f) => f.cleanup()));
  }, 120_000);
  // Lessons, defect 24: the suite leaves no daemon of its fixtures running.
  afterAll(async () => {
    await until("no fixture daemon left", 10_000, async () =>
      clis.every((cli) => cli.pids("daemon").length === 0) ? true : null,
    );
  }, 20_000);
  return (ctx, plugin, options = {}) => {
    const ready = install;
    // On CI a failed install fails the test, so a broken npm cannot hide the suite.
    if (!ready.ok && process.env.CI) throw new Error(`end to end install failed: ${ready.reason}`);
    if (!ready.ok) return ctx.skip(`end to end skipped: ${ready.reason}`);
    const fixture = E2E.create(plugin, ready.dir, {
      ...options,
      nodeTest: kind === "node-test",
      pytest: kind === "pytest",
    });
    fixtures.push(fixture);
    return fixture;
  };
}
