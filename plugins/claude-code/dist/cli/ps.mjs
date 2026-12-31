#!/usr/bin/env node
import { createRequire as __squealCreateRequire } from "node:module";
const require = __squealCreateRequire(import.meta.url);

// src/harness/claude-code/cli/native.ts
import { lstatSync as nativeStat } from "node:fs";
import { flushCompileCache } from "node:module";
import { join as nativePath } from "node:path";
import { fileURLToPath as nativeLauncher } from "node:url";

// src/core/env/compile-cache.ts
var COMPILE_CACHE = "NODE_COMPILE_CACHE";
var OWN_COMPILE_CACHE = "SQUEAL_OWN_COMPILE_CACHE";
function hasOwnCompileCache(env) {
  return env[OWN_COMPILE_CACHE] === "1";
}
function withoutOwnCompileCache(env) {
  if (!hasOwnCompileCache(env)) return env;
  const { [COMPILE_CACHE]: _cache, [OWN_COMPILE_CACHE]: _own, ...rest2 } = env;
  return rest2;
}

// src/harness/claude-code/cli/native.ts
function handOffNativeCli() {
  const env = process.env;
  const data = env.XDG_DATA_HOME || nativePath(env.HOME || "/", ".local/share");
  const native = env.SQUEAL_NATIVE_HOME || nativePath(data, "squeal/native");
  if (["current", "previous.json", "pending.json"].some(
    (name2) => nativeStat(nativePath(native, name2), { throwIfNoEntry: false })
  )) {
    const launcher = nativeLauncher(new URL("../../bin/squeal-launcher", import.meta.url));
    if (!process.execve) throw new Error("Cannot start native Squeal. Rerun install.sh --native.");
    flushCompileCache();
    process.execve(
      "/bin/sh",
      ["sh", launcher, ...process.argv.slice(2)],
      withoutOwnCompileCache(env)
    );
  }
}
handOffNativeCli();

// src/cli/ps.ts
import { homedir as homedir5 } from "node:os";
import { isAbsolute as isAbsolute12, resolve as resolve5 } from "node:path";
import { setTimeout as sleep2 } from "node:timers/promises";

// src/core/daemon/paths.ts
import { dirname, isAbsolute, join } from "node:path";
var SOCKET_NAME = /^squeal-([0-9a-f]{16})\.sock$/;
function socketWorktreeId(name2) {
  return SOCKET_NAME.exec(name2)?.[1] ?? null;
}
function userTmpDir(uid = currentUid()) {
  return join("/tmp", `squeal-${uid}`);
}
function currentUid() {
  return process.getuid?.() ?? 0;
}

// src/core/daemon/user-config.ts
import { availableParallelism, homedir } from "node:os";
import { dirname as dirname4, isAbsolute as isAbsolute3, join as join5, resolve as resolve2 } from "node:path";

// src/core/capacity/background.ts
var DEFAULT_BACKGROUND_SHARE = 0.75;
function isBackgroundShare(value) {
  return typeof value === "number" && Number.isFinite(value) && value >= 0 && value <= 1;
}
function backgroundCeiling(share2, cpus3) {
  return Math.round(share2 * cpus3 * 100) / 100;
}

// src/core/fs/git-layout.ts
import { createHash } from "node:crypto";
import { existsSync, lstatSync, readFileSync, realpathSync } from "node:fs";
import { dirname as dirname2, isAbsolute as isAbsolute2, join as join2, resolve } from "node:path";

// src/core/fs/errors.ts
function isMissing(error) {
  const code = error?.code;
  return code === "ENOENT" || code === "ENOTDIR" || code === "EISDIR";
}

// src/core/fs/git-layout.ts
var GITDIR_LINE = /^gitdir:\s*(.+?)\s*$/m;
function findWorktreeRoot(path) {
  let dir = resolve(path);
  if (existsSync(dir)) dir = realpathSync(dir);
  for (; ; ) {
    if (existsSync(join2(dir, ".git"))) return dir;
    const parent2 = dirname2(dir);
    if (parent2 === dir) return null;
    dir = parent2;
  }
}
function worktreeIdFor(root) {
  return worktreeIdOfRealPath(realpathSync(root));
}
function worktreeIdOfRealPath(realPath) {
  return createHash("sha256").update(realPath).digest("hex").slice(0, 16);
}
function linkedWorktreeDir(root) {
  const entry = dotGit(root);
  return entry?.isFile ? entry.gitDir : null;
}
function resolveCommonDir(root) {
  const entry = dotGit(root);
  if (entry === null) return null;
  if (!entry.isFile) return realpathSync(entry.gitDir);
  const { gitDir } = entry;
  if (lstatOrNull(gitDir) === null) return null;
  const commondirFile = join2(gitDir, "commondir");
  if (lstatOrNull(commondirFile) === null) return realpathSync(gitDir);
  const commondir = readFileSync(commondirFile, "utf8").trim();
  const common = isAbsolute2(commondir) ? commondir : resolve(gitDir, commondir);
  return lstatOrNull(common) === null ? null : realpathSync(common);
}
function lstatOrNull(path) {
  try {
    return lstatSync(path);
  } catch (error) {
    if (isMissing(error)) return null;
    throw error;
  }
}
function dotGit(root) {
  const path = join2(root, ".git");
  const stat2 = lstatOrNull(path);
  if (stat2 === null) return null;
  if (stat2.isDirectory()) return { gitDir: path, isFile: false };
  if (!stat2.isFile()) return null;
  const match = GITDIR_LINE.exec(readFileSync(path, "utf8"));
  return match?.[1] ? { gitDir: resolve(root, match[1]), isFile: true } : null;
}

// src/core/fs/json.ts
function isRecord(value) {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

// src/core/slow/slot-files.ts
import { basename as basename2, join as join4 } from "node:path";

// src/core/store/paths.ts
import { basename, dirname as dirname3, join as join3 } from "node:path";
function storePaths(commonDir) {
  const dir = join3(commonDir, "squeal");
  return {
    dir,
    database: join3(dir, "store.sqlite"),
    runsDir: join3(dir, "runs"),
    locksDir: join3(dir, "locks")
  };
}
function lockFileFor(commonDir, worktreeId) {
  return join3(storePaths(commonDir).locksDir, `${worktreeId}.sqlite`);
}
var LOCK_NAME = /^([0-9a-f]{16})\.sqlite$/;
function lockFileWorktreeId(name2) {
  return LOCK_NAME.exec(name2)?.[1] ?? null;
}
function lockFileParts(path) {
  const worktreeId = lockFileWorktreeId(basename(path));
  if (worktreeId === null) return null;
  const commonDir = dirname3(dirname3(dirname3(path)));
  return lockFileFor(commonDir, worktreeId) === path ? { commonDir, worktreeId } : null;
}

// src/core/slow/slot-files.ts
var REPOSITORY_DIR = /^repo\.[0-9a-f]{16}$/;
function isRepositorySlotDir(dir) {
  return REPOSITORY_DIR.test(basename2(dir));
}
var SLOT_WAITER_FRESH_MS = 3e4;

// src/core/daemon/config-file.ts
import { readFileSync as readFileSync2 } from "node:fs";
var positiveInteger = (v) => Number.isInteger(v) && v > 0 ? null : "a positive integer";
var lastLoads = /* @__PURE__ */ new WeakMap();
function loadConfigFile(path, shape, defaults) {
  let text2;
  try {
    text2 = readFileSync2(path, "utf8");
  } catch (error) {
    if (!isMissing(error)) {
      return { value: defaults, problems: [`could not be read: ${String(error)}`], unparsed: true };
    }
    text2 = null;
  }
  let byPath3 = lastLoads.get(shape);
  const last = byPath3?.get(path);
  if (last !== void 0 && last.text === text2 && last.defaults === defaults) {
    return last.loaded;
  }
  const loaded = text2 === null ? { value: defaults, problems: [] } : parse(text2, shape, defaults);
  if (byPath3 === void 0) {
    byPath3 = /* @__PURE__ */ new Map();
    lastLoads.set(shape, byPath3);
  }
  byPath3.set(path, { text: text2, defaults, loaded });
  return loaded;
}
function parse(text2, shape, defaults) {
  let parsed3;
  try {
    parsed3 = JSON.parse(text2);
  } catch (error) {
    const problem = `not valid JSON (${error.message})`;
    return { value: defaults, problems: [problem], unparsed: true };
  }
  if (!isRecord(parsed3)) {
    const got = Array.isArray(parsed3) ? "an array" : JSON.stringify(parsed3);
    return { value: defaults, problems: [`must be a JSON object, got ${got}`], unparsed: true };
  }
  const problems = [];
  const unknownKeys = [];
  const merged = merge(shape, defaults, parsed3, "", { problems, unknownKeys });
  return {
    value: merged,
    problems,
    ...unknownKeys.length === 0 ? {} : { unknownKeys }
  };
}
function merge(shape, defaults, given2, prefix, found2) {
  const { problems } = found2;
  const result = { ...defaults };
  for (const [key, value] of Object.entries(given2)) {
    const path = `${prefix}${key}`;
    const rule = Object.hasOwn(shape, key) ? shape[key] : void 0;
    if (rule === void 0) {
      problems.push(unknownKey(path));
      found2.unknownKeys.push(path);
    } else if (typeof rule === "function") {
      const expected = rule(value);
      if (expected === null) result[key] = value;
      else if (typeof expected === "object" && "kept" in expected) {
        result[key] = expected.kept;
        problems.push(...expected.problems);
      } else if (typeof expected === "object") problems.push(`"${path}" ${expected.problem}`);
      else problems.push(`"${path}" must be ${expected}, got ${JSON.stringify(value)}`);
    } else if (!isRecord(value)) {
      problems.push(`"${path}" must be an object, got ${JSON.stringify(value)}`);
    } else {
      const nested = defaults[key] ?? {};
      result[key] = merge(rule, nested, value, `${path}.`, found2);
    }
  }
  return result;
}
function unknownKey(path) {
  return `unknown key "${path}"`;
}

// src/core/daemon/host-idle.ts
var GIB = 2 ** 30;
var hostIdleMinutes = (v) => Number.isSafeInteger(v) && v >= 0 ? null : "a whole number of minutes >= 0";

// src/core/daemon/user-config.ts
function userConfigPath(env = process.env) {
  const xdg = env.XDG_CONFIG_HOME;
  const base = xdg !== void 0 && xdg !== "" && isAbsolute3(xdg) ? xdg : join5(env.HOME !== void 0 && env.HOME !== "" ? env.HOME : homedir(), ".config");
  return join5(base, "squeal", "config.json");
}
function defaultHostSlots(cpus3 = availableParallelism()) {
  return Math.max(1, cpus3 - 1);
}
var backgroundShare = (v) => isBackgroundShare(v) ? null : "a number from 0 to 1";

// src/core/ps/containers.ts
import { execFile } from "node:child_process";

// src/core/runner-host/container/docker.ts
var MANAGED_LABEL = "org.squeal.managed";
var FORBIDDEN = /* @__PURE__ */ new Set(["--privileged", "-v", "--volume", "--volumes-from"]);
var FORBIDDEN_COMMANDS = /* @__PURE__ */ new Set(["build", "buildx", "builder", "pull", "push", "compose"]);
function guarded(command2, options, operands) {
  const words = command2.split(" ");
  for (const option of options) {
    const flag3 = option.split("=")[0] ?? option;
    if (FORBIDDEN.has(flag3) || FORBIDDEN_COMMANDS.has(option) || /^-v./.test(option)) {
      throw new Error(`squeal never runs docker ${command2} with ${option}`);
    }
    if (flag3 === "--mount" && !option.startsWith("--mount=type=bind,")) {
      throw new Error(`squeal mounts only with --mount type=bind, not ${option}`);
    }
    if (flag3 === "--pull" && option !== "--pull=never") {
      throw new Error(`squeal never runs docker ${command2} with ${option}`);
    }
  }
  if (command2 === "run") {
    for (const needed of ["--init", "--pull=never", "--user"]) {
      if (!options.some((option) => option === needed || option.startsWith(`${needed}=`))) {
        throw new Error(`squeal never runs docker run without ${needed}`);
      }
    }
  }
  return [...words, ...options, ...operands];
}
var PS_FORMAT = [
  "{{.ID}}",
  "{{.Names}}",
  "{{.State}}",
  '{{.Label "org.squeal.worktree"}}',
  '{{.Label "org.squeal.target"}}',
  '{{.Label "org.squeal.image"}}',
  '{{.Label "org.squeal.pid"}}'
].join("	");
function psArgs(filter) {
  const labels = { [MANAGED_LABEL]: "true", ...filter.labels };
  return guarded(
    "ps",
    [
      "--all",
      "--no-trunc",
      ...Object.entries(labels).map(([key, value]) => `--filter=label=${key}=${value}`),
      ...filter.id === void 0 ? [] : [`--filter=id=${filter.id}`],
      `--format=${PS_FORMAT}`
    ],
    []
  );
}
function parsePs(text2) {
  return text2.split("\n").filter((line) => line.trim() !== "").map((line) => {
    const [id = "", name2 = "", state = "", worktree = "", target = "", image = "", pid = ""] = line.split("	");
    return { id, name: name2, state, worktree, target, image, pid };
  });
}

// src/core/types/runner-kinds.ts
var RUNNER_KINDS = {
  vitest: { key: "vitest", grouped: true, name: "Vitest", focuses: true },
  "node-test": { key: "nodeTest", grouped: true, name: "node:test", focuses: false },
  pytest: { key: "pytest", grouped: true, name: "pytest", focuses: true },
  jest: { key: "jest", grouped: false, name: "Jest", focuses: false }
};
var KINDS = ["vitest", "node-test", "pytest", "jest"];
function kindOfProject(policy, project) {
  for (const kind of KINDS) {
    if (kind === "vitest") continue;
    if (policy[RUNNER_KINDS[kind].key]?.some((p) => p.name === project)) return kind;
  }
  return "vitest";
}
function listedKinds(policy) {
  const kinds = [];
  for (const kind of KINDS) {
    if (kind === "vitest") continue;
    if ((policy[RUNNER_KINDS[kind].key]?.length ?? 0) > 0) kinds.push(kind);
  }
  return kinds;
}
function projectsOf(policy, kind) {
  return policy[RUNNER_KINDS[kind].key];
}

// src/core/runner-host/container/manager.ts
function pidAlive(pid) {
  if (!Number.isInteger(pid) || pid <= 0) return false;
  try {
    process.kill(pid, 0);
    return true;
  } catch (error) {
    return error.code !== "ESRCH";
  }
}

// src/core/ps/containers.ts
var PS_MS = 3e3;
function listManagedContainers(run5 = dockerPs, alive = pidAlive) {
  return run5(psArgs({})).then((text2) => parsePs(text2).map((listing) => psContainer(listing, alive))).catch(() => []);
}
function psContainer(listing, alive) {
  const pid = /^\d+$/.test(listing.pid) ? Number(listing.pid) : null;
  return {
    id: listing.id.slice(0, 12),
    name: listing.name,
    state: listing.state,
    worktree: listing.worktree,
    target: listing.target,
    image: listing.image,
    pid,
    ownerAlive: pid !== null && pid > 0 && alive(pid)
  };
}
function containerBlock(containers) {
  if (containers.length === 0) return [];
  const lines = ["", "Squeal containers"];
  for (const c of containers) {
    const owner = c.pid === null ? "no owning daemon" : c.ownerAlive ? `daemon ${c.pid}` : `daemon ${c.pid} gone, removed at the next start`;
    lines.push(`  ${c.id}  ${c.name}  ${c.state}  target ${c.target} \xB7 ${owner}`);
  }
  return lines;
}
function dockerPs(args) {
  return new Promise((resolve6, reject) => {
    execFile(
      "docker",
      args,
      { timeout: PS_MS, encoding: "utf8" },
      (error, stdout) => error === null ? resolve6(stdout) : reject(error)
    );
  });
}

// src/core/ps/darwin.ts
import { availableParallelism as availableParallelism2, cpus, loadavg, totalmem, uptime } from "node:os";
import { basename as basename3 } from "node:path";

// src/core/ps/source.ts
import { execFileSync } from "node:child_process";
function ticksToMs(ticks, clockTicks) {
  return ticks * 1e3 / clockTicks;
}
var runCommand = (command2, args) => {
  try {
    return execFileSync(command2, args, {
      encoding: "utf8",
      stdio: ["ignore", "pipe", "ignore"],
      timeout: 2e3,
      maxBuffer: 16 * 1024 * 1024
    });
  } catch {
    return null;
  }
};

// src/core/ps/darwin.ts
var CLOCK_TICKS = 100;
var PS = [
  "-u",
  "LC_ALL",
  "LC_TIME=C",
  "ps",
  "-axww",
  "-o",
  "pid=,ppid=,pgid=,uid=,nice=,time=,rss=,lstart=,command="
];
var ROW = /^\s*(\d+)\s+(\d+)\s+\d+\s+(\d+)\s+(-?\d+)\s+(\S+)\s+(\d+)\s+[A-Z][a-z]{2}\s+([A-Z][a-z]{2})\s+(\d{1,2})\s+(\d{2}):(\d{2}):(\d{2})\s+(\d{4})(?:\s+(.*))?$/;
var MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
var TIME = /^(?:(\d+)-)?(?:(\d+):)?(\d+):(\d{2})(?:\.(\d+))?$/;
function createDarwinSource(options = {}) {
  return new DarwinSource(options);
}
var DarwinSource = class {
  platform = "darwin";
  memoryKind = "rss";
  readsMarks = false;
  #run;
  #os;
  /** Read once, so a process's start ticks are the same in every read: with its pid, its identity. */
  #boot;
  #last = /* @__PURE__ */ new Map();
  constructor(options) {
    this.#run = options.run ?? runCommand;
    this.#os = options.os ?? { loadavg, totalmem, cpus, availableParallelism: availableParallelism2, uptime };
    const boot = (options.now ?? Date.now)() - this.#os.uptime() * 1e3;
    this.#boot = Number.isFinite(boot) ? Math.floor(boot / 1e3) * 1e3 : null;
  }
  clockTicks() {
    return CLOCK_TICKS;
  }
  bootTime() {
    return this.#boot;
  }
  processTable(pids3, since) {
    if (pids3?.length === 0 && since === void 0) return /* @__PURE__ */ new Map();
    this.#last = this.#read();
    const wanted = pids3 === void 0 ? null : new Set(pids3);
    const table = /* @__PURE__ */ new Map();
    for (const [pid, line] of this.#last)
      if ((wanted?.has(pid) ?? true) || since !== void 0 && !since.has(pid))
        table.set(pid, line.row);
    return table;
  }
  cmdline(pid) {
    return this.#last.get(pid)?.args ?? null;
  }
  markOf() {
    return null;
  }
  memory(pid) {
    const line = this.#last.get(pid);
    return line === void 0 ? null : { bytes: line.rssBytes, swapBytes: null };
  }
  fds() {
    return null;
  }
  locks() {
    return null;
  }
  fileKey() {
    return null;
  }
  unixListeners() {
    return null;
  }
  pidNamespace() {
    return null;
  }
  host() {
    const load = this.#os.loadavg();
    const memTotal = this.#os.totalmem();
    const used = usedMemory(this.#run("vm_stat", []));
    const swap = swapUsage(this.#run("sysctl", ["-n", "vm.swapusage"]));
    return {
      load: load.length === 3 && load.every(Number.isFinite) ? [load[0] ?? 0, load[1] ?? 0, load[2] ?? 0] : null,
      cpuPressure: null,
      memoryPressure: null,
      memTotal,
      memAvailable: used === null ? null : Math.max(0, memTotal - used),
      swapTotal: swap?.total ?? null,
      swapUsed: swap?.used ?? null,
      cpuTime: cpuTime(this.#os.cpus()),
      cpus: this.#os.availableParallelism()
    };
  }
  /**
   * Rows by pid; a line that does not parse (a header, a cut line, a `-`
   * value) is left out. A `ps` that failed throws: no table is no snapshot
   * (D1's exit 3), never a host without daemons (`reviews/wave-2.md` B4).
   */
  #read() {
    const output = this.#run("env", PS);
    if (output === null)
      throw new Error("the process table cannot be read: ps failed, is missing or timed out");
    const lines = /* @__PURE__ */ new Map();
    for (const text2 of output.split("\n")) {
      const line = this.#line(text2);
      if (line !== null) lines.set(line.row.pid, line);
    }
    return lines;
  }
  #line(text2) {
    const m = ROW.exec(text2);
    if (m === null) return null;
    const [, pid, ppid, uid, nice, time = "", rss, month = "", day, h, min, s, year, command2 = ""] = m;
    const cpuTicks = ticksOf(time);
    const start = localTime(Number(year), month, Number(day), [h, min, s].map(Number));
    if (cpuTicks === null || start === null) return null;
    const args = command2 === "" ? null : command2.split(" ");
    return {
      row: {
        pid: Number(pid),
        ppid: Number(ppid),
        comm: basename3(args?.[0] ?? ""),
        state: null,
        startTicks: Math.round((start - (this.#boot ?? 0)) * CLOCK_TICKS / 1e3),
        cpuTicks,
        // `time=` is the process's own; `-S`, which adds the children's, would hide it.
        childTicks: null,
        nice: Number(nice),
        uid: Number(uid)
      },
      args,
      rssBytes: Number(rss) * 1024
    };
  }
};
function ticksOf(time) {
  const m = TIME.exec(time);
  if (m === null) return null;
  const [, days = "0", hours = "0", minutes = "0", seconds2 = "0", fraction = "0"] = m;
  const total = ((Number(days) * 24 + Number(hours)) * 60 + Number(minutes)) * 60 + Number(seconds2);
  return total * CLOCK_TICKS + Math.round(Number(`0.${fraction}`) * CLOCK_TICKS);
}
function localTime(year, month, day, time) {
  const index = MONTHS.indexOf(month);
  const [hours = 0, minutes = 0, seconds2 = 0] = time;
  const date = new Date(year, index, day, hours, minutes, seconds2);
  return index < 0 || date.getDate() !== day || date.getMonth() !== index ? null : date.getTime();
}
function usedMemory(text2) {
  const pageSize = /page size of (\d+) bytes/.exec(text2 ?? "")?.[1];
  const pages = /* @__PURE__ */ new Map();
  for (const m of (text2 ?? "").matchAll(/^([^:\n]+):\s+(\d+)\.$/gm))
    pages.set(m[1] ?? "", Number(m[2]));
  const counts = [
    "Anonymous pages",
    "Pages purgeable",
    "Pages wired down",
    "Pages occupied by compressor"
  ].map((name2) => pages.get(name2));
  const [anonymous, purgeable, wired, compressed] = counts;
  if (pageSize === void 0 || counts.some((n) => n === void 0)) return null;
  return ((anonymous ?? 0) - (purgeable ?? 0) + (wired ?? 0) + (compressed ?? 0)) * Number(pageSize);
}
function swapUsage(text2) {
  const bytes2 = (name2) => {
    const m = new RegExp(`\\b${name2} = ([\\d.]+)([KMG])`).exec(text2 ?? "");
    if (m === null) return null;
    return Number(m[1]) * 1024 ** ("KMG".indexOf(m[2] ?? "") + 1);
  };
  const total = bytes2("total");
  const used = bytes2("used");
  return total === null || used === null ? null : { total, used };
}
function cpuTime(cpus3) {
  if (cpus3.length === 0) return null;
  let busy = 0;
  let total = 0;
  for (const { times } of cpus3) {
    busy += times.user + times.nice + times.sys + times.irq;
    total += times.user + times.nice + times.sys + times.irq + times.idle;
  }
  return { busy: busy * CLOCK_TICKS / 1e3, total: total * CLOCK_TICKS / 1e3 };
}

// src/core/ps/flags.ts
import { existsSync as existsSync5 } from "node:fs";
import { dirname as dirname9, join as join18 } from "node:path";

// src/core/daemon/codex-runtime-version.ts
import { existsSync as existsSync2 } from "node:fs";
import { join as join10 } from "node:path";

// src/harness/codex/adapter/store.ts
import { readFileSync as readFileSync5, rmSync as rmSync2 } from "node:fs";
import { join as join8 } from "node:path";

// src/harness/codex/adapter/layout.ts
import {
  linkSync,
  mkdirSync,
  readdirSync,
  readFileSync as readFileSync3,
  renameSync,
  rmSync,
  writeFileSync
} from "node:fs";
import { dirname as dirname5, join as join6 } from "node:path";
var SCHEMA = 1;
var VERSION = /^\d+\.\d+\.\d+$/;
var runtimeRoot = (data, version) => join6(data, "versions", version);
var currentFile = (data) => join6(data, "runtime", "current.json");
var sessionsDir = (data) => join6(data, "runtime", "sessions");
var isObject = (value) => typeof value === "object" && value !== null && !Array.isArray(value);
function readJson(path) {
  let text2;
  try {
    text2 = readFileSync3(path, "utf8");
  } catch (error) {
    return error.code === "ENOENT" ? void 0 : null;
  }
  try {
    return JSON.parse(text2);
  } catch {
    return null;
  }
}
function readCurrent(data) {
  const value = readJson(currentFile(data));
  if (value === void 0) return null;
  return isObject(value) && value.schema === SCHEMA && typeof value.version === "string" && VERSION.test(value.version) ? { schema: SCHEMA, version: value.version } : "invalid";
}
function readPin(path) {
  const value = readJson(path);
  if (value === void 0) return null;
  return isObject(value) && value.schema === SCHEMA && typeof value.sessionId === "string" && typeof value.version === "string" && VERSION.test(value.version) ? { schema: SCHEMA, sessionId: value.sessionId, version: value.version } : "invalid";
}
function pinnedVersions(data) {
  let names4;
  try {
    names4 = readdirSync(sessionsDir(data)).filter((n) => n.endsWith(".json"));
  } catch {
    return [];
  }
  const versions = /* @__PURE__ */ new Set();
  for (const name2 of names4) {
    const pin = readPin(join6(sessionsDir(data), name2));
    if (pin !== null && pin !== "invalid") versions.add(pin.version);
  }
  return [...versions].sort();
}

// src/harness/codex/adapter/manifest.ts
import { lstatSync as lstatSync2, readdirSync as readdirSync2, readFileSync as readFileSync4 } from "node:fs";
import { join as join7 } from "node:path";
var RUNTIME_MANIFEST = "runtime.json";
var PLUGIN_MANIFEST = ".codex-plugin/plugin.json";
var RUNTIME_ENTRY = "dist/runtime.mjs";
var RUNTIME_HOOKS = [
  "session-start",
  "user-prompt-submit",
  "pre-tool-use",
  "post-tool-use",
  "stop",
  "stop-slow",
  "subagent-start",
  "subagent-stop",
  "interrupt",
  "session-end"
];
var REQUIRED_ENTRIES = [
  PLUGIN_MANIFEST,
  RUNTIME_ENTRY,
  "dist/cli/squeal.mjs",
  ...RUNTIME_HOOKS.map((name2) => `dist/${name2}.mjs`),
  "skills/squeal/SKILL.md",
  "bin/squeal-launcher"
];
var MODES = /* @__PURE__ */ new Set([420, 493]);
var SHA256 = /^[0-9a-f]{64}$/;
var NODE_FLOOR = /^\d+\.\d+\.\d+$/;
var LAUNCHER = "bin/squeal-launcher";
var RuntimeError = class extends Error {
  constructor(kind, message2) {
    super(message2);
    this.kind = kind;
    this.name = "RuntimeError";
  }
  kind;
};
var invalid = (root, detail) => new RuntimeError("invalid-runtime", `${root} is no valid Squeal runtime: ${detail}`);
var isObject2 = (value) => typeof value === "object" && value !== null && !Array.isArray(value);
function meetsFloor(node2, floor) {
  const have = node2.split(".").map(Number);
  const need = floor.split(".").map(Number);
  for (let i = 0; i < 3; i++) {
    const a = have[i] ?? 0;
    const b = need[i] ?? 0;
    if (a !== b) return a > b;
  }
  return true;
}
function isInventoryPath(path) {
  if (path === RUNTIME_MANIFEST || path.includes("\\") || path.startsWith("/")) return false;
  return path.split("/").every((s) => s !== "" && s !== "." && s !== "..");
}
function parseManifest(root, text2) {
  let value;
  try {
    value = JSON.parse(text2);
  } catch {
    throw invalid(root, `${RUNTIME_MANIFEST} is not JSON`);
  }
  if (!isObject2(value) || value.schema !== SCHEMA) {
    throw invalid(root, `${RUNTIME_MANIFEST} has no supported schema`);
  }
  const { version, nodeFloor, files } = value;
  if (typeof version !== "string" || !VERSION.test(version)) {
    throw invalid(root, `${RUNTIME_MANIFEST} names no plain version`);
  }
  if (typeof nodeFloor !== "string" || !NODE_FLOOR.test(nodeFloor)) {
    throw invalid(root, `${RUNTIME_MANIFEST} names no supported Node floor`);
  }
  const inventory = parseInventory(root, files);
  for (const required of REQUIRED_ENTRIES) {
    if (inventory[required] === void 0) throw invalid(root, `${required} is missing`);
  }
  if (inventory[LAUNCHER]?.mode !== 493) throw invalid(root, `${LAUNCHER} must have mode 0755`);
  const manifest = { schema: SCHEMA, version, nodeFloor, files: inventory };
  if (serializeManifest(manifest) !== text2) {
    throw invalid(root, `${RUNTIME_MANIFEST} is not in its canonical form`);
  }
  return manifest;
}
function parseInventory(root, files) {
  if (!isObject2(files)) throw invalid(root, `${RUNTIME_MANIFEST} has no file inventory`);
  const inventory = {};
  for (const [path, entry] of Object.entries(files)) {
    if (!isInventoryPath(path)) {
      throw invalid(root, `unsafe inventory path ${JSON.stringify(path)}`);
    }
    if (!isObject2(entry) || typeof entry.sha256 !== "string" || !SHA256.test(entry.sha256)) {
      throw invalid(root, `${path} has no SHA-256`);
    }
    if (typeof entry.mode !== "number" || !MODES.has(entry.mode)) {
      throw invalid(root, `${path} has a mode other than 0644 or 0755`);
    }
    inventory[path] = { sha256: entry.sha256, mode: entry.mode };
  }
  return inventory;
}
function serializeManifest(manifest) {
  const files = {};
  for (const path of Object.keys(manifest.files).sort()) {
    const entry = manifest.files[path];
    files[path] = { sha256: entry.sha256, mode: entry.mode };
  }
  const { schema, version, nodeFloor } = manifest;
  return `${JSON.stringify({ schema, version, nodeFloor, files }, null, 2)}
`;
}
function pluginVersion(root) {
  let value;
  try {
    value = JSON.parse(readFileSync4(join7(root, PLUGIN_MANIFEST), "utf8"));
  } catch {
    throw invalid(root, `${PLUGIN_MANIFEST} is missing or not JSON`);
  }
  if (!isObject2(value) || value.name !== "squeal" || typeof value.version !== "string") {
    throw invalid(root, `${PLUGIN_MANIFEST} does not name squeal and a version`);
  }
  return value.version;
}
function readManifest(root) {
  let text2;
  try {
    text2 = readFileSync4(join7(root, RUNTIME_MANIFEST), "utf8");
  } catch {
    throw invalid(root, `${RUNTIME_MANIFEST} is missing`);
  }
  return { manifest: parseManifest(root, text2), text: text2 };
}
function checkRoot(root, expected, node2) {
  const { manifest } = readManifest(root);
  const named3 = pluginVersion(root);
  if (named3 !== manifest.version) {
    throw invalid(
      root,
      `${PLUGIN_MANIFEST} names ${named3}, ${RUNTIME_MANIFEST} ${manifest.version}`
    );
  }
  if (expected !== null && manifest.version !== expected) {
    throw invalid(root, `it holds runtime ${manifest.version}, not ${expected}`);
  }
  if (!meetsFloor(node2, manifest.nodeFloor)) {
    throw new RuntimeError(
      "unsupported-node",
      `Squeal runtime ${manifest.version} needs Node ${manifest.nodeFloor} or later; this hook runs Node ${node2}.`
    );
  }
  for (const entry of REQUIRED_ENTRIES) {
    if (!isRegularFile(join7(root, entry))) throw invalid(root, `${entry} is missing`);
  }
  return manifest;
}
function isRegularFile(path) {
  try {
    return lstatSync2(path).isFile();
  } catch {
    return false;
  }
}

// src/harness/codex/adapter/selection.ts
import { DatabaseSync } from "node:sqlite";

// src/harness/codex/adapter/publish.ts
var errorText = (error) => error instanceof Error ? error.message : String(error);

// src/harness/codex/adapter/store.ts
var SEED = "seed";
function runtimeReadiness(options) {
  const { pluginRoot, data } = options;
  const node2 = options.node ?? process.versions.node;
  const state = (root, expected) => {
    try {
      return { version: checkRoot(root, expected, node2).version, ready: true, problem: null };
    } catch (error) {
      return { version: expected, ready: false, problem: errorText(error) };
    }
  };
  const record = readCurrent(data);
  const current = record === null ? { version: null, ready: false, problem: "no runtime is selected" } : record === "invalid" ? { version: null, ready: false, problem: `${currentFile(data)} is unreadable` } : state(runtimeRoot(data, record.version), record.version);
  const seed = state(join8(pluginRoot, SEED), null);
  const pinned = pinnedVersions(data).map((version) => ({
    version,
    ready: state(runtimeRoot(data, version), version).ready
  }));
  return {
    schema: SCHEMA,
    adapter: { root: pluginRoot, version: adapterVersion(pluginRoot) },
    current,
    seed,
    pinned,
    ready: current.ready || seed.ready
  };
}
function adapterVersion(pluginRoot) {
  try {
    const value = JSON.parse(readFileSync5(join8(pluginRoot, PLUGIN_MANIFEST), "utf8"));
    return typeof value === "object" && value !== null && "version" in value ? typeof value.version === "string" ? value.version : null : null;
  } catch {
    return null;
  }
}

// src/core/daemon/version.ts
import { readdirSync as readdirSync3, readFileSync as readFileSync6 } from "node:fs";
import { dirname as dirname6, join as join9 } from "node:path";
function isNewerVersion(version, than) {
  const a = versionParts(version);
  const b = versionParts(than);
  if (a === null || b === null) return false;
  for (let i = 0; i < 3; i++) {
    if (a[i] !== b[i]) return (a[i] ?? 0) > (b[i] ?? 0);
  }
  return false;
}
function versionParts(version) {
  const match = /^(\d+)\.(\d+)\.(\d+)$/.exec(version);
  return match === null ? null : match.slice(1).map(Number);
}
function claudeInstalls(plugins, marketplace) {
  let file;
  try {
    file = JSON.parse(readFileSync6(join9(plugins, "installed_plugins.json"), "utf8"));
  } catch {
    return [];
  }
  const entries = isRecord(file) && isRecord(file.plugins) ? file.plugins[`squeal@${marketplace}`] : null;
  const text2 = (value) => typeof value === "string" ? value : null;
  return (Array.isArray(entries) ? entries : []).filter(isRecord).map((entry) => ({
    scope: text2(entry.scope),
    projectPath: text2(entry.projectPath),
    version: text2(entry.version),
    installPath: text2(entry.installPath)
  }));
}
function claudeLoaded(plugins, marketplace, root) {
  for (const { scope, projectPath, version } of claudeInstalls(plugins, marketplace)) {
    if (version === null || scope === null) continue;
    if (scope === "user" || scope === "project" && root !== null && projectPath === root)
      return { version, scope };
  }
  return null;
}
function codexNewest(plugins, marketplace) {
  let names4;
  try {
    names4 = readdirSync3(join9(plugins, "cache", marketplace, "squeal"));
  } catch {
    return null;
  }
  let newest = null;
  for (const name2 of names4)
    if (versionParts(name2) !== null && (newest === null || isNewerVersion(name2, newest)))
      newest = name2;
  return newest;
}

// src/core/daemon/codex-runtime-version.ts
function codexRuntimeVersion(plugins, marketplace) {
  const installed = codexNewest(plugins, marketplace);
  if (installed === null) return null;
  const root = join10(plugins, "cache", marketplace, "squeal", installed);
  const fixed = existsSync2(join10(root, "hooks", "hooks.json")) && (existsSync2(join10(root, "seed")) || !existsSync2(join10(root, "dist", "cli", "squeal.mjs")));
  if (!fixed) return installed;
  const { current, seed } = runtimeReadiness({
    pluginRoot: root,
    data: join10(plugins, "data", `squeal-${marketplace}`)
  });
  if (current.ready && current.version !== null) {
    return seed.ready && seed.version !== null && isNewerVersion(seed.version, current.version) ? seed.version : current.version;
  }
  return seed.ready ? seed.version : null;
}

// src/core/presence/heartbeat.ts
var HEARTBEAT_GRACE_INTERVALS = 2;
var DAEMON_START_GRACE_MS = 1e4;
var DAEMON_START_SLOW_MS = 6 * DAEMON_START_GRACE_MS;
function heartbeatGraceMs(intervalMs) {
  return HEARTBEAT_GRACE_INTERVALS * intervalMs;
}
function heartbeatAge(record, now) {
  return now - record.heartbeatAt;
}
function heartbeatFresh(record, now) {
  return heartbeatAge(record, now) <= heartbeatGraceMs(record.heartbeatIntervalMs);
}
function heartbeatLateBy(record, now) {
  return heartbeatFresh(record, now) ? null : heartbeatAge(record, now);
}
function beatBetween(first, second) {
  return second.heartbeatAt > first.heartbeatAt;
}

// src/core/text.ts
var SAFE_WORD = /^[\w@%+=:,./-]+$/;
function shellWord(word) {
  return SAFE_WORD.test(word) ? word : `'${word.replaceAll("'", `'\\''`)}'`;
}

// src/core/ps/discover.ts
import { readFileSync as readFileSync8, statSync } from "node:fs";
import { isAbsolute as isAbsolute5, join as join13 } from "node:path";

// src/core/daemon/lock-wait.ts
var VACANT_LOCK_WAIT_MS = 3e4;

// src/core/store/codec.ts
var CHECK_COLUMNS = "c.project AS check_project, c.test_path AS check_test_path, c.kind AS check_kind, c.full_name AS check_full_name";

// src/core/store/listing-views.ts
var LISTING_VIEWS_TABLE = "worktree_listing_views";
var LISTING_VIEWS_TABLE_SQL = `
CREATE TABLE ${LISTING_VIEWS_TABLE} (
  worktree_id TEXT NOT NULL,
  path TEXT NOT NULL,
  identity TEXT,
  trusted INTEGER NOT NULL,
  listed INTEGER NOT NULL,
  view TEXT,
  recorded_at INTEGER NOT NULL,
  PRIMARY KEY (worktree_id, path)
) STRICT, WITHOUT ROWID;
`;

// src/core/store/repos/replaced.ts
var FAILING_AT = `SELECT r.*, ${CHECK_COLUMNS}, f.summary, f.errors FROM results r
  JOIN checks c ON c.id = r.check_id LEFT JOIN failure_texts f ON f.id = r.failure_id
  WHERE r.key = ? AND r.outcome = 'fail'`;

// src/core/store/prune-rules.ts
var DAY_MS = 24 * 60 * 60 * 1e3;
var LIVE_KEYS = `SELECT k.key FROM test_file_keys k JOIN worktrees w ON w.id = k.worktree_id
  WHERE k.key IS NOT NULL`;
var MAIN = "SELECT id FROM worktrees WHERE is_main = 1";
var UNPROTECTED = `key NOT IN (${LIVE_KEYS})
  AND NOT (worktree_id IN (${MAIN}) AND NOT EXISTS (
    SELECT 1 FROM results n
    WHERE n.check_id = results.check_id AND n.worktree_id IN (${MAIN})
      AND (n.recorded_at > results.recorded_at
           OR (n.recorded_at = results.recorded_at AND n.rowid > results.rowid))))`;
var PRUNABLE = `${UNPROTECTED} AND recorded_at < ?`;

// src/core/types/store.ts
var WORKTREE_META_ROWS = {
  runtimeFiles: { prefix: "runtimeFiles.", owner: "keys/runtime-applied" },
  turn: { prefix: "turn:", owner: "delivery/turn", session: true },
  edits: { prefix: "edits:", owner: "delivery/edits", session: true },
  editsLate: { prefix: "edits-late:", owner: "delivery/late", session: true },
  editTimings: { prefix: "edit-timings:", owner: "scheduler/edit-timings" },
  harnessProcess: { prefix: "harness-process:", owner: "delivery/harness-process", session: true },
  departed: { prefix: "departed:", owner: "delivery/expiry" },
  consumerVersion: {
    prefix: "consumer-version:",
    owner: "delivery/consumer-version",
    session: true
  },
  registered: { prefix: "revision-registered:", owner: "delivery/registered", session: true },
  registeredLeft: {
    prefix: "revision-registered-left:",
    owner: "delivery/registered",
    session: true
  },
  registeredKeys: { prefix: "registered-keys:", owner: "state/before-edits", session: true },
  livenessTold: { prefix: "liveness-told:", owner: "delivery/liveness", session: true },
  revisionTold: { prefix: "revision-told:", owner: "delivery/liveness", session: true },
  uncoveredTold: { prefix: "uncovered-told:", owner: "delivery/uncovered", session: true },
  slowTierTold: { prefix: "slow-tier-told:", owner: "delivery/slow-told", session: true },
  groupTiersTold: { prefix: "group-tiers-told:", owner: "delivery/slow-told", session: true },
  commitTold: { prefix: "commit-told:", owner: "delivery/commit-told", session: true },
  countsOwed: { prefix: "counts-owed:", owner: "delivery/counts-owed", session: true },
  holdTold: { prefix: "hold-told:", owner: "delivery/hold-told", session: true },
  leaving: { prefix: "leaving:", owner: "delivery/leaving", session: true },
  registrationOwed: {
    prefix: "registration-owed:",
    owner: "delivery/registration-owed",
    session: true
  },
  viewMark: { prefix: "view-mark:", owner: "delivery/view-mark", session: true },
  notes: { prefix: "notes.", owner: "notes" },
  refined: { prefix: "refined.", owner: "scheduler/refined" },
  awaitingInstall: { prefix: "awaiting-install.", owner: "scheduler/install-wait" },
  installCommand: { prefix: "install-command.", owner: "scheduler/install-wait" },
  checkpoint: { prefix: "checkpoint.", owner: "scheduler/checkpoint-progress" },
  checkpointLanes: { prefix: "checkpoint-lanes.", owner: "store/repos/runs" },
  headMove: { prefix: "head-move.", owner: "scheduler/head-move-record" },
  commitReports: { prefix: "commit-reports:", owner: "commit/store" },
  feedDelivered: { prefix: "feed-delivered:", owner: "presence/stored" },
  daemonBootstrapped: { prefix: "daemon-bootstrapped:", owner: "daemon/bootstrapped" },
  daemonToken: { prefix: "daemon-token:", owner: "store/repos/worktrees" },
  daemonExit: { prefix: "daemon-exit:", owner: "presence/stored" },
  daemonRest: { prefix: "daemon-rest:", owner: "presence/stored" },
  daemonUsed: { prefix: "daemon-used:", owner: "daemon/last-use" },
  daemonStopped: { prefix: "daemon-stopped:", owner: "presence/stored" },
  daemonHandoff: { prefix: "daemon-handoff:", owner: "presence/stored" },
  daemonHandoffShort: { prefix: "daemon-handoff-short:", owner: "presence/stored" },
  slowTier: { prefix: "slow-tier:", owner: "slow/state" },
  groupTiers: { prefix: "group-tier:", owner: "slow/state" },
  slowEvidence: { prefix: "slow-evidence:", owner: "slow/rank-store" },
  failureKeys: { prefix: "failure-keys:", owner: "slow/state" },
  failureProducers: { prefix: "failure-producers:", owner: "state/producers" },
  runners: { prefix: "runners:", owner: "store/repos/test-files" },
  reruns: { prefix: "reruns:", owner: "scheduler/rerun-memory" },
  interrupted: { prefix: "interrupted:", owner: "scheduler/interrupted" },
  heldFiles: { prefix: "held-files:", owner: "scheduler/held" },
  outageWork: { prefix: "outage-work:", owner: "retry/outage-work" },
  promotions: { prefix: "promotions:", owner: "scheduler/promotions-row" },
  narrowAsks: { prefix: "narrow-asks:", owner: "scheduler/narrow-asks-row" },
  focused: { prefix: "focused:", owner: "scheduler/focused-row" },
  yields: { prefix: "yields:", owner: "scheduler/yields" },
  quiet: { prefix: "quiet:", owner: "scheduler/quiet" },
  poolWait: { prefix: "pool-wait:", owner: "scheduler/pool-wait" },
  mergeHold: { prefix: "merge-hold:", owner: "scheduler/hold-rows" },
  commandHold: { prefix: "command-hold:", owner: "scheduler/hold-rows" },
  rekeyed: { prefix: "rekeyed.", owner: "scheduler/rekeyed-record" },
  rekeyedMoves: { prefix: "rekeyed-moves.", owner: "scheduler/rekeyed-moves" },
  statesMarker: { prefix: "states-marker.", owner: "store/write-markers" },
  optimizerOff: { prefix: "optimizer-off.", owner: "state/optimizer-note" },
  baselineFindings: { prefix: "state.baseline-findings.", owner: "state/baseline" },
  stopWait: { prefix: "stop-wait:", owner: "slow/stop-wait", session: true },
  testCommandDenied: {
    prefix: "test-command-denied:",
    owner: "delivery/test-command-denied",
    session: true
  },
  ignoredReads: { prefix: "ignored-reads:", owner: "scheduler/ignored-reads" },
  omittedTestFiles: { prefix: "omitted-test-files:", owner: "scheduler/omitted-test-files" },
  unknownFiles: { prefix: "unknown-files:", owner: "scheduler/unknown-files" },
  otherMachineKeys: { prefix: "other-machine-keys:", owner: "scheduler/other-machine-keys" },
  importRewalk: { prefix: "import-rewalk:", owner: "scheduler/import-rewalk" },
  importsWaiting: { prefix: "imports-waiting:", owner: "scheduler/imports-waiting" },
  sharedRefused: { prefix: "shared-refused:", owner: "shared/refused" },
  remoteSummary: { prefix: "remote-summary:", owner: "status/remote-status" },
  remotePool: { prefix: "remote-pool:", owner: "status/remote-status" },
  containerSummary: { prefix: "container-summary:", owner: "status/container-status" }
};
function worktreeMetaKey(row2, worktreeId) {
  return `${WORKTREE_META_ROWS[row2].prefix}${worktreeId}`;
}

// src/core/store/repos/worktrees.ts
function toDaemonToken(value, startedAt, version) {
  if (!isRecord(value) || typeof value.token !== "string") return void 0;
  return value.startedAt === startedAt && value.squealVersion === version ? value.token : null;
}

// src/core/store/repos/results.ts
var SELECT_RESULTS = `
  SELECT r.*, ${CHECK_COLUMNS}, f.summary, f.errors
  FROM results r
  JOIN checks c ON c.id = r.check_id
  LEFT JOIN failure_texts f ON f.id = r.failure_id`;
var NEWEST_OF_FILE = `${SELECT_RESULTS}
  WHERE c.project = ? AND c.test_path = ? AND r.key = (
    SELECT r2.key FROM checks c2 JOIN results r2 ON r2.check_id = c2.id
    WHERE c2.project = ? AND c2.test_path = ?
    ORDER BY r2.recorded_at DESC, r2.rowid DESC LIMIT 1)
  ORDER BY c.kind, c.full_name`;

// src/core/store/repos/runs.ts
function toCheckpointLanes(value) {
  if (typeof value !== "object" || value === null) return void 0;
  const lanes = {};
  for (const [id, lane] of Object.entries(value)) {
    if (lane === "fast" || lane === "slow") lanes[id] = lane;
  }
  return lanes;
}

// src/core/store/repos/states.ts
var SELECT_STATES = `SELECT s.*, ${CHECK_COLUMNS} FROM known_states s JOIN checks c ON c.id = s.check_id`;

// src/core/daemon/lock.ts
import { mkdirSync as mkdirSync2 } from "node:fs";
import { dirname as dirname7 } from "node:path";
import { DatabaseSync as DatabaseSync2 } from "node:sqlite";
import { setTimeout as sleep } from "node:timers/promises";

// src/core/store/connection.ts
import { AsyncLocalStorage } from "node:async_hooks";
var slices = new AsyncLocalStorage();
function isBusy(error) {
  const code = error?.errcode;
  return typeof code === "number" && [5, 6].includes(code & 255);
}

// src/core/daemon/test-pause.ts
import { channel } from "node:diagnostics_channel";
var TEST_PAUSE_CHANNEL = "squeal:test-pause";
var pauses = channel(TEST_PAUSE_CHANNEL);
function pauseAt(point) {
  if (pauses.hasSubscribers) pauses.publish(point);
}

// src/core/daemon/lock.ts
function acquireDaemonLock(path) {
  const db = lockDatabase(path);
  let lock;
  try {
    lock = tryLock(db);
  } catch (error) {
    db.close();
    throw error;
  }
  if (lock === null) db.close();
  return lock;
}
async function awaitDaemonLock(path, wait) {
  const deadline = performance.now() + wait.timeoutMs;
  let checkAt = 0;
  for (; ; ) {
    const lock = acquireDaemonLock(path);
    if (lock !== null) return lock;
    const at = performance.now();
    if (at >= checkAt) {
      if (wait.giveUp()) return "gave-up";
      if (checkAt === 0) pauseAt("lock-wait");
      checkAt = at + (wait.checkMs ?? 250);
    }
    if (at >= deadline) return "timed-out";
    await sleep(Math.min(wait.pollMs ?? 10, deadline - at));
  }
}
function lockDatabase(path) {
  mkdirSync2(dirname7(path), { recursive: true });
  const db = new DatabaseSync2(path);
  try {
    db.exec("PRAGMA busy_timeout = 0");
    db.exec("PRAGMA locking_mode = EXCLUSIVE");
  } catch (error) {
    db.close();
    throw error;
  }
  return db;
}
function tryLock(db) {
  try {
    db.exec("BEGIN EXCLUSIVE");
  } catch (error) {
    if (isBusy(error)) return null;
    throw error;
  }
  let held = true;
  return {
    release() {
      if (!held) return;
      held = false;
      try {
        db.exec("ROLLBACK");
      } finally {
        db.close();
      }
    }
  };
}

// src/core/daemon/terminate.ts
import { readdirSync as readdirSync4, readFileSync as readFileSync7 } from "node:fs";
import { readFile } from "node:fs/promises";
var TICKS_PER_SECOND = 100;
var COMMAND_CHARS = 120;
async function commandLine(pid) {
  try {
    const text2 = (await readFile(`/proc/${pid}/cmdline`, "utf8")).replaceAll("\0", " ").trim();
    return text2.length > COMMAND_CHARS ? `${text2.slice(0, COMMAND_CHARS - 3)}...` : text2;
  } catch {
    return "";
  }
}
function uptimeTicks() {
  if (process.platform !== "linux") return 0;
  try {
    return Math.floor(
      Number(readFileSync7("/proc/uptime", "utf8").split(" ")[0]) * TICKS_PER_SECOND
    );
  } catch {
    return 0;
  }
}

// src/core/presence/stored.ts
var SUCCESSOR_LOCK_WAIT_MS = 12e4;
var HANDOFF_BOUND_MS = SUCCESSOR_LOCK_WAIT_MS + 1e4;

// src/core/ps/reads.ts
import { lstatSync as lstatSync3, readdirSync as readdirSync5 } from "node:fs";
import { join as join12 } from "node:path";

// src/core/slow/slot.ts
import { dirname as dirname8, isAbsolute as isAbsolute4, join as join11 } from "node:path";
import { DatabaseSync as DatabaseSync4 } from "node:sqlite";

// src/core/slow/slot-holding.ts
import { DatabaseSync as DatabaseSync3 } from "node:sqlite";
import { pathToFileURL } from "node:url";
var RAN_FRESH_MS = 3 * 60 * 6e4;
function immutableUrl(path) {
  const url = pathToFileURL(path);
  url.search = "immutable=1";
  return url;
}

// src/core/slow/slot.ts
function slowSlotDir(env = process.env, userDir = userTmpDir()) {
  const xdg = env.XDG_RUNTIME_DIR;
  return xdg !== void 0 && xdg !== "" && isAbsolute4(xdg) ? join11(xdg, "squeal") : userDir;
}

// src/core/ps/reads.ts
var NODE_COMMS = /* @__PURE__ */ new Set(["node-MainThread", "MainThread", "node"]);
function names(dir) {
  try {
    return readdirSync5(dir).sort();
  } catch {
    return [];
  }
}
function lstatOrNull2(path) {
  try {
    return lstatSync3(path);
  } catch {
    return null;
  }
}
function poolDirs(places) {
  const userDir = join12(places.tempDir, `squeal-${places.uid}`);
  const envs = places.runtimeDir === null ? [{}] : [{}, { XDG_RUNTIME_DIR: places.runtimeDir }];
  return [...new Set(envs.map((env) => slowSlotDir(env, userDir)))];
}

// src/core/ps/store-processes.ts
function storeProcessOf(pid, args) {
  const at = args.indexOf("store-process");
  if (at < 1 || !SCRIPT.test(args[at - 1] ?? "")) return null;
  const flag3 = args.indexOf("--store", at);
  return {
    pid,
    file: flag3 < 0 ? "code" : args[flag3 + 1] ?? "code",
    commonDir: args[at + 1] ?? null
  };
}
function storeProcessLines(stores) {
  if (stores.length === 0) return [];
  return [
    "",
    "Store processes",
    ...stores.map((s) => `  ${s.pid}  ${s.file}.sqlite of ${s.commonDir ?? "an unknown clone"}`)
  ];
}

// src/core/ps/discover.ts
var START_MARGIN_MS = 1e3;
var SCRIPT = /(?:^|\/)(?:squeal|squeal\.mjs|squeal\/dist\/cli\/index\.js)$/;
var BARE_OPTION = /^-[^=]*$/;
var HOLDERS = "daemon lock holders";
var CACHE_INSTALL = /^(.*\/\.(claude|codex)\/plugins)\/cache\/([^/]+)\/squeal\/([^/]+)\//;
var PACKAGE_INSTALL = /\/squeal-(pi|opencode)\/dist\/cli\/squeal\.mjs$/;
var ANTIGRAVITY_INSTALL = /^(.*\/\.gemini)\/(?:config\/plugins\/squeal|antigravity-cli\/plugin_data\/squeal\/versions\/([^/]+))\/dist\//;
var discover = (source, table, places, locks = source.locks()) => {
  const unknown = [];
  if (locks === null) {
    const why = "they cannot be read: a phase is serving by its heartbeat, or unknown (D10)";
    unknown.push({ what: HOLDERS, why });
  }
  const daemons = [];
  const stores = [];
  for (const row2 of table.values()) {
    if (!NODE_COMMS.has(row2.comm)) continue;
    if (row2.uid !== null && row2.uid !== places.uid) continue;
    const args = source.cmdline(row2.pid);
    const at = args === null ? -1 : daemonVerbAt(args);
    const store = args === null || at >= 0 ? null : storeProcessOf(row2.pid, args);
    if (store !== null) stores.push(store);
    if (args === null || at < 0) continue;
    const daemon = found(source, row2, args, at, locks);
    if (daemon.worktreeId === null) {
      const why = daemon.root === null ? "no lock file is open and the root in its arguments is relative" : `no lock file is open and its root ${daemon.root} cannot be read`;
      unknown.push({ what: `daemon ${row2.pid} worktreeId`, why });
    }
    daemons.push(daemon);
  }
  const sockets = socketFiles(source, places, daemons);
  return { daemons, sockets, unknown, ...stores.length === 0 ? {} : { storeProcesses: stores } };
};
function lockedAgain(source, discovery, [first, second]) {
  const both = first !== null && second !== null;
  if (first === null && second === null) return discovery;
  if (both && discovery.daemons.every((d) => d.holdsLock !== false)) return discovery;
  const daemons = discovery.daemons.map((d) => {
    const shown = d.holdsLock === true || second !== null && holds(source, d.row.pid, d.lockPath, second) === true;
    const held = shown ? true : both && d.holdsLock === false ? false : null;
    return held === d.holdsLock ? d : { ...d, holdsLock: held };
  });
  const sockets = discovery.sockets.map(
    (s) => s.daemonPid === null ? { ...s, daemonPid: holderOf(daemons, s.worktreeId) } : s
  );
  if (both) return { ...discovery, daemons, sockets };
  const [lost, read] = first === null ? ["first", "second"] : ["second", "first"];
  const why = `the window's ${lost} /proc/locks reading cannot be read, so a lock the ${read} misses is unknown, not absent: a phase is serving by its heartbeat, or unknown`;
  const unknown = discovery.unknown.filter((u) => u.what !== HOLDERS);
  return { daemons, sockets, unknown: [...unknown, { what: HOLDERS, why }] };
}
function ownStartOn(source) {
  const boot = source.bootTime();
  const ticks = source.clockTicks();
  return (daemon, startedAt) => boot === null ? null : startedAt >= boot + ticksToMs(daemon.row.startTicks, ticks) - START_MARGIN_MS;
}
function phaseOn(source) {
  const ownStart = ownStartOn(source);
  return (daemon, work, now) => {
    if (daemon.holdsLock === false) return "waiting";
    if (work === null) return "unknown";
    const own = (startedAt) => ownStart(daemon, startedAt);
    const record = work.record;
    if (daemon.holdsLock === null) {
      const fresh = record !== null && heartbeatFresh(record, now);
      return fresh && own(record.startedAt) === true ? "serving" : "unknown";
    }
    const recorded = work.recordedStartedAt;
    if (recorded === null) return "starting";
    const mine = own(recorded);
    if (mine === null) return "unknown";
    if (!mine) return "starting";
    return record === null ? "stopping" : "serving";
  };
}
function daemonVerbAt(args) {
  for (let k = 1; k < args.length; k++) {
    const entry = args[k - 1] ?? "";
    if (args[k] === "daemon" && SCRIPT.test(entry)) return k;
    const ofNode = entry.startsWith("-") || BARE_OPTION.test(args[k - 2] ?? "");
    if (k >= 2 && !ofNode) return -1;
  }
  return -1;
}
function found(source, row2, args, at, locks) {
  const script = args[at - 1] ?? "";
  const given2 = args[at + 1];
  const root = given2 !== void 0 && isAbsolute5(given2) ? given2 : null;
  const fromFd = lockFd(source.fds(row2.pid));
  const lock = fromFd ?? (root === null ? null : lockOfRoot(root));
  const commonDir = lock?.commonDir ?? null;
  const lockPath = lock?.lockPath ?? null;
  return {
    row: row2,
    script,
    root,
    lockWaitMs: lockWaitOf(args.slice(at + 2)),
    ...installOf(script),
    worktreeId: lock?.worktreeId ?? null,
    lockPath,
    commonDir,
    storePath: commonDir === null ? null : storePaths(commonDir).database,
    holdsLock: holds(source, row2.pid, lockPath, locks)
  };
}
function lockWaitOf(options) {
  const at = options.indexOf("--await-lock");
  if (at < 0) return VACANT_LOCK_WAIT_MS;
  const value = options[at + 1] ?? "";
  return /^\d+$/.test(value) ? Number(value) : SUCCESSOR_LOCK_WAIT_MS;
}
function lockFd(fds) {
  for (const target of fds ?? []) {
    const lock = lockFileParts(target);
    if (lock !== null) return { ...lock, lockPath: target };
  }
  return null;
}
function lockOfRoot(root) {
  try {
    const worktreeId = worktreeIdFor(root);
    const commonDir = resolveCommonDir(root);
    return {
      worktreeId,
      commonDir,
      lockPath: commonDir === null ? null : lockFileFor(commonDir, worktreeId)
    };
  } catch {
    return null;
  }
}
function holds(source, pid, lockPath, locks) {
  if (locks === null || lockPath === null) return null;
  const file = source.fileKey(lockPath);
  return locks.some((l) => l.pid === pid && l.file === file && l.access === "write" && !l.blocked);
}
function installOf(script) {
  const cache = CACHE_INSTALL.exec(script);
  if (cache !== null) {
    const [, plugins = null, harness2 = null, marketplace = null, version = null] = cache;
    return { harness: harness2, version, plugins, marketplace };
  }
  const antigravity = ANTIGRAVITY_INSTALL.exec(script);
  if (antigravity !== null) {
    return {
      harness: "antigravity",
      version: antigravity[2] ?? null,
      plugins: null,
      marketplace: null
    };
  }
  const harness = PACKAGE_INSTALL.exec(script)?.[1] ?? null;
  return { harness, version: null, plugins: null, marketplace: null };
}
function antigravityInstalled(script) {
  const gemini = ANTIGRAVITY_INSTALL.exec(script)?.[1];
  if (gemini === void 0) return null;
  const manifest = join13(gemini, "config", "plugins", "squeal", "plugin.json");
  try {
    const version = JSON.parse(readFileSync8(manifest, "utf8")).version;
    return { manifest, version: typeof version === "string" && version !== "" ? version : null };
  } catch {
    return { manifest, version: null };
  }
}
function socketFiles(source, places, daemons) {
  const listeners = source.unixListeners();
  const dirs = /* @__PURE__ */ new Set([places.runtimeDir, join13(places.tempDir, `squeal-${places.uid}`)]);
  const sockets = [];
  for (const dir of dirs) {
    if (dir === null) continue;
    for (const name2 of names(dir)) {
      const worktreeId = socketWorktreeId(name2);
      if (worktreeId === null) continue;
      const path = join13(dir, name2);
      let stat2;
      try {
        stat2 = statSync(path);
      } catch {
        continue;
      }
      sockets.push({
        path,
        worktreeId,
        mtimeMs: stat2.mtimeMs,
        daemonPid: holderOf(daemons, worktreeId),
        listening: listeners === null ? null : listeners.some((l) => l.fileInode === stat2.ino)
      });
    }
  }
  return sockets;
}
function holderOf(daemons, worktreeId) {
  return daemons.find((d) => d.worktreeId === worktreeId && (d.holdsLock ?? true))?.row.pid ?? null;
}

// src/core/ps/flags-files.ts
import { join as join14 } from "node:path";

// src/core/ps/render-units.ts
var KIB = 1024;
var MIB = KIB * 1024;
var GIB2 = MIB * 1024;
var UNKNOWN = "?";
var NO_BOOT = "the boot time cannot be read, so no process has an age";
function dateOf(ms) {
  return `${new Date(ms).toISOString().slice(0, 16).replace("T", " ")} UTC`;
}
function count(n, one, many = `${one}s`) {
  return `${thousands(n)} ${n === 1 ? one : many}`;
}
function thousands(n) {
  return String(n).replace(/\B(?=(\d{3})+$)/g, ",");
}
function share(value) {
  return value >= 10 ? `${Math.round(value)}%` : `${value.toFixed(1)}%`;
}
function percent(value) {
  return value === null ? UNKNOWN : `${Math.round(value)}%`;
}
function cpus2(value) {
  return (value / 100).toFixed(1);
}
function bytes(n, column = false) {
  if (n === null) return column ? UNKNOWN : "unknown";
  if (n === 0) return "0";
  const [value, unit] = n >= GIB2 ? [(n / GIB2).toFixed(1), "G"] : n >= MIB ? [String(Math.round(n / MIB)), "M"] : [String(Math.round(n / KIB)), "K"];
  return column ? `${value}${unit}` : `${value} ${unit}iB`;
}
function ofGib(part, whole) {
  return `${(part / GIB2).toFixed(1)} of ${(whole / GIB2).toFixed(1)} GiB`;
}
function age(since, at) {
  return since === null ? UNKNOWN : columnDuration(at - since);
}
function sentenceDuration(ms) {
  const s = Math.floor(ms / 1e3);
  if (s < 120) return `${s} s`;
  const m = Math.floor(s / 60);
  if (m < 120) return `${m}m`;
  return `${Math.floor(m / 60)}h ${String(m % 60).padStart(2, "0")}m`;
}
function columnDuration(ms) {
  const s = Math.max(0, Math.floor(ms / 1e3));
  if (s < 60) return `${s}s`;
  if (s < 100 * 60) return `${Math.floor(s / 60)}m`;
  if (s < 48 * 3600) return `${Math.floor(s / 3600)}h`;
  return `${Math.floor(s / 86400)}d`;
}
function cpuTime2(ms) {
  if (ms === null) return UNKNOWN;
  const s = Math.floor(ms / 1e3);
  const two = (n) => String(n).padStart(2, "0");
  if (s < 3600) return `${Math.floor(s / 60)}m${two(s % 60)}s`;
  return `${Math.floor(s / 3600)}h${two(Math.floor(s / 60) % 60)}m`;
}

// src/core/ps/flags-files.ts
var WAITER_LOCK = /^waiter-.+\.sqlite$/;
var PERMIT = /^pool\.(\d+)\.lock$/;
var MARK = /^pool\.mark\.(?:exec\.)?[^.]+$/;
function fileFlags(model) {
  const unknown = [];
  return {
    files: [...staleSockets(model, unknown), ...stalePoolMarks(model)],
    unflagged: unflagged(model),
    unknown
  };
}
function staleSockets(model, unknown) {
  const flags = [];
  for (const socket of model.discovery.sockets) {
    if (socket.daemonPid !== null) continue;
    if (socket.listening === true) {
      const why = `a process listens at it, but no daemon of worktree ${socket.worktreeId} was found`;
      unknown.push({ what: `socket ${socket.path}`, why });
      continue;
    }
    flags.push({
      flag: "stale-socket",
      reason: `no live daemon of worktree ${socket.worktreeId} holds its lock; changed ${dateOf(socket.mtimeMs)}`,
      path: socket.path,
      count: 1,
      bytes: 0,
      command: `rm ${shellWord(socket.path)}`
    });
  }
  return flags;
}
function stalePoolMarks(model) {
  const flags = [];
  for (const dir of poolDirs(model.places)) {
    for (const name2 of names(dir)) {
      if (!MARK.test(name2)) continue;
      const path = join14(dir, name2);
      const stat2 = lstatOrNull2(path);
      if (stat2 === null || !stat2.isFile() || model.now - stat2.mtimeMs <= SLOT_WAITER_FRESH_MS)
        continue;
      flags.push({
        flag: "stale-pool-mark",
        reason: `unchanged since ${dateOf(stat2.mtimeMs)}; readers skip a mark older than ${SLOT_WAITER_FRESH_MS / 1e3} s`,
        path,
        count: 1,
        bytes: stat2.size,
        command: `rm ${shellWord(path)}`
      });
    }
  }
  return flags;
}
function unflagged(model) {
  const counts = /* @__PURE__ */ new Map();
  const count2 = (kind) => counts.set(kind, (counts.get(kind) ?? 0) + 1);
  const commonDirs = new Set(
    [...model.discovery.daemons.map((d) => d.commonDir), model.places.commonDir].filter(
      (dir) => dir !== null
    )
  );
  for (const dir of commonDirs) {
    for (const name2 of names(storePaths(dir).locksDir)) {
      if (lockFileWorktreeId(name2) !== null) count2("lock");
      else if (WAITER_LOCK.test(name2)) count2("waiter-lock");
    }
  }
  for (const dir of poolDirs(model.places)) {
    for (const name2 of names(dir)) {
      const i = PERMIT.exec(name2)?.[1];
      if (i !== void 0 && Number(i) >= model.pool.pool.slots) count2("surplus-permit");
    }
  }
  for (const dir of sessionDirs(model.places)) {
    for (const _ of names(dir)) count2("session-root");
  }
  const kinds = [
    "lock",
    "waiter-lock",
    "surplus-permit",
    "session-root"
  ];
  return kinds.flatMap((kind) => {
    const n = counts.get(kind) ?? 0;
    return n === 0 ? [] : [{ kind, count: n }];
  });
}
function sessionDirs(places) {
  const dirs = [join14(places.tempDir, `squeal-${places.uid}`, "squeal-sessions")];
  if (places.runtimeDir !== null) dirs.push(join14(places.runtimeDir, "squeal-sessions"));
  return dirs;
}

// src/core/ps/held-commands.ts
import { existsSync as existsSync4 } from "node:fs";
import { join as join17 } from "node:path";

// src/core/capacity/marks.ts
import { createHash as createHash2 } from "node:crypto";
import { readdirSync as readdirSync6, readFileSync as readFileSync9, renameSync as renameSync2, rmSync as rmSync3, statSync as statSync2, writeFileSync as writeFileSync2 } from "node:fs";
import { join as join15 } from "node:path";
var MARK_PREFIX = "pool.mark.";
var EXEC_MARK_PREFIX = `${MARK_PREFIX}exec.`;
function hash16(text2) {
  return createHash2("sha256").update(text2).digest("hex").slice(0, 16);
}
function markPath(dir, id) {
  return join15(dir, `${MARK_PREFIX}${hash16(id)}`);
}
function readMarks(dir, ownId, now) {
  const own = markPath(dir, ownId);
  let names4;
  try {
    names4 = readdirSync6(dir);
  } catch {
    return [];
  }
  const marks = [];
  for (const name2 of names4) {
    const path = join15(dir, name2);
    if (!name2.startsWith(MARK_PREFIX) || name2.endsWith(".tmp") || path === own) continue;
    try {
      const stat2 = statSync2(path, { throwIfNoEntry: false });
      if (stat2 === void 0 || now - stat2.mtimeMs >= SLOT_WAITER_FRESH_MS) continue;
      const mark = parseMark(readFileSync9(path, "utf8"));
      if (mark !== null && mark.id !== ownId) marks.push(mark);
    } catch {
    }
  }
  return marks;
}
function parseMark(text2) {
  const raw = JSON.parse(text2);
  if (typeof raw !== "object" || raw === null) return null;
  const record = raw;
  const { id, want, grant, since, project, slow, least, cores, background } = record;
  if (typeof id !== "string" || !isCount(want) || !isCount(grant)) return null;
  if (since !== null && typeof since !== "number") return null;
  const mark = {
    id,
    want,
    grant,
    since,
    ...slow === true ? { slow: true } : {},
    ...isCount(least) && least > 1 ? { least } : {},
    ...typeof cores === "number" && Number.isFinite(cores) && cores >= 0 ? { cores } : {},
    ...isCount(background) ? { background } : {},
    ...execInfoOf(record)
  };
  if (project === null || project === void 0) return mark;
  const p = project;
  if (typeof p.id !== "string" || !isCount(p.slots)) return mark;
  return { ...mark, project: { id: p.id, slots: p.slots } };
}
function execInfoOf(record) {
  const { kind, pid, permitIndex, worktreeId, command: command2 } = record;
  if (kind !== "exec" || !isCount(pid) || typeof worktreeId !== "string") return {};
  if (typeof command2 !== "string" || !(permitIndex === null || isCount(permitIndex))) return {};
  return { exec: { pid, permitIndex, worktreeId, command: command2 } };
}
function isCount(value) {
  return typeof value === "number" && Number.isInteger(value) && value >= 0;
}

// src/core/delivery/harness-process.ts
import { readFileSync as readFileSync10, readlinkSync } from "node:fs";

// src/core/delivery/session-rows/row.ts
var CLEAR = /* @__PURE__ */ Symbol("session-row:clear");
function defineRow(row2) {
  return row2;
}

// src/core/delivery/harness-process.ts
function readProcStat(pid) {
  let text2;
  try {
    text2 = readFileSync10(`/proc/${pid}/stat`, "utf8");
  } catch (error) {
    if (error.code === "ENOENT") return null;
    throw error;
  }
  const open = text2.indexOf("(");
  const close = text2.lastIndexOf(")");
  const rest2 = text2.slice(close + 2).split(" ");
  const ppid = Number(rest2[1]);
  const startTime = Number(rest2[19]);
  if (open < 0 || close < open || !Number.isInteger(ppid) || !Number.isInteger(startTime)) {
    throw new Error(`unreadable /proc/${pid}/stat`);
  }
  return { comm: text2.slice(open + 1, close), state: rest2[0] ?? "", ppid, startTime };
}
function pidNamespace() {
  try {
    return readlinkSync("/proc/self/ns/pid");
  } catch {
    return null;
  }
}
function harnessAlive(harness, namespace, statOf2) {
  if (namespace === null || harness.pidNamespace !== namespace) return null;
  const stat2 = statOf2(harness.pid);
  return stat2 !== null && stat2.startTime === harness.startTime && stat2.state !== "Z";
}
function harnessMetaKey(worktreeId) {
  return worktreeMetaKey("harnessProcess", worktreeId);
}
var harnessProcessRow = defineRow({
  name: "harnessProcess",
  key: harnessMetaKey,
  parse: (stored) => toHarness(stored) ?? null,
  stored: (value) => value,
  clear: "write",
  end: { clears: true },
  registration: {
    at: "closing",
    next: ({ delivery }) => delivery.harnessProcess?.() ?? CLEAR
  },
  tell: { as: "outside", writer: "registration" }
});
function toHarness(value) {
  if (!isRecord(value)) return void 0;
  const { pid, startTime, pidNamespace: pidNamespace2 } = value;
  return typeof pid === "number" && typeof startTime === "number" && typeof pidNamespace2 === "string" ? { pid, startTime, pidNamespace: pidNamespace2 } : void 0;
}

// src/core/fs/compare.ts
function compare(a, b) {
  return a < b ? -1 : a > b ? 1 : 0;
}

// src/core/scheduler/hold-rows.ts
function commandHoldMetaKey(worktreeId) {
  return worktreeMetaKey("commandHold", worktreeId);
}
function readCommandHolds(store, worktreeId) {
  return parseCommandHolds(store.meta.get(commandHoldMetaKey(worktreeId)));
}
function parseCommandHolds(raw) {
  if (raw === null) return [];
  try {
    const row2 = JSON.parse(raw);
    if (!isRecord(row2) || row2.v !== 1 || !Array.isArray(row2.entries)) return [];
    return row2.entries.filter(isCommandHold).map(placedAsRead);
  } catch {
    return [];
  }
}
function placedAsRead(entry) {
  const { placement, remoteMachineId, ...rest2 } = entry;
  if (placement !== "local" && placement !== "remote") return rest2;
  if (placement === "local" || typeof remoteMachineId !== "string") return { ...rest2, placement };
  return { ...rest2, placement, remoteMachineId };
}
function isCommandHold(entry) {
  if (!isRecord(entry)) return false;
  const { token: token2, since, until, command: command2, wrapper, child } = entry;
  return typeof token2 === "string" && typeof since === "number" && typeof until === "number" && typeof command2 === "string" && (wrapper === null || toHarness(wrapper) !== void 0) && (child === null || toHarness(child) !== void 0);
}

// src/core/ps/measure.ts
var takeSample = (source, pids3, since) => {
  const before = performance.now();
  const table = source.processTable(pids3, since);
  const host = source.host();
  return { atMs: (before + performance.now()) / 2, table, host };
};
function below(table, pids3) {
  const children = /* @__PURE__ */ new Map();
  for (const row2 of table.values())
    children.set(row2.ppid, [...children.get(row2.ppid) ?? [], row2.pid]);
  const all2 = /* @__PURE__ */ new Set();
  const next = [...pids3];
  for (let pid = next.pop(); pid !== void 0; pid = next.pop()) {
    if (all2.has(pid)) continue;
    all2.add(pid);
    next.push(...children.get(pid) ?? []);
  }
  return [...all2];
}
var measure = (source, first, second, pids3) => {
  const windowMs = second.atMs - first.atMs;
  const clockTicks = source.clockTicks();
  const rows = new Set(pids3);
  const tree = below(first.table, pids3);
  const inTree = new Set(tree);
  const lived = (pid) => {
    const before = first.table.get(pid);
    return before !== void 0 && second.table.get(pid)?.startTicks === before.startTicks;
  };
  const steps = inTree.size + second.table.size;
  const homeOf = (pid) => {
    let p = pid;
    for (let n = 0; p !== void 0 && inTree.has(p) && n <= steps; n++) {
      if (rows.has(p) && lived(p)) return p;
      p = first.table.get(p)?.ppid;
    }
    return null;
  };
  const homeAfter = (pid) => {
    let p = pid;
    for (let n = 0; p !== void 0 && n <= steps; n++) {
      if (lived(p)) return homeOf(p);
      const row2 = second.table.get(p);
      if (row2 === void 0) return null;
      if (rows.has(p) && !first.table.has(p)) return p;
      p = row2.ppid;
    }
    return null;
  };
  const counted2 = /* @__PURE__ */ new Map();
  const count2 = (home, ticks) => {
    if (home !== null) counted2.set(home, (counted2.get(home) ?? 0) + ticks);
  };
  const endedUnder = /* @__PURE__ */ new Map();
  for (const pid of tree) {
    const before = first.table.get(pid);
    if (before === void 0) continue;
    const after = second.table.get(pid);
    if (after !== void 0 && after.startTicks === before.startTicks) {
      const home = homeOf(pid);
      if (!rows.has(pid)) count2(home, after.cpuTicks - before.cpuTicks);
      count2(home, (after.childTicks ?? 0) - (before.childTicks ?? 0));
      continue;
    }
    endedUnder.set(before.ppid, [...endedUnder.get(before.ppid) ?? [], before]);
  }
  const reapedBy = /* @__PURE__ */ new Map();
  const unsure = /* @__PURE__ */ new Set();
  for (const [ppid, ended] of endedUnder) {
    const parent2 = first.table.get(ppid);
    const home = homeOf(ppid);
    if (parent2 === void 0 || parent2.childTicks === null || home === null) continue;
    const had = ended.reduce((n, p) => n + p.cpuTicks + (p.childTicks ?? 0), 0);
    count2(home, -had);
    const later = second.table.get(ppid);
    const grew = later === void 0 || later.childTicks === null ? null : later.childTicks - parent2.childTicks;
    const waited = lived(ppid) && later?.state !== "Z" && grew !== null && grew >= had;
    for (const p of ended) {
      if (waited) reapedBy.set(p.pid, home);
      else unsure.add(rows.has(p.pid) ? p.pid : home);
    }
  }
  for (const [pid, after] of second.table) {
    if (first.table.get(pid)?.startTicks === after.startTicks) continue;
    count2(homeAfter(pid), after.cpuTicks + (after.childTicks ?? 0));
  }
  const costs = /* @__PURE__ */ new Map();
  for (const pid of pids3) {
    const before = first.table.get(pid);
    const after = second.table.get(pid);
    const now = before === void 0 || after?.startTicks === before.startTicks ? after : void 0;
    const last = now ?? before;
    if (last === void 0) continue;
    const own = now === void 0 ? null : now.cpuTicks - (before?.cpuTicks ?? now.cpuTicks);
    const ticks = own === null || own < 0 ? null : own + Math.max(0, counted2.get(pid) ?? 0);
    const ended = now === void 0 || now.state === "Z";
    const memory = ended ? null : source.memory(pid);
    costs.set(pid, {
      cpuPct: ticks === null || windowMs <= 0 ? null : ticksToMs(ticks, clockTicks) / windowMs * 100,
      cpuMs: ticksToMs(last.cpuTicks, clockTicks),
      privateBytes: memory?.bytes ?? null,
      swapBytes: memory?.swapBytes ?? null,
      reapedBy: reapedBy.get(pid) ?? null,
      reaperUnknown: unsure.has(pid),
      left: ended,
      childCpuUnread: ticks !== null && now?.childTicks === null
    });
  }
  return costs;
};
function sumCosts(costs) {
  const sum = (value, out) => {
    const known = costs.flatMap((c) => value(c) ?? []);
    const skipped = costs.filter(out).length;
    const total = known.length === 0 && skipped > 0 ? null : known.reduce((a, b) => a + b, 0);
    return { total, skipped };
  };
  const cpu = sum(
    (c) => c.cpuPct,
    (c) => c.cpuPct === null ? c.reapedBy === null : c.reaperUnknown || c.childCpuUnread
  );
  const memory = sum(
    (c) => c.privateBytes,
    (c) => c.privateBytes === null && !c.left
  );
  const swap = sum(
    (c) => c.swapBytes,
    (c) => c.swapBytes === null && !c.left
  );
  return {
    cpuPct: cpu.total,
    cpuMs: costs.reduce((a, c) => a + c.cpuMs, 0),
    privateBytes: memory.total,
    swapBytes: swap.total,
    skipped: { cpuPct: cpu.skipped, privateBytes: memory.skipped, swapBytes: swap.skipped }
  };
}

// src/core/ps/work.ts
import { existsSync as existsSync3, statSync as statSync3 } from "node:fs";
import { DatabaseSync as DatabaseSync5 } from "node:sqlite";

// src/core/daemon/last-use.ts
function daemonUsedMetaKey(worktreeId) {
  return worktreeMetaKey("daemonUsed", worktreeId);
}
function readDaemonUsed(value, startedAt) {
  if (value === null) return null;
  let parsed3;
  try {
    parsed3 = JSON.parse(value);
  } catch {
    return null;
  }
  if (!isRecord(parsed3) || parsed3.v !== 1) return null;
  const { usedAt, activeAt } = parsed3;
  if (!isEpochMs(usedAt) || !isEpochMs(activeAt) || usedAt < startedAt) return null;
  return { usedAt, activeAt };
}
function isEpochMs(value) {
  return typeof value === "number" && Number.isSafeInteger(value) && value >= 0;
}

// src/core/daemon/policy.ts
import { join as join16 } from "node:path";

// src/core/keys/glob.ts
function globToRegExp(glob) {
  if (glob.startsWith("!")) throw new Error(`squeal: negated input glob is not supported: ${glob}`);
  if (glob.startsWith("/")) throw new Error(`squeal: input glob must be relative: ${glob}`);
  const source = glob.startsWith("./") ? glob.slice(2) : glob;
  return new RegExp(`^${compile(source, glob)}$`, "s");
}
function compileInputGlob(glob) {
  if (!glob.startsWith("!")) return { negated: false, pattern: globToRegExp(glob) };
  const rest2 = glob.slice(1);
  if (rest2 === "") throw new Error(`squeal: negated input glob names no path: ${glob}`);
  return { negated: true, pattern: globToRegExp(rest2) };
}
function createInputMatcher(globs4) {
  if (globs4.length === 0) return () => false;
  const compiled = globs4.map(compileInputGlob);
  if (!compiled.some((glob) => glob.negated)) {
    const patterns = compiled.map((glob) => glob.pattern);
    return (path) => patterns.some((pattern) => pattern.test(path));
  }
  return (path) => {
    for (let i = compiled.length - 1; i >= 0; i--) {
      const glob = compiled[i];
      if (glob.pattern.test(path)) return !glob.negated;
    }
    return false;
  };
}
function compile(glob, original) {
  let out = "";
  let i = 0;
  while (i < glob.length) {
    const char = glob[i];
    if (char === "*") {
      if (glob[i + 1] === "*") {
        const atStart = i === 0 || glob[i - 1] === "/";
        const atEnd = i + 2 === glob.length || glob[i + 2] === "/";
        if (atStart && atEnd) {
          if (i + 2 === glob.length) out += ".+";
          else out += "(?:.+/)?";
          i += 3;
          continue;
        }
      }
      out += "[^/]*";
      i += glob[i + 1] === "*" ? 2 : 1;
    } else if (char === "?") {
      out += "[^/]";
      i++;
    } else if (char === "[") {
      const end = glob.indexOf("]", i + 2);
      if (end === -1) throw new Error(`squeal: unclosed [ in input glob: ${original}`);
      let body = glob.slice(i + 1, end);
      const negated = body.startsWith("!");
      if (negated) body = body.slice(1);
      out += `[${negated ? "^/" : ""}${body.replace(/[\\\]]/g, "\\$&")}]`;
      i = end + 1;
    } else if (char === "{") {
      const end = matchingBrace(glob, i, original);
      const alternatives = splitTopLevel(glob.slice(i + 1, end));
      out += `(?:${alternatives.map((alt) => compile(alt, original)).join("|")})`;
      i = end + 1;
    } else {
      out += char.replace(/[.+^$()|\\{}\]]/, "\\$&");
      i++;
    }
  }
  return out;
}
function matchingBrace(glob, open, original) {
  let depth = 0;
  for (let i = open; i < glob.length; i++) {
    if (glob[i] === "{") depth++;
    else if (glob[i] === "}" && --depth === 0) return i;
  }
  throw new Error(`squeal: unclosed { in input glob: ${original}`);
}
function splitTopLevel(body) {
  const parts = [];
  let depth = 0;
  let start = 0;
  for (let i = 0; i < body.length; i++) {
    if (body[i] === "{") depth++;
    else if (body[i] === "}") depth--;
    else if (body[i] === "," && depth === 0) {
      parts.push(body.slice(start, i));
      start = i + 1;
    }
  }
  parts.push(body.slice(start));
  return parts;
}

// src/core/types/scheduler.ts
var TESTS_GROUP = "tests";

// src/core/daemon/check-groups.ts
var CHECK_MOMENTS = ["edit", "pause", "stop", "commit", "manual"];
var CHECK_RUNNERS = ["vitest", "nodeTest", "pytest"];
var DEFAULT_GROUP_NAMES = ["tests", "slow"];
var NO_LIMITS = {
  maxParallel: null,
  maxWorkers: null,
  priority: "normal",
  deferUnderLoad: null
};
function defaultGroups(policy) {
  const { slow, stop } = policy;
  const slowProjects = listedKinds(policy).flatMap((kind) => {
    if (kind === "jest") return [];
    const runner = RUNNER_KINDS[kind].key;
    return projectsOf(policy, kind).filter((p) => p.slow === true).map((p) => ({ runner, name: p.name }));
  });
  const marked = (isSlow) => ({
    kind: "marked",
    slow: isSlow,
    include: slow.include,
    projects: slowProjects
  });
  const continuous = slow.trigger === "continuous";
  const slowAt = continuous ? "edit" : stop.requireSlowSuite ? "stop" : "pause";
  return [
    {
      name: "tests",
      index: null,
      at: "edit",
      stopRequires: false,
      after: [],
      quietMs: 0,
      limits: NO_LIMITS,
      select: marked(false)
    },
    {
      name: "slow",
      index: null,
      at: slowAt,
      stopRequires: stop.requireSlowSuite,
      after: ["tests"],
      quietMs: continuous ? slow.quietMs : 0,
      limits: {
        maxParallel: slow.maxParallel,
        maxWorkers: slow.maxWorkers,
        priority: "low",
        deferUnderLoad: { maxLoadPerCpu: slow.maxLoadPerCpu, maxDeferMs: slow.maxDeferMs }
      },
      select: marked(true)
    }
  ];
}
function resolveGroups(policy) {
  return [...policy.checks.map(resolveEntry), ...defaultGroups(policy)];
}
function resolveEntry(group, index) {
  const given2 = group.limits ?? {};
  const defer = given2.deferUnderLoad;
  return {
    name: group.name,
    index,
    at: group.at,
    ...group.description === void 0 ? {} : { description: group.description },
    stopRequires: group.at === "stop",
    after: group.after ?? [],
    quietMs: group.quietMs ?? 0,
    limits: {
      maxParallel: given2.maxParallel ?? null,
      maxWorkers: given2.maxWorkers ?? null,
      priority: given2.priority ?? "normal",
      deferUnderLoad: defer === void 0 ? null : {
        maxLoadPerCpu: defer.maxLoadPerCpu ?? DEFER_DEFAULTS.maxLoadPerCpu,
        maxDeferMs: defer.maxDeferMs ?? DEFER_DEFAULTS.maxDeferMs
      }
    },
    select: "lint" in group ? { kind: "lint", tools: group.lint === true ? null : group.lint } : {
      kind: "tests",
      runner: group.runner,
      project: group.project ?? null,
      tests: group.tests ?? null
    }
  };
}
var DEFER_DEFAULTS = { maxLoadPerCpu: 1, maxDeferMs: 6e5 };
function groupOf(groups2, check) {
  return groups2.find((group) => selects(group.select, check)) ?? null;
}
function selects(selector, check) {
  switch (selector.kind) {
    case "lint":
      return check.kind === "lint" && (selector.tools?.includes(check.tool) ?? true);
    case "tests":
      return check.kind === "test" && check.runner === selector.runner && (selector.project === null || check.project === selector.project) && (selector.tests === null || matcher(selector.tests)(check.path));
    case "marked":
      return check.kind === "test" && markedSlow(selector, check) === selector.slow;
  }
}
function markedSlow(selector, check) {
  return selector.projects.some((p) => p.runner === check.runner && p.name === check.project) || matcher(selector.include)(check.path);
}
var matchers = /* @__PURE__ */ new WeakMap();
function matcher(globs4) {
  let match = matchers.get(globs4);
  if (match === void 0) {
    match = createInputMatcher(globs4);
    matchers.set(globs4, match);
  }
  return match;
}

// src/core/keys/reverse-index.ts
function testFileId(ref2) {
  return `${ref2.project}\0${ref2.path}`;
}

// src/core/scheduler/slow.ts
var groupViews = /* @__PURE__ */ new WeakMap();
function groupView(policy) {
  let view = groupViews.get(policy);
  if (view === void 0) {
    const groups2 = resolveGroups(policy);
    const owners = /* @__PURE__ */ new Map();
    const of = (ref2) => {
      const id = testFileId(ref2);
      let owner = owners.get(id);
      if (owner === void 0) {
        const check = { kind: "test", runner: runnerOf(policy, ref2.project), ...ref2 };
        owner = groupOf(groups2, check) ?? fallback(groups2);
        owners.set(id, owner);
      }
      return owner;
    };
    view = { groups: groups2, of };
    groupViews.set(policy, view);
  }
  return view;
}
function fallback(groups2) {
  const tests2 = groups2.find((group) => group.index === null && group.name === TESTS_GROUP);
  if (tests2 === void 0) throw new Error("the default tests group is missing");
  return tests2;
}
function runnerOf(policy, project) {
  return RUNNER_KINDS[kindOfProject(policy, project)].key;
}

// src/core/scheduler/deferred-keying.ts
var EAGER_MOMENTS = /* @__PURE__ */ new Set(["edit", "pause"]);
function runnerKeyingDeferred(policy, runner) {
  const entries = entryNames(policy, runner);
  if (entries !== null && entries.length === 0) return true;
  const taken = /* @__PURE__ */ new Set();
  for (const group of groupView(policy).groups) {
    if (!ownsAny(group, runner)) continue;
    if (EAGER_MOMENTS.has(group.at)) return false;
    const { select } = group;
    if (select.kind !== "tests" || select.tests !== null) continue;
    if (select.project === null) return true;
    taken.add(select.project);
    if (entries?.every((name2) => taken.has(name2))) return true;
  }
  return true;
}
function keyingDeferred(policy) {
  return CHECK_RUNNERS.every((runner) => runnerKeyingDeferred(policy, runner));
}
function ownsAny(group, runner) {
  const { select } = group;
  if (select.kind === "lint") return false;
  if (select.kind === "tests") return select.runner === runner;
  return true;
}
function entryNames(policy, runner) {
  for (const kind of KINDS) {
    if (kind === "vitest") continue;
    if (RUNNER_KINDS[kind].key === runner) {
      return projectsOf(policy, kind).map((entry) => entry.name);
    }
  }
  return null;
}

// src/core/types/policy.ts
var DEFAULT_POLICY = {
  interrupt: { onRegression: true },
  stop: {
    blockOnKnownFailures: false,
    requireFullSuite: false,
    waitMs: 0,
    requireSlowSuite: false,
    slowWaitMs: 12e4,
    maxHolds: 1
  },
  checks: [],
  testCommand: { denyWhenCurrent: false },
  baseline: { onStart: "lookup-only" },
  inputs: [],
  runtimeFiles: [],
  observe: { runtimeInputs: true },
  env: { allowlist: [] },
  runner: {
    tierSize: 4,
    backlogTierSize: 200,
    timeoutMs: 6e5,
    hostIdleMinutes: null,
    nice: 10
  },
  nodeTest: [],
  pytest: [],
  jest: [],
  containers: {},
  vitest: { excludeProjects: [], exclude: [] },
  slow: {
    include: [],
    maxWorkers: 2,
    maxLoadPerCpu: 1,
    maxDeferMs: 6e5,
    maxParallel: 4,
    rank: "tokens",
    trigger: "continuous",
    quietMs: 3e3
  },
  delivery: { uncoveredEdits: true },
  daemon: { idleExitMinutes: 60, unusedExitMinutes: 30 },
  store: { retentionDays: 7, maxSizeMb: null },
  complexity: {
    enabled: true,
    threshold: 20,
    include: ["**/*.{ts,tsx,mts,cts,js,jsx,mjs,cjs,py}"],
    exclude: ["**/dist/**", "**/build/**", "**/vendor/**", "**/*.min.js"],
    maxFileBytes: 524288,
    blocking: false
  },
  coverage: { enabled: true, untested: true, exclude: [], children: false },
  crap: { enabled: true, threshold: 30 },
  lint: {
    enabled: false,
    include: ["**"],
    exclude: [],
    blocking: false,
    tools: ["eslint", "oxlint"]
  },
  gate: { groups: null },
  ci: { proof: { ignore: [] } },
  shared: { ref: null, lookAgain: { everySeconds: 30, forSeconds: 600 } },
  node: "project",
  requires: { commands: [] },
  remote: {
    allowed: true,
    needsRepository: [],
    alwaysLocal: [],
    ignoredInputs: "here",
    setup: null
  }
};

// src/core/daemon/policy-node-test.ts
import { isAbsolute as isAbsolute6, posix } from "node:path";
function compiles(globs4) {
  for (const glob of globs4) {
    try {
      globToRegExp(glob);
    } catch (error) {
      return { problem: `has a glob Squeal cannot use: ${error.message}` };
    }
  }
  return null;
}
var boolean = (v) => typeof v === "boolean" ? null : "true or false";
var nonEmptyString = (v) => typeof v === "string" && v.length > 0 ? null : "a non-empty string";
var strings = (v) => Array.isArray(v) && v.every((s) => typeof s === "string") ? null : "an array of strings";
var globs = (v) => Array.isArray(v) && v.length > 0 && v.every((s) => typeof s === "string") ? compiles(v) : "a non-empty array of strings";
var variables = (v) => isRecord(v) && Object.values(v).every((s) => typeof s === "string") ? null : "an object from variable name to string";
var insideRoot = (v) => {
  if (typeof v !== "string") return "a path inside the worktree, relative to its root";
  const normal = posix.normalize(v.replaceAll("\\", "/"));
  return isAbsolute6(v) || normal === ".." || normal.startsWith("../") ? "a path inside the worktree, relative to its root" : null;
};
var PREPARE_SHAPE = "{ command: [executable, ...arguments], timeoutSeconds?: seconds }";
var prepare = (v) => {
  if (!isRecord(v)) return PREPARE_SHAPE;
  const unknown = Object.keys(v).find((key) => key !== "command" && key !== "timeoutSeconds");
  if (unknown !== void 0) {
    return { problem: `has an unknown key "${unknown}"; it takes ${PREPARE_SHAPE}` };
  }
  const { command: command2, timeoutSeconds } = v;
  const list = Array.isArray(command2) && command2.every((s) => typeof s === "string");
  if (!list || command2.length === 0 || command2[0] === "") {
    return {
      problem: `has a command that is not a list with an executable first: ${JSON.stringify(command2)}; it takes ${PREPARE_SHAPE}`
    };
  }
  const positive = typeof timeoutSeconds === "number" && Number.isFinite(timeoutSeconds) && timeoutSeconds > 0;
  if (timeoutSeconds !== void 0 && !positive) {
    return {
      problem: `has a timeoutSeconds that is not a positive number: ${JSON.stringify(timeoutSeconds)}`
    };
  }
  return null;
};
var FIELDS = {
  name: nonEmptyString,
  cwd: insideRoot,
  node: nonEmptyString,
  argv: strings,
  env: variables,
  include: globs,
  exclude: globs,
  slow: boolean,
  prepare,
  container: nonEmptyString
};
var REQUIRED = /* @__PURE__ */ new Set(["name", "include"]);
function nodeTestProjects(value, path) {
  return projectEntries(value, path, FIELDS, REQUIRED, withDefaults);
}
function withDefaults(entry) {
  return { ...entry, argv: entry.argv ?? [], env: entry.env ?? {} };
}
function projectEntries(value, path, fields, required, withDefaults5, check) {
  if (!Array.isArray(value)) return "an array of projects";
  const kept2 = [];
  const problems = [];
  value.forEach((entry, index) => {
    const at = `${path}[${index}]`;
    const problem = entryProblem(entry, at, kept2, fields, required, check);
    if (problem === null) kept2.push(withDefaults5(entry));
    else problems.push(problem);
  });
  return { kept: kept2, problems };
}
function entryProblem(entry, at, kept2, fields, required, check) {
  if (!isRecord(entry))
    return `"${at}" must be an object, got ${JSON.stringify(entry)}; it is skipped`;
  const named3 = nonEmptyString(entry.name) === null ? entry.name : null;
  const skipped = named3 === null ? "it is skipped" : `project ${JSON.stringify(named3)} is skipped`;
  for (const key of Object.keys(entry)) {
    if (!Object.hasOwn(fields, key)) return `unknown key "${at}.${key}"; ${skipped}`;
  }
  for (const [key, field] of Object.entries(fields)) {
    const given2 = entry[key];
    if (given2 === void 0 && !required.has(key)) continue;
    const expected = field(given2);
    if (expected === null) continue;
    const why = typeof expected === "object" ? expected.problem : `must be ${expected}, got ${given2 === void 0 ? "undefined" : JSON.stringify(given2)}`;
    return `"${at}.${key}" ${why}; ${skipped}`;
  }
  const across = check?.(entry) ?? null;
  if (across !== null) return `"${at}.${across.key}" ${across.problem}; ${skipped}`;
  if (kept2.some((project) => project.name === named3)) {
    return `"${at}.name" repeats ${JSON.stringify(named3)} of an earlier project; it is skipped`;
  }
  return null;
}

// src/core/daemon/policy-checks.ts
var show = (value) => value === void 0 ? "undefined" : JSON.stringify(value);
var must = (expected, ok) => (value, path) => ok(value) ? null : `"${path}" must be ${expected}, got ${show(value)}`;
var oneOf2 = (values, hint = "") => must(
  `one of ${values.map((v) => `"${v}"`).join(", ")}${hint}`,
  (v) => values.includes(v)
);
var isNumber = (v) => typeof v === "number" && Number.isFinite(v);
var positiveInteger2 = must("a positive integer", (v) => Number.isInteger(v) && v > 0);
var atLeastZero = must("a number >= 0", (v) => isNumber(v) && v >= 0);
var aboveZero = must("a number > 0", (v) => isNumber(v) && v > 0);
var NAME = /^[A-Za-z0-9][A-Za-z0-9_-]*$/;
var name = must(
  "a name of letters, digits, - and _",
  (v) => typeof v === "string" && NAME.test(v)
);
var names2 = must(
  "an array of group names",
  (v) => Array.isArray(v) && v.every((s) => typeof s === "string")
);
var DESCRIPTION_MAX_CHARS = 200;
var description = must(
  `one line of 1 to ${DESCRIPTION_MAX_CHARS} characters`,
  (v) => typeof v === "string" && v.trim().length > 0 && v.length <= DESCRIPTION_MAX_CHARS && !/[\r\n]/.test(v)
);
var tests = (value, path) => {
  const wrong = must(
    "a non-empty array of strings",
    (v) => Array.isArray(v) && v.length > 0 && v.every((s) => typeof s === "string")
  )(value, path);
  if (wrong !== null) return wrong;
  const bad = compiles(value);
  return bad === null ? null : `"${path}" ${bad.problem}`;
};
var lint = must(
  `true, or a non-empty array of "eslint" and "oxlint"`,
  (v) => v === true || Array.isArray(v) && v.length > 0 && v.every((s) => s === "eslint" || s === "oxlint")
);
var object = (rules) => (value, path) => {
  if (!isRecord(value)) return `"${path}" must be an object, got ${show(value)}`;
  for (const key of Object.keys(value)) {
    if (!Object.hasOwn(rules, key)) return `unknown key "${path}.${key}"`;
  }
  for (const [key, rule] of Object.entries(rules)) {
    if (value[key] === void 0) continue;
    const problem = rule(value[key], `${path}.${key}`);
    if (problem !== null) return problem;
  }
  return null;
};
var limits = object({
  maxParallel: positiveInteger2,
  maxWorkers: positiveInteger2,
  priority: oneOf2(["normal", "low"]),
  deferUnderLoad: object({ maxLoadPerCpu: aboveZero, maxDeferMs: atLeastZero })
});
var moment = oneOf2(CHECK_MOMENTS);
var COMMON = {
  name,
  at: moment,
  description,
  after: names2,
  quietMs: atLeastZero,
  limits
};
var JEST_RUNNER_HINT = 'Jest is supported through the top-level "jest" project list, not "checks[].runner"';
var runnerRule = oneOf2(CHECK_RUNNERS);
var jestRunnerRule = oneOf2(CHECK_RUNNERS, `; ${JEST_RUNNER_HINT}`);
var TEST_RULES = object({
  ...COMMON,
  runner: (value, path) => (value === "jest" ? jestRunnerRule : runnerRule)(value, path),
  project: must("a non-empty string", (v) => typeof v === "string" && v.length > 0),
  tests
});
var LINT_RULES = object({ name, at: moment, description, lint });
var TEST_ONLY = ["project", "tests"];
var TEST_GROUP_ONLY = ["after", "quietMs", "limits"];
function checkGroups(value) {
  if (!Array.isArray(value)) return "an array of check groups";
  const kept2 = [];
  const problems = [];
  value.forEach((entry, index) => {
    const at = `checks[${index}]`;
    const problem = entryProblem2(entry, at) ?? nameProblem(entry, at, kept2);
    if (problem === null) kept2.push(entry);
    else problems.push(problem);
  });
  return { kept: kept2, problems };
}
function nameProblem(entry, at, kept2) {
  if (DEFAULT_GROUP_NAMES.includes(entry.name)) {
    return `"${at}.name" is "${entry.name}", the name of a default group; it is left out`;
  }
  if (kept2.some((group) => group.name === entry.name)) {
    return `"${at}.name" repeats "${entry.name}" of an earlier group; it is left out`;
  }
  return null;
}
function entryProblem2(entry, at) {
  if (!isRecord(entry)) return `"${at}" must be an object, got ${show(entry)}; it is left out`;
  const problem = shapeProblem(entry, at);
  return problem === null ? null : `${problem}; ${leftOut(entry)}`;
}
function shapeProblem(entry, at) {
  const isTest = entry.runner !== void 0;
  const isLint = entry.lint !== void 0;
  if (isTest && isLint) return `"${at}" has both "runner" and "lint"; a group has one`;
  if (!isTest && !isLint) return `"${at}" has neither "runner" nor "lint"; a group needs one`;
  if (isLint) {
    const testKey = TEST_ONLY.find((key) => entry[key] !== void 0);
    if (testKey !== void 0) return `"${at}.${testKey}" needs "runner"; a lint group has none`;
    const unbuilt = TEST_GROUP_ONLY.find((key) => entry[key] !== void 0);
    if (unbuilt !== void 0) {
      return `"${at}.${unbuilt}" applies to test groups only; a lint group has "name", "lint", "at" and "description"`;
    }
  }
  for (const key of ["name", "at"]) {
    if (entry[key] === void 0) return `"${at}.${key}" is missing; every group needs one`;
  }
  return (isTest ? TEST_RULES : LINT_RULES)(entry, at);
}
function leftOut(entry) {
  return typeof entry.name === "string" && NAME.test(entry.name) ? `group "${entry.name}" is left out` : "it is left out";
}

// src/core/daemon/policy-checks-settle.ts
function settleChecks(policy) {
  const why = /* @__PURE__ */ new Map();
  for (const group of policy.checks) {
    const problem = keyProblem(policy, group);
    if (problem !== null) why.set(group, problem);
  }
  const defaults = new Map(defaultGroups(policy).map((group) => [group.name, group.at]));
  for (let changed2 = true; changed2; ) {
    const alive = policy.checks.filter((group) => !why.has(group));
    const byName = new Map(alive.map((group) => [group.name, group]));
    const found2 = /* @__PURE__ */ new Map();
    for (const group of alive) {
      const problem = afterProblem(group, byName, defaults, policy.checks) ?? cycleOf(group, byName);
      if (problem !== null) found2.set(group, problem);
    }
    for (const [group, problem] of found2) why.set(group, problem);
    changed2 = found2.size > 0;
  }
  return {
    checks: policy.checks.filter((group) => !why.has(group)),
    problems: policy.checks.flatMap((group) => {
      const problem = why.get(group);
      return problem === void 0 ? [] : [`"checks" group "${group.name}": ${problem}; it is left out`];
    })
  };
}
function keyProblem(policy, group) {
  if ("lint" in group) {
    if (group.lint === true) return null;
    const missing = group.lint.find((tool) => !policy.lint.tools.includes(tool));
    return missing === void 0 ? null : `"lint" names "${missing}", which "lint.tools" does not run`;
  }
  if (group.project === void 0 || group.runner === "vitest") return null;
  const kind = KINDS.find((k) => k !== "vitest" && RUNNER_KINDS[k].key === group.runner);
  if (kind === void 0 || kind === "vitest") return null;
  const projects = projectsOf(policy, kind);
  return projects.some((project) => project.name === group.project) ? null : `"project" names no ${group.runner} project "${group.project}"`;
}
function afterProblem(group, byName, defaults, all2) {
  for (const name2 of group.after ?? []) {
    const named3 = byName.get(name2);
    if (named3 !== void 0 && "lint" in named3) {
      return `"after" names "${name2}", a lint group; a group follows test groups only`;
    }
    const at = named3?.at ?? defaults.get(name2);
    if (at === void 0) {
      return all2.some((other) => other.name === name2) ? `"after" names "${name2}", a group that is left out` : `"after" names no group "${name2}"`;
    }
    if (CHECK_MOMENTS.indexOf(at) > CHECK_MOMENTS.indexOf(group.at)) {
      return `"after" names "${name2}", a group at "${at}", later than its own "${group.at}"`;
    }
  }
  return null;
}
function cycleOf(group, byName) {
  const seen = /* @__PURE__ */ new Set();
  const paths = [[group.name]];
  for (let path = paths.pop(); path !== void 0; path = paths.pop()) {
    for (const next of byName.get(path.at(-1))?.after ?? []) {
      if (next === group.name) return `"after" makes a cycle (${[...path, next].join(" after ")})`;
      if (seen.has(next) || !byName.has(next)) continue;
      seen.add(next);
      paths.push([...path, next]);
    }
  }
  return null;
}

// src/core/daemon/policy-code.ts
var boolean2 = (v) => typeof v === "boolean" ? null : "true or false";
var globs2 = (v) => Array.isArray(v) && v.every((s) => typeof s === "string") ? compiles(v) : "an array of strings";
var aboveZero2 = (v) => typeof v === "number" && Number.isFinite(v) && v > 0 ? null : "a number > 0";
var CODE_SHAPE = {
  complexity: {
    enabled: boolean2,
    threshold: positiveInteger,
    include: globs2,
    exclude: globs2,
    maxFileBytes: positiveInteger,
    blocking: boolean2
  },
  coverage: { enabled: boolean2, untested: boolean2, exclude: globs2, children: boolean2 },
  crap: { enabled: boolean2, threshold: aboveZero2 }
};

// src/core/types/policy-containers.ts
var CONTAINER_TARGET_DEFAULTS = {
  keyMode: "build-content",
  dockerfileInputs: [],
  dependencyServices: [],
  env: {}
};

// src/core/runner-host/remote/tree-wire.ts
import { promisify } from "node:util";
import { gunzip, gzip } from "node:zlib";

// src/core/hash/blob.ts
import { constants } from "node:fs";
var OPEN_FLAGS = constants.O_RDONLY | constants.O_NOFOLLOW | constants.O_NONBLOCK;

// src/core/runner-host/remote/tree-wire.ts
var LOG_BYTES = 2 * 1024 * 1024;
function insideRoot2(path) {
  if (path === "" || path.startsWith("/") || path.includes("\0")) return false;
  const parts = path.split("/");
  if (parts[0] === ".git") return false;
  return parts.every((part) => part !== "" && part !== "." && part !== "..");
}
var zip = promisify(gzip);
var unzip = promisify(gunzip);

// src/core/daemon/policy-remote.ts
var boolean3 = (v) => typeof v === "boolean" ? null : "true or false";
var kept = (key, bad) => (value) => {
  if (!Array.isArray(value) || !value.every((entry) => typeof entry === "string")) {
    return "an array of strings";
  }
  const good = [];
  const problems = [];
  value.forEach((entry, index) => {
    const why = bad(entry);
    if (why === null) good.push(entry);
    else problems.push(`"${key}[${index}]" ${why}; it is left out`);
  });
  return { kept: good, problems };
};
function commandName(entry) {
  return /^[^-\s/\\][^\s/\\]*$/.test(entry) && !new RegExp("\\p{Cc}", "u").test(entry);
}
var nameProblem2 = (entry) => commandName(entry) ? null : `must be a command name such as "git", got ${JSON.stringify(entry)}`;
var commandList = kept("requires.commands", nameProblem2);
function needProblem(entry) {
  if (typeof entry === "string") return nameProblem2(entry);
  const expected = `must be a command name or { "command": "<name>", "version": "<argument>" }, got ${JSON.stringify(entry)}`;
  if (!isRecord(entry) || Object.keys(entry).some((key) => key !== "command" && key !== "version")) {
    return expected;
  }
  const { command: command2, version } = entry;
  if (typeof command2 !== "string" || !commandName(command2)) return expected;
  const argument = typeof version === "string" && version !== "" && !new RegExp("\\p{Cc}", "u").test(version);
  return version === void 0 || argument ? null : expected;
}
var commands = (value) => {
  if (Array.isArray(value)) return commandList(value);
  if (!isRecord(value))
    return "an array of command names, or an object of test-file globs to lists of them";
  const good = {};
  const problems = [];
  for (const [glob, entries] of Object.entries(value)) {
    const at = `"requires.commands.${glob}"`;
    const bad = glob === "*" ? null : compiles([glob])?.problem ?? null;
    if (bad !== null) problems.push(`${at} ${bad}; it is left out`);
    else if (!Array.isArray(entries)) {
      problems.push(
        `${at} must be an array of commands, got ${JSON.stringify(entries)}; it is left out`
      );
    } else {
      good[glob] = entries.filter((entry, index) => {
        const why = needProblem(entry);
        if (why !== null)
          problems.push(`"requires.commands.${glob}[${index}]" ${why}; it is left out`);
        return why === null;
      });
    }
  }
  return { kept: good, problems };
};
var needsRepository = kept("remote.needsRepository", (glob) => compiles([glob])?.problem ?? null);
var alwaysLocal = kept("remote.alwaysLocal", (glob) => compiles([glob])?.problem ?? null);
var ignoredInputs = (value) => value === "here" || value === "refuse" ? null : 'one of "here", "refuse"';
var setup = (value) => value === null || typeof value === "string" && insideRoot2(value) ? null : 'null or a repository-relative path to a script, such as ".squeal/remote-setup.sh"';
var REMOTE_SHAPE = {
  requires: { commands },
  remote: { allowed: boolean3, needsRepository, alwaysLocal, ignoredInputs, setup }
};

// src/core/daemon/policy-containers.ts
function dockerToken(value) {
  return typeof value === "string" && /^[^-\s]\S*$/.test(value) && !new RegExp("\\p{Cc}", "u").test(value);
}
var token = (what) => (v) => dockerToken(v) ? null : `${what} with no space, control character or leading "-"`;
var KEY_MODES = ["build-content", "image-id"];
var keyMode = (v) => KEY_MODES.includes(v) ? null : '"build-content" or "image-id"';
var workdir = (v) => typeof v === "string" && v.startsWith("/") && !new RegExp("\\p{Cc}", "u").test(v) ? null : "an absolute POSIX path such as /app";
var listOf = (what, each) => (v) => Array.isArray(v) && v.every(each) ? null : `an array of ${what}`;
var repositoryPath = (v) => typeof v === "string" && v !== "" && !v.startsWith("\\") && insideRoot(v) === null;
var FIELDS2 = {
  image: token("an image name"),
  network: token("a network name"),
  workdir,
  keyMode,
  dockerfileInputs: listOf("repository-relative paths", repositoryPath),
  dependencyServices: listOf("service names", dockerToken),
  env: variables
};
function targetProblem(entry) {
  if (!isRecord(entry)) return `must be an object, got ${JSON.stringify(entry)}`;
  const unknown = Object.keys(entry).find((key) => !Object.hasOwn(FIELDS2, key));
  if (unknown !== void 0) return `has unknown key "${unknown}"`;
  if (entry.image === void 0) return 'has no "image"';
  for (const [key, field] of Object.entries(FIELDS2)) {
    const given2 = entry[key];
    if (given2 === void 0) continue;
    const expected = field(given2);
    if (expected !== null) {
      const why = typeof expected === "object" ? expected.problem : `must be ${expected}`;
      return `"${key}" ${why}, got ${JSON.stringify(given2)}`;
    }
  }
  return null;
}
function containerTargets(value) {
  if (!isRecord(value)) return "an object from target name to a container target";
  const kept2 = {};
  const problems = [];
  for (const [name2, entry] of Object.entries(value)) {
    const problem = commandName(name2) ? targetProblem(entry) : 'has a name with a space, "/", "\\", control character or leading "-"';
    if (problem === null) {
      kept2[name2] = {
        ...CONTAINER_TARGET_DEFAULTS,
        ...entry
      };
    } else problems.push(`"containers.${name2}" ${problem}; it is left out`);
  }
  return { kept: kept2, problems };
}
var RUNNER_LISTS = ["nodeTest", "pytest", "jest"];
function settleContainers(policy) {
  const problems = [];
  let settled = policy;
  for (const list of RUNNER_LISTS) {
    const projects = policy[list];
    const kept2 = projects.filter((project) => {
      const { container } = project;
      if (container === void 0 || Object.hasOwn(policy.containers, container)) return true;
      problems.push(
        `"${list}" project ${JSON.stringify(project.name)} names container ${JSON.stringify(container)}, which "containers" does not declare; it is skipped`
      );
      return false;
    });
    if (kept2.length !== projects.length) settled = { ...settled, [list]: kept2 };
  }
  return { policy: settled, problems };
}

// src/core/daemon/policy-gate.ts
var groups = (v) => v === null || Array.isArray(v) && v.every((s) => typeof s === "string") ? null : "an array of check-group names, or null";
var GATE_SHAPE = { gate: { groups } };

// src/core/daemon/policy-jest.ts
import { posix as posix2 } from "node:path";
var CONFIG_EXTENSIONS = [
  ".js",
  ".ts",
  ".mjs",
  ".cjs",
  ".mts",
  ".cts",
  ".json"
];
var configPath = (v) => nonEmptyString(v) ?? insideRoot(v);
var positiveInteger3 = (v) => Number.isInteger(v) && v > 0 ? null : "a positive integer";
var FIELDS3 = {
  name: nonEmptyString,
  config: configPath,
  project: nonEmptyString,
  cwd: insideRoot,
  include: globs,
  exclude: globs,
  args: strings,
  env: variables,
  slow: boolean,
  batchSize: positiveInteger3,
  warmMemoryLimitMb: positiveInteger3,
  container: nonEmptyString
};
var REQUIRED2 = /* @__PURE__ */ new Set(["name", "config"]);
function jestProjects(value, path) {
  return projectEntries(value, path, FIELDS3, REQUIRED2, withDefaults2, configFile);
}
function withDefaults2(entry) {
  return {
    ...entry,
    include: entry.include ?? [],
    exclude: entry.exclude ?? [],
    args: entry.args ?? [],
    env: entry.env ?? {}
  };
}
var configFile = (entry) => {
  const config = posix2.basename(entry.config.replaceAll("\\", "/"));
  if (config === "package.json" || CONFIG_EXTENSIONS.includes(posix2.extname(config))) return null;
  return {
    key: "config",
    problem: `must name a Jest config file (${CONFIG_EXTENSIONS.join(", ")}) or a package.json, got ${JSON.stringify(entry.config)}`
  };
};

// src/core/daemon/policy-lint.ts
var boolean4 = (v) => typeof v === "boolean" ? null : "true or false";
var globs3 = (v) => Array.isArray(v) && v.every((s) => typeof s === "string") ? compiles(v) : "an array of strings";
var TOOL_NAMES = ["eslint", "oxlint"];
var tools = (v) => Array.isArray(v) && v.every((s) => TOOL_NAMES.includes(s)) ? null : `an array of ${TOOL_NAMES.join(" and ")}`;
var LINT_SHAPE = {
  lint: { enabled: boolean4, include: globs3, exclude: globs3, blocking: boolean4, tools }
};

// src/core/daemon/policy-node.ts
var node = (v) => v === "project" || v === "session" ? null : '"project" or "session"';
var NODE_SHAPE = { node };

// src/core/daemon/policy-pytest.ts
import { isAbsolute as isAbsolute7, posix as posix3 } from "node:path";
var FIELDS4 = {
  name: nonEmptyString,
  cwd: insideRoot,
  python: nonEmptyString,
  args: strings,
  env: variables,
  include: globs,
  exclude: globs,
  slow: boolean,
  batchSize: positiveInteger4,
  slots,
  container: nonEmptyString
};
var REQUIRED3 = /* @__PURE__ */ new Set(["name", "include"]);
function positiveInteger4(value) {
  return Number.isInteger(value) && value > 0 ? null : "a positive integer";
}
var SLOT_FIELDS = {
  toxParallelEnv: boolean,
  max: positiveInteger4
};
function slots(value) {
  const valid = isRecord(value) && Object.entries(value).every(([k, v]) => SLOT_FIELDS[k]?.(v) === null);
  return valid ? null : "{ toxParallelEnv?: true or false, max?: a positive integer }";
}
function pytestProjects(value, path) {
  return projectEntries(value, path, FIELDS4, REQUIRED3, withDefaults3, pythonInsideRoot);
}
function withDefaults3(entry) {
  return { ...entry, args: entry.args ?? [], env: entry.env ?? {} };
}
var pythonInsideRoot = (entry) => {
  const python = entry.python;
  if (python === void 0 || isAbsolute7(python)) return null;
  const path = posix3.join(entry.cwd ?? ".", python.replaceAll("\\", "/"));
  if (insideRoot(path) === null) return null;
  return {
    key: "python",
    problem: `must stay inside the worktree when relative (absolute only for an environment outside it), got ${JSON.stringify(python)}`
  };
};

// src/core/keys/observed.ts
import { createHash as createHash3 } from "node:crypto";
var ABSENT_LISTING = createHash3("sha1").update("\0absent").digest("hex");
var EMPTY_LISTING = createHash3("sha1").update("\0empty").digest("hex");

// src/core/keys/runtime-files.ts
function normalizeRuntimePath(given2) {
  const path = given2.replaceAll("\\", "/").replace(/^(\.\/)+/, "");
  const parts = path.split("/");
  if (!path || path === "." || path.startsWith("/") || /^[a-z]:/i.test(path) || path.includes("\0") || /[*?{}[\]!]/.test(path) || parts.some((part) => ["..", ".git", "node_modules"].includes(part)) || path.endsWith("/"))
    throw new Error(`invalid exact runtime file: ${given2}`);
  return parts.filter((part) => part !== "" && part !== ".").join("/");
}

// src/core/daemon/policy-runtime.ts
var runtimeFiles = (value) => {
  if (!Array.isArray(value)) return "an array of runtime-file rules";
  const kept2 = [];
  const problems = [];
  for (const [i, rule] of value.entries()) {
    try {
      if (!isRecord(rule)) throw new Error("must be an object");
      const unknown = Object.keys(rule).filter(
        (key) => !["project", "tests", "paths", "createdByRun"].includes(key)
      );
      if (unknown.length) throw new Error(`unknown fields: ${unknown.join(", ")}`);
      if (typeof rule.project !== "string") throw new Error("project must be a string");
      if (rule.createdByRun !== void 0 && typeof rule.createdByRun !== "boolean")
        throw new Error("createdByRun must be a boolean");
      for (const key of ["tests", "paths"]) {
        if (!Array.isArray(rule[key]) || rule[key].length === 0 || !rule[key].every((v) => typeof v === "string" && v.length > 0))
          throw new Error(`${key} must be a nonempty array of nonempty strings`);
      }
      const tests2 = rule.tests.map(
        (glob) => glob.replaceAll("\\", "/").replace(/^(\.\/)+/, "")
      );
      if (tests2.some((glob) => glob.startsWith("!") || glob.includes("\0")))
        throw new Error("invalid test glob");
      const problem = compiles(tests2);
      if (problem !== null)
        throw new Error(typeof problem === "string" ? problem : problem.problem);
      kept2.push({
        project: rule.project,
        tests: tests2,
        paths: [...new Set(rule.paths.map(normalizeRuntimePath))].sort(),
        // Row 026-111: `false` is the default, so a rule spelling it out normalizes as one without it.
        ...rule.createdByRun === true ? { createdByRun: true } : {}
      });
    } catch (error) {
      problems.push(`runtimeFiles[${i}]: ${error.message}`);
    }
  }
  return { kept: kept2, problems };
};

// src/core/daemon/policy-shared.ts
var RESERVED = ["refs/heads", "refs/tags", "refs/remotes"];
var COMPONENT = /^[A-Za-z0-9_-][A-Za-z0-9._-]*$/;
function isSharedRef(prefix) {
  const parts = prefix.split("/");
  if (parts[0] !== "refs" || parts.length < 2) return false;
  if (RESERVED.some((r) => prefix === r || prefix.startsWith(`${r}/`))) return false;
  return parts.slice(1).every((p) => COMPONENT.test(p) && !p.includes("..") && !p.endsWith(".lock"));
}
var ref = (v) => v === null || typeof v === "string" && isSharedRef(v) ? null : 'a ref prefix outside refs/heads, refs/tags and refs/remotes, such as "refs/squeal", or null';
var MAX_LOOK_AGAIN_SECONDS = 2147483;
var seconds = (min) => (v) => Number.isInteger(v) && v >= min && v <= MAX_LOOK_AGAIN_SECONDS ? null : `a whole number from ${min} to ${MAX_LOOK_AGAIN_SECONDS}`;
var SHARED_SHAPE = {
  shared: { ref, lookAgain: { everySeconds: seconds(1), forSeconds: seconds(0) } }
};

// src/core/daemon/policy-slow.ts
function slowInclude(value) {
  if (!Array.isArray(value) || !value.every((glob) => typeof glob === "string")) {
    return "an array of strings";
  }
  const kept2 = [];
  const problems = [];
  value.forEach((glob, index) => {
    const bad = compiles([glob]);
    if (bad === null) kept2.push(glob);
    else problems.push(`"slow.include[${index}]" ${bad.problem}; it is left out`);
  });
  return { kept: kept2, problems };
}

// src/core/daemon/policy.ts
var POLICY_FILE = "squeal.config.json";
var boolean5 = (v) => typeof v === "boolean" ? null : "true or false";
var strings2 = (v) => Array.isArray(v) && v.every((s) => typeof s === "string") ? null : "an array of strings";
var inputs = (v) => {
  const isList = strings2(v) === null;
  if (!isList && !(isRecord(v) && Object.values(v).every((globs4) => strings2(globs4) === null))) {
    return "an array of strings, or an object from test-file glob to an array of strings";
  }
  const rules = isList ? [v] : Object.values(v);
  const keys = compiles(isList ? [] : Object.keys(v));
  if (keys !== null) return keys;
  for (const globs4 of rules) {
    const problem = compilesInputGlobs(globs4);
    if (problem !== null) return { problem };
  }
  return null;
};
function compilesInputGlobs(globs4) {
  for (const glob of globs4) {
    try {
      compileInputGlob(glob);
    } catch (error) {
      return `has a glob Squeal cannot use: ${error.message}`;
    }
  }
  return null;
}
var proofIgnore = (v) => {
  if (strings2(v) !== null) return "an array of strings";
  const problem = compilesInputGlobs(v);
  return problem === null ? null : { problem };
};
var atLeastZero2 = (v) => isNumber2(v) && v >= 0 ? null : "a number >= 0";
var aboveZero3 = (v) => isNumber2(v) && v > 0 ? null : "a number > 0";
var runnerNice = (v) => Number.isInteger(v) && v >= 0 && v <= 19 ? null : "an integer from 0 to 19";
var orNull = (leaf) => (v) => {
  const expected = v === null ? null : leaf(v);
  return expected === null || typeof expected === "object" ? expected : `${expected}, or null`;
};
var oneOf3 = (...values) => (v) => values.includes(v) ? null : `one of ${values.map((s) => `"${s}"`).join(", ")}`;
var SHAPE = {
  interrupt: { onRegression: boolean5 },
  stop: {
    blockOnKnownFailures: boolean5,
    requireFullSuite: boolean5,
    waitMs: atLeastZero2,
    requireSlowSuite: boolean5,
    slowWaitMs: atLeastZero2,
    // Spec 019 D4 step 3.
    maxHolds: positiveInteger
  },
  // Spec 019 D1.
  checks: checkGroups,
  testCommand: { denyWhenCurrent: boolean5 },
  baseline: { onStart: oneOf3("lookup-then-run-missing", "lookup-only") },
  inputs,
  runtimeFiles,
  observe: { runtimeInputs: boolean5 },
  env: { allowlist: strings2 },
  runner: {
    tierSize: positiveInteger,
    backlogTierSize: positiveInteger,
    timeoutMs: orNull(positiveInteger),
    // Spec 021 D20.4 (row 021-26).
    hostIdleMinutes: orNull(hostIdleMinutes),
    // Spec 001 D11 (row 025-46).
    nice: runnerNice
  },
  nodeTest: (v) => nodeTestProjects(v, "nodeTest"),
  pytest: (v) => pytestProjects(v, "pytest"),
  // Spec 028 D1 (row 028-05).
  jest: (v) => jestProjects(v, "jest"),
  // Spec 027 D4 (row 027-04).
  containers: containerTargets,
  vitest: { excludeProjects: strings2, exclude: (v) => strings2(v) ?? compiles(v) },
  slow: {
    include: slowInclude,
    maxWorkers: positiveInteger,
    maxLoadPerCpu: aboveZero3,
    maxDeferMs: atLeastZero2,
    maxParallel: positiveInteger,
    rank: oneOf3("tokens", "duration"),
    // Spec 004 D2, D7 as amended 2026-10-18 (row 004-80).
    trigger: oneOf3("continuous", "idle"),
    quietMs: atLeastZero2
  },
  delivery: { uncoveredEdits: boolean5 },
  daemon: {
    idleExitMinutes: aboveZero3,
    unusedExitMinutes: aboveZero3,
    // Spec 023 D7.4 (row 023-40).
    maxCommitDaemons: orNull(positiveInteger)
  },
  store: { retentionDays: atLeastZero2, maxSizeMb: orNull(aboveZero3) },
  // Spec 018 D41 (row 018-90).
  ci: { proof: { ignore: proofIgnore } },
  ...CODE_SHAPE,
  ...LINT_SHAPE,
  ...SHARED_SHAPE,
  ...REMOTE_SHAPE,
  ...GATE_SHAPE,
  ...NODE_SHAPE,
  // Spec 025 Wave 9 (row 025-38).
  watcher: { legacy: boolean5 }
};
function loadPolicy(root) {
  const loaded = loadConfigFile(join16(root, POLICY_FILE), SHAPE, UNSET_EXITS);
  const last = lastPolicies.get(root);
  if (last?.loaded === loaded) return last.policy;
  const policy = settle(loaded);
  lastPolicies.set(root, { loaded, policy });
  return policy;
}
var lastPolicies = /* @__PURE__ */ new Map();
function settle(loaded) {
  const named3 = settleJestNames(loaded.value);
  const contained = settleContainers(named3.policy);
  const settled = settleChecks(contained.policy);
  return {
    policy: withExits(
      settled.problems.length === 0 ? contained.policy : { ...contained.policy, checks: settled.checks }
    ),
    problems: [...loaded.problems, ...named3.problems, ...contained.problems, ...settled.problems],
    ...loaded.unparsed === true ? { unparsed: true } : {},
    ...loaded.unknownKeys === void 0 ? {} : { unknownKeys: loaded.unknownKeys }
  };
}
function settleJestNames(policy) {
  if (policy.jest.length === 0) return { policy, problems: [] };
  const taken = new Set([...policy.nodeTest, ...policy.pytest].map((project) => project.name));
  const problems = [];
  const jest = policy.jest.filter((project) => {
    if (!taken.has(project.name)) return true;
    problems.push(
      `"jest" project ${JSON.stringify(project.name)} has the name of another project, and names are unique across runners; it is skipped`
    );
    return false;
  });
  return { policy: jest.length === policy.jest.length ? policy : { ...policy, jest }, problems };
}
var UNSET_EXITS = {
  ...DEFAULT_POLICY,
  daemon: { ...DEFAULT_POLICY.daemon, idleExitMinutes: Number.NaN, unusedExitMinutes: Number.NaN }
};
function withExits(policy) {
  const { idleExitMinutes: idle, unusedExitMinutes: unused } = policy.daemon;
  const defaults = DEFAULT_POLICY.daemon;
  const set = { idleExitMinutes: !Number.isNaN(idle), unusedExitMinutes: !Number.isNaN(unused) };
  const daemon = {
    ...policy.daemon,
    idleExitMinutes: set.idleExitMinutes ? idle : defaults.idleExitMinutes,
    unusedExitMinutes: set.unusedExitMinutes ? unused : defaults.unusedExitMinutes,
    ...set.idleExitMinutes || set.unusedExitMinutes ? { set } : {}
  };
  return { ...policy, daemon };
}
var EDIT_FREE_UNUSED_EXIT_MINUTES = 2;
function daemonExits(policy) {
  const { idleExitMinutes: idle, unusedExitMinutes: unused, set } = policy.daemon;
  const defaults = DEFAULT_POLICY.daemon;
  const derive = (key, value) => set?.[key] !== true && value === defaults[key] && keyingDeferred(policy);
  const unusedExitMinutes = derive("unusedExitMinutes", unused) ? EDIT_FREE_UNUSED_EXIT_MINUTES : unused;
  const idleExitMinutes = derive("idleExitMinutes", idle) ? Math.min(idle, unusedExitMinutes) : idle;
  return { idleExitMinutes, unusedExitMinutes };
}
function readPolicy(root) {
  return loadPolicy(root).policy;
}
function isNumber2(value) {
  return typeof value === "number" && Number.isFinite(value);
}

// src/core/slow/state.ts
var WAITS = /* @__PURE__ */ new Set(["fast", "idle", "slot", "pool", "load"]);
var SLOT_WAITS = /* @__PURE__ */ new Set(["held", "turn", "in use", "free"]);
function slotAtOf(value) {
  if (typeof value !== "object" || value === null) return void 0;
  const { dir, permits } = value;
  if (typeof dir !== "string" || typeof permits !== "number" || !(permits >= 1)) return void 0;
  return { dir, permits };
}
function toSlowActivity(value) {
  if (value === null) return null;
  if (typeof value !== "object") return void 0;
  const v = value;
  if (v.kind === "waiting" && WAITS.has(v.for)) {
    const wait = v.for;
    const slot2 = wait === "slot" && SLOT_WAITS.has(v.slot) ? v.slot : void 0;
    const at = slot2 === void 0 ? void 0 : slotAtOf(v.slotAt);
    return {
      kind: "waiting",
      for: wait,
      ...slot2 === void 0 ? {} : { slot: slot2 },
      ...at === void 0 ? {} : { slotAt: at }
    };
  }
  if (v.kind === "running" && typeof v.path === "string" && typeof v.since === "number") {
    const last = typeof v.lastDurationMs === "number" ? v.lastDurationMs : null;
    const paths = Array.isArray(v.paths) ? v.paths : [];
    const several = paths.length > 1 && paths.every((p) => typeof p === "string");
    return {
      kind: "running",
      path: v.path,
      ...several ? { paths } : {},
      since: v.since,
      lastDurationMs: last
    };
  }
  return void 0;
}

// src/core/ps/work.ts
var BUSY_TIMEOUT_MS = 100;
var READS_SCHEMA = 1;
var readWork = (source, table, daemons) => {
  const work = /* @__PURE__ */ new Map();
  const unknown = [];
  const namespace = source.pidNamespace();
  const ownStart = ownStartOn(source);
  for (const [path, group] of byStore(daemons)) {
    const store = openReadOnly(path);
    if (typeof store === "string") {
      for (const d of group) unknown.push({ what: `daemon ${d.row.pid} work`, why: store });
      continue;
    }
    const { db, file } = store;
    const read = /* @__PURE__ */ new Map();
    const named3 = [];
    let runs;
    const runsOf = (id) => {
      runs ??= openRuns(db);
      return runs.get(id) ?? [];
    };
    try {
      db.exec("BEGIN");
      for (const d of group) {
        try {
          read.set(d.row.pid, readOne(db, d, runsOf, table, namespace, ownStart, named3));
        } catch (error) {
          const why = `its store ${path} cannot be read: ${message(error)}`;
          named3.push({ what: `daemon ${d.row.pid} work`, why });
        }
      }
      db.exec("COMMIT");
    } finally {
      db.close();
    }
    if (file !== null && changed(path, file)) {
      const why = `its store ${path} changed while it was read without its WAL`;
      for (const d of group) unknown.push({ what: `daemon ${d.row.pid} work`, why });
      continue;
    }
    for (const [pid, w] of read) work.set(pid, w);
    unknown.push(...named3);
  }
  return { work, unknown };
};
function byStore(daemons) {
  const stores = /* @__PURE__ */ new Map();
  for (const d of daemons) {
    if (d.storePath === null || d.worktreeId === null || d.holdsLock === false) continue;
    stores.set(d.storePath, [...stores.get(d.storePath) ?? [], d]);
  }
  return stores;
}
function openReadOnly(path) {
  let db;
  try {
    const file = statSync3(path, { bigint: true });
    const wal = statSync3(`${path}-wal`, { throwIfNoEntry: false });
    const held = wal !== void 0 && existsSync3(`${path}-shm`);
    if (!held && (wal?.size ?? 0) > 0)
      return `its store ${path} has a WAL whose commits cannot be read without creating its -shm`;
    db = new DatabaseSync5(held ? path : immutableUrl(path), { readOnly: true });
    db.exec(`PRAGMA busy_timeout = ${BUSY_TIMEOUT_MS}`);
    const version = Number(db.prepare("PRAGMA user_version").get()?.user_version);
    if (version >= READS_SCHEMA) return { db, file: held ? null : file };
    db.close();
    return `its store ${path} is at schema ${version}, which has no tables yet`;
  } catch (error) {
    db?.close();
    return `its store ${path} cannot be read: ${message(error)}`;
  }
}
function changed(path, before) {
  try {
    const after = statSync3(path, { bigint: true });
    return after.ino !== before.ino || after.size !== before.size || after.mtimeNs !== before.mtimeNs || after.ctimeNs !== before.ctimeNs;
  } catch {
    return true;
  }
}
function openRuns(db) {
  const byWorktree = /* @__PURE__ */ new Map();
  for (const r of all(db, OPEN_RUNS)) {
    const rows = byWorktree.get(str2(r, "worktree_id"));
    if (rows === void 0) byWorktree.set(str2(r, "worktree_id"), [r]);
    else rows.push(r);
  }
  return byWorktree;
}
function readOne(db, d, runsOf, table, namespace, ownStart, unknown) {
  const id = d.worktreeId;
  const name2 = (what, why) => unknown.push({ what: `daemon ${d.row.pid} ${what}`, why });
  const meta = (row3, what, decode, absent) => {
    const key = worktreeMetaKey(row3, id);
    const text2 = get(db, "SELECT value FROM meta WHERE key = ?", key)?.value;
    if (typeof text2 !== "string") return absent;
    const value = decode(parsed(text2));
    if (value !== void 0) return value;
    name2(what, `its ${key} ${UNKNOWN2}`);
    return null;
  };
  const row2 = get(db, "SELECT * FROM worktrees WHERE id = ?", id);
  const startedAt = row2 === null ? null : numOrNull2(row2, "daemon_started_at");
  const version = row2 === null ? null : strOrNull2(row2, "daemon_version");
  const theirs = startedAt !== null && ownStart(d, startedAt) === false;
  if (theirs)
    name2(
      "work",
      `its row is a predecessor's: its record, token and last use are ${UNKNOWN2} until it registers`
    );
  const token2 = startedAt === null || theirs ? null : meta("daemonToken", "token", (v) => toDaemonToken(v, startedAt, version), null);
  const record = row2 === null || theirs ? null : recordOf(row2, token2);
  const counts = new Map(
    all(db, PENDING, id).map((r) => [str2(r, "pending"), num2(r, "n")])
  );
  const slow = meta("slowTier", "slowWaiting", (v) => slowOf(toSlowActivity(v)), NO_SLOW);
  let lanes;
  const laneOf = (checkpointId) => {
    if (lanes === void 0)
      lanes = meta("checkpointLanes", "checkpoint lanes", toCheckpointLanes, {});
    return lanes?.[checkpointId] ?? null;
  };
  const since = theirs ? Number.POSITIVE_INFINITY : startedAt ?? Number.POSITIVE_INFINITY;
  const tiers = runsOf(id).filter((r) => num2(r, "started_at") >= since).map((r) => {
    const checkpointId = strOrNull2(r, "checkpoint_id");
    const paths = testFiles(r).map((f) => isRecord(f) ? f.path : void 0);
    const slowRun = paths.some((p) => typeof p === "string" && slow?.running.includes(p));
    const lane = slow === null ? null : slowRun ? "slow" : "fast";
    return {
      runId: str2(r, "id"),
      lane: (checkpointId === null ? null : laneOf(checkpointId)) ?? lane,
      files: paths.length,
      startedAt: num2(r, "started_at"),
      checkpointId
    };
  });
  const checkpoints = all(db, OPEN_CHECKPOINTS, id, since).map(
    (r) => ({
      id: str2(r, "id"),
      startedAt: num2(r, "started_at"),
      lane: laneOf(str2(r, "id")),
      files: testFiles(r).length
    })
  );
  const harnesses = meta("harnessProcess", "consumer harnesses", slotsOf, {});
  const versions = meta("consumerVersion", "consumer versions", slotsOf, {});
  const slot2 = (slots2, of, what, decode) => {
    const value = slots2?.[of];
    const decoded = value === void 0 ? null : decode(value);
    if (decoded === void 0) name2(what, `its slot ${UNKNOWN2}`);
    return decoded ?? null;
  };
  const consumers = all(db, CONSUMERS, id).map((r) => {
    const sessionId = str2(r, "session_id");
    const agentId = str2(r, "agent_id");
    const of = `${sessionId}
${agentId}`;
    const harness = slot2(harnesses, of, `consumer ${sessionId} harness`, toHarness);
    return {
      sessionId,
      agentId,
      harness,
      // `harnessGone`'s rule, over the process table.
      alive: harness === null ? null : harnessAlive(harness, namespace, statIn(table)),
      version: slot2(versions, of, `consumer ${sessionId} version`, text)
    };
  });
  const usedText = get(db, "SELECT value FROM meta WHERE key = ?", daemonUsedMetaKey(id))?.value;
  const lastUse = startedAt === null || theirs ? null : readDaemonUsed(typeof usedText === "string" ? usedText : null, startedAt);
  if (lastUse === null && record !== null)
    name2(
      "lastUsedAt",
      typeof usedText === "string" ? `its ${daemonUsedMetaKey(id)} is a predecessor's or ${UNKNOWN2} (D9)` : "its daemon records no last use: a release before D9 (D9)"
    );
  const root = d.root ?? (row2 === null ? null : strOrNull2(row2, "root"));
  if (root === null) name2("settings", "its root is unknown: the defaults stand in");
  return {
    record,
    recordedStartedAt: startedAt,
    token: token2,
    pending: counts.get("queued") ?? 0,
    running: counts.get("running") ?? 0,
    tiers,
    checkpoints,
    consumers,
    departedAt: meta("departed", "departedAt", finiteNumber, null),
    slowWaiting: slow === null ? null : slow.waits,
    lastUse,
    settings: settingsOf(root)
  };
}
var PENDING = `SELECT pending, count(*) AS n FROM test_file_keys
  WHERE worktree_id = ? AND pending IS NOT NULL GROUP BY pending`;
var OPEN_RUNS = `SELECT worktree_id, id, test_files, checkpoint_id, started_at FROM runs
  WHERE end_state IS NULL ORDER BY started_at, rowid`;
var OPEN_CHECKPOINTS = `SELECT id, test_files, started_at FROM checkpoints
  WHERE worktree_id = ? AND completed_at IS NULL AND started_at >= ? ORDER BY started_at, rowid`;
var CONSUMERS = `SELECT session_id, agent_id FROM consumers
  WHERE worktree_id = ? ORDER BY session_id, agent_id`;
var UNKNOWN2 = "has a format this release does not know";
function recordOf(row2, token2) {
  const socketPath = strOrNull2(row2, "daemon_socket");
  if (socketPath === null) return null;
  return {
    socketPath,
    startedAt: num2(row2, "daemon_started_at"),
    heartbeatAt: num2(row2, "daemon_heartbeat_at"),
    heartbeatIntervalMs: num2(row2, "daemon_heartbeat_interval_ms"),
    squealVersion: str2(row2, "daemon_version"),
    ...token2 === null ? {} : { token: token2 }
  };
}
var NO_SLOW = { waits: false, running: [] };
function slowOf(activity) {
  if (activity === void 0) return void 0;
  if (activity === null) return NO_SLOW;
  return {
    waits: true,
    running: activity.kind === "running" ? activity.paths ?? [activity.path] : []
  };
}
var slotsOf = (v) => isRecord(v) ? v : void 0;
var text = (v) => typeof v === "string" ? v : void 0;
var finiteNumber = (v) => typeof v === "number" && Number.isFinite(v) ? v : void 0;
var statIn = (table) => (pid) => {
  const row2 = table.get(pid);
  return row2 === void 0 ? null : { startTime: row2.startTicks, state: row2.state };
};
function settingsOf(root) {
  const policy = root === null ? DEFAULT_POLICY : readPolicy(root);
  const { runner } = policy;
  return {
    // Spec 026 D2.2: the bounds the daemon keeps, as its timers resolve them.
    ...daemonExits(policy),
    // `null` is no limit, which no process outlives.
    timeoutMs: runner.timeoutMs ?? Number.POSITIVE_INFINITY
  };
}
function get(db, sql, ...params) {
  return db.prepare(sql).get(...params) ?? null;
}
function all(db, sql, ...params) {
  return db.prepare(sql).all(...params);
}
function testFiles(row2) {
  const files = JSON.parse(str2(row2, "test_files"));
  if (!Array.isArray(files)) throw new TypeError("test_files is not a list");
  return files;
}
function parsed(text2) {
  try {
    return JSON.parse(text2);
  } catch {
    return void 0;
  }
}
function num2(row2, column) {
  if (typeof row2[column] === "number") return row2[column];
  throw new TypeError(`${column} is not a number`);
}
function str2(row2, column) {
  if (typeof row2[column] === "string") return row2[column];
  throw new TypeError(`${column} is not text`);
}
var orNull2 = (read) => (row2, column) => row2[column] === null ? null : read(row2, column);
var numOrNull2 = orNull2(num2);
var strOrNull2 = orNull2(str2);
function message(error) {
  return error instanceof Error ? error.message : String(error);
}

// src/core/ps/held-commands.ts
var COMMAND_HOLD = WORKTREE_META_ROWS.commandHold.prefix;
var AFTER_COMMAND_HOLD = `${COMMAND_HOLD.slice(0, -1)};`;
var POOL_PERMIT = /^pool\.(\d+)\.lock$/;
function readHeldCommands(source, places, table, daemons, now) {
  const unknown = [];
  const roots = /* @__PURE__ */ new Map();
  const held = [];
  const alive = aliveIn(table, source.pidNamespace());
  for (const commonDir of commonDirsOf(places, daemons)) {
    const read = readStore(commonDir);
    if (typeof read === "string") {
      unknown.push({ what: `held commands of ${commonDir}`, why: read });
      continue;
    }
    for (const [id, root] of read.roots) roots.set(id, { root, commonDir });
    for (const { worktreeId, entry } of read.entries) {
      const live = livePids(entry, alive, now);
      if (live === null) continue;
      held.push({
        root: read.roots.get(worktreeId) ?? null,
        worktreeId,
        commonDir,
        command: entry.command,
        placement: entry.placement ?? null,
        remoteMachineId: entry.remoteMachineId ?? null,
        wrapperPid: entry.wrapper?.pid ?? null,
        childPid: entry.child?.pid ?? null,
        until: entry.until,
        permitIndex: null,
        pids: below(table, live)
      });
    }
  }
  for (const exec of execMarks(places, now)) addMark(held, exec, roots, table);
  held.sort((a, b) => byRoot(a.root, b.root) || pidOf(a) - pidOf(b));
  return { held, unknown };
}
function aliveIn(table, namespace) {
  return (p) => p === null ? null : harnessAlive(p, namespace, statIn(table));
}
function livePids(entry, alive, now) {
  if (entry.until <= now) return null;
  const recorded = [entry.wrapper, entry.child].filter((p) => p !== null);
  const states = recorded.map(alive);
  if (states.length > 0 && states.every((a) => a === false)) return null;
  return recorded.filter((_, i) => states[i] === true).map((p) => p.pid);
}
function addMark(held, exec, roots, table) {
  const at = held.findIndex((h) => h.wrapperPid === exec.pid);
  const entry = held[at];
  if (entry !== void 0) {
    held[at] = { ...entry, permitIndex: exec.permitIndex };
    return;
  }
  const worktreeId = exec.worktreeId;
  const known = roots.get(worktreeId);
  held.push({
    root: known?.root ?? null,
    worktreeId,
    commonDir: known?.commonDir ?? null,
    command: exec.command,
    // D5: only a local command takes a host permit and writes a mark.
    placement: "local",
    remoteMachineId: null,
    wrapperPid: exec.pid,
    childPid: null,
    until: null,
    permitIndex: exec.permitIndex,
    pids: table.has(exec.pid) ? below(table, [exec.pid]) : []
  });
}
function byRoot(a, b) {
  if (a === null || b === null) return Number(a === null) - Number(b === null);
  return compare(a, b);
}
function withPermits(held, source, places, readings) {
  if (held.length === 0) return [];
  const holders = /* @__PURE__ */ new Map();
  for (const locks of readings)
    for (const lock of locks ?? []) {
      if (lock.blocked || lock.access !== "write" || lock.pid === null) continue;
      holders.set(lock.file, (holders.get(lock.file) ?? /* @__PURE__ */ new Set()).add(lock.pid));
    }
  const permitOf = /* @__PURE__ */ new Map();
  for (const dir of poolDirs(places))
    for (const name2 of names(dir)) {
      const index = POOL_PERMIT.exec(name2)?.[1];
      const key = index === void 0 ? null : source.fileKey(join17(dir, name2));
      for (const pid of (key === null ? void 0 : holders.get(key)) ?? [])
        permitOf.set(pid, Number(index));
    }
  return held.map((h) => {
    const index = h.pids.map((pid) => permitOf.get(pid)).find((i) => i !== void 0);
    return index === void 0 ? h : { ...h, permitIndex: index };
  });
}
function heldPids(held) {
  return new Set(held.flatMap((h) => h.pids));
}
function pidOf(h) {
  return h.childPid ?? h.wrapperPid ?? 0;
}
function commonDirsOf(places, daemons) {
  const dirs = daemons.map((d) => d.commonDir).filter((d) => d !== null);
  if (places.commonDir !== null) dirs.push(places.commonDir);
  return [...new Set(dirs)];
}
function readStore(commonDir) {
  const path = storePaths(commonDir).database;
  if (!existsSync4(path)) return { roots: /* @__PURE__ */ new Map(), entries: [] };
  const store = openReadOnly(path);
  if (typeof store === "string") return store;
  const { db, file } = store;
  let read;
  try {
    db.exec("BEGIN");
    read = { roots: rootsOf(db), entries: entriesOf(db) };
    db.exec("COMMIT");
  } catch (error) {
    return `its store ${path} cannot be read: ${error instanceof Error ? error.message : String(error)}`;
  } finally {
    db.close();
  }
  if (file !== null && changed(path, file))
    return `its store ${path} changed while it was read without its WAL`;
  return read;
}
function rootsOf(db) {
  const roots = /* @__PURE__ */ new Map();
  for (const row2 of db.prepare("SELECT id, root FROM worktrees").all())
    if (typeof row2.id === "string" && typeof row2.root === "string")
      roots.set(row2.id, row2.root);
  return roots;
}
function entriesOf(db) {
  const rows = db.prepare("SELECT key, value FROM meta WHERE key > ? AND key < ? ORDER BY key").all(COMMAND_HOLD, AFTER_COMMAND_HOLD);
  return rows.flatMap((row2) => {
    const { key, value } = row2;
    if (typeof key !== "string" || typeof value !== "string") return [];
    const worktreeId = key.slice(COMMAND_HOLD.length);
    return readCommandHolds(metaOnly(key, value), worktreeId).map((entry) => ({
      worktreeId,
      entry
    }));
  });
}
function metaOnly(key, value) {
  const meta = { get: (k) => k === key ? value : null };
  return { meta };
}
function execMarks(places, now) {
  const byPid = /* @__PURE__ */ new Map();
  for (const dir of poolDirs(places))
    for (const mark of readMarks(dir, "", now))
      if (mark.exec !== void 0 && !byPid.has(mark.exec.pid)) byPid.set(mark.exec.pid, mark.exec);
  return [...byPid.values()];
}
function measuredPids(held) {
  return [...new Set(held.filter((h) => h.placement !== "remote").flatMap((h) => h.pids))];
}
function heldShape(held, costOf2, now) {
  const costs = held.placement === "remote" ? [] : held.pids.flatMap((pid) => costOf2(pid) ?? []);
  const sum = costs.length === 0 ? null : sumCosts(costs);
  return {
    root: held.root,
    worktreeId: held.worktreeId,
    command: held.command,
    placement: held.placement,
    remoteMachineId: held.remoteMachineId,
    pid: held.childPid ?? held.wrapperPid,
    wrapperPid: held.wrapperPid,
    cpuPct: sum?.cpuPct ?? null,
    privateBytes: sum?.privateBytes ?? null,
    swapBytes: sum?.swapBytes ?? null,
    permitIndex: held.permitIndex,
    until: held.until,
    remainingMs: held.until === null ? null : Math.max(0, held.until - now)
  };
}

// src/core/ps/flags-processes.ts
var ORPHAN_WINDOW_MS = 1e3;
var ORPHAN_AGE_MS = 6e4;
var OVERDUE_MS = 6e4;
var WAITER = /\/dist\/waiter\.mjs$/;
function overdue(c) {
  const { model } = c;
  const out = /* @__PURE__ */ new Map();
  if (!model.source.readsMarks) return out;
  const table = model.second.sample.table;
  for (const p of model.second.attribution.processes) {
    const work = model.second.work.get(p.daemonPid) ?? model.first.work.get(p.daemonPid);
    if (work === void 0 || !Number.isFinite(work.settings.timeoutMs)) continue;
    const bound = work.settings.timeoutMs + OVERDUE_MS;
    for (const pid of [p.pid, ...p.descendants]) {
      const row2 = table.get(pid);
      if (row2 === void 0 || row2.ppid === p.daemonPid) continue;
      const age2 = c.ageOf(row2);
      if (age2 === null) c.name("flag overdue-test-process", NO_BOOT);
      if (age2 === null || age2 <= bound) continue;
      if (pid !== p.pid && model.source.markOf(pid) === null) continue;
      const who = pid === p.pid ? "it is" : `its descendant ${pid} (${row2.comm}) carries its mark, is not its daemon's child, and is`;
      const reason = `${who} ${sentenceDuration(age2)} old, past runner.timeoutMs plus ${OVERDUE_MS / 1e3} s`;
      out.set(p.pid, [
        ...out.get(p.pid) ?? [],
        { flag: "overdue-test-process", reason, command: `kill ${pid}` }
      ]);
    }
  }
  return out;
}
function orphans(c) {
  const { model } = c;
  const table = model.second.sample.table;
  const byPid = /* @__PURE__ */ new Map();
  const held = heldPids(model.heldCommands ?? []);
  const add = (pid, flag3, reason) => {
    if (held.has(pid)) return;
    byPid.set(pid, [...byPid.get(pid) ?? [], { flag: flag3, reason, command: `kill ${pid}` }]);
  };
  for (const { pid, reason } of orphanTestProcesses(c)) add(pid, "orphan-test-process", reason);
  const host = model.first.sample.table;
  for (const row2 of host.values()) {
    if (!NODE_COMMS.has(row2.comm) || row2.uid !== null && row2.uid !== model.places.uid) continue;
    if (!(model.source.cmdline(row2.pid) ?? []).some((a) => WAITER.test(a))) continue;
    const parent2 = host.get(row2.ppid);
    if (parent2 === void 0) add(row2.pid, "orphan-waiter", `its parent ${row2.ppid} is gone`);
    else if (row2.ppid === 1 || parent2.comm === "systemd")
      add(
        row2.pid,
        "orphan-waiter",
        `its parent is ${parent2.comm} ${row2.ppid}: its session is gone`
      );
  }
  for (const { pid, path } of model.pool.foreign)
    if (table.has(pid) || host.has(pid))
      add(pid, "foreign-permit", `it holds the pool permit ${path} and is no daemon`);
  return [...byPid].sort(([a], [b]) => a - b).map(([pid, flags]) => {
    const row2 = table.get(pid) ?? host.get(pid);
    return {
      pid,
      comm: row2?.comm ?? "",
      startedAt: row2 === void 0 ? null : c.startOf(row2),
      flags
    };
  });
}
function orphanTestProcesses(c) {
  const { model } = c;
  if (!model.source.readsMarks) return [];
  for (const d of model.discovery.daemons) {
    const pid = d.row.pid;
    if ([model.first, model.second].some((r) => (r.work.get(pid)?.token ?? null) === null)) {
      c.name(
        "flag orphan-test-process",
        `the token of daemon ${pid} is unread, so a mark may be its`
      );
      return [];
    }
  }
  const windowMs = model.second.sample.atMs - model.first.sample.atMs;
  if (windowMs < ORPHAN_WINDOW_MS) {
    c.name(
      "flag orphan-test-process",
      `the samples are ${Math.round(windowMs)} ms apart, under 1 s`
    );
    return [];
  }
  const before = new Map(model.first.attribution.unowned.map((u) => [u.pid, u.mark]));
  const found2 = [];
  for (const { pid, mark } of model.second.attribution.unowned) {
    const a = model.first.sample.table.get(pid);
    const b = model.second.sample.table.get(pid);
    if (before.get(pid) !== mark || a === void 0 || a.startTicks !== b?.startTicks) continue;
    const age2 = c.ageOf(a);
    if (age2 === null || age2 < ORPHAN_AGE_MS) {
      const why = age2 === null ? NO_BOOT : `process ${pid}'s mark names no live daemon, but it is ${sentenceDuration(age2)} old, under ${ORPHAN_AGE_MS / 1e3} s`;
      c.name("flag orphan-test-process", why);
      continue;
    }
    const token2 = mark.split(":")[0];
    found2.push({ pid, reason: `its mark's token ${token2} names no live daemon, on both samples` });
  }
  return found2;
}

// src/core/ps/flags.ts
var NO_LOCK_MARGIN_MS = 1e4;
var DEPARTURE_MS = 6e4;
var NOT_INSTALLED_MS = 60 * 6e4;
var NO_LOCKS = "the source has no lock state (D10)";
var ONE_READING = "one of the window's two /proc/locks readings cannot be read, so a lock the other misses is unknown, not absent";
var NO_MARKS = "the source reads no marks (D10)";
var flag2 = (model) => {
  const unknown = [];
  const named3 = /* @__PURE__ */ new Set();
  const name2 = (what, why) => {
    if (named3.has(`${what}
${why}`)) return;
    named3.add(`${what}
${why}`);
    unknown.push({ what, why });
  };
  const { source } = model;
  if (model.locksRead !== "both")
    for (const what of ["flag no-lock", "flag hung", "flag foreign-permit", "phase stopping"])
      name2(what, model.locksRead === "none" ? NO_LOCKS : ONE_READING);
  if (!source.readsMarks)
    for (const what of ["flag orphan-test-process", "flag overdue-test-process"])
      name2(what, NO_MARKS);
  const boot = source.bootTime();
  const ticks = source.clockTicks();
  const startOf = (row2) => boot === null ? null : boot + ticksToMs(row2.startTicks, ticks);
  const ageOf = (row2) => {
    const start = startOf(row2);
    return start === null ? null : model.now - start;
  };
  const c = { model, phase: phaseOn(source), ageOf, startOf, name: name2 };
  const daemons = /* @__PURE__ */ new Map();
  const states = /* @__PURE__ */ new Map();
  const drainLeftMs2 = /* @__PURE__ */ new Map();
  const add = (pid, flags) => daemons.set(pid, [...daemons.get(pid) ?? [], ...flags]);
  for (const d of model.discovery.daemons) {
    const { flags, state, drainLeft } = daemonFlags(c, d);
    add(d.row.pid, flags);
    if (state !== null) states.set(d.row.pid, state);
    if (drainLeft !== null) drainLeftMs2.set(d.row.pid, drainLeft);
  }
  for (const [pid, flags] of duplicates(c)) add(pid, flags);
  const files = fileFlags(model);
  return {
    daemons,
    states,
    drainLeftMs: drainLeftMs2,
    processes: overdue(c),
    orphans: orphans(c),
    files: files.files,
    unflagged: files.unflagged,
    unknown: [...unknown, ...files.unknown]
  };
};
function drainLeftMs(work, now) {
  const departed = ownDeparture(work);
  if (work === null || departed === null) return null;
  if (work.slowWaiting !== true && work.checkpoints.length === 0) return null;
  const left = departed + work.settings.idleExitMinutes * 6e4 - now;
  return left > 0 ? left : null;
}
function ownDeparture(work) {
  if (work?.record == null || work.consumers.length > 0 || work.departedAt === null) return null;
  return work.departedAt >= work.record.startedAt ? work.departedAt : null;
}
function daemonFlags(c, d) {
  const { model } = c;
  const pid = d.row.pid;
  const work = model.second.work.get(pid) ?? model.first.work.get(pid) ?? null;
  const phase = c.phase(d, work, model.now);
  const flags = [];
  const add = (flag3, reason, command2) => flags.push({ flag: flag3, reason, command: command2 });
  const kill = `kill ${pid}`;
  const stop = d.root === null ? kill : `squeal stop ${shellWord(d.root)}`;
  if (d.root === null) c.name(`daemon ${pid} flag root-gone`, "its root argument is relative");
  else {
    const gone = rootGone(d.root);
    if (gone !== null) add("root-gone", gone, kill);
  }
  const bundle = bundleOf(d.script);
  if (!existsSync5(bundle)) add("install-gone", `its bundle ${bundle} is missing`, stop);
  const older = olderOf(c, d, work);
  const life = phase === "serving" && work?.record != null ? lifeOf2(c, pid, work, work.record.heartbeatIntervalMs) : null;
  let state = life?.state ?? null;
  if (typeof older === "string") state ??= older;
  else if (older !== null) {
    if (state === null) add("older", older.reason, stop);
    else state = `${state}, older`;
  }
  const age2 = c.ageOf(d.row);
  if (phase === "waiting") {
    const bound = noLockBound(d);
    if (age2 === null) c.name(`daemon ${pid} flag no-lock`, NO_BOOT);
    else if (age2 > bound)
      add(
        "no-lock",
        `it has waited ${sentenceDuration(age2)} for its lock, past ${bound / 1e3} s`,
        kill
      );
  }
  const hung = hungOf(c, d);
  if (hung !== null) add("hung", hung, `kill ${pid}; sleep 5; kill -9 ${pid}`);
  if (life?.flag != null) add(life.flag.flag, life.flag.reason, stop);
  for (const reason of deadConsumers(c, pid)) add("dead-consumer", reason, null);
  const home = model.places.home;
  const installed = d.harness !== null && within(d.script, home) || within(d.script, join18(home, ".local"));
  if (!installed && d.root !== null && within(d.root, model.places.tempDir)) {
    if (age2 === null) c.name(`daemon ${pid} flag not-installed`, NO_BOOT);
    else if (age2 > NOT_INSTALLED_MS)
      add(
        "not-installed",
        `its bundle is in no plugin cache, its root is under ${model.places.tempDir}, and it has run ${sentenceDuration(age2)}`,
        kill
      );
  }
  return { flags, state, drainLeft: life?.drainLeft ?? null };
}
function noLockBound(d) {
  return d.lockWaitMs + NO_LOCK_MARGIN_MS;
}
function rootGone(root) {
  if (!existsSync5(root)) return `its root ${root} is missing`;
  let linked;
  try {
    linked = linkedWorktreeDir(root);
  } catch {
    return null;
  }
  return linked !== null && !existsSync5(linked) ? `the gitdir ${linked} its .git names is missing` : null;
}
function bundleOf(script) {
  const at = script.lastIndexOf("/dist/");
  return at < 0 ? script : script.slice(0, at + "/dist".length);
}
function olderOf(c, d, work) {
  if (d.version === null) return null;
  const installed = installedOf(d);
  if (installed === null) return null;
  const { newest, where } = installed;
  const { harness } = d;
  if (newest === null) {
    c.name(
      `daemon ${d.row.pid} flag older`,
      `no installed ${harness} version can be read under ${where}`
    );
    return null;
  }
  if (!isNewerVersion(newest, d.version)) return null;
  const old = (work?.consumers ?? []).filter(
    (x) => x.version === null || isNewerVersion(newest, x.version)
  );
  const holder = old.find((x) => x.alive === true);
  if (holder?.harness != null) return `older (session ${holder.harness.pid} holds it)`;
  if (old.some((x) => x.alive === null && x.harness !== null)) {
    const why = "a consumer of an older version has a harness process this PID namespace cannot see";
    c.name(`daemon ${d.row.pid} flag older`, why);
    return null;
  }
  return { reason: `version ${d.version}; ${harness} installs ${newest}` };
}
function installedOf(d) {
  const antigravity = antigravityInstalled(d.script);
  if (antigravity !== null)
    return { newest: antigravity.version, where: dirname9(antigravity.manifest) };
  const { plugins, marketplace } = d;
  if (plugins === null || marketplace === null) return null;
  const newest = d.harness === "claude" ? claudeLoaded(plugins, marketplace, d.root)?.version ?? null : codexRuntimeVersion(plugins, marketplace);
  return { newest, where: plugins };
}
function hungOf(c, d) {
  const { model } = c;
  let age2 = 0;
  for (const reading of [model.first, model.second]) {
    const work = reading.work.get(d.row.pid) ?? null;
    const record = work?.record;
    if (record == null || c.phase(d, work, model.now) !== "serving") return null;
    const late = heartbeatLateBy(record, model.now);
    if (late === null) return null;
    age2 = late;
  }
  return `its heartbeat is ${sentenceDuration(age2)} old on both samples, past two intervals`;
}
function lifeOf2(c, pid, work, intervalMs) {
  const now = c.model.now;
  const grace = heartbeatGraceMs(intervalMs);
  const idleMs = work.settings.idleExitMinutes * 6e4;
  const unusedMs = work.settings.unusedExitMinutes * 6e4;
  const none = { flag: null, state: null };
  const departed = ownDeparture(work);
  if (departed !== null) {
    const since = now - departed;
    const left = drainLeftMs(work, now);
    if (left !== null)
      return { flag: null, state: `draining ${Math.ceil(left / 6e4)}m left`, drainLeft: left };
    const drains = work.slowWaiting === true || work.checkpoints.length > 0;
    if (!drains && work.slowWaiting === null) {
      c.name(`daemon ${pid} flag past-departure`, "its slow-tier row cannot be read");
      return none;
    }
    if (drains && since > idleMs + grace) {
      const reason2 = `its last session left ${sentenceDuration(since)} ago, and its drain is past daemon.idleExitMinutes (${work.settings.idleExitMinutes})`;
      return { flag: { flag: "past-departure", reason: reason2 }, state: null };
    }
    if (!drains && since > DEPARTURE_MS) {
      const reason2 = `its last session left ${sentenceDuration(since)} ago, and no slow work is left`;
      return { flag: { flag: "past-departure", reason: reason2 }, state: null };
    }
    return none;
  }
  const consumers = work.consumers.length;
  const rule = consumers === 0 ? "past-idle" : "past-unused";
  if (work.lastUse === null) {
    c.name(
      `daemon ${pid} flag ${rule}`,
      "its daemon records no last use: a release before D9 (D9)"
    );
    return none;
  }
  if (consumers === 0) {
    const quiet2 = now - work.lastUse.activeAt;
    if (quiet2 <= idleMs + grace) return none;
    const reason2 = `no consumer, and no request for ${sentenceDuration(quiet2)}, past daemon.idleExitMinutes (${work.settings.idleExitMinutes})`;
    return { flag: { flag: "past-idle", reason: reason2 }, state: null };
  }
  const quiet = now - work.lastUse.usedAt;
  if (quiet <= unusedMs + grace) return none;
  const reason = `${consumers === 1 ? "1 consumer" : `${consumers} consumers`}, and no edit, run, wait or request for ${sentenceDuration(quiet)}, past daemon.unusedExitMinutes (${work.settings.unusedExitMinutes})`;
  return { flag: { flag: "past-unused", reason }, state: null };
}
function deadConsumers(c, pid) {
  const first = c.model.first.work.get(pid) ?? null;
  const second = c.model.second.work.get(pid) ?? null;
  if (first?.record == null || second?.record == null) return [];
  const beat = beatBetween(first.record, second.record);
  const reasons = [];
  for (const x of second.consumers) {
    if (x.harness === null) continue;
    if (x.alive === null) {
      const why = `consumer ${x.sessionId}: its harness process ${x.harness.pid} is in another PID namespace`;
      c.name(`daemon ${pid} flag dead-consumer`, why);
      continue;
    }
    const before = first.consumers.find(
      (y) => y.sessionId === x.sessionId && y.agentId === x.agentId
    );
    if (x.alive || before?.alive !== false || !beat) continue;
    reasons.push(
      `consumer ${x.sessionId}: its harness process ${x.harness.pid} is gone, and the heartbeat between the samples kept it`
    );
  }
  return reasons;
}
function duplicates(c) {
  const byRoot2 = /* @__PURE__ */ new Map();
  for (const d of c.model.discovery.daemons)
    if (d.root !== null) byRoot2.set(d.root, [...byRoot2.get(d.root) ?? [], d]);
  const out = /* @__PURE__ */ new Map();
  const add = (d, reason, command2) => out.set(d.row.pid, [{ flag: "duplicate", reason, command: command2 }]);
  for (const [root, group] of byRoot2) {
    if (group.length < 2) continue;
    const waited = (d) => {
      const age2 = c.ageOf(d.row);
      if (age2 === null) c.name(`daemon ${d.row.pid} flag duplicate`, NO_BOOT);
      return age2 !== null && age2 > noLockBound(d);
    };
    if (c.model.locksRead === "none") {
      if (!group.every(waited)) continue;
      for (const d of group) {
        const others = pids(group.filter((o) => o !== d));
        add(
          d,
          `daemon ${others} has its root ${root} too; which holds the lock is unknown`,
          `kill ${d.row.pid}  # or ${others}: whichever holds no lock`
        );
      }
      continue;
    }
    const byLock = /* @__PURE__ */ new Map();
    for (const d of group)
      if (d.holdsLock === true) byLock.set(d.lockPath, [...byLock.get(d.lockPath) ?? [], d]);
    for (const d of group) {
      if (d.holdsLock === null)
        c.name(
          `daemon ${d.row.pid} flag duplicate`,
          `whether it holds a lock of its root ${root} is unknown`
        );
      else if (d.holdsLock) {
        const others = [...byLock].flatMap(([lock, ds]) => lock === d.lockPath ? [] : ds);
        if (others.length > 0)
          add(
            d,
            `${heldBy(others)} a lock of its root ${root} too`,
            `kill ${d.row.pid}  # or ${pids(others)}: keep one`
          );
      } else if (byLock.size > 0 && waited(d)) {
        const mine = byLock.get(d.lockPath);
        const by = mine ?? [...byLock.values()].flat();
        const turn = (mine?.length ?? 0) > 1 ? " in turn" : "";
        add(d, `${heldBy(by)} the lock of its root ${root}${turn}`, `kill ${d.row.pid}`);
      }
    }
  }
  return out;
}
function pids(daemons) {
  return daemons.map((d) => d.row.pid).join(", ");
}
function heldBy(daemons) {
  return daemons.length === 1 ? `daemon ${pids(daemons)} holds` : `daemons ${pids(daemons)} held`;
}
function within(path, dir) {
  return path.startsWith(dir.endsWith("/") ? dir : `${dir}/`);
}

// src/core/ps/locks.ts
import { existsSync as existsSync7 } from "node:fs";
import { join as join20 } from "node:path";

// src/core/store/lock-holders.ts
import { existsSync as existsSync6 } from "node:fs";
import { basename as basename4 } from "node:path";

// src/core/ps/proc.ts
import { readdirSync as readdirSync8, readFileSync as readFileSync12, readlinkSync as readlinkSync2, statSync as statSync4 } from "node:fs";
import { availableParallelism as availableParallelism3 } from "node:os";
import { join as join19 } from "node:path";

// src/core/daemon/outlived.ts
import { execFile as execFile2 } from "node:child_process";
import { readdirSync as readdirSync7, readFileSync as readFileSync11 } from "node:fs";
import { readFile as readFile2 } from "node:fs/promises";
import { promisify as promisify2 } from "node:util";

// src/runners/process/recorders.ts
var UNOBSERVED = JSON.stringify({ out: "" });

// src/core/daemon/outlived.ts
var PF_EXITING = 4;
var CHUNK = 64;
function procRow(pid) {
  let text2;
  try {
    text2 = readFileSync11(`/proc/${pid}/stat`, "latin1");
  } catch {
    return null;
  }
  const fields = text2.slice(text2.lastIndexOf(")") + 2).split(" ");
  if (fields[0] === "Z" || fields[0] === "X" || (Number(fields[6]) & PF_EXITING) !== 0) return null;
  return {
    pid,
    ppid: Number(fields[1]),
    pgrp: Number(fields[2]),
    session: Number(fields[3]),
    start: Number(fields[19])
  };
}
var PROC = {
  mark: (msAgo = 0) => Math.max(0, uptimeTicks() - TICKS_PER_SECOND - Math.ceil(msAgo * TICKS_PER_SECOND / 1e3)),
  async list() {
    const names4 = readdirSync7("/proc").filter((name2) => /^\d+$/.test(name2));
    const rows = [];
    for (let at = 0; at < names4.length; at += CHUNK) {
      if (at > 0) await new Promise((done) => setImmediate(done));
      for (const name2 of names4.slice(at, at + CHUNK)) {
        const row2 = procRow(Number(name2));
        if (row2 !== null) rows.push(row2);
      }
    }
    return rows;
  },
  async variable(pid, variable) {
    let environ;
    try {
      environ = `\0${await readFile2(`/proc/${pid}/environ`, "latin1")}`;
    } catch {
      return null;
    }
    const needle = `\0${variable}=`;
    const at = environ.indexOf(needle);
    if (at < 0) return null;
    const end = environ.indexOf("\0", at + needle.length);
    return environ.slice(at + needle.length, end < 0 ? void 0 : end);
  },
  running: async (found2) => found2.flatMap(({ pid, start }) => {
    const row2 = procRow(pid);
    return row2?.start === start ? [row2] : [];
  }),
  command: commandLine
};
var run = promisify2(execFile2);
var COMMAND_CHARS2 = 120;
var PS_TIMEOUT_MS = 2e3;
var PS_MAX_BYTES = 16 * 1024 * 1024;
var PS_LINE = /^\s*(\d+)\s+(\d+)\s+(\d+)\s+(\S+)\s+\S+\s+(\S+)\s+(\S+)\s+(\S+)\s+(\S+)(.*)$/;
function psLines(text2) {
  return text2.split("\n").flatMap((line) => {
    const [, pid, ppid, pgrp, state, month, day, time, year, shown] = PS_LINE.exec(line) ?? [];
    if (state === void 0 || state.startsWith("Z")) return [];
    const start = Date.parse(`${month} ${day} ${year} ${time}`) / 1e3;
    if (!Number.isInteger(start)) return [];
    const row2 = { pid: Number(pid), ppid: Number(ppid), pgrp: Number(pgrp), session: null, start };
    return [{ row: row2, shown: shown ?? "" }];
  });
}
function shownValue(shown, name2) {
  const needle = ` ${name2}=`;
  const at = shown.indexOf(needle);
  if (at < 0 || shown.includes(needle, at + 1)) return null;
  const end = shown.indexOf(" ", at + needle.length);
  return shown.slice(at + needle.length, end < 0 ? void 0 : end);
}
function psTable(calls) {
  let shown = /* @__PURE__ */ new Map();
  async function list() {
    let lines;
    try {
      lines = psLines(await calls.listing());
    } catch (error) {
      shown = /* @__PURE__ */ new Map();
      throw error;
    }
    shown = new Map(lines.map((line) => [line.row.pid, line.shown]));
    return lines.map(({ row: row2 }) => row2);
  }
  return {
    mark: (msAgo = 0) => Math.floor((Date.now() - msAgo) / 1e3) - 1,
    list,
    variable: async (pid, name2) => {
      const line = shown.get(pid);
      return line === void 0 ? null : shownValue(line, name2);
    },
    running: async (found2) => (await list()).filter(
      (row2) => found2.some(({ pid, start }) => row2.pid === pid && row2.start === start)
    ),
    command: calls.command
  };
}
var PS2 = psTable({
  async listing() {
    const args = ["-A", "-E", "-ww", "-o", "pid=,ppid=,pgid=,stat=,lstart=,command="];
    const { stdout } = await run("ps", args, {
      env: { ...process.env, LC_ALL: "C" },
      timeout: PS_TIMEOUT_MS,
      maxBuffer: PS_MAX_BYTES
    });
    return stdout;
  },
  async command(pid) {
    try {
      const args = ["-ww", "-o", "command=", "-p", String(pid)];
      const { stdout } = await run("ps", args, { timeout: PS_TIMEOUT_MS });
      const text2 = stdout.trim();
      return text2.length > COMMAND_CHARS2 ? `${text2.slice(0, COMMAND_CHARS2 - 3)}...` : text2;
    } catch {
      return "";
    }
  }
});
var NONE = {
  mark: () => 0,
  list: async () => [],
  variable: async () => null,
  running: async () => [],
  command: async () => ""
};
var HOST = process.platform === "linux" ? PROC : process.platform === "darwin" ? PS2 : NONE;

// src/core/daemon/escaped.ts
var CHILD_VARIABLE = "SQUEAL_DAEMON_CHILD";

// src/core/ps/proc.ts
var MARK2 = Buffer.from(`${CHILD_VARIABLE}=`);
function createProcSource(options = {}) {
  return new ProcSource(options);
}
var ProcSource = class {
  platform = "linux";
  memoryKind = "private";
  readsMarks = true;
  #proc;
  #cpus;
  #run;
  constructor(options) {
    this.#proc = join19(options.root ?? "/", "proc");
    this.#cpus = options.availableParallelism ?? availableParallelism3;
    this.#run = options.run ?? runCommand;
  }
  clockTicks() {
    return TICKS_PER_SECOND;
  }
  bootTime() {
    const seconds2 = /^btime (\d+)$/m.exec(this.#read("stat") ?? "")?.[1];
    return seconds2 === void 0 ? null : Number(seconds2) * 1e3;
  }
  processTable(pids3, since) {
    const table = /* @__PURE__ */ new Map();
    const born = since === void 0 ? [] : this.#pids().filter((pid) => !since.has(pid));
    for (const pid of pids3 === void 0 ? this.#pids() : /* @__PURE__ */ new Set([...pids3, ...born])) {
      const row2 = this.#row(pid);
      if (row2 !== null) table.set(pid, row2);
    }
    return table;
  }
  cmdline(pid) {
    const text2 = this.#read(`${pid}/cmdline`);
    if (text2 === null) return null;
    const args = text2.split("\0");
    if (args.at(-1) === "") args.pop();
    return args;
  }
  markOf(pid) {
    const bytes2 = this.#bytes(`${pid}/environ`);
    if (bytes2 === null) return null;
    for (let at = bytes2.indexOf(MARK2); at >= 0; at = bytes2.indexOf(MARK2, at + 1)) {
      if (at > 0 && bytes2[at - 1] !== 0) continue;
      const start = at + MARK2.length;
      const end = bytes2.indexOf(0, start);
      return bytes2.toString("utf8", start, end < 0 ? bytes2.length : end);
    }
    return null;
  }
  memory(pid) {
    const status = kilobytes(this.#read(`${pid}/status`));
    const anon = status.get("RssAnon");
    const shmem = status.get("RssShmem");
    if (anon === void 0 || shmem === void 0) return null;
    const swap = status.get("VmSwap");
    return { bytes: anon + shmem, swapBytes: swap ?? null };
  }
  fds(pid) {
    const dir = join19(this.#proc, String(pid), "fd");
    let names4;
    try {
      names4 = readdirSync8(dir);
    } catch {
      return null;
    }
    const targets = [];
    for (const fd of names4.filter(isPid).map(Number).sort((a, b) => a - b)) {
      const target = this.#link(`${pid}/fd/${fd}`);
      if (target !== null) targets.push(target);
    }
    return targets;
  }
  locks() {
    const text2 = this.#read("locks");
    if (text2 === null) return null;
    const locks = [];
    for (const line of text2.split("\n")) {
      const m = /^\s*\d+:\s+((?:->\s*)+)?(\S+)\s+\S+\s+(READ|WRITE)\s+(-?\d+)\s+([0-9a-f]+):([0-9a-f]+):(\d+)\s(?:\s*(\d+)\s+(\d+|EOF)\b)?/i.exec(
        line
      );
      if (m === null) continue;
      const [, arrow, kind = "", access = "", pid = "", major = "", minor = "", inode = ""] = m;
      const [start, end] = [m[8], m[9]];
      locks.push({
        kind,
        access: access.toUpperCase() === "WRITE" ? "write" : "read",
        pid: Number(pid) > 0 ? Number(pid) : null,
        file: `${hex(BigInt(`0x${major}`))}:${hex(BigInt(`0x${minor}`))}:${inode}`,
        blocked: arrow !== void 0,
        // Spec 021 D5: the byte range, which names SQLite's WAL write lock (byte 120 of `-shm`).
        ...start === void 0 ? {} : { start: Number(start), end: end === "EOF" ? null : Number(end) }
      });
    }
    return locks;
  }
  fileKey(path) {
    let dev;
    let ino;
    try {
      ({ dev, ino } = statSync4(path, { bigint: true }));
    } catch {
      return null;
    }
    const major = (dev & 0xfff00n) >> 8n | (dev & 0xfffff00000000000n) >> 32n;
    const minor = dev & 0xffn | (dev & 0xffffff00000n) >> 12n;
    return `${hex(major)}:${hex(minor)}:${ino}`;
  }
  unixListeners() {
    const text2 = this.#run("ss", ["-xle"]);
    if (text2 === null) return null;
    const listeners = [];
    for (const line of text2.split("\n")) {
      const m = /^u_\w+\s+LISTEN\s+\d+\s+\d+\s+(\S.*?)\s+-?\d+\s+\*\s+\d+\b(?:.*?\bino:(\d+)\b)?/.exec(
        line
      );
      if (m === null) continue;
      if (m[2] !== void 0) listeners.push({ fileInode: Number(m[2]) });
      else if (m[1] !== "*" && !m[1]?.startsWith("@")) return null;
    }
    return listeners;
  }
  pidNamespace() {
    return this.#link("self/ns/pid");
  }
  host() {
    const load = (this.#read("loadavg") ?? "").split(" ").slice(0, 3).map(Number);
    const cpu = pressure(this.#read("pressure/cpu"));
    const memory = pressure(this.#read("pressure/memory"));
    const meminfo = kilobytes(this.#read("meminfo"));
    const swapTotal = meminfo.get("SwapTotal") ?? null;
    const swapFree = meminfo.get("SwapFree");
    return {
      load: load.length === 3 && load.every(Number.isFinite) ? [load[0] ?? 0, load[1] ?? 0, load[2] ?? 0] : null,
      cpuPressure: cpu.get("some") ?? null,
      memoryPressure: memory.has("some") && memory.has("full") ? { some: memory.get("some") ?? 0, full: memory.get("full") ?? 0 } : null,
      memTotal: meminfo.get("MemTotal") ?? null,
      memAvailable: meminfo.get("MemAvailable") ?? null,
      swapTotal,
      swapUsed: swapTotal !== null && swapFree !== void 0 ? swapTotal - swapFree : null,
      cpuTime: cpuTime3(this.#read("stat")),
      cpus: this.#cpus()
    };
  }
  #pids() {
    try {
      return readdirSync8(this.#proc).filter(isPid).map(Number);
    } catch {
      return [];
    }
  }
  /** Fields are counted after the last `)`, since the command name may hold spaces and parentheses. */
  #row(pid) {
    const text2 = this.#read(`${pid}/stat`);
    if (text2 === null) return null;
    const open = text2.indexOf("(");
    const close = text2.lastIndexOf(")");
    if (open < 0 || close < open) return null;
    const f = text2.slice(close + 2).split(" ");
    const [ppid, utime, stime, cutime, cstime, nice, startTicks] = [
      f[1],
      f[11],
      f[12],
      f[13],
      f[14],
      f[16],
      f[19]
    ].map(Number);
    const numbers = [ppid, utime, stime, cutime, cstime, nice, startTicks];
    if (!numbers.every(Number.isInteger)) return null;
    return {
      pid,
      ppid: ppid ?? 0,
      comm: text2.slice(open + 1, close),
      state: f[0] ?? null,
      startTicks: startTicks ?? 0,
      cpuTicks: (utime ?? 0) + (stime ?? 0),
      childTicks: (cutime ?? 0) + (cstime ?? 0),
      nice: nice ?? 0,
      uid: this.#uid(pid)
    };
  }
  #uid(pid) {
    try {
      return statSync4(join19(this.#proc, String(pid))).uid;
    } catch {
      return null;
    }
  }
  #read(path) {
    try {
      return readFileSync12(join19(this.#proc, path), "utf8");
    } catch {
      return null;
    }
  }
  #bytes(path) {
    try {
      return readFileSync12(join19(this.#proc, path));
    } catch {
      return null;
    }
  }
  #link(path) {
    try {
      return readlinkSync2(join19(this.#proc, path));
    } catch {
      return null;
    }
  }
};
function isPid(name2) {
  return /^\d+$/.test(name2);
}
function hex(n) {
  return n.toString(16).padStart(2, "0");
}
function kilobytes(text2) {
  const values = /* @__PURE__ */ new Map();
  for (const m of (text2 ?? "").matchAll(/^(\w+):\s+(\d+) kB$/gm))
    values.set(m[1] ?? "", Number(m[2]) * 1024);
  return values;
}
function pressure(text2) {
  const values = /* @__PURE__ */ new Map();
  for (const m of (text2 ?? "").matchAll(/^(\w+) avg10=([\d.]+)/gm))
    values.set(m[1] ?? "", Number(m[2]));
  return values;
}
function cpuTime3(text2) {
  const line = /^cpu\s+(.*)$/m.exec(text2 ?? "")?.[1];
  if (line === void 0) return null;
  const ticks = line.trim().split(/\s+/).slice(0, 8).map(Number);
  if (ticks.length < 5 || !ticks.every(Number.isFinite)) return null;
  const total = ticks.reduce((a, b) => a + b, 0);
  return { busy: total - (ticks[3] ?? 0) - (ticks[4] ?? 0), total };
}

// src/core/store/lock-holders.ts
var WRITE_LOCK_BYTE = 120;
var COMMAND_CHARS3 = 160;
var NO_COMMAND = "command unknown";
function holdersFrom(source, databasePath) {
  try {
    const shm = `${databasePath}-shm`;
    const key = source.fileKey(shm);
    if (key === null) return existsSync6(shm) ? void 0 : [];
    const locks = source.locks();
    if (locks === null) return void 0;
    const entries = onWriteLock(locks, key);
    const held = entries.filter((e) => !e.blocked && e.access === "write");
    const waiting = entries.filter((e) => e.blocked);
    return [...named(source, held, false), ...named(source, waiting, true)];
  } catch {
    return void 0;
  }
}
var PAUSE = new Int32Array(new SharedArrayBuffer(4));
function onWriteLock(locks, key) {
  const inode = inodeOf(key);
  const onByte = locks.filter(
    (e) => e.kind === "POSIX" && e.pid !== null && e.start !== void 0 && e.start <= WRITE_LOCK_BYTE && (e.end === null || e.end !== void 0 && e.end >= WRITE_LOCK_BYTE) && inodeOf(e.file) === inode
  );
  const exact = onByte.filter((e) => e.file === key);
  return exact.length > 0 ? exact : onByte;
}
function inodeOf(key) {
  return key.slice(key.lastIndexOf(":") + 1);
}
function named(source, entries, waiting) {
  const holders = [];
  for (const { pid } of entries) {
    if (pid === null || holders.some((h) => h.pid === pid)) continue;
    const args = source.cmdline(pid);
    holders.push({ pid, command: args === null ? NO_COMMAND : shortCommand(args), waiting });
  }
  return holders;
}
function shortCommand(args) {
  const words = args.map(
    (arg, at) => arg.startsWith("/") && (at === 0 || /\.[cm]?[jt]s$/.test(arg)) ? basename4(arg) : arg
  );
  const line = words.join(" ").replace(/\s+/g, " ").trim();
  if (line === "") return NO_COMMAND;
  return line.length > COMMAND_CHARS3 ? `${line.slice(0, COMMAND_CHARS3 - 3)}...` : line;
}
function describeHolders(holders) {
  const holder = holders?.find((entry) => !entry.waiting);
  return holder === void 0 ? "the holder is not known" : `held by pid ${holder.pid} (${holder.command})`;
}

// src/core/ps/locks.ts
var PS_LOCKS_VERSION = 1;
function readLocks(source, places, repo) {
  const others = repo ? [] : discover(source, source.processTable(), places).daemons.flatMap((d) => d.commonDir === null ? [] : [d.commonDir]).filter((dir) => dir !== places.commonDir);
  const current = places.commonDir === null ? [] : [places.commonDir];
  const repositories = [...current, ...[...new Set(others)].sort()].map((commonDir) => ({
    commonDir,
    current: commonDir === places.commonDir,
    store: lockedFile(source, storePaths(commonDir).database),
    codeStore: lockedFile(source, codeStoreOf(commonDir))
  }));
  return { version: PS_LOCKS_VERSION, repositories };
}
function codeStoreOf(commonDir) {
  return join20(storePaths(commonDir).dir, "code.sqlite");
}
function lockedFile(source, path) {
  return { path, exists: existsSync7(path), holders: holdersFrom(source, path) ?? null };
}
function renderLocks(locks, cwd) {
  if (locks.repositories.length === 0) {
    return `No Squeal store to show: no daemon of this user runs, and ${cwd} is not inside a git repository.
`;
  }
  const lines = ["Write locks of each Squeal store, from /proc/locks:", ""];
  for (const r of locks.repositories) {
    lines.push(`${join20(r.commonDir, "squeal")}${r.current ? " (this repository)" : ""}`);
    lines.push(...fileLines("store.sqlite", r.store), ...fileLines("code.sqlite", r.codeStore));
  }
  const files = locks.repositories.flatMap((r) => [r.store, r.codeStore]);
  if (files.every((f) => f.holders !== null && f.holders.length === 0)) {
    lines.push("", "No process holds or waits for a store's write lock.");
  }
  return `${lines.join("\n")}
`;
}
var NAME_WIDTH = "store.sqlite".length + 2;
function fileLines(name2, file) {
  const label = `  ${name2.padEnd(NAME_WIDTH)}`;
  const indent = " ".repeat(label.length);
  if (!file.exists) return [`${label}no file`];
  if (file.holders === null) return [`${label}holders unknown: /proc/locks cannot be read`];
  if (file.holders.length === 0) return [`${label}not held`];
  const clauses = file.holders.map(
    (h) => h.waiting ? `pid ${h.pid} waits (${h.command})` : describeHolders([h])
  );
  if (file.holders.every((h) => h.waiting)) clauses.unshift("not held");
  return clauses.map((clause, at) => `${at === 0 ? label : indent}${clause}`);
}

// src/core/ps/held-lines.ts
function heldCommandBlock(held) {
  if (held.length === 0) return [];
  return ["", "Held commands", ...held.map(heldLine)];
}
function heldLine(h) {
  const parts = [
    `pid ${h.pid ?? UNKNOWN}`,
    worktreeOf(h),
    placementOf(h),
    ...h.placement === "remote" ? ["CPU and memory on the remote"] : [`CPU ${percent(h.cpuPct)}`, `memory ${bytes(h.privateBytes, true)}`],
    h.permitIndex !== null ? `permit ${h.permitIndex}` : h.placement === "remote" ? "no local permit" : "no permit held",
    ...h.remainingMs === null ? [] : [`${columnDuration(h.remainingMs)} left`]
  ];
  return `  ${parts.join(" \xB7 ")} \xB7 \`${h.command}\``;
}
function worktreeOf(h) {
  if (h.root !== null) return h.root;
  return h.worktreeId === null ? "worktree unknown" : `worktree ${h.worktreeId.slice(0, 8)}`;
}
function placementOf(h) {
  if (h.placement === "local") return "local";
  if (h.placement === "remote") return `remote ${h.remoteMachineId ?? "machine unknown"}`;
  return "placement not recorded";
}

// src/core/ps/render.ts
var STATE_WIDTH = 19;
var DETAIL = "      ";
var render = (snapshot, { full }) => {
  const lines = [
    firstLine(snapshot),
    hostLine(snapshot.host, snapshot.squeal.pool),
    squealLine(snapshot)
  ];
  if (snapshot.repositories.length === 0) lines.push("", "No Squeal daemon runs.");
  for (const repository of snapshot.repositories)
    lines.push("", ...repositoryBlock(repository, snapshot, full));
  lines.push(...heldCommandBlock(snapshot.heldCommands ?? []));
  if (snapshot.orphans.length > 0) {
    lines.push("", "Processes no live daemon owns");
    for (const orphan of snapshot.orphans) lines.push(...orphanLines(orphan, snapshot.at));
  }
  if (snapshot.files.length > 0) {
    lines.push("", "Files no live process uses");
    for (const file of snapshot.files) lines.push(...fileLines2(file));
  }
  lines.push(...storeProcessLines(snapshot.storeProcesses ?? []));
  lines.push(...containerBlock(snapshot.containers ?? []));
  const checkouts = snapshot.checkouts ?? [];
  if (checkouts.length > 0) {
    lines.push("", "Temporary checkouts");
    for (const checkout of checkouts) lines.push(...checkoutLines(checkout, snapshot.at));
  }
  if (snapshot.unflaggedFiles !== null) {
    const counts = snapshot.unflaggedFiles.map((f) => `${f.kind} ${thousands(f.count)}`);
    lines.push(
      "",
      `Files that never get a flag: ${counts.length === 0 ? "none" : counts.join(", ")}`
    );
  }
  if (snapshot.unknown.length > 0 && !full)
    lines.push("", `Unknown: ${count(snapshot.unknown.length, "value")}; --full names each`);
  if (snapshot.unknown.length > 0 && full) {
    lines.push("", "Unknown");
    for (const u of snapshot.unknown) lines.push(`  ${u.what}: ${u.why}`);
  }
  return `${lines.join("\n")}
`;
};
function firstLine(s) {
  const names4 = /* @__PURE__ */ new Map();
  const daemons = s.repositories.flatMap((r) => r.daemons);
  const all2 = [
    ...daemons.flatMap((d) => [...d.flags, ...d.processes.flatMap((p) => p.flags)]),
    ...s.orphans.flatMap((o) => o.flags),
    ...s.files,
    ...(s.checkouts ?? []).flatMap((c) => c.flags)
  ];
  for (const f of all2) names4.set(f.flag, (names4.get(f.flag) ?? 0) + 1);
  const listed = [...names4].map(([name2, n]) => n === 1 ? name2 : `${name2} \xD7${n}`).join(", ");
  const flags = s.flags === 0 ? "no flags" : `${count(s.flags, "flag")}: ${listed}`;
  const processes = count(s.squeal.testProcesses, "test process", "test processes");
  return `squeal ps \xB7 ${count(s.squeal.daemons, "daemon")}, ${processes} \xB7 ${flags}`;
}
function hostLine(h, pool) {
  const load = h.load === null ? "load unknown" : `load ${h.load.map((l) => l.toFixed(1)).join(" ")}`;
  const ceiling = pool.ceiling === void 0 ? [] : [`background ceiling ${Math.round(pool.ceiling * 10) / 10} busy CPUs`];
  const pressure2 = h.memoryPressure === null ? "memory pressure unknown" : `memory pressure ${share(h.memoryPressure.some)} (${share(h.memoryPressure.full)} full)`;
  const used = h.memTotal === null || h.memAvailable === null ? null : h.memTotal - h.memAvailable;
  const swap = h.swapUsed === null || h.swapTotal === null ? "swap unknown" : `swap ${ofGib(h.swapUsed, h.swapTotal)}`;
  return [
    `Host    ${load} on ${count(h.cpus, "CPU")}`,
    ...ceiling,
    `CPU pressure ${h.cpuPressure === null ? "unknown" : share(h.cpuPressure)}`,
    pressure2,
    `${used === null || h.memTotal === null ? "memory unknown" : `memory ${ofGib(used, h.memTotal)} used`}, ${swap}`
  ].join(" \xB7 ");
}
function squealLine(s) {
  const q = s.squeal;
  const out = q.skipped;
  const ofBusy = lower(q.cpuShare, out.cpuPct, (v) => `${share(v)} of busy`);
  const cpu = lower(q.cpuPct, out.cpuPct, (v) => `${cpus2(v)} CPUs`);
  const used = lower(q.memoryShare, out.privateBytes, (v) => `${share(v)} of used`);
  const kind = s.memory === "rss" ? "RSS" : "memory";
  const rss = s.memory === "rss" ? ", shared pages counted more than once" : "";
  const amount = lower(q.privateBytes, out.privateBytes, (v) => bytes(v)) ?? "unknown";
  const memory = `${kind} ${amount} (${used ?? "share of used unknown"})${rss}`;
  const swap = lower(q.swapBytes, out.swapBytes, (v) => `${bytes(v)} swap`) ?? "swap unknown";
  const pool = q.pool.held === null ? `pool ${q.pool.slots} permits, held unknown` : `pool ${q.pool.held} of ${count(q.pool.slots, "permit")}`;
  const busy = ofBusy ?? "share of busy unknown";
  return `Squeal  ${cpu === null ? "CPU unknown" : `CPU ${cpu} (${busy})`} \xB7 ${memory} + ${swap} \xB7 ${pool}`;
}
function repositoryBlock(r, s, full) {
  const name2 = r.commonDir === null ? "repository unknown" : r.commonDir.replace(/\/\.git$/, "");
  const cpu = lower(r.cpuPct, r.skipped.cpuPct, cpus2) ?? "unknown";
  const memory = lower(r.privateBytes, r.skipped.privateBytes, (v) => bytes(v)) ?? "unknown";
  const lines = [
    [
      `${name2}${r.current ? " (this repository)" : ""}`,
      count(r.daemons.length, "daemon"),
      `CPU ${cpu}`,
      `${s.memory === "rss" ? "RSS" : "memory"} ${memory}`
    ].join(" \xB7 "),
    row("  ", {
      state: "STATE",
      pid: "PID",
      worktree: "WORKTREE",
      version: "VERSION",
      up: "UP",
      cpu: "CPU",
      time: "CPU TIME",
      memory: s.memory === "rss" ? "RSS" : "MEMORY",
      swap: "SWAP",
      work: "WORK"
    })
  ];
  for (const d of r.daemons) {
    lines.push(...daemonLines(d, s.at));
    for (const h of d.hosts ?? []) lines.push(runnerHostLine(h, s.at));
    for (const p of d.processes) lines.push(...processLines(p, s.at, full));
  }
  return lines;
}
function daemonLines(d, at) {
  const margin = d.flags.length > 0 ? "! " : "  ";
  const own = d.state.length < STATE_WIDTH;
  const version = [d.version ?? UNKNOWN, d.harness].filter((v) => v !== null).join(" ");
  return [
    ...own ? [] : [`${margin}${d.state}`],
    row(own ? margin : "  ", {
      state: own ? d.state : "",
      pid: String(d.pid),
      worktree: d.worktreeId?.slice(0, 8) ?? UNKNOWN,
      version,
      up: age(d.startedAt, at),
      cpu: percent(d.cpuPct),
      time: cpuTime2(d.cpuMs),
      memory: bytes(d.privateBytes, true),
      swap: bytes(d.swapBytes, true),
      work: workOf(d, at)
    }),
    ...flagLines(d.flags)
  ];
}
function runnerHostLine(h, at) {
  const { machine } = h;
  return row("  ", {
    state: `  host ${h.runner ?? "runner"}`,
    pid: String(h.pid),
    detail: h.target === null ? "local" : machine === void 0 ? `remote ${h.target} (ssh)` : `remote ${machine.provider}`,
    up: age(h.startedAt, at),
    cpu: percent(h.cpuPct),
    time: cpuTime2(h.cpuMs),
    memory: bytes(h.privateBytes, true),
    swap: bytes(h.swapBytes, true),
    work: machine === void 0 ? "" : `${machine.id}, ${machine.state}`
  });
}
function processLines(p, at, full) {
  const d = p.descendants;
  const and = (own, sum) => d.count === 0 ? own : own === null || sum === null ? null : own + sum;
  const plus = (text2, out) => out > 0 && text2 !== UNKNOWN ? `${text2}+` : text2;
  const children = d.count === 0 ? [] : [`+${count(d.count, "child", "children")}`];
  const lines = [
    row(p.flags.length > 0 ? "! " : "  ", {
      state: `  ${p.lane ?? p.runner ?? "test"}`,
      pid: String(p.pid),
      detail: detailOf(p),
      up: age(p.startedAt, at),
      cpu: plus(percent(and(p.cpuPct, d.cpuPct)), d.skipped.cpuPct),
      time: cpuTime2(and(p.cpuMs, d.cpuMs)),
      memory: plus(bytes(and(p.privateBytes, d.privateBytes), true), d.skipped.privateBytes),
      swap: plus(bytes(and(p.swapBytes, d.swapBytes), true), d.skipped.swapBytes),
      work: [...p.escaped ? ["escaped"] : [], `nice ${p.nice}`, ...children].join(", ")
    }),
    ...flagLines(p.flags)
  ];
  if (!full) return lines;
  for (const c of d.list ?? [])
    lines.push(
      row("  ", {
        state: `    ${c.comm}`,
        pid: String(c.pid),
        detail: "",
        up: "",
        cpu: percent(c.cpuPct),
        time: cpuTime2(c.cpuMs),
        memory: bytes(c.privateBytes, true),
        swap: bytes(c.swapBytes, true),
        work: ""
      })
    );
  return lines;
}
function orphanLines(o, at) {
  return o.flags.flatMap((f) => [
    `  ! ${f.flag}  pid ${o.pid} ${o.comm}, up ${age(o.startedAt, at)} (${f.reason})`,
    `${DETAIL}ends it: ${f.command ?? "none"}`
  ]);
}
function fileLines2(f) {
  return [`  ! ${f.flag}  ${f.path} (${f.reason})`, `${DETAIL}ends it: ${f.command}`];
}
function checkoutLines(c, at) {
  const mark = c.flags.length > 0 ? "!" : " ";
  const commit = c.commit === null ? UNKNOWN : c.commit.slice(0, 12);
  const pid = c.pid === null ? UNKNOWN : String(c.pid);
  const owner = c.owner === "live" ? "" : `  owner ${c.owner}`;
  const kind = c.kind === "commit" ? "commit worktree  " : "";
  const who = c.daemon === true ? "daemon pid" : "pid";
  return [
    `  ${mark} ${kind}${c.path}  ${who} ${pid}  age ${age(c.createdAt, at)}  at ${commit}${owner}`,
    ...flagLines(c.flags)
  ];
}
function flagLines(flags) {
  return flags.flatMap((f) => [
    `${DETAIL}${f.flag}: ${f.reason}`,
    `${DETAIL}ends it: ${f.command ?? "none"}`
  ]);
}
function workOf(d, at) {
  if (d.phase === "waiting") return "waits for its lock";
  const w = d.work;
  const parts = w.tiers.map(
    (t) => `${t.lane === null ? "" : `${t.lane} `}tier, ${count(t.files, "file")}`
  );
  if (w.tiers.length === 0)
    for (const c of w.checkpoints) parts.push(`checkpoint, ${count(c.files, "file")}`);
  if (w.pending === null) parts.push("work unknown");
  else if (w.pending > 0) parts.push(`${w.pending} pending`);
  if (d.consumers.length > 0) parts.push(count(d.consumers.length, "session"));
  if (ownDeparture2(d)) parts.push(`session left ${age(w.departedAt, at)} ago`);
  return parts.length === 0 ? "idle" : parts.join("; ");
}
function ownDeparture2(d) {
  const left = d.work.departedAt;
  return left !== null && d.consumers.length === 0 && d.startedAt !== null && left >= d.startedAt;
}
function lower(value, out, text2) {
  return value === null ? null : `${out > 0 ? "at least " : ""}${text2(value)}`;
}
function detailOf(p) {
  if (p.runner === "vitest" && p.files === null) return "fork worker";
  if (p.files === null) return p.runner ?? "";
  const [only2] = p.files;
  return p.files.length === 1 && only2 !== void 0 ? only2 : `${p.runner ?? "test"}, ${count(p.files.length, "file")}`;
}
function row(margin, r) {
  const left = r.detail === void 0 ? (r.worktree ?? "").padEnd(10) + (r.version ?? "").padEnd(15) : clip(r.detail, 24).padEnd(25);
  const line = margin + r.state.padEnd(STATE_WIDTH) + r.pid.padEnd(9) + left + r.up.padStart(4) + r.cpu.padStart(6) + r.time.padStart(10) + "  " + r.memory.padEnd(8) + r.swap.padEnd(6) + r.work;
  return line.trimEnd();
}
function clip(text2, width) {
  return text2.length <= width ? text2 : `\u2026${text2.slice(text2.length - width + 1)}`;
}

// src/core/ps/checkouts.ts
import { basename as basename6, dirname as dirname12 } from "node:path";

// src/core/checkout/commit-identity.ts
import { lstatSync as lstatSync4, readdirSync as readdirSync9, readFileSync as readFileSync14, realpathSync as realpathSync2, rmdirSync, rmSync as rmSync4 } from "node:fs";
import { basename as basename5, dirname as dirname11, isAbsolute as isAbsolute9, join as join23, resolve as resolve3 } from "node:path";

// src/core/daemon/lease-process.ts
function leaseProcessAlive(holder) {
  const { pid, startTime, pidNamespace: namespace } = holder;
  if (startTime !== null && namespace !== null) {
    try {
      return harnessAlive(
        { pid, startTime, pidNamespace: namespace },
        pidNamespace(),
        readProcStat
      );
    } catch {
      return null;
    }
  }
  try {
    process.kill(pid, 0);
    return true;
  } catch (error) {
    const code = error.code;
    return code === "ESRCH" ? false : code === "EPERM" ? true : null;
  }
}

// src/core/checkout/marker.ts
import { readFileSync as readFileSync13, renameSync as renameSync3, writeFileSync as writeFileSync3 } from "node:fs";
import { join as join21 } from "node:path";
var MARKER_VERSION = 1;
function markerPath(folder) {
  return join21(folder, "marker.json");
}
function treePath(folder) {
  return join21(folder, "tree");
}
function readMarker(folder) {
  let value;
  try {
    value = JSON.parse(readFileSync13(markerPath(folder), "utf8"));
  } catch {
    return null;
  }
  if (!isRecord(value) || value.v !== MARKER_VERSION || !isRecord(value.owner)) return null;
  const { owner, commit, commonDir, createdAt, group, fingerprint, daemon, installed } = value;
  if (typeof owner.pid !== "number") return null;
  if (typeof commit !== "string" || typeof commonDir !== "string") return null;
  if (typeof createdAt !== "number") return null;
  return {
    v: MARKER_VERSION,
    owner: leaseOf(owner),
    commit,
    commonDir,
    createdAt,
    ...isRecord(group) && typeof group.pid === "number" ? { group: leaseOf(group) } : {},
    ...typeof fingerprint === "string" ? { fingerprint } : {},
    ...isRecord(daemon) && typeof daemon.pid === "number" ? { daemon: leaseOf(daemon) } : {},
    ...installed === true ? { installed } : {}
  };
}
function leaseOf(value) {
  return {
    pid: value.pid,
    startTime: typeof value.startTime === "number" ? value.startTime : null,
    pidNamespace: typeof value.pidNamespace === "string" ? value.pidNamespace : null
  };
}
function ownerOf(marker) {
  return marker.daemon ?? marker.owner;
}
function ownerState(marker) {
  const alive = leaseProcessAlive(ownerOf(marker));
  return alive === null ? "unknown" : alive ? "live" : "dead";
}

// src/core/checkout/location.ts
import { homedir as homedir2 } from "node:os";
import { dirname as dirname10, isAbsolute as isAbsolute8, join as join22 } from "node:path";
function cacheCheckoutsRoot(env = process.env, platform = process.platform) {
  return join22(cacheHome(env, platform), "squeal", "checkouts");
}
function cacheHome(env, platform) {
  const xdg = env.XDG_CACHE_HOME;
  if (xdg !== void 0 && xdg !== "" && isAbsolute8(xdg)) return xdg;
  const home = env.HOME !== void 0 && env.HOME !== "" ? env.HOME : homedir2();
  return platform === "darwin" ? join22(home, "Library", "Caches") : join22(home, ".cache");
}
function gitCheckoutsDir(commonDir) {
  return join22(commonDir, "squeal", "checkouts");
}

// src/core/checkout/commit-identity.ts
function commitFolderName(commit, fingerprint) {
  return `commit-${commit}-${fingerprint}`;
}
function commitIdentity(tree) {
  try {
    return identityOf(tree);
  } catch {
    return null;
  }
}
function identityOf(given2) {
  if (basename5(given2) !== "tree" || lstatOrNull(given2)?.isDirectory() !== true) return null;
  const tree = realpathSync2(given2);
  const folder = dirname11(tree);
  const marker = readMarker(folder);
  if (marker?.fingerprint === void 0) return null;
  const { commonDir, commit, fingerprint } = marker;
  if (basename5(folder) !== commitFolderName(commit, fingerprint)) return null;
  if (!isCheckoutLocation(dirname11(folder), commonDir)) return null;
  if (!isSqueals(tree, commonDir)) return null;
  return { tree, folder, marker: { ...marker, fingerprint } };
}
function isCheckoutLocation(dir, commonDir) {
  return dir === gitCheckoutsDir(commonDir) || basename5(dir) === worktreeIdOfRealPath(commonDir);
}
function isSqueals(tree, commonDir) {
  const dotGit2 = join23(tree, ".git");
  if (lstatOrNull(dotGit2)?.isFile() !== true) return false;
  const line = /^gitdir: (.+)$/m.exec(readFileSync14(dotGit2, "utf8"))?.[1]?.trim();
  if (line === void 0) return false;
  const admin = realpathSync2(isAbsolute9(line) ? line : resolve3(tree, line));
  if (dirname11(admin) !== join23(commonDir, "worktrees")) return false;
  const back = readFileSync14(join23(admin, "gitdir"), "utf8").trim();
  if (realpathSync2(isAbsolute9(back) ? back : resolve3(admin, back)) !== realpathSync2(dotGit2))
    return false;
  return readFileSync14(join23(admin, "locked"), "utf8").trim() === "squeal";
}
var IDENTITY_FAILED = "its tree is not a commit worktree Squeal made; check it and remove it by hand";

// src/core/checkout/sweep.ts
import { readdirSync as readdirSync10 } from "node:fs";
import { join as join24 } from "node:path";
function listCheckouts(dirs) {
  const listed = [];
  for (const dir of dirs) {
    for (const name2 of entriesOf2(dir)) {
      const folder = join24(dir, name2);
      const marker = readMarker(folder);
      listed.push({
        folder,
        tree: treePath(folder),
        marker,
        owner: marker === null ? "unknown" : ownerState(marker)
      });
    }
  }
  return listed.sort((a, b) => a.folder.localeCompare(b.folder));
}
function cacheRepositoryDirs(cacheRoot) {
  return entriesOf2(cacheRoot).map((name2) => join24(cacheRoot, name2));
}
function entriesOf2(dir) {
  try {
    return readdirSync10(dir, { withFileTypes: true }).filter((entry) => entry.isDirectory()).map((entry) => entry.name);
  } catch (error) {
    if (isMissing(error) || error.code === "ENOTDIR") return [];
    throw error;
  }
}

// src/core/ps/checkouts.ts
function readCheckouts(places, repo) {
  const cacheRoot = places.checkoutsRoot ?? cacheCheckoutsRoot({ HOME: places.home, XDG_CACHE_HOME: process.env.XDG_CACHE_HOME });
  const dirs = cacheRepositoryDirs(cacheRoot);
  if (places.commonDir !== null) dirs.push(gitCheckoutsDir(places.commonDir));
  return listCheckouts(dirs).filter((c) => !repo || c.marker !== null && c.marker.commonDir === places.commonDir).map(shapeOf);
}
function shapeOf(listed) {
  const { marker, owner } = listed;
  const dead = owner === "dead" && marker !== null;
  return {
    path: listed.tree,
    folder: listed.folder,
    commit: marker?.commit ?? null,
    commonDir: marker?.commonDir ?? null,
    pid: marker === null ? null : ownerOf(marker).pid,
    createdAt: marker?.createdAt ?? null,
    ...marker?.fingerprint === void 0 ? {} : { kind: "commit", daemon: marker.daemon !== void 0 },
    owner,
    flags: dead ? [deadFlag(listed, marker)] : []
  };
}
function deadFlag(listed, marker) {
  const reason = `its owner, pid ${ownerOf(marker).pid}, is gone`;
  if (marker.fingerprint === void 0)
    return { flag: "dead-checkout", reason, command: removal(marker.commonDir, listed) };
  if (commitIdentity(listed.tree) === null)
    return { flag: "dead-checkout", reason: `${reason}; ${IDENTITY_FAILED}`, command: null };
  const repo = basename6(marker.commonDir) === ".git" ? dirname12(marker.commonDir) : listed.tree;
  const command2 = `cd ${shellWord(repo)} && squeal stop --at ${marker.commit}`;
  return { flag: "dead-checkout", reason, command: command2 };
}
function removal(commonDir, listed) {
  const git = `git -C ${shellWord(commonDir)} worktree`;
  return [
    `${git} unlock ${shellWord(listed.tree)}`,
    `${git} remove --force ${shellWord(listed.tree)}`,
    `rm -rf ${shellWord(listed.folder)}`
  ].join("; ");
}

// src/core/ps/host.ts
import { join as join25 } from "node:path";
var hostTotals = (first, second) => {
  const a = first.cpuTime;
  const b = second.cpuTime;
  const total = a === null || b === null ? 0 : b.total - a.total;
  return {
    load: second.load,
    cpus: second.cpus,
    cpuPressure: second.cpuPressure,
    memoryPressure: second.memoryPressure,
    memTotal: second.memTotal,
    memAvailable: second.memAvailable,
    swapTotal: second.swapTotal,
    swapUsed: second.swapUsed,
    busyCpuPct: a === null || b === null || total <= 0 ? null : (b.busy - a.busy) / total * 100
  };
};
function cpuShare(cpuPct, first, second, clockTicks) {
  const windowMs = second.atMs - first.atMs;
  const a = first.host?.cpuTime ?? null;
  const b = second.host?.cpuTime ?? null;
  if (cpuPct === null || a === null || b === null || windowMs <= 0) return null;
  const busyPct = ticksToMs(b.busy - a.busy, clockTicks) / windowMs * 100;
  return busyPct <= 0 ? null : cpuPct / busyPct * 100;
}
function memoryShare(privateBytes, host) {
  if (privateBytes === null || host.memTotal === null || host.memAvailable === null) return null;
  const used = host.memTotal - host.memAvailable;
  return used <= 0 ? null : privateBytes / used * 100;
}
var PERMIT2 = /^(pool\.\d+|slow(\.\d+)?|group\.[A-Za-z0-9][A-Za-z0-9_-]*\.\d+)\.lock$/;
var REPOSITORY_PERMIT = /^(slow(\.\d+)?|group\.[A-Za-z0-9][A-Za-z0-9_-]*\.\d+)\.lock$/;
var readPool = (source, places, daemons, readings = [source.locks()], cpus3 = source.host().cpus) => {
  const { slots: slots2, ceiling } = capacityOf(places.userConfig, cpus3);
  const holders = /* @__PURE__ */ new Map();
  for (const locks of readings)
    for (const [file, pids3] of holdersOf(locks ?? [])) holders.set(file, pids3);
  let held = 0;
  const permits = /* @__PURE__ */ new Map();
  const foreign = [];
  for (const path of permitFiles(places)) {
    const key = source.fileKey(path);
    const pids3 = key === null ? void 0 : holders.get(key);
    if (pids3 === void 0) continue;
    held++;
    for (const pid of pids3) {
      if (daemons.has(pid)) permits.set(pid, (permits.get(pid) ?? 0) + 1);
      else foreign.push({ pid, path });
    }
  }
  if (readings.some((locks) => locks === null))
    return { pool: { slots: slots2, held: null, ceiling }, permits: /* @__PURE__ */ new Map(), foreign };
  return { pool: { slots: slots2, held, ceiling }, permits, foreign };
};
function holdersOf(locks) {
  const holders = /* @__PURE__ */ new Map();
  for (const lock of locks) {
    if (lock.blocked || lock.access !== "write" || lock.pid === null) continue;
    const pids3 = holders.get(lock.file) ?? /* @__PURE__ */ new Set();
    holders.set(lock.file, pids3.add(lock.pid));
  }
  return holders;
}
function capacityOf(path, cpus3) {
  const shape = { capacity: { hostSlots: positiveInteger, backgroundShare, projects: () => null } };
  const defaults = {
    capacity: { hostSlots: defaultHostSlots(cpus3), backgroundShare: DEFAULT_BACKGROUND_SHARE }
  };
  const { capacity } = loadConfigFile(path, shape, defaults).value;
  return { slots: capacity.hostSlots, ceiling: backgroundCeiling(capacity.backgroundShare, cpus3) };
}
function permitFiles(places) {
  const files = [];
  const add = (dir, permit) => {
    for (const name2 of names(dir)) if (permit.test(name2)) files.push(join25(dir, name2));
  };
  for (const base of poolDirs(places)) {
    add(base, PERMIT2);
    for (const name2 of names(base)) {
      const dir = join25(base, name2);
      if (isRepositorySlotDir(dir)) add(dir, REPOSITORY_PERMIT);
    }
  }
  return files;
}

// src/core/ps/processes.ts
function parseMark2(mark) {
  const colon = mark.indexOf(":");
  if (colon < 0) return { token: mark, lane: null, runId: null };
  const rest2 = mark.slice(colon + 1);
  const hash = rest2.indexOf("#");
  const lane = hash < 0 ? rest2 : rest2.slice(0, hash);
  return {
    token: mark.slice(0, colon),
    lane: lane === "" ? null : lane,
    runId: hash < 0 ? null : rest2.slice(hash + 1)
  };
}
var attribute = (source, table, owners) => {
  const owner = new Map(owners.map((o) => [o.pid, o]));
  const marks = /* @__PURE__ */ new Map();
  if (source.readsMarks) {
    for (const pid of table.keys()) {
      if (owner.has(pid)) continue;
      const mark = source.markOf(pid);
      if (mark !== null) marks.set(pid, mark);
    }
  }
  const hosts = runnerHosts(source, table, owner, marks);
  const hostPids = new Set(hosts.map((h) => h.pid));
  const isHead = (pid) => {
    if (owner.has(pid) || hostPids.has(pid)) return false;
    const parent2 = table.get(pid)?.ppid;
    if (!source.readsMarks) return parent2 !== void 0 && owner.has(parent2);
    if (!marks.has(pid)) return false;
    const above = nearest(table, parent2, (p) => owner.has(p) || marks.has(p));
    return above === null || owner.has(above);
  };
  const pids3 = [...table.keys()].sort((a, b) => a - b);
  const heads = new Set(pids3.filter(isHead));
  const descendants = new Map([...heads].map((h) => [h, []]));
  for (const pid of pids3) {
    if (owner.has(pid) || heads.has(pid)) continue;
    const head = nearest(table, table.get(pid)?.ppid, (p) => owner.has(p) || heads.has(p));
    if (head !== null) descendants.get(head)?.push(pid);
  }
  const byToken = /* @__PURE__ */ new Map();
  for (const o of owners) if (o.token !== null && !byToken.has(o.token)) byToken.set(o.token, o);
  const tokensKnown = owners.every((o) => o.token !== null);
  const processes = [];
  const unowned = [];
  for (const head of heads) {
    const mark = marks.get(head);
    const parsed3 = mark === void 0 ? null : parseMark2(mark);
    const ancestor = nearest(table, table.get(head)?.ppid, (p) => owner.has(p));
    const by = ancestor !== null ? owner.get(ancestor) : parsed3 === null ? void 0 : byToken.get(parsed3.token);
    if (by === void 0) {
      if (mark === void 0 || !tokensKnown) continue;
      for (const pid of [head, ...descendants.get(head) ?? []]) {
        const carried = marks.get(pid);
        if (carried !== void 0) unowned.push({ pid, mark: carried });
      }
      continue;
    }
    const args = source.cmdline(head);
    processes.push({
      pid: head,
      daemonPid: by.pid,
      escaped: ancestor === null,
      lane: parsed3?.lane ?? null,
      runId: parsed3 === null ? null : runOf(parsed3, by),
      runner: args === null ? null : runnerOf2(args),
      files: args === null ? null : filesOf(args),
      descendants: descendants.get(head) ?? []
    });
  }
  return { processes, unowned, ...hosts.length === 0 ? {} : { hosts } };
};
function runnerHosts(source, table, owner, marks) {
  const hosts = [];
  if (!source.readsMarks) return hosts;
  for (const [pid, row2] of table) {
    if (!owner.has(row2.ppid) || owner.has(pid) || marks.has(pid)) continue;
    const args = source.cmdline(pid);
    const host = args === null ? null : hostOf(args);
    if (host !== null) hosts.push({ pid, daemonPid: row2.ppid, ...host });
  }
  return hosts;
}
function hostOf(args) {
  const at = args.indexOf("runner-host");
  if (at > 0 && !/(^|\/)ssh$/.test(args[0] ?? "")) {
    const flag3 = args.indexOf("--runner", at);
    return { runner: flag3 < 0 ? null : args[flag3 + 1] ?? null, target: null };
  }
  const command2 = args.at(-1) ?? "";
  if (!/(^|\/)ssh$/.test(args[0] ?? "") || !/ runner-host /.test(command2)) return null;
  return { runner: /--runner (\S+)/.exec(command2)?.[1] ?? null, target: args.at(-2) ?? null };
}
function nearest(table, pid, is) {
  for (let at = pid, steps = 0; at !== void 0 && steps <= table.size; steps++) {
    if (is(at)) return at;
    const row2 = table.get(at);
    if (row2 === void 0 || row2.ppid === at) return null;
    at = row2.ppid;
  }
  return null;
}
function runOf(mark, owner) {
  if (mark.runId !== null) return mark.runId;
  const lane = mark.lane?.startsWith("slow:") === true ? "slow" : "fast";
  const ofLane = owner.tiers.filter((t) => t.lane === lane);
  if (ofLane.length > 0) return ofLane.length === 1 ? ofLane[0]?.runId ?? null : null;
  const [only2] = owner.tiers;
  return owner.tiers.length === 1 && only2?.lane === null ? only2.runId : null;
}
var VITEST_WORKER = /\/vitest\/dist\/workers\/[^/]+\.js$/;
function runnerOf2(args) {
  if (args.some((a) => VITEST_WORKER.test(a))) return "vitest";
  if (args.some((a) => a.startsWith("--basetemp=")) && isPytest(args)) return "pytest";
  if (args.includes("--test")) return "node-test";
  return null;
}
function isPytest(args) {
  return args.some((a, i) => a === "-m" && args[i + 1] === "pytest" || /(^|\/)pytest$/.test(a));
}
function filesOf(args) {
  const runner = runnerOf2(args);
  if (runner === "pytest")
    return args.slice(args.findLastIndex((a) => a.startsWith("--basetemp=")) + 1);
  if (runner === "node-test")
    return args.slice(args.indexOf("--test") + 1).filter((a) => !a.startsWith("-"));
  return null;
}

// src/core/ps/snapshot-shape.ts
import { basename as basename8 } from "node:path";

// src/core/runner-host/remote/machines-store.ts
import { mkdirSync as mkdirSync4, readFileSync as readFileSync18, renameSync as renameSync4, writeFileSync as writeFileSync4 } from "node:fs";
import { homedir as homedir4 } from "node:os";
import { dirname as dirname15, isAbsolute as isAbsolute11, join as join31 } from "node:path";

// src/core/runner-host/remote/providers/agent37/index.ts
import { randomBytes as randomBytes2 } from "node:crypto";

// src/core/runner-host/remote/connect.ts
import { createHash as createHash4 } from "node:crypto";
import { hostname } from "node:os";

// src/core/types/runner-traits.ts
function declareTraits(stated = {}) {
  const { omittedTestFiles, slowWidth, tierWidth, tierPart, besideBacklog, backlogSlot } = stated;
  const { focuses, lane, backgroundRunsRemotely, remoteGrant } = stated;
  return {
    omittedTestFiles: () => omittedTestFiles?.() ?? 0,
    slowWidth: (testFiles2) => Math.max(1, slowWidth?.(testFiles2) ?? testFiles2.length),
    tierWidth: (testFile, grant) => Math.max(1, tierWidth?.(testFile, grant) ?? grant),
    tierPart: (testFile) => tierPart?.(testFile) ?? "",
    besideBacklog: (testFile) => besideBacklog?.(testFile) ?? false,
    backlogSlot: (testFile) => {
      const files = backlogSlot?.(testFile) ?? null;
      return files === null ? null : Math.max(1, Math.floor(files));
    },
    focuses: (testFile) => focuses?.(testFile) ?? false,
    lane: (testFile) => lane?.(testFile) ?? "",
    backgroundRunsRemotely: (testFile) => backgroundRunsRemotely?.(testFile) ?? false,
    promotedRunsRemotely: (testFile) => stated.promotedRunsRemotely?.(testFile) ?? false,
    remoteGrant: (testFile) => {
      const grant = remoteGrant?.(testFile) ?? null;
      return grant === null || !(grant >= 1) ? null : Math.floor(grant);
    }
  };
}
var NO_TRAITS = declareTraits();

// src/core/fs/command-line.ts
var COMMAND_LINE_PATH_BYTES = 16 * 1024;

// src/runners/observe/outside.ts
import { dirname as dirname13, sep } from "node:path";
import { fileURLToPath } from "node:url";
var OWN = `${dirname13(dirname13(fileURLToPath(import.meta.url)))}${sep}`;

// src/runners/jest/run/wrapper-config.ts
var INLINE_PROJECT_RULE = String.raw`
const inlineName = (entry) => {
  const d = entry.displayName;
  if (typeof d === "string") return d.trim();
  return d !== null && typeof d === "object" && typeof d.name === "string" ? d.name.trim() : "";
};
const inlineProjects = (list) => (Array.isArray(list) ? list : [])
  .filter((entry) => entry !== null && typeof entry === "object" && !Array.isArray(entry));
const inlineSelectors = (list) => {
  const names = inlineProjects(list).map(inlineName);
  return names.map((name, i) =>
    name !== "" && !name.startsWith("#") && names.indexOf(name) === names.lastIndexOf(name) ? name : "#" + i);
};
const selectInline = (list, selector) => {
  const inlines = inlineProjects(list);
  if (/^#\d+$/.test(selector)) {
    const at = inlines[Number(selector.slice(1))];
    if (at === undefined) {
      throw new Error("its Jest config has no inline project " + selector + ": it has " + inlines.length);
    }
    return at;
  }
  const hits = inlines.filter((entry) => inlineName(entry) === selector);
  if (hits.length !== 1) {
    throw new Error("its Jest config has " + (hits.length === 0 ? "no" : hits.length) +
      " inline projects with displayName " + JSON.stringify(selector) + ": name one by #<index>");
  }
  return hits[0];
};
const inlineOptions = (selected, configDir) => {
  const options = { ...selected };
  delete options.projects;
  const rootDir = options.rootDir;
  options.rootDir = typeof rootDir !== "string" || rootDir === "" ? configDir
    : rootDir.startsWith("<rootDir>") ? path.resolve(configDir, path.normalize("./" + rootDir.slice(9)))
    : path.resolve(configDir, rootDir);
  return options;
};
`;

// src/runners/pytest/run/bytecode.ts
var ABANDONED_MS = 24 * 60 * 60 * 1e3;

// node_modules/.pnpm/smol-toml@1.9.1/node_modules/smol-toml/dist/stringify.js
var HAS_WELLFORMED = !!"".isWellFormed;

// src/core/runner-host/remote/ssh.ts
import { spawn } from "node:child_process";
function shellQuote(word) {
  return /^[A-Za-z0-9_./:=@%+,-]+$/.test(word) ? word : `'${word.replaceAll("'", `'\\''`)}'`;
}
function sshArgs(target, command2) {
  return ["-T", "-o", "BatchMode=yes", ...target.args ?? [], target.destination, command2];
}
function validTarget(target) {
  return typeof target === "string" && /^[^-\s][^\s]*$/.test(target) && !new RegExp("\\p{Cc}", "u").test(target);
}
var OWN_GROUP = process.platform !== "win32";
function spawnSsh(target, command2) {
  return spawn(target.ssh ?? "ssh", sshArgs(target, command2), {
    env: target.env ?? process.env,
    stdio: ["pipe", "pipe", "pipe"],
    detached: OWN_GROUP
  });
}
var KEEP2 = 4e3;
function sshRun(target, command2, options) {
  return new Promise((resolve6) => {
    const { signal } = options;
    if (signal?.aborted === true) {
      resolve6({ code: null, stdout: "", stderr: "", failure: "aborted before it started" });
      return;
    }
    let child;
    try {
      child = spawnSsh(target, command2);
    } catch (error) {
      resolve6({ code: null, stdout: "", stderr: "", failure: `could not start ssh: ${error}` });
      return;
    }
    let stdout = "";
    let stderr = "";
    let failure;
    child.stdout.setEncoding("utf8").on("data", (chunk) => {
      stdout += chunk;
    });
    child.stderr.setEncoding("utf8").on("data", (chunk) => {
      stderr = (stderr + chunk).slice(-KEEP2);
    });
    child.stdin.on("error", () => {
    });
    const timer = setTimeout(() => {
      failure = `no answer within ${options.deadlineMs} ms`;
      child.kill("SIGKILL");
      ended(null);
    }, options.deadlineMs);
    child.on("error", (error) => {
      failure ??= `could not start ssh: ${error.message}`;
    });
    let settled = false;
    const ended = (code) => {
      if (settled) return;
      settled = true;
      clearTimeout(timer);
      signal?.removeEventListener("abort", onAbort);
      resolve6({
        code,
        stdout,
        stderr: stderr.trim(),
        ...failure === void 0 ? {} : { failure }
      });
    };
    const onAbort = () => {
      failure ??= "aborted";
      child.kill("SIGKILL");
      ended(null);
    };
    signal?.addEventListener("abort", onAbort, { once: true });
    child.on("close", ended);
    const { input } = options;
    if (input === void 0) child.stdin.end();
    else if (Buffer.isBuffer(input)) child.stdin.end(input);
    else input.pipe(child.stdin);
  });
}
function sshFailure(what, result) {
  const why = result.failure ?? (result.stderr === "" ? `exit code ${String(result.code)}` : result.stderr.split("\n").at(-1));
  return `${what}: ${why}`;
}

// src/core/runner-host/remote/bundle.ts
var CHECK_SCRIPT = [
  'const fs=require("fs"),path=require("path"),crypto=require("crypto");',
  "const [,mode,dir,want]=process.argv;const files=[];",
  'const walk=(d,r)=>{for(const e of fs.readdirSync(d,{withFileTypes:true})){const p=r===""?e.name:r+"/"+e.name;',
  "if(e.isDirectory())walk(path.join(d,e.name),p);else if(e.isFile())files.push(p);}};",
  'let got="absent";try{walk(dir,"");files.sort();const h=crypto.createHash("sha256");',
  'for(const f of files){const b=fs.readFileSync(path.join(dir,f));h.update(f+"\\n"+b.length+"\\n");h.update(b);}',
  'got=h.digest("hex");}catch{}',
  'const bundle=got===want?"present":got==="absent"?"absent":"differs";',
  'if(mode==="verify")process.exit(bundle==="present"?0:1);',
  // Row 026-27: the remote's Git, in the same ssh call; `null` when it has none.
  'let git=null;try{git=require("child_process").execFileSync("git",["--version"],{encoding:"utf8",stdio:["ignore","pipe","ignore"]}).trim();}catch{}',
  "process.stdout.write(JSON.stringify({node:process.version,platform:process.platform,arch:process.arch,bundle,git}));"
].join("");

// src/core/daemon/required-commands.ts
var MISSING_SCRIPT = [
  'const fs=require("fs"),path=require("path");',
  'const dirs=(process.env.PATH||"").split(path.delimiter).filter((d)=>d!=="");',
  "const ok=(p)=>{try{fs.accessSync(p,fs.constants.X_OK);return fs.statSync(p).isFile();}catch{return false;}};",
  "process.stdout.write(JSON.stringify(process.argv.slice(1).filter((c)=>!dirs.some((d)=>ok(path.join(d,c))))));"
].join("");

// src/core/runner-host/remote/remote-setup.ts
var SETUP_MS = 9e5;

// src/core/runner-host/remote/tree.ts
var WRITE_BYTES = 8 * 1024 * 1024;

// src/core/keys/pnpm-lockfile.ts
var PNPM_VIRTUAL_STORE = "node_modules/.pnpm";
var PNPM_LOCKFILE = `${PNPM_VIRTUAL_STORE}/lock.yaml`;

// src/core/runner-host/remote/package-manager.ts
var NUM = "(?:0|[1-9]\\d{0,8})";
var PRE = "(?:0|[1-9]\\d*|\\d*[A-Za-z-][0-9A-Za-z-]*)";
var VERSION2 = new RegExp(`^${NUM}\\.${NUM}\\.${NUM}(?:-${PRE}(?:\\.${PRE})*)?$`);

// src/core/runner-host/remote/connect.ts
var REMOTE_DEADLINES = {
  sshMs: 12e4,
  installMs: 18e5,
  setupMs: SETUP_MS + 6e4
};
function treeDir(places, root) {
  if (places.tree !== void 0) return places.tree;
  const key = createHash4("sha256").update(`${hostname()}\0${root}`).digest("hex").slice(0, 16);
  return `${places.cache}/squeal/trees/${key}`;
}
function repositoryHash(repositoryKey) {
  return createHash4("sha256").update(repositoryKey).digest("hex");
}
function repositoryTreeDir(cache, repositoryKey) {
  return `${cache}/squeal/trees/repo-${repositoryHash(repositoryKey).slice(0, 16)}`;
}
function slotTreeDir(cache, repositoryKey, slotIndex) {
  return `${repositoryTreeDir(cache, repositoryKey)}-slot-${slotIndex}`;
}

// src/core/runner-host/remote/providers/bootstrap/abort.ts
var BootstrapAborted = class extends Error {
  constructor(provider) {
    super(`${provider} acquire stopped: the daemon's exit began`);
  }
};

// src/core/runner-host/remote/providers/bootstrap/bundle-cache.ts
import { execFile as execFile3 } from "node:child_process";
import { createHash as createHash5, randomBytes } from "node:crypto";
import { copyFile, link, mkdir, readdir, rename, rm, stat } from "node:fs/promises";
import { join as join26, resolve as resolve4 } from "node:path";
import { promisify as promisify3 } from "node:util";
var run2 = promisify3(execFile3);
var MAX_CACHED_BUNDLES = 2;
var SINGLE_THREAD_PACK = ["-c", "pack.threads=1"];
function fullBundleKey(local) {
  const lines = local.refs.split("\n").filter((line) => !line.startsWith("ref "));
  return createHash5("sha256").update(lines.join("\n")).digest("hex").slice(0, 24);
}
function expectedBundleRefs(local) {
  const tags = /* @__PURE__ */ new Map();
  for (const line of local.refs.split("\n")) {
    if (!line.startsWith("tag ")) continue;
    const rest2 = line.slice(4);
    const space = rest2.indexOf(" ");
    if (space > 0) tags.set(rest2.slice(space + 1), rest2.slice(0, space));
  }
  return { head: local.head, tags };
}
async function currentFullBundleKey(root, signal) {
  try {
    const { stdout } = await run2("git", ["-C", root, "show-ref", "--head", "--tags"], {
      maxBuffer: 64 * 1024 * 1024,
      ...signal === void 0 ? {} : { signal }
    });
    const shown = stdout.split("\n").map((line) => line.trim()).filter((line) => line !== "").map((line) => line.split(" "));
    const head = shown.find(([, name2]) => name2 === "HEAD")?.[0];
    if (head === void 0 || !/^[0-9a-f]{40,64}$/.test(head)) return null;
    const tags = shown.filter(([object2, name2]) => object2 !== void 0 && name2?.startsWith("refs/tags/") === true).map(([object2, name2]) => `tag ${object2} ${name2}`).sort();
    const text2 = [`head ${head}`, ...tags].join("\n");
    return createHash5("sha256").update(text2).digest("hex").slice(0, 24);
  } catch {
    return null;
  }
}
async function bundleMatchesState(bundlePath, local, signal) {
  try {
    const { stdout } = await run2("git", ["bundle", "list-heads", bundlePath], {
      maxBuffer: 64 * 1024 * 1024,
      ...signal === void 0 ? {} : { signal }
    });
    const expected = expectedBundleRefs(local);
    let head;
    const tags = /* @__PURE__ */ new Map();
    for (const raw of stdout.split("\n")) {
      const line = raw.trim();
      if (line === "") continue;
      const space = line.indexOf(" ");
      if (space <= 0) continue;
      const oid = line.slice(0, space);
      const name2 = line.slice(space + 1);
      if (name2 === "HEAD") head = oid;
      else if (name2.startsWith("refs/tags/")) tags.set(name2, oid);
    }
    if (head !== expected.head || tags.size !== expected.tags.size) return false;
    for (const [name2, oid] of expected.tags) {
      if (tags.get(name2) !== oid) return false;
    }
    return true;
  } catch {
    return false;
  }
}
async function gitCommonDir(root) {
  try {
    const { stdout } = await run2("git", ["-C", root, "rev-parse", "--git-common-dir"], {
      maxBuffer: 1024 * 1024
    });
    const raw = stdout.trim();
    return raw === "" ? null : resolve4(root, raw);
  } catch {
    return null;
  }
}
async function createGitBundle(root, target, args, signal) {
  await run2("git", ["-C", root, ...SINGLE_THREAD_PACK, "bundle", "create", "-q", target, ...args], {
    maxBuffer: 1024 * 1024,
    ...signal === void 0 ? {} : { signal }
  });
}
async function hasBundle(path) {
  try {
    const info = await stat(path);
    return info.isFile() && info.size > 0;
  } catch {
    return false;
  }
}
async function pruneCache(cacheDir, keep) {
  let names4;
  try {
    names4 = await readdir(cacheDir);
  } catch {
    return;
  }
  const dated = [];
  for (const name2 of names4) {
    if (!name2.endsWith(".bundle")) continue;
    const path = join26(cacheDir, name2);
    if (path === keep) continue;
    try {
      const info = await stat(path);
      dated.push({ path, mtimeMs: info.mtimeMs });
    } catch {
    }
  }
  dated.sort((a, b) => b.mtimeMs - a.mtimeMs);
  for (const stale of dated.slice(Math.max(0, MAX_CACHED_BUNDLES - 1))) {
    await rm(stale.path, { force: true }).catch(() => {
    });
  }
}
async function pinToCaller(cached, target) {
  try {
    await link(cached, target);
    return;
  } catch {
    await rm(target, { force: true }).catch(() => {
    });
  }
  try {
    await copyFile(cached, target);
  } catch (error) {
    await rm(target, { force: true }).catch(() => {
    });
    throw error;
  }
}
async function ensureCachedBundle(root, local, cacheDir, cached, key, signal) {
  if (await hasBundle(cached) && await bundleMatchesState(cached, local, signal)) return true;
  signal?.throwIfAborted();
  if (await currentFullBundleKey(root, signal) !== key) return false;
  const tmp = join26(cacheDir, `${key}.${process.pid}.${randomBytes(4).toString("hex")}.tmp`);
  try {
    await createGitBundle(root, tmp, ["HEAD", "--tags"], signal);
    signal?.throwIfAborted();
    if (!await bundleMatchesState(tmp, local, signal)) {
      await rm(tmp, { force: true }).catch(() => {
      });
      return false;
    }
    await rename(tmp, cached);
  } catch (error) {
    await rm(tmp, { force: true }).catch(() => {
    });
    if (signal?.aborted === true) throw error;
    return false;
  }
  await pruneCache(cacheDir, cached);
  return true;
}
async function trySharedCache(root, local, target, deadlineMs, signal) {
  const common = await gitCommonDir(root);
  if (common === null) return null;
  const cacheDir = join26(common, "squeal", "remote-bundles");
  try {
    await mkdir(cacheDir, { recursive: true });
  } catch {
    return null;
  }
  const lockPath = join26(cacheDir, "bundle.lock.sqlite");
  let acquired;
  try {
    acquired = await awaitDaemonLock(lockPath, {
      timeoutMs: deadlineMs,
      pollMs: 50,
      checkMs: 50,
      giveUp: () => signal?.aborted === true
    });
  } catch {
    signal?.throwIfAborted();
    return null;
  }
  if (acquired === "gave-up" || acquired === "timed-out") {
    signal?.throwIfAborted();
    return null;
  }
  try {
    signal?.throwIfAborted();
    const key = fullBundleKey(local);
    const cached = join26(cacheDir, `${key}.bundle`);
    if (!await ensureCachedBundle(root, local, cacheDir, cached, key, signal)) return null;
    signal?.throwIfAborted();
    try {
      await pinToCaller(cached, target);
      return target;
    } catch (error) {
      if (signal?.aborted === true) throw error;
      return null;
    }
  } finally {
    acquired.release();
  }
}
async function sharedFullBundle(root, local, callerDir, deadlineMs, signal) {
  signal?.throwIfAborted();
  const fallback2 = join26(callerDir, "full.bundle");
  const fromCache = await trySharedCache(root, local, fallback2, deadlineMs, signal);
  if (fromCache !== null) return fromCache;
  signal?.throwIfAborted();
  await createGitBundle(root, fallback2, ["HEAD", "--tags"], signal);
  return fallback2;
}

// src/core/runner-host/remote/providers/bootstrap/git-index.ts
import { execFile as execFile4, spawn as spawn2 } from "node:child_process";
import { createWriteStream } from "node:fs";
import { join as join27 } from "node:path";
import { pipeline } from "node:stream/promises";
import { promisify as promisify4 } from "node:util";
var run3 = promisify4(execFile4);
var INDEX_HASH = `{ git ls-files -s -z; printf '.\\0'; git diff --cached --no-renames --no-color --no-ext-diff --ignore-submodules=none --name-status -z; } | git hash-object --stdin`;
var INDEX_SCRIPT = `set -eu
D=$(cd "$1" && pwd -P)
E=$D/git.index; A=$D/git.intent; P=$D/git.pack
trap 'rm -f "$E" "$A" "$P"' EXIT
: > "$E"; : > "$A"
while IFS= read -r l; do [ "$l" = . ] && break; printf '%s\\n' "$l" >> "$E"; done
while IFS= read -r l; do [ "$l" = . ] && break; printf '%s\\n' "$l" >> "$A"; done
cat > "$P"
cd "$1/root"
if [ -s "$P" ]; then git unpack-objects -q < "$P" || exit 3; fi
git hash-object -w --stdin < /dev/null > /dev/null
git read-tree --reset HEAD
if [ -s "$E" ]; then git update-index --index-info < "$E" || exit 3; fi
if [ -s "$A" ]; then GIT_LITERAL_PATHSPECS=1 git reset -q -N HEAD --pathspec-from-file="$A" || exit 3; fi
`;
var GITLINK = "160000";
async function gitLines(root, args) {
  const { stdout } = await run3("git", ["-C", root, "-c", "core.quotePath=true", ...args], {
    maxBuffer: 256 * 1024 * 1024
  });
  return stdout.split("\n").filter((line) => line !== "");
}
var pathOf = (line) => line.slice(line.indexOf("	") + 1);
function byPath(lines) {
  const out = /* @__PURE__ */ new Map();
  for (const line of lines) {
    const path = pathOf(line);
    const got = out.get(path);
    if (got === void 0) out.set(path, [line]);
    else got.push(line);
  }
  return out;
}
async function stagedIndex(root, dir) {
  const [staged, tree, debug] = await Promise.all([
    gitLines(root, ["ls-files", "-s"]),
    gitLines(root, ["ls-tree", "-r", "--full-tree", "HEAD"]),
    gitLines(root, ["ls-files", "--debug"])
  ]);
  const head = byPath(
    tree.map((line) => {
      const [mode, , object2] = line.slice(0, line.indexOf("	")).split(" ");
      return `${mode} ${object2} 0	${pathOf(line)}`;
    })
  );
  const here = byPath(staged);
  const empty = (await run3("git", ["-C", root, "hash-object", "-t", "blob", "/dev/null"])).stdout.trim();
  const zero = "0".repeat(empty.length);
  const out = [];
  const blobs = /* @__PURE__ */ new Set();
  for (const path of /* @__PURE__ */ new Set([...head.keys(), ...here.keys()])) {
    const mine = here.get(path) ?? [];
    if (mine.join("\n") === (head.get(path) ?? []).join("\n")) continue;
    out.push(`0 ${zero}	${path}`, ...mine);
    for (const line of mine) {
      const [mode, object2] = line.split(" ");
      if (mode !== GITLINK && object2 !== void 0 && object2 !== empty) blobs.add(object2);
    }
  }
  if (out.length === 0) return { lines: "", intent: "", pack: null };
  const lines = `${out.join("\n")}
`;
  const marked = intentToAdd(debug);
  const intent = marked.length === 0 ? "" : `${marked.join("\n")}
`;
  if (blobs.size === 0) return { lines, intent, pack: null };
  const pack = join27(dir, "staged.pack");
  await packBlobs(root, [...blobs], pack);
  return { lines, intent, pack };
}
var INTENT_TO_ADD = 536870912;
function intentToAdd(debug) {
  const out = [];
  let path = "";
  for (const line of debug) {
    if (!/^\s/.test(line)) {
      path = line;
      continue;
    }
    const flags = /flags: ([0-9a-f]+)\s*$/.exec(line)?.[1];
    if (flags !== void 0 && (Number.parseInt(flags, 16) & INTENT_TO_ADD) !== 0) out.push(path);
  }
  return out;
}
async function packBlobs(root, blobs, path) {
  const child = spawn2(
    "git",
    ["-C", root, ...SINGLE_THREAD_PACK, "pack-objects", "--stdout", "-q"],
    { stdio: ["pipe", "pipe", "pipe"] }
  );
  let stderr = "";
  child.stderr.on("data", (chunk) => {
    stderr += chunk.toString();
  });
  const exited2 = new Promise((resolve6, reject) => {
    child.on("error", reject);
    child.on("close", resolve6);
  });
  child.stdin.end(`${blobs.join("\n")}
`);
  await pipeline(child.stdout, createWriteStream(path));
  const code = await exited2;
  if (code !== 0) throw new Error(`git pack-objects failed: ${stderr.trim().split("\n").at(-1)}`);
}

// src/core/runner-host/remote/providers/bootstrap/git-tree.ts
import { execFile as execFile5 } from "node:child_process";
import { createReadStream } from "node:fs";
import { mkdtemp, rm as rm2 } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join as join28 } from "node:path";
import { Readable } from "node:stream";
import { promisify as promisify5 } from "node:util";

// src/core/runner-host/remote/providers/bootstrap/tools.ts
var MISSING_EXIT = 4;
var NEED = `need() { for t in "$@"; do command -v "$t" >/dev/null 2>&1 || { printf 'squeal-missing %s\\n' "$t" >&2; exit ${MISSING_EXIT}; }; done; }`;
var NEED_GIT = `command -v git >/dev/null 2>&1 || { printf 'squeal-missing git\\n' >&2; exit ${MISSING_EXIT}; }`;
function missingTool(target, result) {
  if (result.code !== MISSING_EXIT) return null;
  const tool = /squeal-missing (\S+)/.exec(result.stderr)?.[1];
  if (tool === void 0) return null;
  return `${target.destination} has no ${tool}: the SSH bootstrap needs it before remote.setup runs; add it to the machine's image or template`;
}

// src/core/runner-host/remote/providers/bootstrap/node.ts
var NODE_SCRIPT = `set -eu
${NEED}
N=$1; V=$2
if [ "$("$N" -v 2>/dev/null || true)" = "v$V" ]; then printf '%s\\n' "$N"; exit 0; fi
D=$HOME/.local/node-v$V
if [ ! -x "$D/bin/node" ]; then
  need curl tar sha256sum grep mktemp uname
  A=$(uname -m); case $A in x86_64) A=x64;; aarch64) A=arm64;; esac
  if command -v xz >/dev/null 2>&1; then F=node-v$V-linux-$A.tar.xz; X=-xJf
  else need gzip; F=node-v$V-linux-$A.tar.gz; X=-xzf; fi
  W=$(mktemp -d); cd "$W"
  curl -fsSLO "https://nodejs.org/dist/v$V/$F"
  curl -fsSL "https://nodejs.org/dist/v$V/SHASUMS256.txt" | grep " $F\\$" | sha256sum -c - >&2
  mkdir -p "$D"; tar "$X" "$F" -C "$D" --strip-components=1
  cd /; rm -rf "$W"
fi
if ! E=$("$D/bin/node" -v 2>&1); then
  case $E in *libatomic*) printf 'squeal-missing libatomic.so.1\\n' >&2; exit ${MISSING_EXIT};; esac
  printf '%s\\n' "$E" >&2; exit 1
fi
mkdir -p "$HOME/.local/bin"
for b in node npm npx corepack; do
  P=$HOME/.local/bin/$b
  if [ -x "$D/bin/$b" ]; then ln -sfn "$D/bin/$b" "$P"
  elif [ -L "$P" ] && [ ! -e "$P" ]; then rm -f "$P"; fi
done
L='export PATH="$HOME/.local/bin:$PATH" # squeal-node'
for f in .bashrc .profile; do
  touch "$HOME/$f"
  grep -Eq 'squeal-(node|agent37)' "$HOME/$f" || { printf '%s\\n' "$L" | cat - "$HOME/$f" > "$HOME/$f.new"; mv "$HOME/$f.new" "$HOME/$f"; }
done
if [ -x "$D/bin/corepack" ]; then "$D/bin/corepack" enable --install-directory "$HOME/.local/bin" >&2 || true; fi
printf '%s\\n' "$D/bin/node"`;
enableOnlyYarn();
function enableOnlyYarn() {
  NODE_SCRIPT = NODE_SCRIPT.replace('--install-directory "$HOME/.local/bin"', "$& yarn");
}
function scriptCommand(script, args) {
  return ["sh", "-c", script, "sh", ...args].map(shellQuote).join(" ");
}
async function ensureNode(target, node2, version, deadlineMs, signal) {
  const bare = version.replace(/^v/, "");
  const result = await sshRun(target, scriptCommand(NODE_SCRIPT, [node2, bare]), {
    deadlineMs,
    ...signal === void 0 ? {} : { signal }
  });
  signal?.throwIfAborted();
  const what = `could not provide Node ${version} on ${target.destination}`;
  const missing = missingTool(target, result);
  if (missing !== null) throw new Error(`${what}: ${missing}`);
  if (result.code !== 0) throw new Error(sshFailure(what, result));
  const path = result.stdout.trim().split("\n").at(-1)?.trim() ?? "";
  if (path === "") throw new Error(`${what}: the script printed no Node`);
  return path;
}

// src/core/runner-host/remote/providers/bootstrap/git-tree.ts
var run4 = promisify5(execFile5);
var STATE = `git symbolic-ref -q HEAD || true
echo .
git show-ref --head --tags || true
echo .
${INDEX_HASH}`;
var LOOK_SCRIPT = `${NEED_GIT}
cd "$1/root" 2>/dev/null && [ -d .git ] || { echo missing; exit 0; }
${STATE}`;
var SYNC_SCRIPT = `set -eu
T=$1
mkdir -p "$T/root"
D=$(cd "$T" && pwd -P)
B=$D/git.bundle; R=$D/git.refs; N=$D/git.tags
trap 'rm -f "$B" "$R" "$N"' EXIT
: > "$R"
while IFS= read -r l; do [ "$l" = . ] && break; printf '%s\\n' "$l" >> "$R"; done
cat > "$B"
cd "$T/root"
[ -d .git ] || git init -q
if [ -s "$B" ]; then git bundle unbundle "$B" > /dev/null || exit 3; fi
H=$(sed -n 's/^head //p' "$R"); S=$(sed -n 's/^ref //p' "$R")
sed -n 's/^tag [^ ]* //p' "$R" > "$N"
{
  git for-each-ref --format='%(refname)' refs/tags | grep -vxF -f "$N" | sed 's/^/delete /'
  sed -n 's/^tag \\([^ ]*\\) \\(.*\\)$/update \\2 \\1/p' "$R"
  if [ -n "$S" ]; then echo "update $S $H"; fi
} | git update-ref --stdin || exit 3
if [ -n "$S" ]; then git symbolic-ref HEAD "$S"; else git update-ref --no-deref HEAD "$H" || exit 3; fi
git read-tree --reset HEAD
${STATE}`;
function gitStateOf(text2) {
  const lines = text2.split("\n").map((line) => line.trim());
  const dot = lines.indexOf(".");
  if (dot < 0) return null;
  const ref2 = lines.slice(0, dot).find((line) => line !== "") ?? "";
  const end = lines.indexOf(".", dot + 1);
  if (end < 0) return null;
  const shown = lines.slice(dot + 1, end).map((line) => line.split(" "));
  const index = lines.slice(end + 1).find((line) => line !== "") ?? "";
  const head = shown.find(([, name2]) => name2 === "HEAD")?.[0];
  if (head === void 0 || !/^[0-9a-f]{40,64}$/.test(head)) return null;
  const tags = shown.filter(([object2, name2]) => object2 !== void 0 && name2?.startsWith("refs/tags/") === true).map(([object2, name2]) => `tag ${object2} ${name2}`).sort();
  const refs = [`head ${head}`, ...ref2 === "" ? [] : [`ref ${ref2}`], ...tags].join("\n");
  return { head, key: `${refs}
index ${index}`, refs };
}
async function localGitState(root) {
  const { stdout } = await run4("sh", ["-c", STATE], { cwd: root, maxBuffer: 64 * 1024 * 1024 });
  return gitStateOf(stdout);
}
async function remoteGitState(target, tree, deadlines, signal) {
  const looked = await sshRun(target, scriptCommand(LOOK_SCRIPT, [tree]), {
    deadlineMs: deadlines.sshMs,
    ...signal === void 0 ? {} : { signal }
  });
  signal?.throwIfAborted();
  const missing = missingTool(target, looked);
  if (missing !== null) throw new Error(missing);
  if (looked.code !== 0) {
    throw new Error(
      sshFailure(`could not read ${tree}/root/.git on ${target.destination}`, looked)
    );
  }
  return gitStateOf(looked.stdout);
}
async function knownHere(root, commit) {
  return run4("git", ["-C", root, "cat-file", "-e", `${commit}^{commit}`]).then(
    () => true,
    () => false
  );
}
async function ensureGitTree(target, tree, root, deadlines, signal) {
  const local = await localGitState(root).catch(() => null);
  signal?.throwIfAborted();
  if (local === null) return { kind: "none", why: "the worktree has no commit yet" };
  const remote = await remoteGitState(target, tree, deadlines, signal);
  if (remote?.key === local.key) return { kind: "present", commit: local.head, state: remote };
  const dir = await mkdtemp(join28(tmpdir(), "squeal-git-bundle-"));
  try {
    let sent = remote;
    if (remote?.refs !== local.refs) {
      const base = remote !== null && await knownHere(root, remote.head) ? remote.head : null;
      const send = (since) => sendGit(target, tree, root, { local, base: since, dir, deadlines, signal });
      sent = await send(base);
      if (sent === "missing" && base !== null) sent = await send(null);
      if (sent === "missing") return { kind: "none", why: "the git bundle lacked objects there" };
    }
    if (sent !== null && sent.key !== local.key) {
      sent = await sendIndex(target, tree, root, { dir, deadlines, signal });
      if (sent === "missing") return { kind: "none", why: "the staged index did not apply there" };
    }
    return { kind: "sent", commit: local.head, state: sent };
  } finally {
    await rm2(dir, { recursive: true, force: true });
  }
}
async function sendGit(target, tree, root, send) {
  const { local, base, dir, deadlines, signal } = send;
  signal?.throwIfAborted();
  let bundle = null;
  if (base === null) {
    try {
      bundle = await sharedFullBundle(root, local, dir, deadlines.bundleMs, signal);
    } catch (error) {
      signal?.throwIfAborted();
      const stderr = String(error.stderr ?? error).trim();
      throw new Error(`git bundle failed: ${stderr.split("\n").at(-1) ?? ""}`);
    }
  } else {
    const sincePath = join28(dir, "since.bundle");
    const created = await createGitBundle(
      root,
      sincePath,
      ["HEAD", "--tags", `^${base}`],
      signal
    ).then(
      () => true,
      () => {
        signal?.throwIfAborted();
        return false;
      }
    );
    if (created) bundle = sincePath;
  }
  const input = Readable.from(
    (async function* () {
      yield Buffer.from(`${local.refs}
.
`);
      if (bundle !== null) yield* createReadStream(bundle);
    })()
  );
  const sent = await sshRun(target, scriptCommand(SYNC_SCRIPT, [tree]), {
    input,
    deadlineMs: deadlines.bundleMs,
    ...signal === void 0 ? {} : { signal }
  });
  signal?.throwIfAborted();
  if (sent.code === 3) return "missing";
  if (sent.code !== 0) {
    throw new Error(sshFailure(`could not unpack the git bundle on ${target.destination}`, sent));
  }
  return gitStateOf(sent.stdout);
}
async function sendIndex(target, tree, root, send) {
  const { dir, deadlines, signal } = send;
  const staged = await stagedIndex(root, dir);
  signal?.throwIfAborted();
  const input = Readable.from(
    (async function* () {
      yield Buffer.from(`${staged.lines}.
${staged.intent}.
`);
      if (staged.pack !== null) yield* createReadStream(staged.pack);
    })()
  );
  const sent = await sshRun(target, scriptCommand(`${INDEX_SCRIPT}${STATE}`, [tree]), {
    input,
    deadlineMs: deadlines.bundleMs,
    ...signal === void 0 ? {} : { signal }
  });
  signal?.throwIfAborted();
  if (sent.code === 3) return "missing";
  if (sent.code !== 0) {
    throw new Error(sshFailure(`could not set the git index on ${target.destination}`, sent));
  }
  return gitStateOf(sent.stdout);
}

// src/core/runner-host/remote/providers/bootstrap/git-keeper.ts
function gitPlace(places, root, deadlines, log) {
  return { tree: treeDir(places, root), root, deadlines, log };
}
function gitKeeper(place, reached) {
  let found2 = reached?.key ?? null;
  let here = found2;
  let turn = Promise.resolve();
  const current = () => found2 !== null && here === found2;
  const bring = async (ssh, signal) => {
    here = (await localGitState(place.root).catch(() => null))?.key ?? null;
    if (here === null || ssh === null || current() || signal?.aborted === true) return current();
    try {
      const got = await ensureGitTree(ssh, place.tree, place.root, place.deadlines);
      found2 = got.kind === "none" ? null : got.state?.key ?? null;
      if (got.kind === "sent")
        place.log(`${ssh.destination}: git history brought to ${got.commit}`);
      if (got.kind === "none") place.log(`${ssh.destination}: no git history (${got.why})`);
    } catch (error) {
      found2 = null;
      place.log(`${ssh.destination}: git history not brought current: ${error.message}`);
    }
    return current();
  };
  return {
    current,
    sync(ssh, signal) {
      const run5 = turn.then(() => bring(ssh, signal));
      turn = run5.catch(() => {
      });
      return run5.catch(() => false);
    }
  };
}

// src/core/runner-host/remote/providers/bootstrap/timing.ts
var BOOTSTRAP_DEADLINES = {
  nodeMs: 3e5,
  bundleMs: 9e5,
  sshMs: 12e4
};
function pause(ms, signal) {
  return new Promise((resolve6, reject) => {
    if (signal?.aborted === true) return reject(signal.reason);
    const timer = setTimeout(() => {
      signal?.removeEventListener("abort", stop);
      resolve6();
    }, ms);
    const stop = () => {
      clearTimeout(timer);
      reject(signal?.reason);
    };
    signal?.addEventListener("abort", stop, { once: true });
  });
}

// src/core/runner-host/remote/providers/bootstrap/ssh-ready.ts
function withConnectTimeout(target, seconds2) {
  return { ...target, args: ["-o", `ConnectTimeout=${seconds2}`, ...target.args ?? []] };
}
async function waitForSsh(target, options) {
  const { deadlineMs, signal } = options;
  const probe = withConnectTimeout(target, options.connectSeconds ?? 5);
  const maxPause = options.maxPauseMs ?? 2e3;
  let wait = options.pauseMs ?? 500;
  const deadline = Date.now() + deadlineMs;
  let lastResult;
  let lastDiagnostic;
  const expired = (attempts2) => new Error(
    sshFailure(
      `SSH to ${target.destination} did not answer within ${deadlineMs} ms (${attempts2} attempts)`,
      lastDiagnostic ?? lastResult
    )
  );
  for (let attempt = 1; ; attempt++) {
    signal?.throwIfAborted();
    const left = deadline - Date.now();
    if (attempt > 1 && left <= 0) throw expired(attempt - 1);
    const result = await sshRun(probe, "true", {
      deadlineMs: Math.max(1, left),
      ...signal === void 0 ? {} : { signal }
    });
    signal?.throwIfAborted();
    if (result.code === 0) return;
    lastResult = result;
    if (result.failure === void 0) lastDiagnostic = result;
    const remaining = deadline - Date.now();
    if (remaining <= 0) throw expired(attempt);
    const sleepMs = Math.min(wait, Math.floor(remaining / 2));
    if (sleepMs > 0) await pause(sleepMs, signal);
    wait = Math.min(wait * 2, maxPause);
  }
}

// src/core/runner-host/remote/providers/bootstrap/unusable.ts
function unusable(provider, record, why) {
  const fail = () => Promise.reject(new Error(why));
  return {
    id: record.id,
    provider,
    ssh: { destination: record.destination, args: record.sshArgs },
    places: record.places,
    capabilities: record.capabilities,
    wake: fail,
    sleep: fail,
    release: fail
  };
}

// src/core/runner-host/remote/providers/config.ts
function unknownKey2(config, known) {
  const unknown = Object.keys(config).find((key) => !known.includes(key));
  return unknown === void 0 ? null : `has unknown key "${unknown}"`;
}
function plainString(value) {
  return typeof value === "string" && !new RegExp("\\p{Cc}", "u").test(value);
}
function argumentList(value, nonEmpty) {
  return Array.isArray(value) && value.every(plainString) && (!nonEmpty || value.length > 0 && value[0] !== "");
}
function placesProblem(config) {
  for (const key of ["node", "cache"]) {
    const value = config[key];
    if (!plainString(value) || value === "") return `"${key}" must be a non-empty string`;
  }
  return null;
}

// src/core/runner-host/remote/providers/proxy.ts
import { createHash as createHash6 } from "node:crypto";
import { readFileSync as readFileSync15 } from "node:fs";
import { request as httpRequest } from "node:http";
import { isIP, connect as netConnect } from "node:net";
import {
  createSecureContext,
  rootCertificates,
  connect as tlsConnect
} from "node:tls";
var LocalError = class extends Error {
};
function safeReason(error) {
  if (error instanceof LocalError) return error.message;
  const code = typeof error === "object" && error !== null ? Reflect.get(error, "code") : void 0;
  if (typeof code !== "string" || !/^[A-Z][A-Z0-9_]{1,63}$/.test(code)) return "connection failed";
  return /CERT|SIGNATURE|ISSUER/.test(code) ? `untrusted certificate (${code})` : code;
}
var ENV_NAME = /^[A-Za-z_][A-Za-z0-9_]*$/;
function proxyChoiceOf(config) {
  const { proxy, proxyEnv } = config;
  return {
    ...proxy === false || typeof proxy === "string" ? { proxy } : {},
    ...typeof proxyEnv === "string" ? { proxyEnv } : {}
  };
}
function cleanProxyUrl(value) {
  if (!plainString(value)) return false;
  try {
    const url = new URL(value);
    return (url.protocol === "http:" || url.protocol === "https:") && url.hostname !== "" && url.username === "" && url.password === "" && (url.pathname === "" || url.pathname === "/") && url.search === "" && url.hash === "";
  } catch {
    return false;
  }
}
function proxyKeysProblem(config) {
  const proxy = config.proxy ?? void 0;
  const proxyEnv = config.proxyEnv ?? void 0;
  if (proxy !== void 0 && proxy !== false && !cleanProxyUrl(proxy)) {
    return '"proxy" must be false, null or an http: or https: URL with no credential, such as "http://proxy.example:3128" (put a proxy credential in the variable "proxyEnv" names)';
  }
  if (proxyEnv !== void 0 && !(plainString(proxyEnv) && ENV_NAME.test(proxyEnv))) {
    return '"proxyEnv" must name an environment variable, such as "SQUEAL_PROXY" (never the proxy URL itself)';
  }
  if (proxy !== void 0 && proxyEnv !== void 0) {
    return '"proxy" and "proxyEnv" cannot both be set: use one';
  }
  return null;
}
function envValue(env, names4) {
  for (const name2 of names4) {
    const value = env[name2];
    if (value !== void 0 && value !== "") return value;
  }
  return void 0;
}
function bypassesProxy(host, port, env) {
  const list = envValue(env, ["no_proxy", "NO_PROXY"]);
  if (list === void 0) return false;
  const name2 = host.toLowerCase().replace(/^\[|\]$/g, "");
  for (const raw of list.split(/[\s,]+/)) {
    let entry = raw.trim().toLowerCase();
    if (entry === "") continue;
    if (entry === "*") return true;
    const at = /^(.*):(\d+)$/.exec(entry);
    if (at !== null && !entry.includes("]")) {
      if (Number(at[2]) !== port) continue;
      entry = at[1] ?? "";
    }
    entry = entry.replace(/^\*?\./, "");
    if (name2 === entry || name2.endsWith(`.${entry}`)) return true;
  }
  return false;
}
function proxyUrl(value, label) {
  let proxy;
  try {
    proxy = new URL(value.includes("://") ? value : `http://${value}`);
  } catch {
    throw new LocalError(`${label} is not a URL`);
  }
  if (proxy.protocol !== "http:" && proxy.protocol !== "https:") {
    throw new LocalError(`${label} must be an http: or https: URL, not ${proxy.protocol}`);
  }
  return proxy;
}
function resolveProxy(host, port, choice, env) {
  if (choice.proxyEnv !== void 0) {
    const value2 = env[choice.proxyEnv];
    if (value2 === void 0 || value2 === "") {
      throw new LocalError(
        `proxy: environment variable ${choice.proxyEnv} (named by "proxyEnv") is not set; Squeal does not connect directly in its place`
      );
    }
    return proxyUrl(value2, choice.proxyEnv);
  }
  if (choice.proxy === false) return null;
  if (typeof choice.proxy === "string") {
    if (!cleanProxyUrl(choice.proxy)) {
      throw new LocalError('"proxy" must be an http: or https: URL with no credential');
    }
    return proxyUrl(choice.proxy, '"proxy"');
  }
  const value = envValue(env, ["https_proxy", "HTTPS_PROXY"]);
  if (value === void 0 || bypassesProxy(host, port, env)) return null;
  return proxyUrl(value, "HTTPS_PROXY");
}
function proxyName(proxy) {
  return `${proxy.hostname}:${proxyPort(proxy)}`;
}
function proxyPort(proxy) {
  return proxy.port === "" ? proxy.protocol === "https:" ? 443 : 80 : Number(proxy.port);
}
var TRUST_FILES = ["NODE_EXTRA_CA_CERTS", "SSL_CERT_FILE"];
function trustFiles(env) {
  const parts = [];
  const pems = [];
  for (const name2 of TRUST_FILES) {
    const file = env[name2];
    let pem = "";
    if (file !== void 0 && file !== "") {
      try {
        pem = readFileSync15(file, "utf8");
      } catch {
      }
    }
    if (pem === "") {
      parts.push(`${name2}=`);
      continue;
    }
    parts.push(`${name2}=${createHash6("sha256").update(pem).digest("hex")}`);
    pems.push(pem);
  }
  return { key: parts.join("\n"), pems };
}
var CONTEXTS_KEPT = 8;
var contexts = /* @__PURE__ */ new Map();
function trustedContext(env) {
  const { key, pems } = trustFiles(env);
  let context2 = contexts.get(key);
  if (context2 === void 0) {
    context2 = createSecureContext({ ca: [...rootCertificates, ...pems] });
    if (contexts.size >= CONTEXTS_KEPT) contexts.delete(contexts.keys().next().value);
    contexts.set(key, context2);
  }
  return context2;
}
function cancelling(signal, cancel) {
  if (signal === void 0) return () => {
  };
  signal.addEventListener("abort", cancel, { once: true });
  return () => signal.removeEventListener("abort", cancel);
}
function stopped(what) {
  return new LocalError(`${what}: stopped`);
}
function connectThrough(proxy, target, env, timeoutMs, signal) {
  const authority = `${target.host.includes(":") ? `[${target.host}]` : target.host}:${target.port}`;
  const headers = { Host: authority };
  if (proxy.username !== "") {
    const user = `${decodeURIComponent(proxy.username)}:${decodeURIComponent(proxy.password)}`;
    headers["Proxy-Authorization"] = `Basic ${Buffer.from(user).toString("base64")}`;
  }
  const host = proxy.hostname.replace(/^\[|\]$/g, "");
  const port = proxyPort(proxy);
  let raw;
  const options = {
    host,
    port,
    method: "CONNECT",
    path: authority,
    headers,
    // Always our own socket, never an Agent: Node 26's Agent reads the process's own
    // proxy settings (NODE_USE_ENV_PROXY), which are not this call's `env`.
    createConnection: () => {
      raw = proxy.protocol === "https:" ? tlsConnect({
        host,
        port,
        secureContext: trustedContext(env),
        // Review 0.1.740: a proxy named by host gets its SNI, so one that picks its certificate by name answers.
        ...isIP(host) === 0 ? { servername: host } : {}
      }) : netConnect({ host, port });
      return raw;
    }
  };
  return new Promise((resolve6, reject) => {
    const asked = httpRequest(options);
    const timer = setTimeout(() => {
      asked.destroy(
        new LocalError(`proxy ${proxyName(proxy)} did not answer within ${timeoutMs} ms`)
      );
    }, timeoutMs);
    const detach = cancelling(signal, () => {
      asked.destroy(stopped(`proxy ${proxyName(proxy)}`));
      raw?.destroy();
    });
    const settle2 = () => {
      clearTimeout(timer);
      detach();
    };
    asked.on("error", (error) => {
      settle2();
      raw?.destroy();
      reject(
        error instanceof LocalError ? error : new LocalError(`proxy ${proxyName(proxy)}: ${safeReason(error)}`)
      );
    });
    asked.on("connect", (response, socket) => {
      settle2();
      if (response.statusCode !== 200) {
        socket.destroy();
        reject(
          new LocalError(
            `proxy ${proxyName(proxy)} refused CONNECT ${authority}: ${response.statusCode}`
          )
        );
        return;
      }
      resolve6(socket);
    });
    if (signal?.aborted === true) asked.destroy(stopped(`proxy ${proxyName(proxy)}`));
    else asked.end();
  });
}

// src/core/runner-host/remote/providers/agent37/net.ts
import { isIP as isIP2, connect as netConnect2 } from "node:net";
import { connect as tlsConnect2 } from "node:tls";
function apiKeyFor(keyEnv, proxied, env) {
  const key = env[keyEnv];
  if (key !== void 0 && key !== "") return key;
  if (proxied) return "placeholder";
  throw new LocalError(
    `no Agent37 API key: set ${keyEnv}, or reach Agent37 through a proxy that adds it ("proxy", "proxyEnv" or HTTPS_PROXY)`
  );
}
function ready(socket, event, timeoutMs, what, signal) {
  return new Promise((resolve6, reject) => {
    const fail = (error) => {
      settle2();
      socket.destroy();
      reject(error);
    };
    const timer = setTimeout(() => {
      fail(new LocalError(`${what}: no connection within ${timeoutMs} ms`));
    }, timeoutMs);
    const detach = cancelling(signal, () => fail(stopped(what)));
    const settle2 = () => {
      clearTimeout(timer);
      detach();
    };
    socket.once("error", (error) => fail(new LocalError(`${what}: ${safeReason(error)}`)));
    socket.once(event, () => {
      settle2();
      resolve6(socket);
    });
    if (signal?.aborted === true) fail(stopped(what));
  });
}
async function openEndpoint(target, proxy, env, timeoutMs, signal) {
  const what = `${target.host}:${target.port}`;
  if (signal?.aborted === true) throw stopped(what);
  if (!target.tls) {
    const socket = netConnect2({ host: target.host, port: target.port });
    return { socket: await ready(socket, "connect", timeoutMs, what, signal), proxied: false };
  }
  const tunnel = proxy === null ? void 0 : await connectThrough(proxy, target, env, timeoutMs, signal);
  const secure = tlsConnect2({
    ...tunnel === void 0 ? { host: target.host, port: target.port } : { socket: tunnel },
    // SNI names a host, never an address.
    ...isIP2(target.host) === 0 ? { servername: target.host } : {},
    secureContext: trustedContext(env),
    ALPNProtocols: ["http/1.1"]
  });
  try {
    return {
      socket: await ready(secure, "secureConnect", timeoutMs, what, signal),
      proxied: proxy !== null
    };
  } catch (error) {
    tunnel?.destroy();
    throw error;
  }
}

// src/core/runner-host/remote/providers/agent37/tunnel.ts
var TUNNEL_HOST_TEMPLATE = "{id}-22022.agent37.app";
var NORMAL_CLOSE = Buffer.from([3, 232]);
var EARLY_LIMIT = 1 << 20;
function validInstanceId(id) {
  return typeof id === "string" && /^[a-z0-9][a-z0-9-]{0,62}$/i.test(id);
}
function tunnelHost(template, id) {
  return template.replaceAll("{id}", id);
}

// src/core/runner-host/remote/providers/agent37/config.ts
var REGIONS = ["eu", "us", "ap-south"];
var TYPES = ["vm", "performance", "default"];
var BOOTSTRAPS = ["git-bundle", "tree-sync"];
var AGENT37_DEFAULTS = {
  region: "eu",
  type: "vm",
  vcpu: 4,
  memoryGb: 8,
  diskGb: 10,
  autoSleepMinutes: 10,
  apiKeyEnv: "AGENT37_API_KEY",
  bootstrap: "git-bundle",
  apiBaseUrl: "https://api.agent37.com",
  tunnelHostTemplate: TUNNEL_HOST_TEMPLATE,
  template: "agent37-base"
};
var KEYS = [
  "region",
  "type",
  "vcpu",
  "memoryGb",
  "diskGb",
  "autoSleepMinutes",
  "apiKeyEnv",
  "sshKeyPath",
  "bootstrap",
  "apiBaseUrl",
  "tunnelHostTemplate",
  "node",
  "cache",
  "template",
  "sshUser",
  "proxy",
  "proxyEnv"
];
var AUTO_SLEEP_MINUTES = { min: 5, max: 1440 };
var ENV_NAME2 = /^[A-Za-z_][A-Za-z0-9_]*$/;
var TEMPLATE = /^[A-Za-z0-9][A-Za-z0-9._-]{0,127}(?:@[A-Za-z0-9._-]{1,64})?$/;
var SSH_USER = /^[A-Za-z_][A-Za-z0-9._-]{0,63}$/;
var UBUNTU = "agent37-ubuntu";
function defaultSshUser(template, mountPath) {
  if (mountPath === "/root" || template === UBUNTU || template.startsWith(`${UBUNTU}@`)) {
    return "root";
  }
  return "node";
}
function oneOf4(key, value, allowed) {
  if (value === void 0 || allowed.includes(value)) return null;
  return `"${key}" must be one of ${allowed.map((a) => `"${a}"`).join(", ")}`;
}
function positiveInteger5(key, value) {
  if (value === void 0 || Number.isInteger(value) && value > 0) return null;
  return `"${key}" must be a positive integer`;
}
function httpUrl(value) {
  if (!plainString(value)) return false;
  try {
    const url = new URL(value);
    return (url.protocol === "http:" || url.protocol === "https:") && url.username === "";
  } catch {
    return false;
  }
}
function regionProblem(config) {
  const region = config.region ?? AGENT37_DEFAULTS.region;
  if (config.type !== "default" || region === "us") return null;
  return `Agent37 ${String(region)} does not support "default" (gVisor); use "vm" or "performance"`;
}
function autoSleepProblem(config) {
  const minutes = config.autoSleepMinutes;
  if (minutes === void 0) return null;
  const { min, max } = AUTO_SLEEP_MINUTES;
  if (Number.isInteger(minutes) && minutes >= min && minutes <= max) {
    return null;
  }
  return `"autoSleepMinutes" must be a whole number of minutes from ${min} to ${max}`;
}
function apiKeyEnvProblem(config) {
  const name2 = config.apiKeyEnv;
  if (name2 === void 0 || plainString(name2) && ENV_NAME2.test(name2) && !/^sk_/i.test(name2)) {
    return null;
  }
  return '"apiKeyEnv" must name an environment variable, such as "AGENT37_API_KEY" (never the key itself)';
}
function sshKeyPathProblem(config) {
  const path = config.sshKeyPath;
  if (path === void 0 || plainString(path) && path !== "") return null;
  return '"sshKeyPath" must be a non-empty path';
}
function templateProblem(config) {
  const template = config.template;
  if (template === void 0 || plainString(template) && TEMPLATE.test(template)) return null;
  return '"template" must be a template name, optionally pinned, such as "agent37-ubuntu" or "my-vm@2"';
}
function sshUserProblem(config) {
  const user = config.sshUser;
  if (user === void 0 || plainString(user) && SSH_USER.test(user)) return null;
  return '"sshUser" must be a login name, such as "root" or "node"';
}
function apiBaseUrlProblem(config) {
  if (config.apiBaseUrl === void 0 || httpUrl(config.apiBaseUrl)) return null;
  return '"apiBaseUrl" must be an http: or https: URL with no credential';
}
function tunnelHostProblem(config) {
  const template = config.tunnelHostTemplate;
  if (template === void 0) return null;
  if (plainString(template) && template.includes("{id}") && /^[A-Za-z0-9.{}-]+$/.test(template)) {
    return null;
  }
  return '"tunnelHostTemplate" must be a host name with "{id}", such as "{id}-22022.agent37.app"';
}
var CHECKS = [
  (config) => unknownKey2(config, KEYS),
  (config) => oneOf4("region", config.region, REGIONS),
  (config) => oneOf4("type", config.type, TYPES),
  (config) => oneOf4("bootstrap", config.bootstrap, BOOTSTRAPS),
  (config) => positiveInteger5("vcpu", config.vcpu),
  (config) => positiveInteger5("memoryGb", config.memoryGb),
  (config) => positiveInteger5("diskGb", config.diskGb),
  regionProblem,
  autoSleepProblem,
  apiKeyEnvProblem,
  sshKeyPathProblem,
  templateProblem,
  sshUserProblem,
  apiBaseUrlProblem,
  tunnelHostProblem,
  proxyKeysProblem,
  placesProblem
];
function validateAgent37(config) {
  for (const check of CHECKS) {
    const problem = check(config);
    if (problem !== null) return problem;
  }
  return null;
}
function agent37Settings(config) {
  const { proxyEnv: _proxyEnv, ...rest2 } = config;
  const merged = { ...AGENT37_DEFAULTS, ...rest2 };
  return {
    ...merged,
    apiBaseUrl: merged.apiBaseUrl.replace(/\/+$/, ""),
    proxy: proxyChoiceOf(config)
  };
}

// src/core/runner-host/remote/machine-gone.ts
var MachineGone = class extends Error {
};

// src/core/runner-host/remote/providers/agent37/api.ts
import { request as httpRequest2 } from "node:http";
var KNOWN_CODES = /* @__PURE__ */ new Set([
  "bad_request",
  "conflict",
  "forbidden",
  "insufficient_balance",
  "internal_error",
  "invalid_request",
  "method_not_allowed",
  "not_found",
  "quota_exceeded",
  "rate_limited",
  "service_unavailable",
  "try_again",
  "unauthorized"
]);
var Agent37Error = class extends Error {
  constructor(message2, status, code) {
    super(message2);
    this.status = status;
    this.code = code;
  }
  status;
  code;
};
var CALL_MS = 6e4;
var CREATE_MS = 3e5;
var Agent37Api = class {
  #options;
  #base;
  constructor(options) {
    this.#options = options;
    this.#base = new URL(options.baseUrl);
  }
  /** The instance, or `null` when Agent37 no longer has it (`404`). */
  async inspect(id, signal) {
    const answer = await this.#call("GET", `/v1/instances/${id}`, void 0, CALL_MS, signal);
    if (answer.status === 404) return null;
    return this.#instance("GET", `/v1/instances/${id}`, answer);
  }
  async create(body) {
    const path = "/v1/instances";
    return this.#instance("POST", path, await this.#call("POST", path, body, CREATE_MS));
  }
  /** Puts a running instance to sleep; returns once it sleeps. */
  async sleep(id) {
    const path = `/v1/instances/${id}/sleep`;
    this.#ok("POST", path, await this.#retrying("POST", path));
  }
  /** Wakes a sleeping instance or starts a stopped one; `starting` when it is still moving host. */
  async start(id) {
    const path = `/v1/instances/${id}/start`;
    return this.#instance("POST", path, await this.#retrying("POST", path));
  }
  /** Deletes the instance; false when it was already gone (`404`). Review 0.1.658 B1: `signal` ends the call. */
  async remove(id, signal) {
    const path = `/v1/instances/${id}`;
    const answer = await this.#call("DELETE", path, void 0, CALL_MS, signal);
    if (answer.status === 404) return false;
    this.#ok("DELETE", path, answer);
    return true;
  }
  async #retrying(method, path) {
    const retries = this.#options.retries ?? 20;
    for (let attempt = 0; ; attempt++) {
      const answer = await this.#call(method, path);
      if (answer.status !== 409 || errorCode(answer.body) !== "try_again" || attempt >= retries) {
        return answer;
      }
      await new Promise((resolve6) => setTimeout(resolve6, this.#options.retryMs ?? 2e3));
    }
  }
  #ok(method, path, answer) {
    if (answer.status >= 200 && answer.status < 300) return;
    const code = errorCode(answer.body);
    throw new Agent37Error(
      `Agent37 ${method} ${path} answered ${answer.status}${code === null ? "" : ` (${code})`}`,
      answer.status,
      code
    );
  }
  #instance(method, path, answer) {
    this.#ok(method, path, answer);
    const { body } = answer;
    if (isRecord(body) && typeof body.id === "string" && typeof body.status === "string") {
      return {
        id: body.id,
        status: body.status,
        ...typeof body.mount_path === "string" ? { mount_path: body.mount_path } : {},
        ...typeof body.template === "string" ? { template: body.template } : {}
      };
    }
    throw new Error(`Agent37 ${method} ${path} answered no instance id and status`);
  }
  /** Row 026-20: `signal` ends the call where it stands; never given to a create (index.ts). */
  async #call(method, path, body, timeoutMs = CALL_MS, signal) {
    signal?.throwIfAborted();
    const base = this.#base;
    const tls = base.protocol === "https:";
    const port = base.port === "" ? tls ? 443 : 80 : Number(base.port);
    const host = base.hostname.replace(/^\[|\]$/g, "");
    const { env, keyEnv } = this.#options;
    const proxy = tls ? resolveProxy(host, port, this.#options.proxy ?? {}, env) : null;
    const key = apiKeyFor(keyEnv, proxy !== null, env);
    const opened = await openEndpoint({ host, port, tls }, proxy, env, timeoutMs, signal);
    if (signal?.aborted === true) {
      opened.socket.destroy();
      signal.throwIfAborted();
    }
    const payload = body === void 0 ? void 0 : Buffer.from(JSON.stringify(body));
    const prefix = base.pathname.replace(/\/+$/, "");
    return new Promise((resolve6, reject) => {
      const asked = httpRequest2({
        method,
        host,
        port,
        path: `${prefix}${path}`,
        // The socket opened above, never an Agent: `agent: false` makes a fresh Agent that
        // ignores `createConnection` and reads the process's own proxy settings.
        createConnection: () => opened.socket,
        headers: {
          Host: base.host,
          Authorization: `Bearer ${key}`,
          Accept: "application/json",
          ...payload === void 0 ? {} : { "Content-Type": "application/json", "Content-Length": String(payload.length) }
        }
      });
      const timer = setTimeout(() => {
        asked.destroy(new LocalError(`no answer within ${timeoutMs} ms`));
      }, timeoutMs);
      const onAbort = () => asked.destroy(new LocalError("stopped: the daemon's exit began"));
      signal?.addEventListener("abort", onAbort, { once: true });
      asked.on("close", () => signal?.removeEventListener("abort", onAbort));
      asked.on("error", (error) => {
        clearTimeout(timer);
        reject(new Error(`Agent37 ${method} ${path}: ${safeReason(error)}`));
      });
      asked.on("response", (response) => {
        const chunks = [];
        response.on("data", (chunk) => chunks.push(chunk));
        response.on("error", (error) => {
          clearTimeout(timer);
          reject(new Error(`Agent37 ${method} ${path}: ${safeReason(error)}`));
        });
        response.on("end", () => {
          clearTimeout(timer);
          opened.socket.destroy();
          const text2 = Buffer.concat(chunks).toString("utf8");
          let parsed3 = null;
          try {
            parsed3 = text2 === "" ? null : JSON.parse(text2);
          } catch {
            parsed3 = null;
          }
          resolve6({ status: response.statusCode ?? 0, body: parsed3 });
        });
      });
      asked.end(payload);
    });
  }
};
function errorCode(body) {
  const code = isRecord(body) && isRecord(body.error) ? body.error.code : void 0;
  return typeof code === "string" && KNOWN_CODES.has(code) ? code : null;
}

// src/core/runner-host/remote/providers/agent37/machine.ts
var AGENT37 = "agent37";
function stateOf(value) {
  if (!isRecord(value) || !validInstanceId(value.instanceId)) return null;
  const text2 = (key) => typeof value[key] === "string" ? value[key] : "";
  const template = text2("template");
  const sshUser = text2("sshUser");
  return {
    instanceId: value.instanceId,
    region: text2("region"),
    type: text2("type"),
    bootstrap: text2("bootstrap"),
    ...template === "" ? {} : { template },
    ...sshUser === "" ? {} : { sshUser }
  };
}
function apiOf(settings, env, timing) {
  return new Agent37Api({
    baseUrl: settings.apiBaseUrl,
    keyEnv: settings.apiKeyEnv,
    env,
    proxy: settings.proxy,
    retryMs: timing.pollMs
  });
}
function goneError(id) {
  return new MachineGone(`Agent37 instance ${id} is gone (deleted, or not in this workspace)`);
}
async function untilRunning(api, id, seen, timing, signal) {
  let status = seen.status;
  if (status === "running") return;
  if (status === "sleeping" || status === "stopped") status = (await api.start(id)).status;
  const deadline = Date.now() + timing.readyMs;
  while (status !== "running") {
    signal?.throwIfAborted();
    if (Date.now() > deadline) {
      throw new Error(`Agent37 instance ${id} is still ${status} after ${timing.readyMs} ms`);
    }
    await pause(timing.pollMs, signal);
    const now = await api.inspect(id, signal);
    if (now === null) throw goneError(id);
    status = now.status;
    if (status === "sleeping" || status === "stopped") status = (await api.start(id)).status;
  }
}
function agent37Machine(parts) {
  const { state, timing, git } = parts;
  const id = state.instanceId;
  const api = apiOf(parts.settings, parts.env, timing);
  const sleep3 = async () => {
    const found2 = await api.inspect(id);
    if (found2 === null) throw goneError(id);
    if (found2.status !== "sleeping" && found2.status !== "stopped") await api.sleep(id);
  };
  return {
    id: `${AGENT37}:${state.region}:${state.type}:${id}`,
    provider: AGENT37,
    ssh: parts.ssh,
    places: parts.places,
    capabilities: {
      hasGitRepository: parts.hasGitRepository,
      sleepOnIdle: true,
      ephemeralHostKey: true
    },
    state,
    ...git === null ? {} : { gitCurrent: () => git.current(), syncGit: (ssh, signal) => git.sync(ssh, signal) },
    wake: async (signal) => {
      const found2 = await api.inspect(id);
      if (found2 === null) throw goneError(id);
      await untilRunning(api, id, found2, timing, signal);
      await git?.sync(parts.ssh, signal);
    },
    sleep: sleep3,
    release: async (reason, signal) => {
      if (reason === "worktree-removed" || reason === "unused") {
        await api.remove(id, signal);
        return;
      }
      await sleep3().catch((error) => {
        if (!(error instanceof MachineGone)) throw error;
      });
    }
  };
}
function unusable2(record, why) {
  return unusable(AGENT37, record, why);
}

// src/core/runner-host/remote/providers/agent37/index.ts
var AcquireAborted = class extends BootstrapAborted {
  constructor() {
    super("Agent37");
  }
};
var TIMING = {
  pollMs: 2e3,
  readyMs: 3e5,
  bootstrap: BOOTSTRAP_DEADLINES,
  cli: [process.execPath, "--disable-warning=ExperimentalWarning", process.argv[1] ?? ""]
};
function proxyWord(word) {
  return shellQuote(word).replaceAll("%", "%%");
}
function tunnelProxyFlags(choice) {
  if (choice.proxyEnv !== void 0) return ["--proxy-env", choice.proxyEnv];
  if (choice.proxy === false) return ["--no-proxy"];
  if (typeof choice.proxy === "string") return ["--proxy", choice.proxy];
  return [];
}
function agent37Ssh(settings, id, env, cli, sshUser) {
  const user = sshUser ?? settings.sshUser ?? defaultSshUser(settings.template);
  const tunnel = [...cli, "remote-tunnel", AGENT37, id];
  if (settings.apiKeyEnv !== AGENT37_DEFAULTS.apiKeyEnv)
    tunnel.push("--api-key-env", settings.apiKeyEnv);
  if (settings.tunnelHostTemplate !== AGENT37_DEFAULTS.tunnelHostTemplate) {
    tunnel.push("--host", tunnelHost(settings.tunnelHostTemplate, id));
  }
  tunnel.push(...tunnelProxyFlags(settings.proxy));
  return {
    destination: `${user}@${id}.agent37.app`,
    args: [
      "-o",
      `ProxyCommand=${tunnel.map(proxyWord).join(" ")}`,
      "-o",
      "StrictHostKeyChecking=no",
      "-o",
      "UserKnownHostsFile=/dev/null",
      "-o",
      "LogLevel=ERROR",
      ...settings.sshKeyPath === void 0 ? [] : ["-i", settings.sshKeyPath, "-o", "IdentitiesOnly=yes"]
    ],
    env
  };
}
function claimedState(request) {
  const record = request.claimed;
  if (record === void 0 || record.provider !== AGENT37) return null;
  return stateOf(record.state);
}
function instanceName(repositoryKey) {
  const random = randomBytes2(6).toString("base64url").toLowerCase().replace(/[^a-z0-9]/g, "0");
  return `squeal-${repositoryHash(repositoryKey).slice(0, 8)}-${random.slice(0, 6)}`;
}
async function acquire(request, config, timing) {
  const settings = agent37Settings(config);
  const env = request.env ?? process.env;
  if (config.type === "default") {
    request.log(
      'Agent37 "default" (gVisor) runs tests 3 to 4 times slower than "vm" and stored false failures in research; prefer "vm"'
    );
  }
  const { signal } = request;
  const stop = () => {
    if (signal?.aborted === true) throw new AcquireAborted();
  };
  const api = apiOf(settings, env, timing);
  const claimed = claimedState(request);
  let state = null;
  stop();
  if (claimed !== null) state = await reuse(request, api, claimed, settings, timing, stop);
  const created = state === null;
  if (state === null) {
    stop();
    const made = await api.create({
      template: settings.template,
      region: settings.region,
      type: settings.type,
      resources: { cpu: settings.vcpu, memory: settings.memoryGb, disk: settings.diskGb },
      auto_sleep: true,
      idle_timeout_seconds: settings.autoSleepMinutes * 60,
      name: instanceName(request.repositoryKey)
    });
    if (!validInstanceId(made.id))
      throw new Error("Agent37 created an instance with an unusable id");
    if (signal?.aborted === true) {
      await api.remove(made.id).catch(() => {
      });
      request.log(`Agent37 instance ${made.id} created after the daemon's exit began; deleted`);
      throw new AcquireAborted();
    }
    state = {
      instanceId: made.id,
      region: settings.region,
      type: settings.type,
      bootstrap: settings.bootstrap,
      template: settings.template,
      sshUser: settings.sshUser ?? defaultSshUser(settings.template, made.mount_path)
    };
    request.log(
      `Agent37 instance ${made.id} created (${settings.region} ${settings.type}, ${settings.template})`
    );
    try {
      await untilRunning(api, made.id, made, timing, signal);
    } catch (error) {
      await api.remove(made.id).catch(() => {
      });
      return aborted(stop)(error);
    }
  }
  try {
    stop();
    const machine = await bootstrap(request, settings, state, env, timing);
    if (created) stop();
    return machine;
  } catch (error) {
    if (created) {
      await api.remove(state.instanceId).catch(() => {
      });
      if (signal?.aborted === true) {
        request.log(`Agent37 instance ${state.instanceId}: the daemon's exit began; deleted`);
      }
    }
    return aborted(stop)(error);
  }
}
async function reuse(request, api, tracked, settings, timing, stop) {
  const id = tracked.instanceId;
  const template = tracked.template ?? AGENT37_DEFAULTS.template;
  const { signal } = request;
  const found2 = await api.inspect(id, signal).catch(aborted(stop));
  stop();
  if (found2 === null) {
    request.log(`Agent37 instance ${id} is gone; creating another`);
    return null;
  }
  await untilRunning(api, id, found2, timing, signal).catch(aborted(stop));
  request.log(`Agent37 instance ${id} reused (${found2.status} before)`);
  const sshUser = settings.sshUser ?? tracked.sshUser ?? defaultSshUser(template, found2.mount_path);
  return sshUser === tracked.sshUser ? tracked : { ...tracked, template, sshUser };
}
function aborted(stop) {
  return (error) => {
    stop();
    throw error;
  };
}
async function bootstrap(request, settings, state, env, timing) {
  const ssh = agent37Ssh(settings, state.instanceId, env, timing.cli, state.sshUser);
  const { signal } = request;
  const node2 = await ensureNode(
    ssh,
    settings.node,
    request.nodeVersion,
    timing.bootstrap.nodeMs,
    signal
  );
  const places = {
    node: node2,
    cache: settings.cache,
    tree: repositoryTreeDir(settings.cache, request.repositoryKey)
  };
  let keeper = null;
  if (settings.bootstrap === "git-bundle") {
    const place = gitPlace2(places, request.worktreeRoot, timing, request.log);
    const git = await ensureGitTree(ssh, place.tree, place.root, timing.bootstrap, signal);
    if (git.kind === "sent")
      request.log(`Agent37 instance ${state.instanceId}: git history sent at ${git.commit}`);
    if (git.kind === "none")
      request.log(`Agent37 instance ${state.instanceId}: no git history (${git.why})`);
    keeper = gitKeeper(place, git.kind === "none" ? null : git.state);
  }
  return agent37Machine({
    settings,
    state,
    env,
    ssh,
    places,
    hasGitRepository: keeper !== null,
    git: keeper,
    timing
  });
}
function gitPlace2(places, root, timing, log) {
  return { tree: treeDir(places, root), root, deadlines: timing.bootstrap, log };
}
function agent37Template(from) {
  const { template } = from;
  if (typeof template === "string" && template !== AGENT37_DEFAULTS.template) return template;
  const region = typeof from.region === "string" ? from.region : AGENT37_DEFAULTS.region;
  const type = typeof from.type === "string" ? from.type : AGENT37_DEFAULTS.type;
  return `${region}/${type}`;
}
function createAgent37Provider(timing = {}) {
  const t = { ...TIMING, ...timing };
  return {
    kind: AGENT37,
    // Spec 026 D15.1, D14.1, D11.2 (spec 029 D1): shared, started on demand; a slow
    // disk is refused and the instance replaced by a fresh one, on another host.
    sharing: "always",
    template: agent37Template,
    templateFromState: (state) => typeof state === "object" && state !== null && !Array.isArray(state) ? agent37Template(state) : "",
    defaults: { start: "on-demand", onSlowDisk: "refuse" },
    replaceOnSlowDisk: true,
    validate: validateAgent37,
    acquire: (request, config) => acquire(request, config, t),
    reattach: (record, config, env) => {
      const state = stateOf(record.state);
      if (state === null)
        return unusable2(record, `${record.id}: its record names no Agent37 instance`);
      return agent37Machine({
        settings: agent37Settings(config),
        state,
        env: env ?? process.env,
        ssh: {
          destination: record.destination,
          args: record.sshArgs,
          ...env === void 0 ? {} : { env }
        },
        places: record.places,
        hasGitRepository: record.capabilities.hasGitRepository,
        // Found at no state yet: its first wake brings it current.
        git: record.capabilities.hasGitRepository ? gitKeeper(
          gitPlace2(record.places, record.worktreeRoot, t, () => {
          }),
          null
        ) : null,
        timing: t
      });
    }
  };
}
var agent37Provider = createAgent37Provider();

// src/core/runner-host/remote/providers/command.ts
import { createHash as createHash7 } from "node:crypto";

// src/core/runner-host/remote/providers/hook.ts
import { spawn as spawn3 } from "node:child_process";
var KEEP3 = 4e3;
function runHook(run5) {
  const [program, ...args] = run5.argv;
  const what = `the ${run5.name} hook (${program ?? ""})`;
  return new Promise((resolve6, reject) => {
    if (run5.signal?.aborted === true) {
      reject(new Error(`${what} was aborted`));
      return;
    }
    let child;
    try {
      child = spawn3(program ?? "", args, {
        env: run5.env,
        stdio: ["ignore", "pipe", "pipe"],
        detached: process.platform !== "win32"
      });
    } catch (error) {
      reject(new Error(`${what} could not start: ${String(error)}`));
      return;
    }
    let stdout = "";
    let stderr = "";
    let settled = false;
    const finish = (error) => {
      if (settled) return;
      settled = true;
      clearTimeout(timer);
      run5.signal?.removeEventListener("abort", onAbort);
      if (error === null) resolve6(stdout);
      else reject(error);
    };
    const killGroup = () => {
      try {
        if (child.pid !== void 0 && process.platform !== "win32") {
          process.kill(-child.pid, "SIGKILL");
        } else child.kill("SIGKILL");
      } catch {
      }
    };
    const fail = (why) => {
      killGroup();
      finish(new Error(`${what} ${why}${context(stderr)}`));
    };
    const onAbort = () => fail("was aborted");
    const timer = setTimeout(
      () => fail(`did not finish within ${run5.timeoutMs} ms`),
      run5.timeoutMs
    );
    run5.signal?.addEventListener("abort", onAbort, { once: true });
    child.stdout?.setEncoding("utf8").on("data", (chunk) => {
      stdout += chunk;
    });
    child.stderr?.setEncoding("utf8").on("data", (chunk) => {
      stderr = (stderr + chunk).slice(-KEEP3);
    });
    child.on("error", (error) => finish(new Error(`${what} could not start: ${error.message}`)));
    child.on("close", (code, signal) => {
      if (code === 0) finish(null);
      else {
        const how = code === null ? `was killed by ${String(signal)}` : `exited with code ${code}`;
        finish(new Error(`${what} ${how}${context(stderr)}`));
      }
    });
  });
}
function context(stderr) {
  const last = stderr.trim().split("\n").at(-1) ?? "";
  return last === "" ? "" : `: ${last}`;
}

// src/core/runner-host/remote/providers/command.ts
var HOOKS = ["acquire", "wake", "sleep", "release"];
var KEYS2 = [...HOOKS, "timeoutMs", "node", "cache"];
var HOOK_TIMEOUT_MS = {
  acquire: 12e4,
  wake: 12e4,
  sleep: 3e4,
  release: 3e4
};
var ID_PREFIX = "cmd:";
function validate(config) {
  const unknown = unknownKey2(config, KEYS2);
  if (unknown !== null) return unknown;
  if (!argumentList(config.acquire, true)) {
    return '"acquire" must be a non-empty argument list such as ["~/bin/lan-up"]';
  }
  for (const hook of ["wake", "sleep", "release"]) {
    if (config[hook] !== void 0 && !argumentList(config[hook], true)) {
      return `"${hook}" must be a non-empty argument list`;
    }
  }
  const timeout = config.timeoutMs;
  if (timeout !== void 0 && !(typeof timeout === "number" && timeout > 0)) {
    return '"timeoutMs" must be a positive number';
  }
  return placesProblem(config);
}
function parseAcquired(stdout) {
  const line = stdout.trim().split("\n").at(-1)?.trim() ?? "";
  let value;
  try {
    value = JSON.parse(line);
  } catch {
    throw new Error(`the acquire hook printed no JSON line: ${JSON.stringify(line.slice(0, 200))}`);
  }
  const bad = (why) => new Error(`the acquire hook's answer ${why}`);
  if (!isRecord(value) || value.v !== 1) throw bad('must be an object with "v": 1');
  if (!plainString(value.id) || value.id === "") throw bad('needs "id", a non-empty string');
  if (!validTarget(value.destination)) throw bad('needs "destination", an SSH destination');
  if (value.sshArgs !== void 0 && !argumentList(value.sshArgs, false)) {
    throw bad('has "sshArgs" that is not an array of strings');
  }
  for (const key of ["node", "cache"]) {
    const place = value[key];
    if (place !== void 0 && (!plainString(place) || place === "")) {
      throw bad(`has "${key}" that is not a non-empty string`);
    }
  }
  const flag3 = (key) => {
    const set = value[key];
    if (set !== void 0 && typeof set !== "boolean")
      throw bad(`has "${key}" that is not a boolean`);
    return set === true;
  };
  return {
    id: value.id,
    destination: value.destination,
    sshArgs: value.sshArgs ?? [],
    ...value.node === void 0 ? {} : { node: value.node },
    ...value.cache === void 0 ? {} : { cache: value.cache },
    capabilities: {
      hasGitRepository: flag3("hasGitRepository"),
      sleepOnIdle: flag3("sleepOnIdle"),
      ephemeralHostKey: flag3("ephemeralHostKey")
    },
    ...value.state === void 0 ? {} : { state: value.state }
  };
}
function hookEnv(context2, more = {}) {
  return {
    ...context2.env,
    SQUEAL_WORKTREE_ID: context2.worktreeId,
    SQUEAL_WORKTREE_ROOT: context2.worktreeRoot,
    SQUEAL_REPO_KEY: context2.repositoryKey,
    SQUEAL_NODE_VERSION: context2.nodeVersion,
    ...more
  };
}
function timeoutOf(config, hook) {
  return typeof config.timeoutMs === "number" ? config.timeoutMs : HOOK_TIMEOUT_MS[hook];
}
function commandMachine(context2, acquired, config) {
  const machineEnv = (more = {}) => hookEnv(context2, {
    SQUEAL_MACHINE_ID: acquired.id,
    SQUEAL_MACHINE_STATE: JSON.stringify(acquired.state ?? null),
    ...more
  });
  const call = async (hook, env, signal) => {
    const argv = config[hook];
    if (argv === void 0) return;
    await runHook({
      name: hook,
      argv,
      env,
      timeoutMs: timeoutOf(config, hook),
      ...signal === void 0 ? {} : { signal }
    });
  };
  const cache = acquired.cache ?? config.cache;
  return {
    id: `${ID_PREFIX}${acquired.id}`,
    provider: "command",
    ssh: {
      destination: acquired.destination,
      ...acquired.sshArgs.length === 0 ? {} : { args: acquired.sshArgs },
      env: context2.env
    },
    places: {
      node: acquired.node ?? config.node,
      cache,
      // D16.1: a machine that sleeps on idle is shareable (D15.1): one tree per repository.
      ...acquired.capabilities.sleepOnIdle ? { tree: repositoryTreeDir(cache, context2.repositoryKey) } : {}
    },
    capabilities: acquired.capabilities,
    ...acquired.state === void 0 ? {} : { state: acquired.state },
    wake: (signal) => call("wake", machineEnv(), signal),
    sleep: () => call("sleep", machineEnv()),
    // Review 0.1.658 B1: an abort kills the release hook's process group.
    // Row 026-43: `SQUEAL_RELEASE_REASON` is `unused` for a machine no daemon used for a day.
    release: (reason, signal) => call("release", machineEnv({ SQUEAL_RELEASE_REASON: reason }), signal)
  };
}
function acquiredOf(record) {
  return {
    id: record.id.startsWith(ID_PREFIX) ? record.id.slice(ID_PREFIX.length) : record.id,
    destination: record.destination,
    sshArgs: record.sshArgs,
    node: record.places.node,
    cache: record.places.cache,
    capabilities: record.capabilities,
    ...record.state === void 0 ? {} : { state: record.state }
  };
}
var commandProvider = {
  kind: "command",
  // Spec 026 D15.1, D14.1, D11.2 (spec 029 D1): shared when its machine sleeps on idle,
  // which only its `acquire` tells, so it starts eagerly; a slow disk warns.
  sharing: "when-sleeps-on-idle",
  // D15.2: the SHA-256 of its `acquire` argument list.
  template: (config) => createHash7("sha256").update(JSON.stringify(config.acquire ?? null)).digest("hex"),
  defaults: { start: "eager", onSlowDisk: "warn" },
  replaceOnSlowDisk: true,
  validate,
  acquire: async (request, config) => {
    const context2 = { ...request, env: request.env ?? process.env };
    const { claimed } = request;
    if (claimed !== void 0 && claimed.provider === "command") {
      const machine = commandMachine(context2, acquiredOf(claimed), config);
      await machine.wake(request.signal);
      request.log(`remote machine ${machine.id} reused at ${claimed.destination}`);
      return machine;
    }
    const stdout = await runHook({
      name: "acquire",
      argv: config.acquire,
      env: hookEnv(context2),
      timeoutMs: timeoutOf(config, "acquire")
    });
    const acquired = parseAcquired(stdout);
    request.log(`remote machine ${ID_PREFIX}${acquired.id} acquired at ${acquired.destination}`);
    return commandMachine(context2, acquired, config);
  },
  reattach: (record, config, env) => commandMachine(
    {
      worktreeId: record.worktreeId,
      worktreeRoot: record.worktreeRoot,
      repositoryKey: record.repositoryKey,
      nodeVersion: process.version,
      env: env ?? process.env
    },
    acquiredOf(record),
    config
  )
};

// src/core/runner-host/remote/providers/proxmox/acquire.ts
import { randomBytes as randomBytes3 } from "node:crypto";
import { existsSync as existsSync8, readFileSync as readFileSync17 } from "node:fs";

// src/core/runner-host/remote/providers/proxmox/peer-text.ts
var WITHHELD = "Proxmox's text is withheld on proxied calls";
var WITHHELD_TASK = "{upid}";
var CLASSES = [
  [/already exists/i, "already exists"],
  [/is locked/i, "is locked"],
  [/can't lock file/i, "can't lock file"],
  [/not running/i, "not running"]
];
function classOf(text2) {
  return CLASSES.filter(([pattern]) => pattern.test(text2)).map(([, words]) => words).join("; ");
}
function shownPath(path) {
  return path.replace(/\/tasks\/[^/?]+/, `/tasks/${WITHHELD_TASK}`);
}

// src/core/runner-host/remote/providers/proxmox/tls.ts
import { timingSafeEqual } from "node:crypto";
import { readFileSync as readFileSync16 } from "node:fs";
import { request as httpRequest3 } from "node:http";
import { isIP as isIP3 } from "node:net";
import { connect } from "node:tls";

// src/core/runner-host/remote/providers/proxmox/config.ts
import { createHash as createHash8 } from "node:crypto";
import { homedir as homedir3 } from "node:os";
import { join as join29 } from "node:path";
var GUEST_TYPES = ["qemu", "lxc"];
var CLONE_MODES = ["linked", "full"];
var QEMU_SLEEPS = ["hibernate", "pause", "stop", "shutdown"];
var LXC_SLEEPS = ["stop", "shutdown"];
var BOOTSTRAPS2 = ["git-bundle", "tree-sync"];
var PROXMOX_DEFAULTS = {
  tokenSecretEnv: "PROXMOX_TOKEN_SECRET",
  guestType: "qemu",
  clone: "linked",
  bootstrap: "git-bundle",
  node: "node",
  cache: ".squeal-remote"
};
var DEFAULT_SSH_USER = {
  qemu: "ubuntu",
  lxc: "root"
};
var DEFAULT_SLEEP = {
  qemu: "hibernate",
  lxc: "stop"
};
var KEYS3 = [
  "apiUrl",
  "pveNode",
  "tokenId",
  "tokenSecretEnv",
  "proxy",
  "proxyEnv",
  "tls",
  "guestType",
  "template",
  "pool",
  "clone",
  "storage",
  "cores",
  "memoryMb",
  "diskGb",
  "cpu",
  "sshUser",
  "sshKeyPath",
  "sshPublicKeyPath",
  "sshJumpHost",
  "ipFilter",
  "sleep",
  "bootstrap",
  "node",
  "cache"
];
var NAME2 = /^[A-Za-z0-9][A-Za-z0-9._-]*$/;
var TOKEN_ID = /^[A-Za-z0-9._-]+@[A-Za-z0-9._-]+![A-Za-z][A-Za-z0-9._-]*$/;
var ENV_NAME3 = /^[A-Za-z_][A-Za-z0-9_]*$/;
var SSH_USER2 = /^[A-Za-z_][A-Za-z0-9._-]{0,63}$/;
var FINGERPRINT = /^(?:[0-9A-Fa-f]{2}:){31}[0-9A-Fa-f]{2}$|^[0-9A-Fa-f]{64}$/;
var HOST2 = /^[A-Za-z0-9]([A-Za-z0-9.-]*[A-Za-z0-9])?$/;
var CIDR = /^(\d{1,3})\.(\d{1,3})\.(\d{1,3})\.(\d{1,3})\/(\d{1,2})$/;
function given(config, key) {
  const value = config[key];
  return value === null ? void 0 : value;
}
function guestTypeOf(config) {
  return given(config, "guestType") === "lxc" ? "lxc" : "qemu";
}
function oneOf5(config, key, allowed) {
  const value = given(config, key);
  if (value === void 0 || allowed.includes(value)) return null;
  return `"${key}" must be one of ${allowed.map((a) => `"${a}"`).join(", ")}`;
}
function integerAtLeast(config, key, min) {
  const value = given(config, key);
  if (value === void 0 || Number.isInteger(value) && value >= min) return null;
  return min === 1 ? `"${key}" must be a positive integer` : `"${key}" must be an integer of at least ${min}`;
}
function named2(config, key, required, pattern, what) {
  const value = given(config, key);
  if (value === void 0 && !required) return null;
  if (plainString(value) && pattern.test(value)) return null;
  return `"${key}" must be ${what}`;
}
function pathProblem(config, key) {
  const value = given(config, key);
  if (value === void 0 || plainString(value) && value !== "") return null;
  return `"${key}" must be a non-empty path`;
}
function apiUrlProblem(config) {
  const problem = '"apiUrl" must be an https: URL with no credential, query or fragment, such as "https://pve.example:8006"';
  const value = config.apiUrl;
  if (!plainString(value)) return problem;
  try {
    const url = new URL(value);
    const clean = url.username === "" && url.password === "" && url.search === "" && url.hash === "";
    return url.protocol === "https:" && clean ? null : problem;
  } catch {
    return problem;
  }
}
function tokenIdProblem(config) {
  const what = 'an API token id, such as "squeal@pve!runner"';
  if (given(config, "tokenId") === void 0 && config.proxy === false) {
    return `"tokenId" must be ${what}; it is required with "proxy": false, since no proxy can add it`;
  }
  return named2(config, "tokenId", false, TOKEN_ID, what);
}
function tokenSecretEnvProblem(config) {
  const name2 = given(config, "tokenSecretEnv");
  if (name2 === void 0 || plainString(name2) && ENV_NAME3.test(name2)) return null;
  return '"tokenSecretEnv" must name an environment variable, such as "PROXMOX_TOKEN_SECRET" (never the secret itself)';
}
function tlsProblem(config) {
  const tls = given(config, "tls");
  if (tls === void 0) return null;
  const forms = '"tls" must be one of { "caFile", "serverName"? }, { "fingerprint" } or { "insecure": true }';
  if (!isRecord(tls)) return forms;
  const keys = Object.keys(tls).sort().join(",");
  if (keys === "caFile" || keys === "caFile,serverName") {
    if (!plainString(tls.caFile) || tls.caFile === "")
      return '"tls.caFile" must be a non-empty path';
    if (tls.serverName !== void 0 && !(plainString(tls.serverName) && HOST2.test(tls.serverName))) {
      return '"tls.serverName" must be a host name, such as "pve2"';
    }
    return null;
  }
  if (keys === "fingerprint") {
    if (plainString(tls.fingerprint) && FINGERPRINT.test(tls.fingerprint)) return null;
    return '"tls.fingerprint" must be a SHA-256 fingerprint: 64 hex digits, colons allowed';
  }
  if (keys === "insecure") return tls.insecure === true ? null : '"tls.insecure" must be true';
  return forms;
}
function templateProblem2(config) {
  const template = config.template;
  if (Number.isInteger(template) && template >= 100) return null;
  if (plainString(template) && NAME2.test(template)) return null;
  return '"template" must be a template VMID (100 or more) or a template name';
}
function storageProblem(config) {
  const problem = named2(config, "storage", false, NAME2, 'a storage name, such as "local-lvm"');
  if (problem !== null) return problem;
  if (given(config, "storage") !== void 0 && given(config, "clone") !== "full") {
    return `"storage" applies to "clone": "full" only; a linked clone stays on its template's storage`;
  }
  return null;
}
function qemuOnly(config, key, why) {
  if (given(config, key) === void 0 || guestTypeOf(config) === "qemu") return null;
  return `"${key}" applies to "guestType": "qemu" only; ${why}`;
}
function cpuProblem(config) {
  const cpu = given(config, "cpu");
  if (cpu !== void 0 && !(plainString(cpu) && /^[^\s]+$/.test(cpu))) {
    return '"cpu" must be a CPU model, such as "host"';
  }
  return qemuOnly(config, "cpu", "a container uses the host's CPU");
}
function jumpHostProblem(config) {
  const host = given(config, "sshJumpHost");
  if (host === void 0 || plainString(host) && /^[^\s-][^\s]*$/.test(host)) return null;
  return '"sshJumpHost" must be an SSH destination, such as "user@bastion"';
}
function ipFilterProblem(config) {
  const filter = given(config, "ipFilter");
  if (filter === void 0) return null;
  const parts = plainString(filter) ? CIDR.exec(filter) : null;
  const numbers = parts?.slice(1).map(Number) ?? [];
  if (parts !== null && numbers.slice(0, 4).every((n) => n <= 255) && (numbers[4] ?? 99) <= 32) {
    return null;
  }
  return '"ipFilter" must be an IPv4 CIDR, such as "192.168.1.0/24"';
}
function sleepProblem(config) {
  if (guestTypeOf(config) === "qemu") return oneOf5(config, "sleep", QEMU_SLEEPS);
  const problem = oneOf5(config, "sleep", LXC_SLEEPS);
  if (problem === null) return null;
  return `${problem} on "guestType": "lxc" (a container cannot hibernate or pause on Proxmox VE)`;
}
function placeProblem(config, key) {
  const value = config[key];
  if (value === void 0 || plainString(value) && value !== "") return null;
  return `"${key}" must be a non-empty string`;
}
var CHECKS2 = [
  (config) => unknownKey2(config, KEYS3),
  apiUrlProblem,
  (config) => named2(config, "pveNode", true, NAME2, 'the Proxmox VE node name, such as "pve2"'),
  tokenIdProblem,
  tokenSecretEnvProblem,
  proxyKeysProblem,
  tlsProblem,
  (config) => oneOf5(config, "guestType", GUEST_TYPES),
  templateProblem2,
  (config) => named2(
    config,
    "pool",
    true,
    NAME2,
    'the Proxmox VE pool the token is scoped to, such as "squeal"'
  ),
  (config) => oneOf5(config, "clone", CLONE_MODES),
  storageProblem,
  (config) => integerAtLeast(config, "cores", 1),
  (config) => integerAtLeast(config, "memoryMb", 512),
  (config) => integerAtLeast(config, "diskGb", 1),
  cpuProblem,
  (config) => named2(config, "sshUser", false, SSH_USER2, 'a login name, such as "ubuntu"'),
  (config) => pathProblem(config, "sshKeyPath"),
  (config) => pathProblem(config, "sshPublicKeyPath"),
  (config) => qemuOnly(
    config,
    "sshPublicKeyPath",
    "the Proxmox VE API cannot put SSH keys into an LXC clone, so bake the public key into the LXC template"
  ),
  jumpHostProblem,
  ipFilterProblem,
  sleepProblem,
  (config) => oneOf5(config, "bootstrap", BOOTSTRAPS2),
  (config) => placeProblem(config, "node"),
  (config) => placeProblem(config, "cache")
];
function validateProxmox(config) {
  for (const check of CHECKS2) {
    const problem = check(config);
    if (problem !== null) return problem;
  }
  return null;
}
function expandHome(path, home = homedir3()) {
  if (path === "~") return home;
  return path.startsWith("~/") ? join29(home, path.slice(2)) : path;
}
function normalFingerprint(fingerprint) {
  const hex2 = fingerprint.replace(/:/g, "").toUpperCase();
  return (hex2.match(/../g) ?? []).join(":");
}
function tlsOf(tls, home) {
  if (!isRecord(tls)) return { mode: "system" };
  if (typeof tls.caFile === "string") {
    return {
      mode: "ca",
      caFile: expandHome(tls.caFile, home),
      ...typeof tls.serverName === "string" ? { serverName: tls.serverName } : {}
    };
  }
  if (typeof tls.fingerprint === "string") {
    return { mode: "fingerprint", fingerprint: normalFingerprint(tls.fingerprint) };
  }
  return tls.insecure === true ? { mode: "insecure" } : { mode: "system" };
}
function proxmoxSettings(config, home = homedir3()) {
  const guestType = guestTypeOf(config);
  const optional = (key) => {
    const value = given(config, key);
    return value === void 0 ? {} : { [key]: value };
  };
  const path = (key) => {
    const value = given(config, key);
    return typeof value === "string" ? { [key]: expandHome(value, home) } : {};
  };
  return {
    apiUrl: config.apiUrl.replace(/\/+$/, ""),
    pveNode: config.pveNode,
    ...optional("tokenId"),
    tokenSecretEnv: given(config, "tokenSecretEnv") ?? PROXMOX_DEFAULTS.tokenSecretEnv,
    proxy: proxyChoiceOf(config),
    tls: tlsOf(given(config, "tls"), home),
    guestType,
    template: config.template,
    pool: config.pool,
    clone: given(config, "clone") ?? PROXMOX_DEFAULTS.clone,
    ...optional("storage"),
    ...optional("cores"),
    ...optional("memoryMb"),
    ...optional("diskGb"),
    ...optional("cpu"),
    sshUser: given(config, "sshUser") ?? DEFAULT_SSH_USER[guestType],
    ...path("sshKeyPath"),
    ...path("sshPublicKeyPath"),
    ...optional("sshJumpHost"),
    ...optional("ipFilter"),
    sleep: given(config, "sleep") ?? DEFAULT_SLEEP[guestType],
    bootstrap: given(config, "bootstrap") ?? PROXMOX_DEFAULTS.bootstrap,
    node: config.node ?? PROXMOX_DEFAULTS.node,
    cache: config.cache ?? PROXMOX_DEFAULTS.cache
  };
}
function proxmoxTemplate(config) {
  const s = proxmoxSettings(config, "~");
  const canonical = {
    apiUrl: s.apiUrl,
    pveNode: s.pveNode,
    guestType: s.guestType,
    template: s.template,
    pool: s.pool,
    clone: s.clone,
    storage: s.storage ?? null,
    cores: s.cores ?? null,
    memoryMb: s.memoryMb ?? null,
    diskGb: s.diskGb ?? null,
    cpu: s.cpu ?? null,
    sshUser: s.sshUser,
    bootstrap: s.bootstrap
  };
  return createHash8("sha256").update(JSON.stringify(canonical)).digest("hex");
}

// src/core/runner-host/remote/providers/proxmox/tls.ts
function loadTrust(tls) {
  if (tls.mode !== "ca") return tls;
  let ca;
  try {
    ca = readFileSync16(tls.caFile, "utf8");
  } catch (error) {
    const code = error.code ?? "unreadable";
    throw new Error(`Proxmox "tls.caFile" ${tls.caFile} cannot be read (${code})`);
  }
  return {
    mode: "ca",
    ca,
    ...tls.serverName === void 0 ? {} : { serverName: tls.serverName }
  };
}
var FingerprintMismatch = class extends Error {
  constructor(expected, actual) {
    super(
      `Proxmox API certificate fingerprint ${actual} does not match "tls.fingerprint" ${expected}; nothing was sent`
    );
    this.expected = expected;
    this.actual = actual;
  }
  expected;
  actual;
};
function sameFingerprint(a, b) {
  const left = Buffer.from(normalFingerprint(a).replace(/:/g, ""), "hex");
  const right = Buffer.from(normalFingerprint(b).replace(/:/g, ""), "hex");
  return left.length === 32 && right.length === 32 && timingSafeEqual(left, right);
}
function tlsOptions(endpoint, trust, env) {
  const base = { host: endpoint.host, port: endpoint.port };
  const sni = isIP3(endpoint.host) === 0 ? { servername: endpoint.host } : {};
  switch (trust.mode) {
    case "system":
      return { ...base, ...sni, secureContext: trustedContext(env) };
    case "ca":
      return {
        ...base,
        ...sni,
        ca: trust.ca,
        ...trust.serverName === void 0 ? {} : { servername: trust.serverName }
      };
    case "fingerprint":
    case "insecure":
      return { ...base, ...sni, rejectUnauthorized: false };
  }
}
function abortError(signal) {
  return signal?.reason instanceof Error ? signal.reason : new Error("aborted");
}
async function openTrusted(endpoint, trust, timeoutMs, signal, route = { proxy: null, env: process.env }) {
  signal?.throwIfAborted();
  let tunnel;
  if (route.proxy !== null) {
    try {
      tunnel = await connectThrough(route.proxy, endpoint, route.env, timeoutMs, signal);
    } catch (error) {
      throw signal?.aborted === true ? abortError(signal) : error;
    }
  }
  return new Promise((resolve6, reject) => {
    const socket = connect({
      ...tlsOptions(endpoint, trust, route.env),
      ...tunnel === void 0 ? {} : { socket: tunnel }
    });
    if (tunnel !== void 0) socket.once("close", () => tunnel.destroy());
    const fail = (error) => {
      cleanup();
      socket.destroy();
      tunnel?.destroy();
      reject(error);
    };
    const failed = (error) => fail(
      tunnel === void 0 || error instanceof LocalError ? error : new LocalError(`${endpoint.host}:${endpoint.port}: ${safeReason(error)}`)
    );
    const timer = setTimeout(
      () => fail(new LocalError(`no TLS connection within ${timeoutMs} ms`)),
      timeoutMs
    );
    const onAbort = () => fail(abortError(signal));
    const cleanup = () => {
      clearTimeout(timer);
      signal?.removeEventListener("abort", onAbort);
      socket.off("error", failed);
    };
    signal?.addEventListener("abort", onAbort, { once: true });
    socket.once("error", failed);
    socket.once("secureConnect", () => {
      if (trust.mode === "fingerprint") {
        const actual = socket.getPeerX509Certificate()?.fingerprint256 ?? "";
        if (!sameFingerprint(actual, trust.fingerprint)) {
          fail(new FingerprintMismatch(trust.fingerprint, actual));
          return;
        }
      }
      cleanup();
      resolve6(socket);
    });
    if (signal?.aborted === true) onAbort();
  });
}
async function exchange(endpoint, trust, asked, timeoutMs, signal, route) {
  const socket = await openTrusted(endpoint, trust, timeoutMs, signal, route);
  return new Promise((resolve6, reject) => {
    const sent = httpRequest3({
      method: asked.method,
      host: endpoint.host,
      port: endpoint.port,
      path: asked.path,
      // The trusted socket, never an Agent: an Agent would open its own.
      createConnection: () => socket,
      headers: {
        Host: isIP3(endpoint.host) === 6 ? `[${endpoint.host}]:${endpoint.port}` : `${endpoint.host}:${endpoint.port}`,
        ...asked.headers,
        ...asked.body === void 0 ? {} : { "Content-Length": String(asked.body.length) }
      }
    });
    let settled = false;
    const finish = (error, answer) => {
      if (settled) return;
      settled = true;
      clearTimeout(timer);
      signal?.removeEventListener("abort", onAbort);
      socket.destroy();
      if (error === null) resolve6(answer);
      else reject(error);
    };
    const timer = setTimeout(() => {
      sent.destroy();
      finish(new LocalError(`no answer within ${timeoutMs} ms`));
    }, timeoutMs);
    const onAbort = () => {
      sent.destroy();
      finish(signal?.reason instanceof Error ? signal.reason : new Error("aborted"));
    };
    signal?.addEventListener("abort", onAbort, { once: true });
    sent.on("error", (error) => finish(error));
    sent.on("response", (response) => {
      const chunks = [];
      response.on("data", (chunk) => chunks.push(chunk));
      response.on("error", (error) => finish(error));
      response.on(
        "end",
        () => finish(null, {
          status: response.statusCode ?? 0,
          reason: response.statusMessage ?? "",
          headers: response.headers,
          body: Buffer.concat(chunks).toString("utf8")
        })
      );
    });
    sent.end(asked.body);
  });
}
var ProxmoxError = class extends Error {
  constructor(method, path, status, reason, via) {
    super(
      via === void 0 ? `Proxmox ${method} ${path} answered ${status}${reason === "" ? "" : `: ${reason}`}` : `Proxmox ${method} ${path} answered ${status} through proxy ${via}; ${WITHHELD}${reason === "" ? "" : ` (${reason})`}`
    );
    this.method = method;
    this.path = path;
    this.status = status;
    this.reason = reason;
    this.via = via;
  }
  method;
  path;
  status;
  reason;
  via;
};
function formOf(form) {
  return Object.entries(form).filter((entry) => entry[1] !== void 0).map(([key, value]) => {
    const text2 = typeof value === "boolean" ? value ? "1" : "0" : String(value);
    return `${encodeURIComponent(key)}=${encodeURIComponent(text2)}`;
  }).join("&");
}
function redact(text2, secret) {
  return secret === "" ? text2 : text2.split(secret).join("[redacted]");
}
function parsed2(body) {
  try {
    return body === "" ? null : JSON.parse(body);
  } catch {
    return null;
  }
}
function reasonOf(answer, body) {
  const message2 = isRecord(body) && typeof body.message === "string" ? body.message.trim() : "";
  const parts = [answer.reason, message2].filter(
    (part, i, all2) => part !== "" && all2.indexOf(part) === i
  );
  const errors = isRecord(body) && isRecord(body.errors) ? ` ${JSON.stringify(body.errors)}` : "";
  return `${parts.join("; ")}${errors}`;
}
function createEnvelopeCaller(options) {
  return async (method, path, form, signal) => {
    const { endpoint, env } = options;
    const proxy = resolveProxy(endpoint.host, endpoint.port, options.proxy ?? {}, env);
    const { tokenId, secret } = options.credentials(proxy !== null);
    const write = method === "POST" || method === "PUT";
    const encoded = form === void 0 ? "" : formOf(form);
    const body = write ? Buffer.from(encoded) : void 0;
    const query = !write && encoded !== "" ? `?${encoded}` : "";
    const headers = {
      Authorization: `PVEAPIToken=${tokenId}=${secret}`,
      Accept: "application/json"
    };
    if (write) headers["Content-Type"] = "application/x-www-form-urlencoded";
    let answer;
    try {
      answer = await exchange(
        options.endpoint,
        options.trust,
        {
          method,
          path: `${options.base}${path}${query}`,
          headers,
          ...body === void 0 ? {} : { body }
        },
        options.callMs,
        signal,
        { proxy, env }
      );
    } catch (error) {
      if (signal?.aborted === true || error instanceof FingerprintMismatch) throw error;
      if (proxy !== null)
        throw new Error(`Proxmox ${method} ${shownPath(path)}: ${safeReason(error)}`);
      const reason = redact(error instanceof Error ? error.message : String(error), secret);
      throw new Error(`Proxmox ${method} ${path}: ${reason}`);
    }
    const data = parsed2(answer.body);
    if (answer.status < 200 || answer.status >= 300) {
      if (proxy !== null) {
        const words = classOf(reasonOf(answer, data));
        throw new ProxmoxError(method, shownPath(path), answer.status, words, proxyName(proxy));
      }
      throw new ProxmoxError(method, path, answer.status, redact(reasonOf(answer, data), secret));
    }
    return isRecord(data) ? data : null;
  };
}

// src/core/runner-host/remote/providers/proxmox/api.ts
var ProxmoxTaskError = class extends Error {
  constructor(upid, exitstatus, logTail) {
    super(
      `Proxmox task ${upid} failed: ${exitstatus}${logTail.length === 0 ? "" : `
${logTail.join("\n")}`}`
    );
    this.upid = upid;
    this.exitstatus = exitstatus;
    this.logTail = logTail;
  }
  upid;
  exitstatus;
  logTail;
};
function isRetryableRace(error) {
  const text2 = error instanceof ProxmoxError ? error.reason : error instanceof ProxmoxTaskError ? `${error.exitstatus}
${error.logTail.join("\n")}` : "";
  return /already exists|is locked|can't lock file/i.test(text2);
}
var LOG_TAIL = 20;
var PREFIX = "/api2/json";
var segment = encodeURIComponent;
function guestPath(node2, type, vmid) {
  return `/nodes/${segment(node2)}/${type}/${vmid}`;
}
function taskOk(exitstatus) {
  return exitstatus === "OK";
}
function upidOf(method, path, data) {
  if (typeof data === "string" && data.startsWith("UPID:")) return data;
  throw new Error(`Proxmox ${method} ${path} answered no task id`);
}
function delay(ms, signal) {
  return new Promise((resolve6, reject) => {
    signal?.throwIfAborted();
    const onAbort = () => {
      clearTimeout(timer);
      reject(signal?.reason instanceof Error ? signal.reason : new Error("aborted"));
    };
    const timer = setTimeout(() => {
      signal?.removeEventListener("abort", onAbort);
      resolve6();
    }, ms);
    signal?.addEventListener("abort", onAbort, { once: true });
  });
}
var PLACEHOLDER_TOKEN_ID = "proxy@pve!placeholder";
var PLACEHOLDER_SECRET = "placeholder";
function credentialsFor(options, proxied) {
  const name2 = options.tokenSecretEnv;
  const value = options.env[name2];
  if (options.tokenId === void 0 && !proxied) {
    throw new Error(
      'Proxmox API token: "tokenId" is not set; set it, or reach the API through a proxy that adds the token'
    );
  }
  if ((value === void 0 || value === "") && !proxied) {
    throw new Error(
      `Proxmox API token secret: environment variable "${name2}" is not set; set it, or reach the API through a proxy that supplies it`
    );
  }
  return {
    tokenId: options.tokenId ?? PLACEHOLDER_TOKEN_ID,
    secret: value === void 0 || value === "" ? PLACEHOLDER_SECRET : value
  };
}
function createProxmoxApi(options) {
  const url = new URL(options.apiUrl);
  const endpoint = {
    host: url.hostname.replace(/^\[|\]$/g, ""),
    port: url.port === "" ? 443 : Number(url.port)
  };
  const base = `${url.pathname.replace(/\/+$/, "")}${PREFIX}`;
  const poll = options.pollMs ?? { first: 500, max: 2e3, limit: 6e5 };
  const logBudgetMs = options.logBudgetMs ?? 1e4;
  const proxied = () => {
    try {
      return resolveProxy(endpoint.host, endpoint.port, options.proxy ?? {}, options.env) !== null;
    } catch {
      return true;
    }
  };
  const taskName = (upid) => proxied() ? WITHHELD_TASK : upid;
  const callEnvelope = createEnvelopeCaller({
    endpoint,
    trust: options.trust,
    base,
    credentials: (proxied2) => credentialsFor(options, proxied2),
    callMs: options.callMs ?? 3e4,
    env: options.env,
    ...options.proxy === void 0 ? {} : { proxy: options.proxy }
  });
  const call = async (method, path, form, signal) => {
    const body = await callEnvelope(method, path, form, signal);
    return body === null ? null : body.data;
  };
  async function members(pool, signal) {
    const data = await call("GET", `/pools/${segment(pool)}`, void 0, signal);
    const list = isRecord(data) && Array.isArray(data.members) ? data.members : [];
    return list.filter(isRecord);
  }
  async function existsInPool(pool, vmid, type, signal) {
    const found2 = await members(pool, signal);
    return found2.some((m) => Number(m.vmid) === vmid && (type === void 0 || m.type === type));
  }
  async function guestRead(pool, vmid, type, read, signal) {
    try {
      return await read();
    } catch (error) {
      if (!(error instanceof ProxmoxError) || ![403, 404, 500].includes(error.status)) throw error;
      if (await existsInPool(pool, vmid, type, signal)) throw error;
      return null;
    }
  }
  async function taskStatus(node2, upid, signal) {
    const data = await call(
      "GET",
      `/nodes/${segment(node2)}/tasks/${segment(upid)}/status`,
      void 0,
      signal
    );
    if (!isRecord(data) || typeof data.status !== "string") {
      throw new Error(`Proxmox task ${taskName(upid)} answered no status`);
    }
    return {
      status: data.status,
      ...typeof data.exitstatus === "string" ? { exitstatus: data.exitstatus } : {}
    };
  }
  const LOG_PAGE = 500;
  const LOG_TRUNCATED = "[task log truncated before end]";
  const LOG_UNAVAILABLE = "[task log unavailable]";
  class LogBudgetExceeded extends Error {
  }
  async function readLogPage(node2, upid, start, limit, budgetMs) {
    const controller = new AbortController();
    const timer = setTimeout(
      () => controller.abort(new LogBudgetExceeded()),
      Math.max(1, budgetMs)
    );
    try {
      const envelope = await callEnvelope(
        "GET",
        `/nodes/${segment(node2)}/tasks/${segment(upid)}/log`,
        { start, limit },
        controller.signal
      );
      const raw = envelope?.data;
      const lines = Array.isArray(raw) ? raw.filter(isRecord).map((line) => String(line.t ?? "")) : [];
      const total = envelope !== null && typeof envelope.total === "number" && Number.isInteger(envelope.total) && envelope.total >= 0 ? envelope.total : void 0;
      return { lines, total };
    } finally {
      clearTimeout(timer);
    }
  }
  async function logTail(node2, upid) {
    const deadline = Date.now() + logBudgetMs;
    let tail = [];
    const truncated = () => [...tail.slice(-(LOG_TAIL - 1)), LOG_TRUNCATED];
    try {
      const firstBudget = deadline - Date.now();
      if (firstBudget <= 0) return [LOG_TRUNCATED];
      const first = await readLogPage(node2, upid, 0, LOG_PAGE, firstBudget);
      tail = first.lines.slice(-LOG_TAIL);
      if (first.total !== void 0) {
        if (first.total <= first.lines.length) return tail;
        const tailStart = Math.max(0, first.total - LOG_TAIL);
        const remaining = deadline - Date.now();
        if (remaining <= 0) return truncated();
        const end = await readLogPage(node2, upid, tailStart, LOG_PAGE, remaining);
        if (end.lines.length === 0) return [...tail.slice(-(LOG_TAIL - 1)), LOG_UNAVAILABLE];
        return end.lines.slice(-LOG_TAIL);
      }
      if (first.lines.length < LOG_PAGE) return tail;
      let start = first.lines.length;
      while (true) {
        const remaining = deadline - Date.now();
        if (remaining <= 0) return truncated();
        const page = await readLogPage(node2, upid, start, LOG_PAGE, remaining);
        if (page.lines.length === 0) return tail;
        tail = [...tail, ...page.lines].slice(-LOG_TAIL);
        if (page.lines.length < LOG_PAGE) return tail;
        start += page.lines.length;
      }
    } catch (error) {
      if (error instanceof LogBudgetExceeded) return truncated();
      return [LOG_UNAVAILABLE];
    }
  }
  async function until(node2, upid, signal) {
    const started = Date.now();
    for (let wait = poll.first; ; wait = Math.min(wait * 2, poll.max)) {
      const status = await taskStatus(node2, upid, signal);
      if (status.status === "stopped") return status;
      if (Date.now() - started > poll.limit) {
        const still = proxied() ? "not stopped" : `still ${status.status}`;
        throw new Error(`Proxmox task ${taskName(upid)} ${still} after ${poll.limit} ms`);
      }
      await delay(wait, signal);
    }
  }
  const api = {
    async nextId(after, signal) {
      const lowest = Number(await call("GET", "/cluster/nextid", void 0, signal));
      if (after === void 0 || lowest > after) return lowest;
      for (let id = after + 1; id < after + 100; id++) {
        try {
          return Number(await call("GET", "/cluster/nextid", { vmid: id }, signal));
        } catch (error) {
          if (!(error instanceof ProxmoxError) || error.status !== 400) throw error;
        }
      }
      throw new Error(`Proxmox has no free VMID from ${after + 1} to ${after + 99}`);
    },
    async resolveTemplate(node2, type, template, signal) {
      if (typeof template === "number") return template;
      const data = await call("GET", `/nodes/${segment(node2)}/${type}`, void 0, signal);
      const list = Array.isArray(data) ? data.filter(isRecord) : [];
      const found2 = list.filter((g) => Number(g.template) === 1 && g.name === template);
      if (found2.length === 1) return Number(found2[0]?.vmid);
      throw new Error(
        found2.length === 0 ? `Proxmox node ${node2} has no ${type} template named "${template}"` : `Proxmox node ${node2} has ${found2.length} ${type} templates named "${template}"; name one by its VMID`
      );
    },
    async clone(node2, type, template, o) {
      const path = `${guestPath(node2, type, template)}/clone`;
      const form = {
        newid: o.newid,
        [type === "qemu" ? "name" : "hostname"]: o.name,
        pool: o.pool,
        full: o.full,
        storage: o.full ? o.storage : void 0,
        description: o.description
      };
      return upidOf("POST", path, await call("POST", path, form));
    },
    async configureQemu(node2, vmid, config) {
      const path = `${guestPath(node2, "qemu", vmid)}/config`;
      const { sshkeys, ...rest2 } = config;
      const form = {
        ...rest2,
        ...sshkeys === void 0 ? {} : { sshkeys: encodeURIComponent(sshkeys) }
      };
      const data = await call("POST", path, form);
      return data === null ? null : upidOf("POST", path, data);
    },
    async configureLxc(node2, vmid, config) {
      await call("PUT", `${guestPath(node2, "lxc", vmid)}/config`, { ...config });
    },
    async resizeDisk(node2, type, vmid, disk, size) {
      const path = `${guestPath(node2, type, vmid)}/resize`;
      const data = await call("PUT", path, { disk, size });
      return data === null ? null : upidOf("PUT", path, data);
    },
    async power(node2, type, vmid, action, form) {
      const path = `${guestPath(node2, type, vmid)}/status/${action}`;
      return upidOf("POST", path, await call("POST", path, form ?? {}));
    },
    async inspectStatus(node2, type, vmid, pool, signal) {
      return guestRead(
        pool,
        vmid,
        type,
        async () => {
          const data = await call(
            "GET",
            `${guestPath(node2, type, vmid)}/status/current`,
            void 0,
            signal
          );
          if (!isRecord(data) || typeof data.status !== "string") {
            throw new Error(`Proxmox ${type} ${vmid} answered no status`);
          }
          const text2 = (key) => typeof data[key] === "string" ? { [key]: data[key] } : {};
          return {
            status: data.status,
            ...text2("qmpstatus"),
            ...text2("lock"),
            ...text2("name")
          };
        },
        signal
      );
    },
    async inspectConfig(node2, type, vmid, pool, signal) {
      return guestRead(
        pool,
        vmid,
        type,
        async () => {
          const data = await call(
            "GET",
            `${guestPath(node2, type, vmid)}/config`,
            void 0,
            signal
          );
          return isRecord(data) ? data : {};
        },
        signal
      );
    },
    existsInPool,
    async lxcInterfaces(node2, vmid, signal) {
      const data = await call(
        "GET",
        `${guestPath(node2, "lxc", vmid)}/interfaces`,
        void 0,
        signal
      );
      return Array.isArray(data) ? data.filter(isRecord) : [];
    },
    async qemuAgentInterfaces(node2, vmid, signal) {
      try {
        const data = await call(
          "GET",
          `${guestPath(node2, "qemu", vmid)}/agent/network-get-interfaces`,
          void 0,
          signal
        );
        const result = isRecord(data) && Array.isArray(data.result) ? data.result : [];
        return result.filter(isRecord);
      } catch (error) {
        if (error instanceof ProxmoxError && error.status === 500 && /not running/i.test(error.reason))
          return null;
        throw error;
      }
    },
    async destroy(node2, type, vmid) {
      const path = guestPath(node2, type, vmid);
      return upidOf("DELETE", path, await call("DELETE", path, { purge: 1 }));
    },
    async waitTask(node2, upid, signal) {
      const status = await until(node2, upid, signal);
      if (taskOk(status.exitstatus)) return;
      const exitstatus = status.exitstatus ?? "unknown";
      const tail = await logTail(node2, upid);
      if (!proxied()) throw new ProxmoxTaskError(upid, exitstatus, tail);
      const words = classOf(`${exitstatus}
${tail.join("\n")}`);
      throw new ProxmoxTaskError(WITHHELD_TASK, words === "" ? "failed" : words, [WITHHELD]);
    },
    async stopTask(node2, upid) {
      try {
        await call("DELETE", `/nodes/${segment(node2)}/tasks/${segment(upid)}`);
      } catch (error) {
        if (!(error instanceof ProxmoxError)) throw error;
      }
      return until(node2, upid);
    }
  };
  return api;
}

// src/core/runner-host/remote/providers/proxmox/machine.ts
import { mkdirSync as mkdirSync3, rmSync as rmSync5 } from "node:fs";
import { basename as basename7, dirname as dirname14, isAbsolute as isAbsolute10, join as join30 } from "node:path";

// src/core/runner-host/remote/providers/proxmox/ip.ts
var IGNORED_NAME = /^(?:lo|docker0|br-.*|veth.*)$/;
function ipv4Number(ip) {
  const parts = /^(\d{1,3})\.(\d{1,3})\.(\d{1,3})\.(\d{1,3})$/.exec(ip);
  if (parts === null) return null;
  const bytes2 = parts.slice(1).map(Number);
  if (bytes2.some((b) => b > 255)) return null;
  return bytes2.reduce((n, b) => n * 256 + b, 0);
}
function inCidr(ip, cidr) {
  const [base = "", bits = "32"] = cidr.split("/");
  const n = ipv4Number(ip);
  const net = ipv4Number(base);
  if (n === null || net === null) return false;
  const size = 2 ** (32 - Number(bits));
  return Math.floor(n / size) === Math.floor(net / size);
}
function unreachable(ip) {
  const lower2 = ip.toLowerCase();
  if (lower2 === "::1" || /^fe[89ab][0-9a-f]:/.test(lower2)) return true;
  return inCidr(ip, "127.0.0.0/8") || inCidr(ip, "169.254.0.0/16");
}
function withoutPrefix(address) {
  return address.split("/")[0] ?? "";
}
function fromLxc(list) {
  return list.map((i) => ({
    name: i.name,
    ...i.hwaddr === void 0 ? {} : { mac: i.hwaddr },
    addresses: [i.inet, i.inet6].filter((a) => typeof a === "string").flatMap((a) => a.split(/\s+/)).filter((a) => a !== "").map(withoutPrefix)
  }));
}
function fromQemu(list) {
  return list.map((i) => ({
    name: i.name,
    ...i["hardware-address"] === void 0 ? {} : { mac: i["hardware-address"] },
    addresses: (i["ip-addresses"] ?? []).map((a) => withoutPrefix(a["ip-address"]))
  }));
}
function net0Of(config) {
  const net0 = config?.net0;
  if (typeof net0 !== "string") return {};
  const fields = net0.split(",").map((f) => f.split("="));
  const mac = fields.find(
    ([, value]) => value !== void 0 && /^(?:[0-9a-f]{2}:){5}[0-9a-f]{2}$/i.test(value)
  )?.[1];
  const name2 = fields.find(([key]) => key === "name")?.[1];
  return { ...mac === void 0 ? {} : { mac }, ...name2 === void 0 ? {} : { name: name2 } };
}
function pickIp(interfaces, ipFilter, net0 = {}) {
  const usable = interfaces.filter((i) => !IGNORED_NAME.test(i.name)).map((i) => ({
    ...i,
    ipv4: i.addresses.filter((a) => ipv4Number(a) !== null && !unreachable(a))
  })).filter((i) => i.ipv4.length > 0);
  if (ipFilter !== void 0) {
    return usable.flatMap((i) => i.ipv4).find((ip) => inCidr(ip, ipFilter)) ?? null;
  }
  const isNet0 = (i) => net0.mac !== void 0 && i.mac?.toLowerCase() === net0.mac.toLowerCase() || net0.name !== void 0 && i.name === net0.name;
  const chosen = usable.find(isNet0) ?? usable[0];
  return chosen?.ipv4[0] ?? null;
}
async function interfacesOf(api, state, signal) {
  if (state.guestType === "lxc") {
    return fromLxc(await api.lxcInterfaces(state.node, state.vmid, signal));
  }
  const found2 = await api.qemuAgentInterfaces(state.node, state.vmid, signal);
  return found2 === null ? null : fromQemu(found2);
}
function boundedSignal(left, signal) {
  const cut = AbortSignal.timeout(Math.max(1, left));
  return { cut, combined: signal === void 0 ? cut : AbortSignal.any([signal, cut]) };
}
async function readNet0Hint(api, state, deadline, signal, config) {
  if (config !== void 0) return net0Of(config);
  signal?.throwIfAborted();
  const left = deadline - Date.now();
  if (left <= 0) return null;
  const { cut, combined } = boundedSignal(left, signal);
  try {
    return net0Of(
      await api.inspectConfig(state.node, state.guestType, state.vmid, state.pool, combined)
    );
  } catch (error) {
    signal?.throwIfAborted();
    if (error instanceof ProxmoxError && error.status === 401) throw error;
    return cut.aborted ? null : {};
  }
}
async function discoverIp(api, settings, state, timing, signal, config) {
  const limit = timing.ipMs[state.guestType];
  const deadline = Date.now() + limit;
  const guest = `Proxmox ${state.guestType} ${state.vmid} on ${state.node}`;
  const expired = (why2) => {
    const filter = settings.ipFilter === void 0 ? "" : ` inside ipFilter ${settings.ipFilter}`;
    return new Error(`${guest} reported no IPv4 address${filter} within ${limit} ms (${why2})`);
  };
  const hint = await readNet0Hint(api, state, deadline, signal, config);
  if (hint === null) throw expired("the API did not answer in time");
  let why = "no address yet";
  let first = true;
  for (let wait = timing.ipPoll.first; ; wait = Math.min(wait * 2, timing.ipPoll.max)) {
    signal?.throwIfAborted();
    const left = deadline - Date.now();
    if (left <= 0) throw expired(first ? "the API did not answer in time" : why);
    const { cut, combined } = boundedSignal(left, signal);
    try {
      const found2 = await interfacesOf(api, state, combined);
      const ip = found2 === null ? null : pickIp(found2, settings.ipFilter, hint);
      if (ip !== null) return ip;
      why = found2 === null ? "its guest agent is not running yet" : "no usable IPv4 address yet";
    } catch (error) {
      signal?.throwIfAborted();
      if (error instanceof ProxmoxError && error.status === 401) throw error;
      if (!cut.aborted) why = error.message;
      else if (first) why = "the API did not answer in time";
    }
    first = false;
    const remaining = deadline - Date.now();
    if (remaining <= 0) throw expired(why);
    const sleepMs = Math.min(wait, Math.floor(remaining / 2));
    if (sleepMs > 0) await pause(sleepMs, signal);
  }
}

// src/core/runner-host/remote/providers/proxmox/machine.ts
var PROXMOX = "proxmox";
var PROXMOX_TIMING = {
  ipMs: { lxc: 6e4, qemu: 12e4 },
  ipPoll: { first: 500, max: 2e3 },
  sshReadyMs: 12e4,
  sshPoll: { first: 500, max: 2e3 },
  cloneRetries: 6,
  cloneJitter: { min: 200, max: 1500 },
  configRetries: 3,
  retryJitter: { min: 100, max: 500 },
  taskPoll: { first: 500, max: 2e3, limit: 6e5 },
  bootstrap: BOOTSTRAP_DEADLINES
};
var ProxmoxGoneError = class extends MachineGone {
  constructor(id, pool) {
    super(`Proxmox guest ${id} is gone (deleted, or no longer in pool "${pool}")`);
  }
};
function stateOf2(value) {
  if (!isRecord(value)) return null;
  const { node: node2, vmid, guestType, pool, knownHostsPath, bootstrap: bootstrap3 } = value;
  const text2 = (v) => typeof v === "string" && v !== "";
  if (!text2(node2) || !text2(pool) || !text2(knownHostsPath) || !isAbsolute10(knownHostsPath))
    return null;
  if (!Number.isInteger(vmid) || vmid < 1) return null;
  if (guestType !== "qemu" && guestType !== "lxc") return null;
  return {
    node: node2,
    vmid,
    guestType,
    pool,
    knownHostsPath,
    bootstrap: typeof bootstrap3 === "string" ? bootstrap3 : ""
  };
}
function machineId(state) {
  return `${PROXMOX}:${state.node}:${state.guestType}:${state.vmid}`;
}
function knownHostsPathOf(id, env) {
  const dir = join30(dirname14(machinesPath(env)), "known-hosts");
  mkdirSync3(dir, { recursive: true, mode: 448 });
  return join30(dir, id.replace(/[^A-Za-z0-9._-]/g, "_"));
}
function forgetHostKeys(path) {
  if (basename7(dirname14(path)) === "known-hosts") rmSync5(path, { force: true });
}
function proxmoxSsh(settings, ip, knownHostsPath, env) {
  if (basename7(dirname14(knownHostsPath)) === "known-hosts") {
    mkdirSync3(dirname14(knownHostsPath), { recursive: true, mode: 448 });
  }
  return {
    destination: `${settings.sshUser}@${ip}`,
    args: [
      ...["-o", "StrictHostKeyChecking=accept-new"],
      ...["-o", `UserKnownHostsFile=${knownHostsPath}`],
      ...["-o", "ServerAliveInterval=15", "-o", "ServerAliveCountMax=3"],
      ...["-o", "LogLevel=ERROR"],
      ...settings.sshKeyPath === void 0 ? [] : ["-i", settings.sshKeyPath, "-o", "IdentitiesOnly=yes"],
      ...settings.sshJumpHost === void 0 ? [] : ["-J", settings.sshJumpHost]
    ],
    ...env === void 0 ? {} : { env }
  };
}
function apiOf2(settings, env, timing) {
  return createProxmoxApi({
    apiUrl: settings.apiUrl,
    ...settings.tokenId === void 0 ? {} : { tokenId: settings.tokenId },
    tokenSecretEnv: settings.tokenSecretEnv,
    proxy: settings.proxy,
    env,
    trust: loadTrust(settings.tls),
    pollMs: timing.taskPoll
  });
}
function jitterMs(jitter) {
  return jitter.min + Math.floor(Math.random() * Math.max(0, jitter.max - jitter.min));
}
async function retrying(attempts2, jitter, run5, signal) {
  for (let attempt = 1; ; attempt++) {
    try {
      return await run5();
    } catch (error) {
      if (attempt >= attempts2 || !isRetryableRace(error) || signal?.aborted === true) throw error;
      await pause(jitterMs(jitter), signal);
    }
  }
}
function powerTask(api, state, timing, action, form, signal, attempts2 = timing.configRetries) {
  return retrying(
    attempts2,
    timing.retryJitter,
    async () => {
      signal?.throwIfAborted();
      const upid = await api.power(state.node, state.guestType, state.vmid, action, form);
      await api.waitTask(state.node, upid, signal);
    },
    signal
  );
}
function sleepCall(type, sleep3) {
  if (type === "lxc") return sleep3 === "shutdown" ? ["shutdown", { timeout: 30 }] : ["stop", {}];
  if (sleep3 === "hibernate") return ["suspend", { todisk: 1 }];
  if (sleep3 === "pause") return ["suspend", { todisk: 0 }];
  if (sleep3 === "shutdown") return ["shutdown", { timeout: 30, forceStop: 1 }];
  return ["stop", {}];
}
function paused(status) {
  return status.status === "running" && status.qmpstatus === "paused";
}
function wakeCall(status, config) {
  if (paused(status)) return "resume";
  const hibernated = status.lock === "suspended" || config.lock === "suspended";
  if (status.status === "stopped" || hibernated || config.vmstate !== void 0) return "start";
  return null;
}
function sameTarget(a, b) {
  const left = a.args ?? [];
  const right = b.args ?? [];
  return a.destination === b.destination && left.length === right.length && left.every((arg, i) => arg === right[i]);
}
async function wakeGuest(api, state, timing, signal) {
  const { node: node2, guestType: type, vmid, pool } = state;
  const before = await api.inspectStatus(node2, type, vmid, pool, signal);
  const config = before === null ? null : await api.inspectConfig(node2, type, vmid, pool, signal);
  if (before === null || config === null) throw new ProxmoxGoneError(machineId(state), pool);
  const action = wakeCall(before, config);
  if (action !== null) await powerTask(api, state, timing, action, {}, signal);
  return { before, config };
}
async function reachGuest(api, settings, state, timing, env, signal, config) {
  const ip = await discoverIp(api, settings, state, timing, signal, config);
  const target = proxmoxSsh(settings, ip, state.knownHostsPath, env);
  await waitForSsh(target, {
    deadlineMs: timing.sshReadyMs,
    pauseMs: timing.sshPoll.first,
    maxPauseMs: timing.sshPoll.max,
    ...signal === void 0 ? {} : { signal }
  });
  return target;
}
async function destroyGuest(api, state, timing, signal) {
  const { node: node2, guestType: type, vmid, pool } = state;
  if (await api.existsInPool(pool, vmid, type, signal)) {
    const status = await api.inspectStatus(node2, type, vmid, pool, signal);
    if (status !== null && (status.status === "running" || status.lock === "suspended")) {
      await powerTask(api, state, timing, "stop", {}, signal, 2);
    }
    signal?.throwIfAborted();
    const upid = await api.destroy(node2, type, vmid);
    await api.waitTask(node2, upid, signal);
  }
  forgetHostKeys(state.knownHostsPath);
}
function proxmoxMachine(parts) {
  const { settings, state, timing, git, env } = parts;
  const id = machineId(state);
  const { node: node2, guestType: type, vmid, pool } = state;
  let made = parts.api;
  const api = () => {
    made ??= apiOf2(settings, env, timing);
    return made;
  };
  let current = parts.ssh;
  const sleep3 = async () => {
    const status = await api().inspectStatus(node2, type, vmid, pool);
    if (status === null) throw new ProxmoxGoneError(id, pool);
    const asleep = status.status === "stopped" || settings.sleep === "pause" && status.qmpstatus === "paused";
    if (asleep) return;
    const [action, form] = sleepCall(type, settings.sleep);
    await powerTask(api(), state, timing, action, form);
  };
  return {
    id,
    provider: PROXMOX,
    get ssh() {
      return current;
    },
    places: parts.places,
    capabilities: {
      hasGitRepository: parts.hasGitRepository,
      sleepOnIdle: true,
      ephemeralHostKey: true
    },
    state,
    ...git === null ? {} : { gitCurrent: () => git.current(), syncGit: (ssh, signal) => git.sync(ssh, signal) },
    wake: async (signal) => {
      const { config } = await wakeGuest(api(), state, timing, signal);
      const next = await reachGuest(api(), settings, state, timing, current.env, signal, config);
      await git?.sync(next, signal);
      const moved = !sameTarget(next, current);
      current = next;
      return moved ? next : void 0;
    },
    sleep: sleep3,
    release: async (reason, signal) => {
      if (reason === "worktree-removed" || reason === "unused") {
        return destroyGuest(api(), state, timing, signal);
      }
      await sleep3().catch((error) => {
        if (!(error instanceof ProxmoxGoneError)) throw error;
      });
    }
  };
}

// src/core/runner-host/remote/providers/proxmox/disk.ts
var UNIT_GB = {
  K: 1 / 1024 / 1024,
  M: 1 / 1024,
  G: 1,
  T: 1024
};
function sizeGbOf(value) {
  if (typeof value !== "string") return null;
  const found2 = /(?:^|,)size=(\d+(?:\.\d+)?)([KMGT])(?:,|$)/i.exec(value);
  if (found2 === null) return null;
  return Number(found2[1]) * (UNIT_GB[(found2[2] ?? "").toUpperCase()] ?? Number.NaN);
}
var QEMU_DISK_KEY = /^(?:scsi|virtio|sata|ide)\d+$/;
function isDisk(config, key) {
  if (!QEMU_DISK_KEY.test(key)) return false;
  const value = config[key];
  return typeof value === "string" && !/media=cdrom|cloudinit/.test(value);
}
function rootDiskOf(type, config) {
  if (type === "lxc") return "rootfs";
  const order = typeof config.boot === "string" ? /order=([^,]+)/.exec(config.boot)?.[1]?.split(";") ?? [] : [];
  const candidates = [
    ...typeof config.bootdisk === "string" ? [config.bootdisk] : [],
    ...order,
    "scsi0",
    "virtio0",
    "sata0",
    "ide0"
  ];
  return candidates.find((key) => isDisk(config, key)) ?? null;
}
async function growDisk(api, state, diskGb, timing, signal) {
  const { node: node2, guestType, vmid, pool } = state;
  const config = await api.inspectConfig(node2, guestType, vmid, pool, signal);
  const disk = config === null ? null : rootDiskOf(guestType, config);
  const size = disk === null || config === null ? null : sizeGbOf(config[disk]);
  if (disk === null || size === null) {
    throw new Error(
      `Proxmox ${guestType} ${vmid}: no root disk of known size to grow to ${diskGb} GiB`
    );
  }
  if (diskGb <= size) return;
  await retrying(
    timing.configRetries,
    timing.retryJitter,
    async () => {
      signal?.throwIfAborted();
      const upid = await api.resizeDisk(node2, guestType, vmid, disk, `${diskGb}G`);
      if (upid !== null) await api.waitTask(node2, upid, signal);
    },
    signal
  );
}

// src/core/runner-host/remote/providers/proxmox/acquire.ts
function aborted2(stop) {
  return (error) => {
    stop();
    throw error;
  };
}
function guestName(repositoryKey) {
  const random = randomBytes3(6).toString("base64url").toLowerCase().replace(/[^a-z0-9]/g, "0");
  return `squeal-${repositoryHash(repositoryKey).slice(0, 8)}-${random.slice(0, 6)}`;
}
function publicKeyOf(settings) {
  const path = settings.sshPublicKeyPath ?? (settings.sshKeyPath !== void 0 && existsSync8(`${settings.sshKeyPath}.pub`) ? `${settings.sshKeyPath}.pub` : void 0);
  if (path === void 0) return void 0;
  try {
    return readFileSync17(path, "utf8").trim();
  } catch (error) {
    const code = error.code ?? "unreadable";
    throw new Error(`Proxmox SSH public key ${path} cannot be read (${code})`);
  }
}
async function cancelClone(api, state, upid, name2, timing, log) {
  const { node: node2, guestType, vmid, pool } = state;
  try {
    await api.stopTask(node2, upid);
    if (await api.existsInPool(pool, vmid, guestType)) {
      const config = await api.inspectConfig(node2, guestType, vmid, pool);
      if (config !== null && (config.name ?? config.hostname) === name2) {
        await destroyGuest(api, state, timing);
      }
    }
    log(`Proxmox clone to ${machineId(state)} cancelled: the daemon's exit began`);
  } catch (error) {
    log(
      `Proxmox clone to ${machineId(state)} may have left guest ${name2}: ${error.message}`
    );
  }
}
async function cloneGuest(request, api, settings, timing, env, stop) {
  const { signal } = request;
  const { pveNode: node2, guestType, pool } = settings;
  const template = await api.resolveTemplate(node2, guestType, settings.template, signal).catch(aborted2(stop));
  const repo = repositoryHash(request.repositoryKey).slice(0, 8);
  let tried;
  for (let attempt = 1; ; attempt++) {
    stop();
    const vmid = await api.nextId(tried, signal).catch(aborted2(stop));
    tried = vmid;
    const id = machineId({ node: node2, guestType, vmid });
    const state = {
      node: node2,
      vmid,
      guestType,
      pool,
      knownHostsPath: knownHostsPathOf(id, env),
      bootstrap: settings.bootstrap
    };
    const name2 = guestName(request.repositoryKey);
    try {
      stop();
      const upid = await api.clone(node2, guestType, template, {
        newid: vmid,
        name: name2,
        pool,
        full: settings.clone === "full",
        ...settings.clone === "full" && settings.storage !== void 0 ? { storage: settings.storage } : {},
        description: `squeal-managed: id=${id} repo=${repo}`
      });
      await api.waitTask(node2, upid, signal).catch(async (error) => {
        if (signal?.aborted !== true) throw error;
        await cancelClone(api, state, upid, name2, timing, request.log);
        throw new BootstrapAborted(PROXMOX);
      });
      if (signal?.aborted === true) {
        await destroyGuest(api, state, timing).catch(() => {
        });
        request.log(`Proxmox guest ${id} cloned after the daemon's exit began; deleted`);
        throw new BootstrapAborted(PROXMOX);
      }
      request.log(`Proxmox guest ${id} cloned from template ${template} (${settings.clone})`);
      return state;
    } catch (error) {
      if (error instanceof BootstrapAborted) throw error;
      if (attempt >= timing.cloneRetries || !isRetryableRace(error)) throw error;
      const why = error.message.split("\n")[0];
      request.log(`Proxmox clone to VMID ${vmid} raced another (${why}); trying again`);
      await pause(jitterMs(timing.cloneJitter), signal).catch(aborted2(stop));
    }
  }
}
async function configure(api, settings, state, timing, signal) {
  const { node: node2, vmid } = state;
  const sshkeys = state.guestType === "qemu" ? publicKeyOf(settings) : void 0;
  await retrying(
    timing.configRetries,
    timing.retryJitter,
    async () => {
      signal?.throwIfAborted();
      if (state.guestType === "lxc") {
        await api.configureLxc(node2, vmid, {
          ...settings.cores === void 0 ? {} : { cores: settings.cores },
          ...settings.memoryMb === void 0 ? {} : { memory: settings.memoryMb },
          tags: "squeal"
        });
        return;
      }
      const upid = await api.configureQemu(node2, vmid, {
        ...settings.cores === void 0 ? {} : { cores: settings.cores },
        ...settings.memoryMb === void 0 ? {} : { memory: settings.memoryMb },
        ...settings.cpu === void 0 ? {} : { cpu: settings.cpu },
        ciuser: settings.sshUser,
        ...sshkeys === void 0 ? {} : { sshkeys },
        tags: "squeal"
      });
      if (upid !== null) await api.waitTask(node2, upid, signal);
    },
    signal
  );
  if (settings.diskGb !== void 0) {
    await growDisk(api, state, settings.diskGb, timing, signal);
  }
}
async function bootstrap2(request, api, settings, state, ssh, timing) {
  const { signal } = request;
  const id = machineId(state);
  const node2 = await ensureNode(
    ssh,
    settings.node,
    request.nodeVersion,
    timing.bootstrap.nodeMs,
    signal
  );
  const places = {
    node: node2,
    cache: settings.cache,
    tree: repositoryTreeDir(settings.cache, request.repositoryKey)
  };
  let keeper = null;
  if (settings.bootstrap === "git-bundle") {
    const place = gitPlace(places, request.worktreeRoot, timing.bootstrap, request.log);
    const git = await ensureGitTree(ssh, place.tree, place.root, timing.bootstrap, signal);
    if (git.kind === "sent") request.log(`Proxmox guest ${id}: git history sent at ${git.commit}`);
    if (git.kind === "none") request.log(`Proxmox guest ${id}: no git history (${git.why})`);
    keeper = gitKeeper(place, git.kind === "none" ? null : git.state);
  }
  return proxmoxMachine({
    settings,
    state,
    env: request.env ?? process.env,
    ssh,
    places,
    hasGitRepository: keeper !== null,
    git: keeper,
    timing,
    api
  });
}
async function reuse2(request, api, settings, tracked, timing, stop) {
  const { signal } = request;
  const id = machineId(tracked);
  const present = await api.existsInPool(tracked.pool, tracked.vmid, tracked.guestType, signal).catch(aborted2(stop));
  if (!present) {
    request.log(`Proxmox guest ${id} is gone from pool "${tracked.pool}"; cloning another`);
    forgetHostKeys(tracked.knownHostsPath);
    return null;
  }
  try {
    const { before, config } = await wakeGuest(api, tracked, timing, signal);
    stop();
    const ssh = await reachGuest(api, settings, tracked, timing, request.env, signal, config);
    stop();
    const machine = await bootstrap2(request, api, settings, tracked, ssh, timing);
    const was = before.qmpstatus === "paused" ? "paused" : before.status;
    request.log(`Proxmox guest ${id} reused (${was} before)`);
    return machine;
  } catch (error) {
    return aborted2(stop)(error);
  }
}
async function acquireProxmox(request, config, timing) {
  const env = request.env ?? process.env;
  const settings = proxmoxSettings(
    config,
    env.HOME !== void 0 && env.HOME !== "" ? env.HOME : void 0
  );
  const { signal } = request;
  const stop = () => {
    if (signal?.aborted === true) throw new BootstrapAborted(PROXMOX);
  };
  stop();
  if (settings.tls.mode === "insecure") {
    request.log(`Proxmox API ${settings.apiUrl}: TLS certificate not verified ("tls.insecure")`);
  }
  const api = apiOf2(settings, env, timing);
  const claimed = request.claimed?.provider === PROXMOX ? stateOf2(request.claimed.state) : null;
  if (claimed !== null) {
    const reused = await reuse2(request, api, settings, claimed, timing, stop);
    if (reused !== null) return reused;
  }
  const state = await cloneGuest(request, api, settings, timing, env, stop);
  try {
    await configure(api, settings, state, timing, signal);
    await powerTask(api, state, timing, "start", {}, signal);
    stop();
    const ssh = await reachGuest(api, settings, state, timing, request.env, signal);
    stop();
    const machine = await bootstrap2(request, api, settings, state, ssh, timing);
    stop();
    return machine;
  } catch (error) {
    await destroyGuest(api, state, timing).catch(
      (cleanup) => request.log(
        `Proxmox guest ${machineId(state)} could not be deleted: ${cleanup.message}`
      )
    );
    if (signal?.aborted === true) {
      request.log(`Proxmox guest ${machineId(state)}: the daemon's exit began; deleted`);
    }
    return aborted2(stop)(error);
  }
}

// src/core/runner-host/remote/providers/proxmox/index.ts
function createProxmoxProvider(timing = {}) {
  const t = { ...PROXMOX_TIMING, ...timing };
  return {
    kind: PROXMOX,
    sharing: "always",
    template: proxmoxTemplate,
    defaults: { start: "on-demand", onSlowDisk: "warn" },
    replaceOnSlowDisk: false,
    validate: validateProxmox,
    acquire: (request, config) => acquireProxmox(request, config, t),
    reattach: (record, config, env) => {
      const state = stateOf2(record.state);
      if (state === null) {
        return unusable(PROXMOX, record, `${record.id}: its record names no Proxmox guest`);
      }
      const runtimeEnv = env ?? process.env;
      let settings;
      try {
        settings = proxmoxSettings(
          config,
          runtimeEnv.HOME !== void 0 && runtimeEnv.HOME !== "" ? runtimeEnv.HOME : void 0
        );
      } catch (error) {
        return unusable(PROXMOX, record, `${record.id}: ${error.message}`);
      }
      return proxmoxMachine({
        settings,
        state,
        env: runtimeEnv,
        ssh: {
          destination: record.destination,
          args: record.sshArgs,
          ...env === void 0 ? {} : { env }
        },
        places: record.places,
        hasGitRepository: record.capabilities.hasGitRepository,
        // Found at no state yet: its first wake brings it current.
        git: record.capabilities.hasGitRepository ? gitKeeper(
          gitPlace(record.places, record.worktreeRoot, t.bootstrap, () => {
          }),
          null
        ) : null,
        timing: t
      });
    }
  };
}
var proxmoxProvider = createProxmoxProvider();

// src/core/runner-host/remote/providers/ssh.ts
var KEYS4 = ["target", "args", "node", "cache"];
function validate2(config) {
  const unknown = unknownKey2(config, KEYS4);
  if (unknown !== null) return unknown;
  if (!validTarget(config.target)) {
    return '"target" must be an SSH destination such as "build-box" or "me@host"';
  }
  if (config.args !== void 0 && !argumentList(config.args, false)) {
    return '"args" must be an array of strings';
  }
  return placesProblem(config);
}
function staticMachine(destination, args, places, env) {
  return {
    id: destination,
    provider: "ssh",
    ssh: {
      destination,
      ...args.length === 0 ? {} : { args },
      ...env === void 0 ? {} : { env }
    },
    places,
    capabilities: STATIC_CAPABILITIES,
    wake: async () => {
    },
    sleep: async () => {
    },
    release: async () => {
    }
  };
}
var sshProvider = {
  kind: "ssh",
  // Spec 026 D15.1, D14.1, D11.2 (spec 029 D1): one static host per worktree, up at once;
  // a slow disk warns, and is never replaced: there is no other host to acquire.
  sharing: "never",
  template: () => "",
  defaults: { start: "eager", onSlowDisk: "warn" },
  replaceOnSlowDisk: false,
  validate: validate2,
  acquire: async (request, config) => staticMachine(
    config.target,
    config.args ?? [],
    {
      node: config.node,
      cache: config.cache,
      ...request.slotIndex === void 0 ? {} : {
        tree: slotTreeDir(config.cache, request.repositoryKey, request.slotIndex)
      }
    },
    request.env
  ),
  reattach: (record, _config, env) => staticMachine(record.destination, record.sshArgs, record.places, env)
};

// src/core/runner-host/remote/providers/index.ts
var PROVIDERS = {
  ssh: sshProvider,
  command: commandProvider,
  // Spec 026 D7.3 (row 026-15).
  agent37: agent37Provider,
  // Spec 029 D9 (row 029-07).
  proxmox: proxmoxProvider
};
function providerOf(kind) {
  return Object.hasOwn(PROVIDERS, kind) ? PROVIDERS[kind] ?? null : null;
}
var PROVIDER_KINDS = Object.keys(PROVIDERS);

// src/core/runner-host/remote/provider.ts
var STATIC_CAPABILITIES = {
  hasGitRepository: false,
  sleepOnIdle: false,
  ephemeralHostKey: false
};
var SLOT_PROVIDER = "slot";
function templateFromState(provider, state) {
  return providerOf(provider)?.templateFromState?.(state) ?? "";
}

// src/core/runner-host/remote/machines-store.ts
var MACHINES_FILE = "remote-machines.json";
function machinesPath(env = process.env) {
  const xdg = env.XDG_STATE_HOME;
  const base = xdg !== void 0 && xdg !== "" && isAbsolute11(xdg) ? xdg : join31(env.HOME !== void 0 && env.HOME !== "" ? env.HOME : homedir4(), ".local", "state");
  return join31(base, "squeal", MACHINES_FILE);
}
function readMachinesAt(path) {
  let text2;
  try {
    text2 = readFileSync18(path, "utf8");
  } catch (error) {
    if (error.code === "ENOENT") return { path, machines: [] };
    return { path, machines: [], problem: `could not be read: ${String(error)}` };
  }
  try {
    const value = JSON.parse(text2);
    if (isRecord(value) && value.v === 1 && Array.isArray(value.machines)) {
      return { path, machines: value.machines.filter(isMachineRecord).map(withDefaults4) };
    }
  } catch {
  }
  return { path, machines: [], problem: "is not a remote machines file" };
}
function isMachineRecord(value) {
  return isRecord(value) && typeof value.provider === "string" && typeof value.id === "string" && typeof value.worktreeId === "string" && typeof value.worktreeRoot === "string" && typeof value.repositoryKey === "string" && typeof value.destination === "string" && Array.isArray(value.sshArgs) && isRecord(value.places) && isRecord(value.capabilities) && typeof value.status === "string" && typeof value.createdAt === "number" && typeof value.lastUsedAt === "number";
}
function withDefaults4(record) {
  const raw = record;
  const held = record.provider !== SLOT_PROVIDER && (record.status === "awake" || record.status === "sleeping");
  return {
    ...record,
    template: typeof raw.template === "string" ? raw.template : templateFromState(record.provider, record.state),
    lastWorktreeId: typeof raw.lastWorktreeId === "string" ? raw.lastWorktreeId : record.worktreeId,
    lease: raw.lease !== void 0 ? leaseOf2(raw.lease) : held ? {
      worktreeId: record.worktreeId,
      worktreeRoot: record.worktreeRoot,
      scope: record.scope ?? "",
      leaseSeenAt: record.lastUsedAt
    } : null
  };
}
function leaseOf2(value) {
  return isRecord(value) && typeof value.worktreeId === "string" && typeof value.worktreeRoot === "string" && typeof value.scope === "string" && typeof value.leaseSeenAt === "number" ? value : null;
}

// src/core/ps/shape.ts
var PS_SHAPE_VERSION = 1;

// src/core/ps/snapshot-unknown.ts
var LISTED = 10;
function unknownOf({ shape, named: named3, costs }) {
  const all2 = /* @__PURE__ */ new Map();
  const name2 = (what, why) => {
    if (!all2.has(what)) all2.set(what, { what, why });
  };
  for (const u of named3) name2(u.what, u.why);
  const { host, squeal } = shape;
  if (host.load === null) name2("host load", "the source cannot read it on this host");
  if (host.cpuPressure === null || host.memoryPressure === null)
    name2("host pressure", "the source cannot read it on this host");
  if (host.memTotal === null || host.memAvailable === null)
    name2("host memory", "the source cannot read it on this host");
  if (host.swapTotal === null || host.swapUsed === null)
    name2("host swap", "the source cannot read it on this host");
  if (host.busyCpuPct === null)
    name2(
      "host busyCpuPct",
      "the host's CPU times cannot be read, or did not change over the window"
    );
  if (squeal.cpuShare === null && squeal.cpuPct !== null && host.busyCpuPct !== null)
    name2("squeal cpuShare", "the host's busy CPU over the window was none");
  if (squeal.memoryShare === null && squeal.privateBytes !== null && host.memTotal !== null)
    name2("squeal memoryShare", "the host's used memory reads none");
  if (squeal.pool.held === null)
    name2("pool permits", "the lock holders cannot be read, so no daemon's permits are known");
  const entries = [...costs];
  const seenOnce = entries.filter(([, c]) => c === null || c.cpuPct === null);
  const reaped = seenOnce.filter(([, c]) => (c?.reapedBy ?? null) !== null);
  if (seenOnce.length > 0)
    name2(
      "processes cpuPct",
      `${were(seenOnce)} in one sample of the window only: ${pids2(seenOnce)}${waitedFor(reaped.length, seenOnce.length)}`
    );
  const lost = seenOnce.filter(([, c]) => (c?.reapedBy ?? null) === null);
  const unsure = entries.filter(([, c]) => c?.reaperUnknown === true);
  const outside = lost.filter(([, c]) => c?.reaperUnknown !== true);
  const ended = unsure.filter(([, c]) => c?.cpuPct === null);
  const holding = unsure.filter(([, c]) => c?.cpuPct !== null);
  const parts = [
    ...outside.length === 0 ? [] : [
      `${counted(outside)} in one sample only, which no process ps measures waited for: ${pids2(outside)}`
    ],
    ...ended.length === 0 ? [] : [`${counted(ended)} that ended ${afterParent(ended.length)}: ${pids2(ended)}`],
    ...holding.length === 0 ? [] : [`processes below ${counted(holding)} that ended ${afterParent(2)}: ${pids2(holding)}`]
  ];
  if (parts.length > 0)
    name2(
      "squeal cpuPct",
      `a lower bound: it leaves out the CPU in the window of ${parts.join("; and of ")}`
    );
  const noMemory = entries.filter(([, c]) => c === null || c.privateBytes === null);
  const left = noMemory.filter(([, c]) => c?.left === true);
  if (left.length > 0)
    name2(
      "processes privateBytes",
      `${counted(left)} ended in the window, so ${left.length === 1 ? "it holds" : "they hold"} none: ${pids2(left)}`
    );
  const unread = noMemory.filter(([, c]) => c?.left !== true);
  if (unread.length > 0)
    name2(
      "squeal privateBytes",
      `a lower bound: it leaves out the memory of ${counted(unread)} whose status could not be read: ${pids2(unread)}`
    );
  const noSwap = entries.filter(
    ([, c]) => c !== null && c.privateBytes !== null && c.swapBytes === null
  );
  if (noSwap.length > 0)
    name2(
      "processes swapBytes",
      shape.memory === "rss" ? "the source reads no swap per process on this platform (D10)" : `${counted(noSwap)} show no swap: ${pids2(noSwap)}`
    );
  const daemons = shape.repositories.flatMap((r) => r.daemons);
  const starts = [...daemons, ...daemons.flatMap((d) => d.processes)];
  if (starts.some((p) => p.startedAt === null))
    name2("processes startedAt", "the boot time cannot be read");
  for (const d of daemons) daemonOf(d, all2, name2);
  const elsewhere = daemons.flatMap((d) => d.consumers).filter((c) => c.harnessPid !== null && c.alive === null);
  if (elsewhere.length > 0)
    name2(
      "consumers alive",
      `${elsewhere.length === 1 ? "1 consumer's harness process is" : `${elsewhere.length} consumers' harness processes are`} in another PID namespace`
    );
  return [...all2.values()];
}
function daemonOf(d, all2, name2) {
  const of = `daemon ${d.pid}`;
  if (d.worktreeId === null)
    name2(`${of} worktreeId`, "its lock file is not open and its root cannot be read");
  if (d.root === null) name2(`${of} root`, "its arguments name a relative root");
  if (d.version === null)
    name2(`${of} version`, "its script path names none, and its store records no daemon of its own");
  if (d.work.pending === null)
    name2(
      `${of} work`,
      d.phase === "waiting" ? "it waits for its lock, and its worktree's row is the holder's" : "its store cannot be found"
    );
  else if (d.work.lastUsedAt === null && !all2.has(`${of} work`))
    name2(`${of} lastUsedAt`, "its store records no last use of its own (D9)");
}
function waitedFor(reaped, once2) {
  if (reaped === 0) return "";
  const whom = reaped < once2 ? `${reaped} of them` : once2 === 1 ? "it" : "them";
  return `; the ancestor that waited for ${whom} counts ${once2 === 1 ? "its" : "their"} CPU`;
}
function afterParent(n) {
  return n === 1 ? "after its parent did, or under one whose children's times grew too little, so no sample shows which process waited for it" : "after their parents did, or under ones whose children's times grew too little, so no sample shows which processes waited for them";
}
function counted(entries) {
  return entries.length === 1 ? "1 process" : `${entries.length} processes`;
}
function were(entries) {
  return `${counted(entries)} ${entries.length === 1 ? "was" : "were"}`;
}
function pids2(entries) {
  const listed = entries.slice(0, LISTED).map(([pid]) => pid);
  const more = entries.length - listed.length;
  return `pid ${listed.join(", ")}${more > 0 ? ` and ${more} more` : ""}`;
}

// src/core/ps/snapshot-shape.ts
function shapeOf2(r, findings, o) {
  const { model, costs } = r;
  const { first, second } = model;
  const ticks = model.source.clockTicks();
  const startOf = (startTicks) => r.bootTime === null ? null : r.bootTime + ticksToMs(startTicks, ticks);
  const phase = phaseOn(model.source);
  const table = first.sample.table;
  let tracked = null;
  const machines = () => {
    const path = model.places.remoteMachines;
    tracked ??= path === void 0 ? [] : readMachinesAt(path).machines;
    return tracked;
  };
  const processOf = (p) => {
    const row2 = table.get(p.pid);
    const sum = sumCosts(p.descendants.flatMap((pid) => costs.get(pid) ?? []));
    return {
      pid: p.pid,
      lane: p.lane,
      runner: p.runner,
      runId: p.runId,
      files: p.files,
      escaped: p.escaped,
      ...costOf(costs.get(p.pid)),
      // `attribute` takes its processes from this table.
      nice: row2?.nice ?? 0,
      startedAt: row2 === void 0 ? null : startOf(row2.startTicks),
      descendants: {
        count: p.descendants.length,
        ...sum,
        list: !o.full ? null : p.descendants.map((pid) => ({
          pid,
          comm: table.get(pid)?.comm ?? "",
          ...costOf(costs.get(pid))
        }))
      },
      flags: findings.processes.get(p.pid) ?? []
    };
  };
  const daemonOf2 = (d) => {
    const pid = d.row.pid;
    const work = first.work.get(pid) ?? second.work.get(pid) ?? null;
    const own = phase(d, work, model.now);
    const state = findings.states.get(pid) ?? own;
    return {
      pid,
      phase: own,
      state,
      worktreeId: d.worktreeId,
      root: d.root,
      // A checkout's `dist` names no version; its store row's own record does (D2).
      version: d.version ?? work?.record?.squealVersion ?? null,
      harness: d.harness,
      startedAt: startOf(d.row.startTicks),
      ...costOf(costs.get(pid)),
      permits: model.pool.pool.held === null ? null : model.pool.permits.get(pid) ?? 0,
      work: workOf2(work, findings.drainLeftMs.get(pid) ?? null),
      consumers: (work?.consumers ?? []).map((c) => ({
        harnessPid: c.harness?.pid ?? null,
        alive: c.alive,
        version: c.version
      })),
      processes: first.attribution.processes.filter((p) => p.daemonPid === pid).map(processOf),
      flags: findings.daemons.get(pid) ?? [],
      ...hostsOf(pid, d.worktreeId)
    };
  };
  const hostsOf = (pid, worktreeId) => {
    const hosts = (first.attribution.hosts ?? []).filter((h) => h.daemonPid === pid);
    if (hosts.length === 0) return {};
    return {
      hosts: hosts.map((h) => {
        const row2 = table.get(h.pid);
        return {
          pid: h.pid,
          runner: h.runner,
          target: h.target,
          ...machineOf(machines(), h.target, worktreeId),
          startedAt: row2 === void 0 ? null : startOf(row2.startTicks),
          ...costOf(costs.get(h.pid))
        };
      })
    };
  };
  const below2 = new Map(first.attribution.processes.map((p) => [p.pid, p.descendants]));
  const pidsOf = (daemons2) => [
    ...daemons2.map((d) => d.pid),
    ...daemons2.flatMap((d) => d.processes).flatMap((p) => [p.pid, ...below2.get(p.pid) ?? []]),
    ...daemons2.flatMap((d) => d.hosts ?? []).map((h) => h.pid)
  ];
  const totalOf = (daemons2) => sumCosts(pidsOf(daemons2).flatMap((pid) => costs.get(pid) ?? []));
  const current = model.places.commonDir;
  const blocks = /* @__PURE__ */ new Map();
  for (const d of model.discovery.daemons) {
    const group = blocks.get(d.commonDir) ?? [];
    blocks.set(d.commonDir, [...group, daemonOf2(d)]);
  }
  const repositories = [...blocks].map(([commonDir, daemons2]) => {
    const { cpuPct, privateBytes, swapBytes, skipped } = totalOf(daemons2);
    return {
      commonDir,
      current: commonDir !== null && commonDir === current,
      cpuPct,
      privateBytes,
      swapBytes,
      skipped,
      daemons: daemons2.sort((a, b) => byPath2(a.root, b.root) || a.pid - b.pid)
    };
  }).filter((repository) => !o.repo || repository.current).sort((a, b) => Number(b.current) - Number(a.current) || byPath2(a.commonDir, b.commonDir));
  const daemons = repositories.flatMap((repository) => repository.daemons);
  const processes = daemons.flatMap((d) => d.processes);
  const ids = !o.repo ? null : current === null ? /* @__PURE__ */ new Set() : worktreeIdsOf2(current);
  const held = (model.heldCommands ?? []).filter(
    (h) => ids === null || current !== null && h.commonDir === current || h.worktreeId !== null && ids.has(h.worktreeId)
  );
  const pids3 = [.../* @__PURE__ */ new Set([...pidsOf(daemons), ...measuredPids(held)])];
  const total = sumCosts(pids3.flatMap((pid) => costs.get(pid) ?? []));
  const files = ids === null ? findings.files : findings.files.filter((f) => ids.has(socketIdOf(f.path)));
  const orphans2 = o.repo ? [] : findings.orphans;
  const kept2 = new Set(daemons.flatMap((d) => [d.pid, ...d.processes.map((p) => p.pid)]));
  const shape = {
    v: PS_SHAPE_VERSION,
    at: model.now,
    sampleMs: Math.round(second.sample.atMs - first.sample.atMs),
    platform: model.source.platform,
    memory: model.source.memoryKind,
    host: r.host,
    squeal: {
      daemons: daemons.length,
      testProcesses: processes.length,
      cpuPct: total.cpuPct,
      cpuShare: cpuShare(total.cpuPct, first.sample, second.sample, ticks),
      privateBytes: total.privateBytes,
      memoryShare: memoryShare(total.privateBytes, r.host),
      swapBytes: total.swapBytes,
      skipped: total.skipped,
      pool: model.pool.pool
    },
    repositories,
    heldCommands: held.map((h) => heldShape(h, (pid) => costs.get(pid), model.now)),
    orphans: orphans2,
    files,
    unflaggedFiles: o.full ? findings.unflagged : null,
    flags: daemons.reduce((n, d) => n + d.flags.length, 0) + processes.reduce((n, p) => n + p.flags.length, 0) + orphans2.reduce((n, p) => n + p.flags.length, 0) + files.length
  };
  const named3 = [...r.unknown, ...findings.unknown].filter((u) => !o.repo || ofKept(u.what, kept2));
  const covered = new Map(pids3.map((pid) => [pid, costs.get(pid) ?? null]));
  return { ...shape, unknown: unknownOf({ shape, named: named3, costs: covered }) };
}
function costOf(cost) {
  if (cost === void 0) return { cpuPct: null, cpuMs: null, privateBytes: null, swapBytes: null };
  const { cpuPct, cpuMs, privateBytes, swapBytes } = cost;
  return { cpuPct, cpuMs, privateBytes, swapBytes };
}
function workOf2(work, drainLeftMs2) {
  return {
    pending: work?.pending ?? null,
    running: work?.running ?? null,
    tiers: work?.tiers ?? [],
    checkpoints: work?.checkpoints ?? [],
    departedAt: work?.departedAt ?? null,
    drainLeftMs: drainLeftMs2,
    lastUsedAt: work?.lastUse?.usedAt ?? null
  };
}
function byPath2(a, b) {
  if (a === null || b === null) return Number(a === null) - Number(b === null);
  return compare(a, b);
}
function worktreeIdsOf2(commonDir) {
  const locks = names(storePaths(commonDir).locksDir);
  return new Set(locks.flatMap((n) => lockFileWorktreeId(n) ?? []));
}
function socketIdOf(path) {
  return socketWorktreeId(basename8(path)) ?? "";
}
function ofKept(what, kept2) {
  const pid = /^(?:daemon|process) (\d+)\b/.exec(what)?.[1];
  return pid === void 0 || kept2.has(Number(pid));
}
function machineOf(records, target, worktreeId) {
  if (target === null) return {};
  const reached = records.filter((m) => m.provider !== SLOT_PROVIDER && m.destination === target);
  const record = reached.find((m) => m.worktreeId === worktreeId) ?? reached[0];
  if (record === void 0) return {};
  return { machine: { provider: record.provider, id: record.id, state: record.status } };
}

// src/core/ps/snapshot.ts
var SAMPLE_MS = 2e3;
async function takeSnapshot(options) {
  const listed = options.containers?.().catch(() => []);
  const read = await readWindow(options);
  const shape = shapeOf2(read, options.flag(read.model), options);
  let checkouts = [];
  let unknown = shape.unknown;
  try {
    checkouts = readCheckouts(options.places, options.repo);
  } catch (error) {
    const why = error instanceof Error ? error.message : String(error);
    unknown = [...unknown, { what: "checkouts", why: `not read: ${why}` }];
  }
  const flags = checkouts.reduce((n, c) => n + c.flags.length, 0);
  const storeProcesses = read.model.discovery.storeProcesses ?? [];
  const containers = listed === void 0 ? {} : { containers: await listed };
  return {
    ...shape,
    checkouts,
    storeProcesses,
    ...containers,
    flags: shape.flags + flags,
    unknown
  };
}
async function readWindow(o) {
  const { source, places } = o;
  const first = takeSample(source);
  const now = o.now();
  const locks = source.locks();
  const found2 = discover(source, first.table, places, locks);
  const work = readWork(source, first.table, found2.daemons);
  const attribution = attribute(source, first.table, ownersOf(found2.daemons, work.work));
  const held = readHeldCommands(source, places, first.table, found2.daemons, now);
  const bootTime = source.bootTime();
  await o.wait(Math.max(0, o.sampleMs - (performance.now() - first.atMs)));
  const own = measured(found2, attribution, held.held);
  const pids3 = followed(own, work.work, attribution);
  const tree = below(first.table, own);
  const read = takeSample(
    source,
    [.../* @__PURE__ */ new Set([...pids3, ...tree])],
    tree.length > 0 ? first.table : void 0
  );
  const costs = measure(source, first, read, own);
  const locksAgain = source.locks();
  const discovery = lockedAgain(source, found2, [locks, locksAgain]);
  const readable = [locks, locksAgain].filter((l) => l !== null).length;
  const daemonPids = new Set(discovery.daemons.map((d) => d.row.pid));
  const pool = readPool(source, places, daemonPids, [locks, locksAgain], read.host.cpus);
  const second = { ...read, table: only(read.table, pids3) };
  const live = discovery.daemons.filter(
    (d) => second.table.get(d.row.pid)?.startTicks === d.row.startTicks
  );
  const again = readWork(source, second.table, live);
  const model = {
    now,
    places,
    source,
    locksRead: readable === 2 ? "both" : readable === 1 ? "one" : "none",
    discovery,
    first: { sample: first, work: work.work, attribution },
    second: {
      sample: second,
      work: again.work,
      attribution: attribute(source, second.table, ownersOf(live, again.work))
    },
    pool,
    heldCommands: withPermits(held.held, source, places, [locks, locksAgain])
  };
  return {
    model,
    host: hostTotals(first.host, second.host),
    costs,
    bootTime,
    unknown: [
      ...discovery.unknown,
      ...work.unknown,
      ...held.unknown,
      ...again.unknown,
      ...blind(first.table, tree)
    ]
  };
}
function blind(table, pids3) {
  if (!pids3.some((pid) => table.get(pid)?.childTicks === null)) return [];
  const why = "a lower bound: the source reads no children's CPU on this platform (D10), so a process that ends in the window adds none";
  return [{ what: "squeal cpuPct", why }];
}
function ownersOf(daemons, work) {
  return daemons.map((d) => {
    const own = work.get(d.row.pid);
    return { pid: d.row.pid, token: own?.token ?? null, tiers: own?.tiers ?? [] };
  });
}
function measured(discovery, attribution, held) {
  return [
    .../* @__PURE__ */ new Set([
      ...discovery.daemons.map((d) => d.row.pid),
      ...attribution.processes.flatMap((p) => [p.pid, ...p.descendants]),
      // Spec 021 D17: a daemon's runner hosts, local, or the ssh that reaches a remote one.
      ...(attribution.hosts ?? []).map((h) => h.pid),
      ...held.filter((h) => h.placement !== "remote").flatMap((h) => h.pids)
    ])
  ];
}
function followed(own, work, attribution) {
  const pids3 = new Set(own);
  for (const u of attribution.unowned) pids3.add(u.pid);
  for (const w of work.values())
    for (const c of w.consumers) if (c.harness !== null) pids3.add(c.harness.pid);
  return [...pids3].sort((a, b) => a - b);
}
function only(table, pids3) {
  const kept2 = /* @__PURE__ */ new Map();
  for (const pid of pids3) {
    const row2 = table.get(pid);
    if (row2 !== void 0) kept2.set(pid, row2);
  }
  return kept2;
}

// src/cli/ps.ts
var USAGE = "usage: squeal ps [--repo] [--full] [--json] [--locks]\n";
var SOURCES = {
  linux: () => createProcSource(),
  // Built untested: nobody has run it on a Mac (the human, 2026-10-21).
  darwin: () => createDarwinSource()
};
async function psCommand(args, io, options = {}) {
  const parsed3 = parseArgs(args);
  if (typeof parsed3 === "string") {
    io.stderr(`squeal ps: ${parsed3}

${USAGE}`);
    return 2;
  }
  const platform = options.platform ?? process.platform;
  const source = (options.sourceFor ?? ((p) => SOURCES[p]?.() ?? null))(platform);
  if (source === null) {
    io.stderr(`squeal ps: ${platform} is not covered; squeal ps runs on Linux and macOS
`);
    return 3;
  }
  const cwd = io.cwd ?? process.cwd();
  const commonDir = commonDirOf(cwd);
  if (parsed3.repo && commonDir === null) {
    io.stderr(`squeal ps --repo: ${resolve5(cwd)} is not inside a git repository

${USAGE}`);
    return 2;
  }
  if (parsed3.locks) return locksCommand(parsed3, io, { platform, source, commonDir, options });
  let shape;
  try {
    shape = await takeSnapshot({
      source,
      places: placesOf(io.env ?? process.env, commonDir, options),
      flag: options.flag ?? flag2,
      full: parsed3.full,
      repo: parsed3.repo,
      sampleMs: SAMPLE_MS,
      now: io.now ?? Date.now,
      wait: options.wait ?? ((ms) => sleep2(ms)),
      ...containerLister(options)
    });
  } catch (error) {
    io.stderr(
      `squeal ps: no snapshot: ${error instanceof Error ? error.message : String(error)}
`
    );
    return 3;
  }
  io.stdout(parsed3.json ? `${JSON.stringify(shape)}
` : render(shape, { full: parsed3.full }));
  return shape.flags === 0 ? 0 : 1;
}
function parseArgs(args) {
  const known = /* @__PURE__ */ new Set(["--repo", "--full", "--json", "--locks"]);
  const unknown = args.find((a) => !known.has(a));
  if (unknown !== void 0) return `unknown option "${unknown}"`;
  if (args.includes("--locks") && args.includes("--full"))
    return "--full does not apply to --locks";
  return {
    repo: args.includes("--repo"),
    full: args.includes("--full"),
    json: args.includes("--json"),
    locks: args.includes("--locks")
  };
}
function locksCommand(parsed3, io, at) {
  if (at.platform !== "linux") {
    io.stderr(
      `squeal ps --locks: ${at.platform} has no /proc/locks; lock holders are read on Linux only
`
    );
    return 3;
  }
  const cwd = resolve5(io.cwd ?? process.cwd());
  try {
    const locks = readLocks(
      at.source,
      placesOf(io.env ?? process.env, at.commonDir, at.options),
      parsed3.repo
    );
    io.stdout(parsed3.json ? `${JSON.stringify(locks)}
` : renderLocks(locks, cwd));
    return 0;
  } catch (error) {
    io.stderr(
      `squeal ps --locks: no answer: ${error instanceof Error ? error.message : String(error)}
`
    );
    return 3;
  }
}
function commonDirOf(cwd) {
  try {
    const root = findWorktreeRoot(resolve5(cwd));
    return root === null ? null : resolveCommonDir(root);
  } catch {
    return null;
  }
}
function placesOf(env, commonDir, options) {
  const xdg = env.XDG_RUNTIME_DIR;
  return {
    uid: options.uid ?? currentUid(),
    home: env.HOME !== void 0 && env.HOME !== "" ? env.HOME : homedir5(),
    userConfig: userConfigPath(env),
    runtimeDir: xdg !== void 0 && xdg !== "" && isAbsolute12(xdg) ? xdg : null,
    tempDir: options.tempDir ?? "/tmp",
    commonDir,
    // Spec 026 D12.2 (row 026-20): names a remote runner host's machine.
    remoteMachines: machinesPath(env)
  };
}
function containerLister(options) {
  const lister = options.containers ?? (options.sourceFor === void 0 ? listManagedContainers : void 0);
  return lister === void 0 ? {} : { containers: lister };
}

// src/cli/ps-index.ts
var [command, ...rest] = process.argv.slice(2);
if (command !== "ps" || rest.includes("--help") || rest.includes("-h")) {
  await import(new URL("squeal.mjs", import.meta.url).href);
} else {
  process.stdout.on("error", (error) => {
    if (error.code !== "EPIPE") throw error;
  });
  process.exitCode = await psCommand(rest, {
    stdout: (text2) => process.stdout.write(text2),
    stderr: (text2) => process.stderr.write(text2),
    cwd: process.cwd()
  });
}
