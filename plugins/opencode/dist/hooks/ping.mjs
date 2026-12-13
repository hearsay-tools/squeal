import { createRequire as __squealCreateRequire } from "node:module";
const require = __squealCreateRequire(import.meta.url);

// src/harness/opencode/bridge.ts
import { readFileSync as readFileSync10 } from "node:fs";
import { fileURLToPath } from "node:url";

// src/core/daemon/policy.ts
import { join } from "node:path";

// src/core/fs/json.ts
function isRecord(value) {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

// src/core/keys/glob.ts
function globToRegExp(glob) {
  if (glob.startsWith("!")) throw new Error(`squeal: negated input glob is not supported: ${glob}`);
  if (glob.startsWith("/")) throw new Error(`squeal: input glob must be relative: ${glob}`);
  const source = glob.startsWith("./") ? glob.slice(2) : glob;
  return new RegExp(`^${compile(source, glob)}$`, "s");
}
function compileInputGlob(glob) {
  if (!glob.startsWith("!")) return { negated: false, pattern: globToRegExp(glob) };
  const rest = glob.slice(1);
  if (rest === "") throw new Error(`squeal: negated input glob names no path: ${glob}`);
  return { negated: true, pattern: globToRegExp(rest) };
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
var MAX_PERSISTED_NOTES = 20;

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
function worktreeMetaKey(row, worktreeId) {
  return `${WORKTREE_META_ROWS[row].prefix}${worktreeId}`;
}

// src/core/notes.ts
function notesMetaKey(worktreeId) {
  return worktreeMetaKey("notes", worktreeId);
}
function readDaemonNotes(store, worktreeId) {
  const notes = parseList(store.meta.get(notesMetaKey(worktreeId))).flatMap(toNote).slice(-MAX_PERSISTED_NOTES);
  const latest = /* @__PURE__ */ new Map();
  for (const note of notes) if (note.topic !== void 0) latest.set(note.topic, note);
  return notes.filter((note) => note.topic === void 0 || latest.get(note.topic) === note);
}
function parseList(raw) {
  if (typeof raw !== "string") return [];
  try {
    const value = JSON.parse(raw);
    return Array.isArray(value) ? value : [];
  } catch {
    return [];
  }
}
function toNote(item) {
  if (typeof item !== "object" || item === null) return [];
  const { at, revision, text } = item;
  if (typeof at !== "number" || typeof text !== "string") return [];
  if (revision !== null && typeof revision !== "number") return [];
  const { stopped: rawStopped, exitOf, topic } = item;
  const stopped = stoppedOf(rawStopped);
  return [
    {
      at,
      revision,
      text,
      ...stopped === void 0 ? {} : { stopped },
      ...typeof exitOf === "string" ? { exitOf } : {},
      ...typeof topic === "string" ? { topic } : {}
    }
  ];
}
function stoppedOf(value) {
  if (typeof value !== "object" || value === null) return void 0;
  const { what, commands: commands2 } = value;
  if (typeof what !== "string" || !Array.isArray(commands2)) return void 0;
  return commands2.every((c) => typeof c === "string") ? { what, commands: commands2 } : void 0;
}

// src/core/text.ts
function plural(count, word) {
  return `${count} ${word}${count === 1 ? "" : "s"}`;
}
function durationText(ms, round = Math.round) {
  const seconds2 = Math.max(0, round(ms / 1e3));
  if (seconds2 < 60) return `${seconds2} s`;
  const rest = seconds2 % 60;
  return `${Math.floor(seconds2 / 60)} min${rest === 0 ? "" : ` ${rest} s`}`;
}
var SAFE_WORD = /^[\w@%+=:,./-]+$/;
function shellWord(word) {
  return SAFE_WORD.test(word) ? word : `'${word.replaceAll("'", `'\\''`)}'`;
}
var EXCLUDED_GLOBS_NAMED = 3;
function excludedFilesText(globs4) {
  const quoted = globs4.slice(0, EXCLUDED_GLOBS_NAMED).map((glob) => JSON.stringify(glob));
  const rest = globs4.length - quoted.length;
  if (rest > 0)
    return `Vitest test files matching ${quoted.join(", ")} and ${plural(rest, "more glob")}`;
  const last = quoted.pop();
  return `Vitest test files matching ${quoted.length === 0 ? last : `${quoted.join(", ")} or ${last}`}`;
}

// src/core/types/runner-kinds.ts
var RUNNER_KINDS = {
  vitest: { key: "vitest", grouped: true, name: "Vitest", focuses: true },
  "node-test": { key: "nodeTest", grouped: true, name: "node:test", focuses: false },
  pytest: { key: "pytest", grouped: true, name: "pytest", focuses: true },
  jest: { key: "jest", grouped: false, name: "Jest", focuses: false }
};
var KINDS = ["vitest", "node-test", "pytest", "jest"];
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

// src/core/fs/compare.ts
function compare(a, b) {
  return a < b ? -1 : a > b ? 1 : 0;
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

// src/core/daemon/config-file.ts
import { readFileSync } from "node:fs";

// src/core/fs/errors.ts
function isMissing(error) {
  const code = error?.code;
  return code === "ENOENT" || code === "ENOTDIR" || code === "EISDIR";
}

// src/core/daemon/config-file.ts
var positiveInteger = (v) => Number.isInteger(v) && v > 0 ? null : "a positive integer";
var lastLoads = /* @__PURE__ */ new WeakMap();
function loadConfigFile(path, shape, defaults) {
  let text;
  try {
    text = readFileSync(path, "utf8");
  } catch (error) {
    if (!isMissing(error)) {
      return { value: defaults, problems: [`could not be read: ${String(error)}`], unparsed: true };
    }
    text = null;
  }
  let byPath = lastLoads.get(shape);
  const last = byPath?.get(path);
  if (last !== void 0 && last.text === text && last.defaults === defaults) {
    return last.loaded;
  }
  const loaded = text === null ? { value: defaults, problems: [] } : parse(text, shape, defaults);
  if (byPath === void 0) {
    byPath = /* @__PURE__ */ new Map();
    lastLoads.set(shape, byPath);
  }
  byPath.set(path, { text, defaults, loaded });
  return loaded;
}
function parse(text, shape, defaults) {
  let parsed2;
  try {
    parsed2 = JSON.parse(text);
  } catch (error) {
    const problem = `not valid JSON (${error.message})`;
    return { value: defaults, problems: [problem], unparsed: true };
  }
  if (!isRecord(parsed2)) {
    const got = Array.isArray(parsed2) ? "an array" : JSON.stringify(parsed2);
    return { value: defaults, problems: [`must be a JSON object, got ${got}`], unparsed: true };
  }
  const problems = [];
  const unknownKeys = [];
  const merged = merge(shape, defaults, parsed2, "", { problems, unknownKeys });
  return {
    value: merged,
    problems,
    ...unknownKeys.length === 0 ? {} : { unknownKeys }
  };
}
function merge(shape, defaults, given, prefix, found2) {
  const { problems } = found2;
  const result = { ...defaults };
  for (const [key, value] of Object.entries(given)) {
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

// src/core/daemon/policy-node-test.ts
import { isAbsolute, posix } from "node:path";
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
  return isAbsolute(v) || normal === ".." || normal.startsWith("../") ? "a path inside the worktree, relative to its root" : null;
};
var PREPARE_SHAPE = "{ command: [executable, ...arguments], timeoutSeconds?: seconds }";
var prepare = (v) => {
  if (!isRecord(v)) return PREPARE_SHAPE;
  const unknown = Object.keys(v).find((key) => key !== "command" && key !== "timeoutSeconds");
  if (unknown !== void 0) {
    return { problem: `has an unknown key "${unknown}"; it takes ${PREPARE_SHAPE}` };
  }
  const { command, timeoutSeconds } = v;
  const list = Array.isArray(command) && command.every((s) => typeof s === "string");
  if (!list || command.length === 0 || command[0] === "") {
    return {
      problem: `has a command that is not a list with an executable first: ${JSON.stringify(command)}; it takes ${PREPARE_SHAPE}`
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
function projectEntries(value, path, fields, required, withDefaults4, check) {
  if (!Array.isArray(value)) return "an array of projects";
  const kept2 = [];
  const problems = [];
  value.forEach((entry, index) => {
    const at = `${path}[${index}]`;
    const problem = entryProblem(entry, at, kept2, fields, required, check);
    if (problem === null) kept2.push(withDefaults4(entry));
    else problems.push(problem);
  });
  return { kept: kept2, problems };
}
function entryProblem(entry, at, kept2, fields, required, check) {
  if (!isRecord(entry))
    return `"${at}" must be an object, got ${JSON.stringify(entry)}; it is skipped`;
  const named2 = nonEmptyString(entry.name) === null ? entry.name : null;
  const skipped = named2 === null ? "it is skipped" : `project ${JSON.stringify(named2)} is skipped`;
  for (const key of Object.keys(entry)) {
    if (!Object.hasOwn(fields, key)) return `unknown key "${at}.${key}"; ${skipped}`;
  }
  for (const [key, field] of Object.entries(fields)) {
    const given = entry[key];
    if (given === void 0 && !required.has(key)) continue;
    const expected = field(given);
    if (expected === null) continue;
    const why = typeof expected === "object" ? expected.problem : `must be ${expected}, got ${given === void 0 ? "undefined" : JSON.stringify(given)}`;
    return `"${at}.${key}" ${why}; ${skipped}`;
  }
  const across = check?.(entry) ?? null;
  if (across !== null) return `"${at}.${across.key}" ${across.problem}; ${skipped}`;
  if (kept2.some((project) => project.name === named2)) {
    return `"${at}.name" repeats ${JSON.stringify(named2)} of an earlier project; it is skipped`;
  }
  return null;
}

// src/core/daemon/policy-checks.ts
var show = (value) => value === void 0 ? "undefined" : JSON.stringify(value);
var must = (expected, ok) => (value, path) => ok(value) ? null : `"${path}" must be ${expected}, got ${show(value)}`;
var oneOf = (values, hint = "") => must(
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
var names = must(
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
  priority: oneOf(["normal", "low"]),
  deferUnderLoad: object({ maxLoadPerCpu: aboveZero, maxDeferMs: atLeastZero })
});
var moment = oneOf(CHECK_MOMENTS);
var COMMON = {
  name,
  at: moment,
  description,
  after: names,
  quietMs: atLeastZero,
  limits
};
var JEST_RUNNER_HINT = 'Jest is supported through the top-level "jest" project list, not "checks[].runner"';
var runnerRule = oneOf(CHECK_RUNNERS);
var jestRunnerRule = oneOf(CHECK_RUNNERS, `; ${JEST_RUNNER_HINT}`);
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
  for (let changed = true; changed; ) {
    const alive = policy.checks.filter((group) => !why.has(group));
    const byName = new Map(alive.map((group) => [group.name, group]));
    const found2 = /* @__PURE__ */ new Map();
    for (const group of alive) {
      const problem = afterProblem(group, byName, defaults, policy.checks) ?? cycleOf(group, byName);
      if (problem !== null) found2.set(group, problem);
    }
    for (const [group, problem] of found2) why.set(group, problem);
    changed = found2.size > 0;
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
function afterProblem(group, byName, defaults, all) {
  for (const name2 of group.after ?? []) {
    const named2 = byName.get(name2);
    if (named2 !== void 0 && "lint" in named2) {
      return `"after" names "${name2}", a lint group; a group follows test groups only`;
    }
    const at = named2?.at ?? defaults.get(name2);
    if (at === void 0) {
      return all.some((other) => other.name === name2) ? `"after" names "${name2}", a group that is left out` : `"after" names no group "${name2}"`;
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
  const { command, version } = entry;
  if (typeof command !== "string" || !commandName(command)) return expected;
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
    const given = entry[key];
    if (given === void 0) continue;
    const expected = field(given);
    if (expected !== null) {
      const why = typeof expected === "object" ? expected.problem : `must be ${expected}`;
      return `"${key}" ${why}, got ${JSON.stringify(given)}`;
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
import { isAbsolute as isAbsolute2, posix as posix3 } from "node:path";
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
  if (python === void 0 || isAbsolute2(python)) return null;
  const path = posix3.join(entry.cwd ?? ".", python.replaceAll("\\", "/"));
  if (insideRoot(path) === null) return null;
  return {
    key: "python",
    problem: `must stay inside the worktree when relative (absolute only for an environment outside it), got ${JSON.stringify(python)}`
  };
};

// src/core/keys/observed.ts
import { createHash } from "node:crypto";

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

// src/core/store/repos/states.ts
var SELECT_STATES = `SELECT s.*, ${CHECK_COLUMNS} FROM known_states s JOIN checks c ON c.id = s.check_id`;

// src/core/store/store.ts
var STORE_PATHS = /* @__PURE__ */ Symbol("squeal.storePaths");
function storePathsOf(store) {
  return store[STORE_PATHS] ?? null;
}

// src/core/keys/observed.ts
var ABSENT_LISTING = createHash("sha1").update("\0absent").digest("hex");
var EMPTY_LISTING = createHash("sha1").update("\0empty").digest("hex");

// src/core/keys/runtime-files.ts
function normalizeRuntimePath(given) {
  const path = given.replaceAll("\\", "/").replace(/^(\.\/)+/, "");
  const parts = path.split("/");
  if (!path || path === "." || path.startsWith("/") || /^[a-z]:/i.test(path) || path.includes("\0") || /[*?{}[\]!]/.test(path) || parts.some((part) => ["..", ".git", "node_modules"].includes(part)) || path.endsWith("/"))
    throw new Error(`invalid exact runtime file: ${given}`);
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
  const loaded = loadConfigFile(join(root, POLICY_FILE), SHAPE, UNSET_EXITS);
  const last = lastPolicies.get(root);
  if (last?.loaded === loaded) return last.policy;
  const policy = settle(loaded);
  lastPolicies.set(root, { loaded, policy });
  return policy;
}
var lastPolicies = /* @__PURE__ */ new Map();
function settle(loaded) {
  const named2 = settleJestNames(loaded.value);
  const contained = settleContainers(named2.policy);
  const settled = settleChecks(contained.policy);
  return {
    policy: withExits(
      settled.problems.length === 0 ? contained.policy : { ...contained.policy, checks: settled.checks }
    ),
    problems: [...loaded.problems, ...named2.problems, ...contained.problems, ...settled.problems],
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
function readPolicy(root) {
  return loadPolicy(root).policy;
}
function isNumber2(value) {
  return typeof value === "number" && Number.isFinite(value);
}

// src/core/store/mark.ts
import { DatabaseSync } from "node:sqlite";

// src/core/store/connection.ts
import { AsyncLocalStorage } from "node:async_hooks";
var slices = new AsyncLocalStorage();
function isBusy(error) {
  const code = error?.errcode;
  return typeof code === "number" && [5, 6].includes(code & 255);
}

// src/core/store/paths.ts
import { basename, dirname, join as join2 } from "node:path";
function storePaths(commonDir) {
  const dir = join2(commonDir, "squeal");
  return {
    dir,
    database: join2(dir, "store.sqlite"),
    runsDir: join2(dir, "runs"),
    locksDir: join2(dir, "locks")
  };
}
function lockFileFor(commonDir, worktreeId) {
  return join2(storePaths(commonDir).locksDir, `${worktreeId}.sqlite`);
}

// src/core/store/open.ts
import { DatabaseSync as DatabaseSync2 } from "node:sqlite";

// src/core/store/schema.ts
var V1 = `
CREATE TABLE meta (
  key TEXT PRIMARY KEY,
  value TEXT NOT NULL
) STRICT;

CREATE TABLE worktrees (
  id TEXT PRIMARY KEY,
  root TEXT NOT NULL,
  common_dir TEXT NOT NULL,
  is_main INTEGER NOT NULL,
  registered_at INTEGER NOT NULL,
  daemon_socket TEXT,
  daemon_started_at INTEGER,
  daemon_heartbeat_at INTEGER,
  daemon_heartbeat_interval_ms INTEGER,
  daemon_version TEXT
) STRICT;

CREATE TABLE revisions (
  worktree_id TEXT NOT NULL,
  number INTEGER NOT NULL,
  created_at INTEGER NOT NULL,
  head TEXT,
  dirty INTEGER NOT NULL,
  trigger TEXT NOT NULL,
  changes TEXT NOT NULL,
  PRIMARY KEY (worktree_id, number)
) STRICT;

CREATE TABLE file_hashes (
  worktree_id TEXT NOT NULL,
  path TEXT NOT NULL,
  mtime_ms REAL NOT NULL,
  ctime_ms REAL NOT NULL,
  size INTEGER NOT NULL,
  inode INTEGER NOT NULL,
  hash TEXT NOT NULL,
  PRIMARY KEY (worktree_id, path)
) STRICT, WITHOUT ROWID;

CREATE TABLE test_files (
  project TEXT NOT NULL,
  path TEXT NOT NULL,
  closure_paths TEXT NOT NULL,
  complete INTEGER NOT NULL,
  method TEXT NOT NULL,
  updated_at INTEGER NOT NULL,
  updated_by TEXT NOT NULL,
  PRIMARY KEY (project, path)
) STRICT;

CREATE TABLE test_file_keys (
  worktree_id TEXT NOT NULL,
  project TEXT NOT NULL,
  path TEXT NOT NULL,
  key TEXT,
  revision INTEGER NOT NULL,
  pending TEXT,
  PRIMARY KEY (worktree_id, project, path)
) STRICT;
CREATE INDEX test_file_keys_by_key ON test_file_keys (key);

CREATE TABLE checks (
  id INTEGER PRIMARY KEY,
  kind TEXT NOT NULL,
  project TEXT NOT NULL,
  test_path TEXT NOT NULL,
  full_name TEXT NOT NULL,
  location_path TEXT,
  location_line INTEGER,
  location_column INTEGER,
  templated INTEGER NOT NULL,
  first_seen_at INTEGER NOT NULL,
  UNIQUE (project, test_path, kind, full_name)
) STRICT;

CREATE TABLE failure_texts (
  id TEXT PRIMARY KEY,
  summary TEXT,
  errors TEXT NOT NULL
) STRICT;

CREATE TABLE results (
  check_id INTEGER NOT NULL,
  key TEXT NOT NULL,
  outcome TEXT NOT NULL,
  duration_ms REAL NOT NULL,
  location_path TEXT,
  location_line INTEGER,
  location_column INTEGER,
  fingerprint TEXT,
  failure_id TEXT,
  worktree_id TEXT NOT NULL,
  revision INTEGER NOT NULL,
  commit_sha TEXT,
  dirty INTEGER NOT NULL,
  run_id TEXT NOT NULL,
  recorded_at INTEGER NOT NULL,
  last_used_at INTEGER NOT NULL,
  PRIMARY KEY (check_id, key)
) STRICT;
CREATE INDEX results_by_key ON results (key);
CREATE INDEX results_by_check_time ON results (check_id, recorded_at);
CREATE INDEX results_by_time ON results (recorded_at);
CREATE INDEX results_by_last_use ON results (last_used_at);
CREATE INDEX results_by_worktree ON results (worktree_id, check_id, recorded_at);
CREATE INDEX results_by_run ON results (run_id);
CREATE INDEX results_by_failure ON results (failure_id);

CREATE TABLE checkpoints (
  id TEXT PRIMARY KEY,
  worktree_id TEXT NOT NULL,
  revision INTEGER NOT NULL,
  kind TEXT NOT NULL,
  test_files TEXT NOT NULL,
  started_at INTEGER NOT NULL,
  completed_at INTEGER,
  end_state TEXT
) STRICT;
CREATE INDEX checkpoints_by_worktree ON checkpoints (worktree_id, end_state, completed_at);

CREATE TABLE runs (
  id TEXT PRIMARY KEY,
  worktree_id TEXT NOT NULL,
  revision INTEGER NOT NULL,
  test_files TEXT NOT NULL,
  checkpoint_id TEXT,
  log_dir TEXT NOT NULL,
  started_at INTEGER NOT NULL,
  ended_at INTEGER,
  end_state TEXT
) STRICT;
CREATE INDEX runs_by_checkpoint ON runs (checkpoint_id);

CREATE TABLE known_states (
  worktree_id TEXT NOT NULL,
  check_id INTEGER NOT NULL,
  outcome TEXT NOT NULL,
  validity TEXT NOT NULL,
  pending_phase TEXT,
  observed_at INTEGER,
  commit_sha TEXT,
  origin_kind TEXT,
  origin_worktree TEXT,
  origin_commit TEXT,
  duration_ms REAL,
  location_path TEXT,
  location_line INTEGER,
  location_column INTEGER,
  summary TEXT,
  fingerprint TEXT,
  PRIMARY KEY (worktree_id, check_id)
) STRICT;

CREATE TABLE transitions (
  id INTEGER PRIMARY KEY,
  worktree_id TEXT NOT NULL,
  check_id INTEGER NOT NULL,
  kind TEXT NOT NULL,
  from_outcome TEXT,
  to_outcome TEXT NOT NULL,
  from_fingerprint TEXT,
  to_fingerprint TEXT,
  revision INTEGER NOT NULL,
  at INTEGER NOT NULL
) STRICT;
CREATE INDEX transitions_by_check ON transitions (worktree_id, check_id, id);

CREATE TABLE consumers (
  worktree_id TEXT NOT NULL,
  session_id TEXT NOT NULL,
  agent_id TEXT NOT NULL,
  registered_at INTEGER NOT NULL,
  last_seen_at INTEGER NOT NULL,
  last_delivered_at INTEGER,
  PRIMARY KEY (worktree_id, session_id, agent_id)
) STRICT;

CREATE TABLE consumer_views (
  worktree_id TEXT NOT NULL,
  session_id TEXT NOT NULL,
  agent_id TEXT NOT NULL,
  check_id INTEGER NOT NULL,
  outcome TEXT NOT NULL,
  fingerprint TEXT,
  told_at INTEGER NOT NULL,
  PRIMARY KEY (worktree_id, session_id, agent_id, check_id)
) STRICT;
`;
var MIGRATIONS = [(db) => db.exec(V1)];
var SCHEMA_VERSION = MIGRATIONS.length;

// src/core/store/open.ts
var JOURNAL_SIZE_LIMIT_BYTES = 64 * 1024 * 1024;

// src/core/code/store/open.ts
import { DatabaseSync as DatabaseSync3 } from "node:sqlite";

// src/core/code/store/schema.ts
var V12 = `
CREATE TABLE meta (
  key TEXT PRIMARY KEY,
  value TEXT NOT NULL
) STRICT;

CREATE TABLE counts (
  blob TEXT NOT NULL,
  language TEXT NOT NULL,
  counter_version INTEGER NOT NULL,
  functions TEXT NOT NULL,
  errors TEXT NOT NULL,
  counted_at INTEGER NOT NULL,
  PRIMARY KEY (blob, language, counter_version)
) STRICT, WITHOUT ROWID;

CREATE TABLE files (
  worktree_id TEXT NOT NULL,
  path TEXT NOT NULL,
  blob TEXT NOT NULL,
  language TEXT NOT NULL,
  counter_version INTEGER NOT NULL,
  size INTEGER NOT NULL,
  revision INTEGER NOT NULL,
  too_big INTEGER NOT NULL DEFAULT 0,
  PRIMARY KEY (worktree_id, path)
) STRICT, WITHOUT ROWID;
CREATE INDEX files_by_count ON files (blob, language, counter_version);

CREATE TABLE checks (
  id INTEGER PRIMARY KEY,
  path TEXT NOT NULL,
  qualified_name TEXT NOT NULL,
  occurrence INTEGER NOT NULL,
  UNIQUE (path, qualified_name, occurrence)
) STRICT;

CREATE TABLE states (
  worktree_id TEXT NOT NULL,
  check_id INTEGER NOT NULL,
  measure TEXT NOT NULL,
  outcome TEXT NOT NULL,
  value REAL,
  threshold REAL,
  counted_at INTEGER NOT NULL,
  blob TEXT NOT NULL,
  changed_at INTEGER NOT NULL,
  edited_revision INTEGER,
  edited_at INTEGER,
  PRIMARY KEY (worktree_id, check_id, measure)
) STRICT, WITHOUT ROWID;

CREATE TABLE transitions (
  id INTEGER PRIMARY KEY,
  worktree_id TEXT NOT NULL,
  check_id INTEGER NOT NULL,
  measure TEXT NOT NULL,
  kind TEXT NOT NULL,
  from_outcome TEXT,
  to_outcome TEXT,
  from_value REAL,
  to_value REAL,
  threshold REAL,
  revision INTEGER NOT NULL,
  at INTEGER NOT NULL
) STRICT;
CREATE INDEX transitions_by_check ON transitions (worktree_id, check_id, id);

CREATE TABLE views (
  worktree_id TEXT NOT NULL,
  session_id TEXT NOT NULL,
  agent_id TEXT NOT NULL,
  check_id INTEGER NOT NULL,
  measure TEXT NOT NULL,
  outcome TEXT NOT NULL,
  threshold REAL,
  told TEXT NOT NULL,
  told_at INTEGER NOT NULL,
  PRIMARY KEY (worktree_id, session_id, agent_id, check_id, measure)
) STRICT, WITHOUT ROWID;

CREATE TABLE coverage (
  result_key TEXT NOT NULL,
  provider_version INTEGER NOT NULL,
  record BLOB NOT NULL,
  recorded_at INTEGER NOT NULL,
  PRIMARY KEY (result_key, provider_version)
) STRICT, WITHOUT ROWID;
`;
var CODE_MIGRATIONS = [(db) => db.exec(V12)];
var CODE_SCHEMA_VERSION = CODE_MIGRATIONS.length;

// src/core/code/coverage/parts.ts
import { constants as constants2, deflateRawSync, inflateRawSync } from "node:zlib";
var SYNC = { finishFlush: constants2.Z_SYNC_FLUSH };
var MANIFEST_HEAD = stored('{"v":1,"sources":[],"parts":');
var RECORD_HEAD = stored('{"v":1,"sources":[');
var COMMA = stored(",");
function stored(text, last = false) {
  const body = Buffer.from(text, "utf8");
  const blocks = [];
  for (let at = 0; at === 0 || at < body.length; at += 65535) {
    const chunk = body.subarray(at, at + 65535);
    const head = Buffer.alloc(5);
    head[0] = last && at + 65535 >= body.length ? 1 : 0;
    head.writeUInt16LE(chunk.length, 1);
    head.writeUInt16LE(~chunk.length & 65535, 3);
    blocks.push(head, chunk);
  }
  return Buffer.concat(blocks);
}

// src/core/code/store/parts.ts
var PART_REFRESH_MS = 60 * 6e4;

// src/core/code/coverage/sourcemap.ts
var BASE64 = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
var DIGIT = new Int8Array(128).fill(-1);
for (let i = 0; i < BASE64.length; i++) DIGIT[BASE64.charCodeAt(i)] = i;

// src/core/code/store/prune.ts
var DAY_MS2 = 24 * 60 * 60 * 1e3;

// src/core/code/store/states.ts
var CHECK_WHERE = "path = ? AND qualified_name = ? AND occurrence = ?";
var CHECK_ID = `(SELECT id FROM checks WHERE ${CHECK_WHERE})`;

// src/runners/jest/describe.ts
import { readFileSync as readFileSync2, realpathSync, statSync } from "node:fs";
import { dirname as dirname2, join as join4, resolve } from "node:path";

// src/core/fs/paths.ts
import { isAbsolute as isAbsolute3, join as join3, relative, sep } from "node:path";
function toRelative(root, abs) {
  const rel = relative(root, abs);
  if (rel === "" || rel === ".." || rel.startsWith(`..${sep}`) || isAbsolute3(rel)) return null;
  return sep === "/" ? rel : rel.split(sep).join("/");
}
function toAbsolute(root, rel) {
  return join3(root, ...rel.split("/"));
}

// src/runners/jest/describe.ts
var OUTPUT_FLAGS = /* @__PURE__ */ new Set([
  "--verbose",
  "--silent",
  "--no-color",
  "--colors",
  "--ci",
  "--runInBand"
]);
var JEST = {
  runner: "jest",
  name: "Jest",
  unconfigured: {},
  projects: (policy) => policy.jest,
  coverage: ({ projects }) => ({ jest: projects }),
  excluded: () => null,
  context: (policy, root, cwd) => ({ jest: jestHere(root, cwd, policy.jest) }),
  command: (words, context, split) => jestCommand(words, context.jest ?? [], split),
  resolves: () => true,
  files: (command, listing) => command.runner === "jest" ? jestFiles(command, listing) : null,
  // The daemon reads `jest[].slow` from the policy itself, as `pytest[].slow` (004 D1).
  slowProjects: () => []
};
function jestHere(root, cwd, projects) {
  return projects.flatMap((project) => {
    if (project.project !== void 0) return [];
    const config = toAbsolute(root, project.config);
    const dir = project.cwd === void 0 ? dirname2(config) : toAbsolute(root, project.cwd);
    if (realPath(dir) !== cwd || realPath(dirname2(config)) !== cwd) return [];
    if (!discovers(dir, config)) return [];
    return [{ project, dir, scripts: scriptsIn(dir) }];
  });
}
var CONFIG_NAMES = [
  "jest.config.js",
  "jest.config.ts",
  "jest.config.mjs",
  "jest.config.cjs",
  "jest.config.mts",
  "jest.config.cts",
  "jest.config.json"
];
function discovers(dir, config) {
  const candidates = CONFIG_NAMES.map((name2) => join4(dir, name2)).filter(isFile);
  const manifest = join4(dir, "package.json");
  if (isFile(manifest)) {
    let parsed2;
    try {
      parsed2 = JSON.parse(readFileSync2(manifest, "utf8"));
    } catch {
      return false;
    }
    if (isRecord(parsed2) && Object.hasOwn(parsed2, "jest")) candidates.push(manifest);
  }
  if (candidates.length !== 1) return false;
  const found2 = realPath(candidates[0]);
  return found2 !== null && found2 === realPath(config);
}
function jestCommand(words, here, split) {
  if (here.length !== 1) return null;
  const at = here[0];
  if (Object.keys(at.project.env).length > 0) return null;
  const [first, second] = words;
  if ((first === "npm" || first === "pnpm") && second === "test" && words.length === 2) {
    const { scripts } = at;
    if (!Object.hasOwn(scripts, "test")) return null;
    if (Object.hasOwn(scripts, "pretest") || Object.hasOwn(scripts, "posttest")) return null;
    const script = split(scripts.test);
    const command = script === null ? null : direct(script, at);
    return command?.paths === null ? command : null;
  }
  return direct(words, at);
}
function direct(words, at) {
  const start = invocation(words, at.dir);
  if (start === null) return null;
  const rest = words.slice(start);
  const { args } = at.project;
  if (!args.every((arg, i) => rest[i] === arg)) return null;
  const paths = [];
  for (const word of rest.slice(args.length)) {
    if (OUTPUT_FLAGS.has(word)) continue;
    if (word.startsWith("-") || word === "") return null;
    paths.push(word);
  }
  const { include, exclude } = at.project;
  if (paths.length > 0 && include.length + exclude.length > 0) return null;
  return {
    runner: "jest",
    project: at.project.name,
    dir: at.dir,
    paths: paths.length === 0 ? null : paths
  };
}
function invocation(words, dir) {
  const [first, second, third] = words;
  if (first === "jest") return 1;
  if (first?.includes("/") === true && resolve(dir, first) === join4(dir, "node_modules/.bin/jest"))
    return 1;
  if (first === "npx" && second === "jest") return 2;
  if (first === "pnpm" && second === "exec" && third === "jest") return 3;
  return null;
}
function jestFiles(command, listing) {
  if (command.paths === null) return null;
  const own = listing.files.filter((ref2) => ref2.project === command.project);
  const named2 = new Set(command.paths.map((path) => listing.pathOf(resolve(command.dir, path))));
  if (![...named2].every((rel) => own.some((ref2) => ref2.path === rel))) return null;
  let patterns;
  try {
    patterns = command.paths.map((path) => new RegExp(path, "i"));
  } catch {
    return null;
  }
  const selected2 = own.filter((ref2) => {
    const path = join4(listing.root, ref2.path);
    return patterns.some((pattern) => pattern.test(path));
  });
  if (!selected2.every((ref2) => named2.has(ref2.path))) return null;
  return own.filter((ref2) => named2.has(ref2.path));
}
function realPath(path) {
  try {
    return realpathSync(resolve(path));
  } catch {
    return null;
  }
}
function isFile(path) {
  try {
    return statSync(path).isFile();
  } catch {
    return false;
  }
}
function scriptsIn(dir) {
  try {
    const manifest = JSON.parse(readFileSync2(join4(dir, "package.json"), "utf8"));
    if (!isRecord(manifest) || !isRecord(manifest.scripts)) return {};
    return Object.fromEntries(
      Object.entries(manifest.scripts).filter(
        (entry) => typeof entry[1] === "string"
      )
    );
  } catch {
    return {};
  }
}

// src/runners/node-test/describe.ts
var UNCONFIGURED = { nodeTest: [] };
var NODE_TEST = {
  runner: "node-test",
  name: "node:test",
  unconfigured: UNCONFIGURED,
  projects: (policy) => policy.nodeTest,
  coverage: ({ projects }) => ({ nodeTest: projects }),
  excluded: () => null,
  context: (policy, _root, _cwd) => ({ nodeTest: policy.nodeTest }),
  command: (words, context) => context.atRoot === false ? null : nodeTestCommand(words, context.nodeTest),
  resolves: () => true,
  files: (command, listing) => command.runner === "node-test" ? nodeTestFiles(command, listing) : null,
  slowProjects: (policy) => policy.nodeTest
};
function nodeTestCommand(words, projects) {
  const at = words.indexOf("--test");
  if (at === -1) return null;
  const argv = words.slice(1, at);
  const args = words.slice(at + 1);
  if (args.length === 0) return null;
  const project = projects.find(
    (p) => (p.node ?? "node") === words[0] && (p.cwd === void 0 || p.cwd === "." || p.cwd === "") && Object.keys(p.env).length === 0 && same(p.argv, argv)
  );
  if (project === void 0) return null;
  if (same(project.include, args))
    return { runner: "node-test", project: project.name, files: null };
  if (args.some((arg) => arg.startsWith("-") || /[*?[\]{}]/.test(arg))) return null;
  return { runner: "node-test", project: project.name, files: args };
}
function same(a, b) {
  return a.length === b.length && a.every((word, i) => word === b[i]);
}
function nodeTestFiles(command, listing) {
  const own = listing.files.filter((ref2) => ref2.project === command.project);
  if (command.files === null) return own.length === 0 ? null : own;
  const byPath = new Map(own.map((ref2) => [ref2.path, ref2]));
  const files = command.files.map((file) => byPath.get(listing.pathOf(file) ?? ""));
  return files.every((ref2) => ref2 !== void 0) ? [...new Set(files)] : null;
}

// src/runners/pytest/describe.ts
import { realpathSync as realpathSync2 } from "node:fs";
import { join as join6, resolve as resolve3 } from "node:path";

// src/runners/pytest/environment/discover.ts
import { existsSync, readdirSync, readFileSync as readFileSync3, statSync as statSync2 } from "node:fs";
import { basename as basename2, dirname as dirname3, isAbsolute as isAbsolute4, join as join5, relative as relative2, resolve as resolve2 } from "node:path";
function projectDir(root, project) {
  return project.cwd === void 0 ? root : toAbsolute(root, project.cwd);
}
function discoverEnvironment(root, project) {
  const cwd = projectDir(root, project);
  if (project.python !== void 0) {
    const declared = resolve2(cwd, project.python);
    if (isDirectory(declared)) return found("declared", declared, join5(declared, "bin", "python"));
    if (existsSync(declared)) return found("declared", dirname3(dirname3(declared)), declared);
    const target = basename2(declared).startsWith("python") ? dirname3(dirname3(declared)) : declared;
    return none(root, cwd, [declared], target);
  }
  const venv = join5(cwd, ".venv");
  if (existsSync(join5(venv, "pyvenv.cfg"))) return found("venv", venv, join5(venv, "bin", "python"));
  const pdm = pdmPython(root, cwd);
  if (pdm !== null) return found("pdm-python", dirname3(dirname3(pdm)), pdm);
  return none(root, cwd, [venv, join5(cwd, ".pdm-python")], venv);
}
function found(source, env, python) {
  return { kind: "found", source, env, python };
}
function pdmPython(root, cwd) {
  let text;
  try {
    text = readFileSync3(join5(cwd, ".pdm-python"), "utf8").trim();
  } catch (error) {
    if (isMissing(error)) return null;
    throw error;
  }
  if (!isAbsolute4(text) || toRelative(root, text) === null || !existsSync(text)) return null;
  return text;
}
var LOCKFILES = [
  ["uv.lock", "uv sync"],
  ["poetry.lock", "poetry install"],
  ["pdm.lock", "pdm install"]
];
var REQUIREMENTS = /^(?:[\w.-]+[-_])?requirements(?:[-_.][\w.-]+)?\.txt$/;
function none(root, cwd, looked, target) {
  const venv = relative2(cwd, target) || ".";
  const dirs = [];
  for (let dir = cwd; ; dir = dirname3(dir)) {
    dirs.push(dir);
    if (toRelative(root, dir) === null) break;
  }
  for (const dir of dirs) {
    const hit = LOCKFILES.find(([file]) => existsSync(join5(dir, file)));
    if (hit !== void 0)
      return { kind: "none", looked, command: hit[1], from: join5(dir, hit[0]) };
  }
  for (const dir of dirs) {
    const files = requirementsIn(dir).map((file) => join5(dir, file));
    if (files.length === 0) continue;
    const install = files.map((file) => `-r ${relative2(cwd, file)}`).join(" ");
    const command = `python -m venv ${venv} && ${venv}/bin/pip install ${install}`;
    return { kind: "none", looked, command, from: files[0] };
  }
  return { kind: "none", looked, command: `python -m venv ${venv}`, from: null };
}
function requirementsIn(dir) {
  let names2;
  try {
    names2 = readdirSync(dir);
  } catch (error) {
    if (isMissing(error)) return [];
    throw error;
  }
  return names2.filter((name2) => REQUIREMENTS.test(name2)).sort();
}
function isDirectory(path) {
  try {
    return statSync2(path).isDirectory();
  } catch (error) {
    if (isMissing(error)) return false;
    throw error;
  }
}

// src/runners/pytest/describe.ts
var OUTPUT_FLAG = /^(-[qvs]+|-r[fEsxXpPaAwN]+|--tb=(auto|long|short|line|native|no))$/;
var PYTEST = {
  runner: "pytest",
  name: "pytest",
  unconfigured: {},
  projects: (policy) => policy.pytest,
  coverage: ({ projects }) => ({ pytest: projects }),
  excluded: () => null,
  context: (policy, root, cwd) => ({ pytest: pytestHere(root, cwd, policy.pytest) }),
  command: (words, context) => pytestCommand(words, context.pytest ?? []),
  resolves: () => true,
  files: (command, listing) => command.runner === "pytest" ? pytestFiles(command, listing) : null,
  // `slowFiles` and `slowGlobs` read `pytest[].slow` from the policy itself (004 D1, 007 D1; row 019-10).
  slowProjects: () => []
};
function pytestHere(root, cwd, projects) {
  return projects.flatMap((project) => {
    const dir = projectDir(root, project);
    if (realPath2(dir) !== cwd) return [];
    let env = null;
    try {
      const found2 = discoverEnvironment(root, project);
      if (found2.kind === "found") env = found2.env;
    } catch {
    }
    return [{ project, dir, env }];
  });
}
function realPath2(path) {
  try {
    return realpathSync2(resolve3(path));
  } catch {
    return null;
  }
}
function pytestCommand(words, here) {
  if (here.length !== 1) return null;
  const { project, dir, env } = here[0];
  if (Object.keys(project.env).length > 0) return null;
  const start = invocation2(words, dir, env);
  if (start === null) return null;
  const rest = words.slice(start);
  const { args } = project;
  if (!args.every((arg, i) => rest[i] === arg)) return null;
  const paths = [];
  for (const word of rest.slice(args.length)) {
    if (OUTPUT_FLAG.test(word)) continue;
    const path = word.split("::")[0];
    if (word.startsWith("-") || path === "") return null;
    paths.push(resolve3(dir, path));
  }
  return { runner: "pytest", project: project.name, paths: paths.length === 0 ? null : paths };
}
function invocation2(words, dir, env) {
  const [first, second, third] = words;
  const inEnv = (name2) => env !== null && first?.includes("/") === true && resolve3(dir, first) === join6(env, "bin", name2);
  if (first === "pytest" || inEnv("pytest")) return 1;
  if (first === "uv" && second === "run" && third === "pytest") return 3;
  if ((first === "python" || inEnv("python")) && second === "-m" && third === "pytest") return 3;
  return null;
}
function pytestFiles(command, listing) {
  if (command.paths === null) return null;
  const own = listing.files.filter((ref2) => ref2.project === command.project);
  const named2 = new Set(command.paths.map((path) => listing.pathOf(path)));
  if (![...named2].every((rel) => own.some((ref2) => ref2.path === rel))) return null;
  return own.filter((ref2) => named2.has(ref2.path));
}

// src/runners/vitest/describe.ts
import { readFileSync as readFileSync5 } from "node:fs";
import { isAbsolute as isAbsolute5, join as join8, relative as relative3, resolve as resolve4 } from "node:path";

// src/core/daemon/runner.ts
import { readdirSync as readdirSync2, readFileSync as readFileSync4 } from "node:fs";
import { join as join7, posix as posix4 } from "node:path";

// src/core/types/runner-traits.ts
function declareTraits(stated2 = {}) {
  const { omittedTestFiles, slowWidth, tierWidth, tierPart, besideBacklog, backlogSlot: backlogSlot2 } = stated2;
  const { focuses, lane, backgroundRunsRemotely, remoteGrant } = stated2;
  return {
    omittedTestFiles: () => omittedTestFiles?.() ?? 0,
    slowWidth: (testFiles) => Math.max(1, slowWidth?.(testFiles) ?? testFiles.length),
    tierWidth: (testFile, grant) => Math.max(1, tierWidth?.(testFile, grant) ?? grant),
    tierPart: (testFile) => tierPart?.(testFile) ?? "",
    besideBacklog: (testFile) => besideBacklog?.(testFile) ?? false,
    backlogSlot: (testFile) => {
      const files = backlogSlot2?.(testFile) ?? null;
      return files === null ? null : Math.max(1, Math.floor(files));
    },
    focuses: (testFile) => focuses?.(testFile) ?? false,
    lane: (testFile) => lane?.(testFile) ?? "",
    backgroundRunsRemotely: (testFile) => backgroundRunsRemotely?.(testFile) ?? false,
    promotedRunsRemotely: (testFile) => stated2.promotedRunsRemotely?.(testFile) ?? false,
    remoteGrant: (testFile) => {
      const grant = remoteGrant?.(testFile) ?? null;
      return grant === null || !(grant >= 1) ? null : Math.floor(grant);
    }
  };
}
var NO_TRAITS = declareTraits();

// src/core/daemon/runner.ts
var VITEST_CONFIG = /^(vitest\.(config|workspace|projects)|vite\.config)\.[cm]?[jt]s$/;
function vitestDetected(root) {
  let names2;
  try {
    names2 = readdirSync2(root);
  } catch {
    return false;
  }
  if (names2.some((name2) => VITEST_CONFIG.test(name2))) return true;
  return listsVitest(readManifest2(join7(root, "package.json")));
}
function listsVitest(manifest) {
  if (!isRecord(manifest)) return false;
  return ["dependencies", "devDependencies"].some((field) => {
    const deps = manifest[field];
    return isRecord(deps) && Object.hasOwn(deps, "vitest");
  });
}
function readManifest2(path) {
  try {
    return JSON.parse(readFileSync4(path, "utf8"));
  } catch {
    return null;
  }
}

// src/runners/vitest/describe.ts
var UNCONFIGURED2 = { vitest: true };
var REPORTER = "--reporter";
var SILENT_VALUES = /* @__PURE__ */ new Set(["true", "false", "yes", "no", "passed-only"]);
var VITEST = {
  runner: "vitest",
  name: "Vitest",
  unconfigured: UNCONFIGURED2,
  projects: () => [],
  coverage({ policy, root, configured }) {
    const vitest = !configured || vitestDetected(root);
    return {
      vitest,
      vitestExcludedFiles: vitest ? policy.vitest.exclude : []
    };
  },
  // Spec 004 D8 as amended 2026-10-18 (task 004-81): the `vitest.exclude` globs, named.
  excluded(coverage) {
    const globs4 = coverage.vitestExcludedFiles ?? [];
    return globs4.length === 0 ? null : excludedFilesText(globs4);
  },
  context: (_policy, root, cwd) => ({
    scripts: cwd === root ? rootScripts(root) : {}
  }),
  command: (words, context, split) => context.atRoot === false ? null : vitestCommand(words) ?? npmCommand(words, context, split),
  // 004 D7: a file `vitest.exclude` drops is one a bare Vitest command still runs; read live, so
  // an exclusion added since the last listing counts too (review 004 wave-12 B2).
  resolves: (live) => live.vitest.exclude.length === 0,
  files: (command, listing) => command.runner === "vitest" ? vitestFiles(command, listing) : null,
  slowProjects: () => []
};
function vitestCommand(words) {
  const start = words[0] === "npx" ? 1 : 0;
  if (words[start] !== "vitest" || words[start + 1] !== "run") return null;
  const filters = [];
  const rest = words.slice(start + 2);
  for (let i = 0; i < rest.length; i++) {
    const word = rest[i];
    if (word === "--silent") {
      const next = rest[i + 1];
      if (next !== void 0 && !next.startsWith("-")) {
        if (!SILENT_VALUES.has(next)) return null;
        i++;
      }
    } else if (word.startsWith("--silent=")) {
      if (!SILENT_VALUES.has(word.slice("--silent=".length))) return null;
    } else if (word === REPORTER) {
      const next = rest[i + 1];
      if (next === void 0 || next.startsWith("-")) return null;
      i++;
    } else if (word.startsWith(`${REPORTER}=`)) {
      if (word === `${REPORTER}=`) return null;
    } else if (word.startsWith("-") || word === "" || /:\d+(-\d+)?$/.test(word)) {
      return null;
    } else {
      filters.push(word);
    }
  }
  return { runner: "vitest", filters };
}
function npmCommand(words, { scripts }, split) {
  if (words[0] !== "npm") return null;
  const name2 = words.length === 2 && words[1] === "test" ? "test" : words.length === 3 && words[1] === "run" ? words[2] : void 0;
  if (name2 === void 0) return null;
  if (!Object.hasOwn(scripts, name2)) return null;
  if (Object.hasOwn(scripts, `pre${name2}`) || Object.hasOwn(scripts, `post${name2}`)) return null;
  const script = split(scripts[name2]);
  return script === null ? null : vitestCommand(script);
}
function vitestFiles(command, listing) {
  const { root, configured } = listing;
  if (listing.omitted !== 0) return null;
  const vitest = listing.files.filter((ref2) => !configured.has(ref2.project));
  if (new Set(vitest.map((ref2) => ref2.project)).size !== 1) return null;
  if (command.filters.length === 0) return vitest;
  const selected2 = /* @__PURE__ */ new Set();
  for (const filter of command.filters) {
    const hits = vitest.filter((ref2) => matchesFilter(join8(root, ref2.path), filter, root));
    if (hits.length === 0) return null;
    for (const ref2 of hits) selected2.add(ref2);
  }
  return vitest.filter((ref2) => selected2.has(ref2));
}
function matchesFilter(file, filter, root) {
  if (isAbsolute5(filter) && file.startsWith(filter)) return true;
  const testFile = relative3(root, file).toLocaleLowerCase();
  const rel = relative3(root, resolve4(root, filter));
  const relativePath = filter.endsWith("/") ? join8(rel, "/") : rel;
  return testFile.includes(filter.toLocaleLowerCase()) || testFile.includes(relativePath.toLocaleLowerCase());
}
function rootScripts(root) {
  try {
    const manifest = JSON.parse(readFileSync5(join8(root, "package.json"), "utf8"));
    if (!isRecord(manifest) || !isRecord(manifest.scripts)) return {};
    return Object.fromEntries(
      Object.entries(manifest.scripts).filter(([, text]) => typeof text === "string")
    );
  } catch {
    return {};
  }
}

// src/runners/descriptions.ts
var UNCONFIGURED3 = {
  ...VITEST.unconfigured,
  ...NODE_TEST.unconfigured,
  ...PYTEST.unconfigured,
  ...JEST.unconfigured
};

// src/core/slow/slot-files.ts
var SLOT_WAITER_FRESH_MS = 3e4;

// src/core/status/open.ts
import { DatabaseSync as DatabaseSync4 } from "node:sqlite";
var SLEEP = new Int32Array(new SharedArrayBuffer(4));

// src/core/lint/store/open.ts
import { DatabaseSync as DatabaseSync5 } from "node:sqlite";

// src/core/lint/store/schema.ts
var V13 = `
CREATE TABLE meta (
  key TEXT PRIMARY KEY,
  value TEXT NOT NULL
) STRICT;

CREATE TABLE checks (
  id INTEGER PRIMARY KEY,
  path TEXT NOT NULL,
  tool TEXT NOT NULL,
  UNIQUE (path, tool)
) STRICT;

CREATE TABLE results (
  check_id INTEGER NOT NULL,
  key TEXT NOT NULL,
  outcome TEXT NOT NULL,
  findings TEXT NOT NULL,
  fingerprint TEXT,
  tool_version TEXT NOT NULL,
  linted_at INTEGER NOT NULL,
  used_at INTEGER NOT NULL,
  PRIMARY KEY (check_id, key)
) STRICT, WITHOUT ROWID;

CREATE TABLE states (
  worktree_id TEXT NOT NULL,
  check_id INTEGER NOT NULL,
  outcome TEXT NOT NULL,
  judged_key TEXT,
  judged_outcome TEXT,
  judged_fingerprint TEXT,
  judged_blob TEXT,
  judged_revision INTEGER,
  stale INTEGER NOT NULL DEFAULT 0,
  reason TEXT,
  changed_at INTEGER NOT NULL,
  PRIMARY KEY (worktree_id, check_id)
) STRICT, WITHOUT ROWID;

CREATE TABLE transitions (
  id INTEGER PRIMARY KEY,
  worktree_id TEXT NOT NULL,
  check_id INTEGER NOT NULL,
  kind TEXT NOT NULL,
  added TEXT NOT NULL,
  removed TEXT NOT NULL,
  revision INTEGER NOT NULL,
  at INTEGER NOT NULL
) STRICT;
CREATE INDEX transitions_by_check ON transitions (worktree_id, check_id, id);

CREATE TABLE views (
  worktree_id TEXT NOT NULL,
  session_id TEXT NOT NULL,
  agent_id TEXT NOT NULL,
  check_id INTEGER NOT NULL,
  outcome TEXT NOT NULL,
  fingerprint TEXT,
  told TEXT NOT NULL,
  told_at INTEGER NOT NULL,
  PRIMARY KEY (worktree_id, session_id, agent_id, check_id)
) STRICT, WITHOUT ROWID;
`;
var LINT_MIGRATIONS = [(db) => db.exec(V13)];
var LINT_SCHEMA_VERSION = LINT_MIGRATIONS.length;

// src/core/lint/store/prune.ts
var DAY_MS3 = 24 * 60 * 60 * 1e3;
var AFTER_PREFIX = "substr(key, instr(key, ':') + 1)";
var LINT_META_OF_DEAD = `key LIKE 'lint-%:%' AND substr(${AFTER_PREFIX} || ':', 1,
    instr(${AFTER_PREFIX} || ':', ':') - 1) NOT IN (SELECT value FROM json_each(?))`;
var OXLINT_CACHE_OF_DEAD = `key LIKE 'oxlint.cache:%' AND ${AFTER_PREFIX} NOT IN (SELECT value FROM json_each(?))`;

// src/core/presence/once.ts
function once(read2) {
  let value = null;
  return () => {
    value ??= { v: read2() };
    return value.v;
  };
}

// src/core/runner-host/remote/summary.ts
var NEXT_CHECK_TEXT = "disk measured again at the first run or wait from";
var FORCE_PATTERN = "or at once after squeal (?:pools|remote) sleep";
var NEXT_CHECK = new RegExp(`; ${NEXT_CHECK_TEXT} (\\S+?)(, ${FORCE_PATTERN})?(?:;|$)`);

// src/core/status/remote-status.ts
var DORMANT_REASON = "dormant (starts on first code edit or squeal run)";
var DORMANT_UNLISTED = `tests not listed: remote ${DORMANT_REASON}`;

// src/core/types/watcher.ts
var WATCHER_TIMINGS = {
  quietMs: 100,
  maxBatchMs: 500,
  reconcileIntervalMs: 3e4
};

// src/core/status/feed-late.ts
var FEED_LATE_MS = 2 * WATCHER_TIMINGS.reconcileIntervalMs;

// src/core/types/store-records.ts
var CONSUMER_EXPIRY_MS = 12 * 60 * 60 * 1e3;
var HOOK_TIMEOUT_MS = 2e3;
var LEAVING_GRACE_MS = 5 * HOOK_TIMEOUT_MS;
var WAITERLESS_EXPIRY_MS = 10 * 60 * 1e3;

// src/core/keys/pnpm-lockfile.ts
var PNPM_VIRTUAL_STORE = "node_modules/.pnpm";
var PNPM_LOCKFILE = `${PNPM_VIRTUAL_STORE}/lock.yaml`;

// src/core/keys/environment.ts
function coreEnvironmentInputs(options) {
  const source = options.env ?? process.env;
  const env = {};
  for (const name2 of [...options.allowlist].sort(compare)) {
    const value = source[name2];
    if (value !== void 0) env[name2] = value;
  }
  return {
    squealVersion: options.squealVersion,
    nodeVersion: process.version,
    platform: process.platform,
    arch: process.arch,
    installedDependencies: options.installedDependencies,
    env
  };
}

// src/core/commit/report.ts
var isFailedReport = (report) => "failed" in report;
var isCount = (value) => typeof value === "number" && Number.isSafeInteger(value) && value >= 0;
function countsOf2(raw, keys) {
  if (typeof raw !== "object" || raw === null) return null;
  const value = raw;
  return keys.every((key) => isCount(value[key])) ? value : null;
}
var TEST_KEYS = ["files", "failures", "notDetermined", "running", "unknown"];
var LINT_KEYS = ["findings", "notDetermined", "running"];
function parseCommitReport(raw) {
  if (typeof raw !== "object" || raw === null) return null;
  const value = raw;
  const { commit, revision, at } = value;
  if (typeof commit !== "string" || !isCount(revision) || !isCount(at)) return null;
  const base = { commit, revision, at };
  if (typeof value.failed === "string") return { ...base, failed: value.failed };
  const tests2 = countsOf2(value.tests, TEST_KEYS);
  if (tests2 === null) return null;
  const pick = (counts, keys) => Object.fromEntries(keys.map((key) => [key, counts[key]]));
  const lint2 = value.lint === void 0 ? void 0 : lintOf(value.lint);
  if (lint2 === null) return null;
  const waiting = waitingOf(value.waiting);
  const { from } = value;
  const { untracked, unanswered, notDeterminedFiles } = value.tests;
  const files = notDeterminedOf(notDeterminedFiles);
  return {
    ...base,
    ...typeof from === "string" ? { from } : {},
    tests: {
      ...pick(tests2, TEST_KEYS),
      ...isCount(untracked) && untracked > 0 ? { untracked } : {},
      ...isCount(unanswered) && unanswered > 0 ? { unanswered } : {},
      ...files.length > 0 ? { notDeterminedFiles: files } : {}
    },
    ...lint2 === void 0 ? {} : { lint: lint2 },
    ...waiting === null ? {} : { waiting },
    ...value.updated === true ? { updated: true } : {}
  };
}
var isText = (value) => typeof value === "string";
var TOOL_KEYS = ["files", ...LINT_KEYS];
function lintOf(raw) {
  const counts = countsOf2(raw, LINT_KEYS);
  if (counts === null) return null;
  const { tools: tools2, notRun } = raw;
  const own = Array.isArray(tools2) ? tools2.flatMap((entry) => {
    const tool = countsOf2(entry, TOOL_KEYS);
    const name2 = entry?.tool;
    if (tool === null || !isText(name2)) return [];
    const { unlisted } = entry;
    return [
      {
        tool: name2,
        ...Object.fromEntries(TOOL_KEYS.map((k) => [k, tool[k]])),
        ...isCount(unlisted) && unlisted > 0 ? { unlisted } : {}
      }
    ];
  }) : null;
  return {
    findings: counts.findings,
    notDetermined: counts.notDetermined,
    running: counts.running,
    ...own === null ? {} : { tools: own },
    ...isText(notRun) ? { notRun } : {}
  };
}
function entriesOf(raw, keys) {
  if (!Array.isArray(raw)) return [];
  return raw.flatMap((entry) => {
    if (typeof entry !== "object" || entry === null) return [];
    const value = entry;
    if (!keys.every((key) => isText(value[key]))) return [];
    return [Object.fromEntries(keys.map((key) => [key, value[key]]))];
  });
}
function waitingOf(raw) {
  if (typeof raw !== "object" || raw === null) return null;
  const value = raw;
  const tests2 = entriesOf(value.tests, ["project", "path", "key"]);
  const lint2 = entriesOf(value.lint, ["tool", "path", "blob"]);
  return tests2.length === 0 && lint2.length === 0 ? null : { tests: tests2, lint: lint2 };
}
function notDeterminedOf(raw) {
  if (!Array.isArray(raw)) return [];
  return raw.flatMap((entry) => {
    if (typeof entry !== "object" || entry === null) return [];
    const { project, path, through, more, deleted, unanswered } = entry;
    if (!isText(project) || !isText(path)) return [];
    if (!Array.isArray(through) || !through.every(isText)) return [];
    const silent = Array.isArray(unanswered) ? through.filter((p) => unanswered.includes(p)) : [];
    return [
      {
        project,
        path,
        through: [...through],
        ...isCount(more) && more > 0 ? { more } : {},
        ...deleted === true ? { deleted: true } : {},
        ...silent.length > 0 ? { unanswered: silent } : {}
      }
    ];
  });
}

// src/core/commit/store.ts
function commitReportsMetaKey(worktreeId) {
  return worktreeMetaKey("commitReports", worktreeId);
}
function readCommitReports(meta, worktreeId) {
  const raw = meta.get(commitReportsMetaKey(worktreeId));
  if (raw === null) return null;
  try {
    const value = JSON.parse(raw);
    if (typeof value.seen !== "string" || !Array.isArray(value.reports)) return null;
    const reports = value.reports.flatMap((r) => parseCommitReport(r) ?? []);
    return { seen: value.seen, reports };
  } catch {
    return null;
  }
}
function readCommitReport(meta, worktreeId, commit) {
  return readCommitReports(meta, worktreeId)?.reports.find((r) => r.commit === commit) ?? null;
}
function newestCommitReport(meta, worktreeId) {
  return readCommitReports(meta, worktreeId)?.reports[0] ?? null;
}

// src/core/commit/text.ts
var commitText = (commit) => commit.slice(0, 7);
function commitReportText(report) {
  const head = `Commit ${commitText(report.commit)}`;
  if (isFailedReport(report)) return `${head}: no report (${report.failed})`;
  const { tests: tests2, lint: lint2 } = report;
  const parts = [plural(tests2.failures, "known failure")];
  if (lint2 !== void 0) parts.push(...lintParts(lint2));
  const untracked = Math.min(tests2.untracked ?? 0, tests2.notDetermined);
  const unanswered = Math.min(tests2.unanswered ?? 0, tests2.notDetermined - untracked);
  const unstaged = tests2.notDetermined - untracked - unanswered;
  if (unstaged > 0) {
    parts.push(`${plural(unstaged, "test file")} not determined (unstaged changes)`);
  }
  if (untracked > 0) {
    parts.push(`${plural(untracked, "test file")} not determined (untracked files)`);
  }
  if (unanswered > 0) {
    parts.push(`${plural(unanswered, "test file")} not determined (git did not answer)`);
  }
  if (tests2.running > 0) parts.push(`${plural(tests2.running, "test file")} still running`);
  if (tests2.unknown > 0) parts.push(`${plural(tests2.unknown, "test file")} unknown`);
  return `${head}: ${parts.join("; ")}`;
}
function lintParts(lint2) {
  if (lint2.tools === void 0) return [legacyLint(lint2)];
  if (lint2.tools.length === 0) return [`lint not run (${lint2.notRun ?? "no tool checked a file"})`];
  return lint2.tools.map(toolPart);
}
function toolPart(counts) {
  const { tool, files, findings, notDetermined, running, unlisted = 0 } = counts;
  const listed = unlisted > 0 ? "listed file" : "file";
  const of = `of ${plural(files, listed)}`;
  const complete = files - notDetermined - running;
  if (complete === files && unlisted === 0) {
    return `lint (${tool}): ${plural(findings, "finding")} in ${files} ${of}`;
  }
  const open = [];
  if (unlisted > 0) open.push(`${plural(unlisted, "changed file")} not listed yet`);
  if (running > 0) open.push(`${running} ${of} still running`);
  if (notDetermined > 0) {
    open.push(`${notDetermined}${running > 0 ? "" : ` ${of}`} not determined`);
  }
  if (complete > 0) {
    const where = complete === files ? `${files} ${of}` : `the other ${complete}`;
    open.push(`${plural(findings, "finding")} in ${where}`);
  }
  return `lint (${tool}): ${open.join(", ")}`;
}
function legacyLint({ findings, notDetermined, running }) {
  const more = [
    ...notDetermined > 0 ? [`${plural(notDetermined, "file")} not determined`] : [],
    ...running > 0 ? [`${plural(running, "file")} still running`] : []
  ];
  return [`lint ${plural(findings, "finding")}`, ...more].join(", ");
}
function commitLine(report) {
  const line = { commit: report.commit, text: commitReportText(report) };
  if (isFailedReport(report)) return line;
  const { notDetermined: count, notDeterminedFiles: files = [] } = report.tests;
  return count > 0 && files.length > 0 ? { ...line, notDetermined: { count, files } } : line;
}

// src/core/delivery/slots.ts
function readAll(store, key) {
  const raw = store.meta.get(key);
  if (raw === null) return {};
  try {
    const value = JSON.parse(raw);
    return isRecord(value) ? value : {};
  } catch {
    return {};
  }
}

// src/core/delivery/session-rows/row.ts
var CLEAR = /* @__PURE__ */ Symbol("session-row:clear");
var KEEP = /* @__PURE__ */ Symbol("session-row:keep");
function defineRow(row) {
  return row;
}
function defineOwnRow(row) {
  return row;
}

// src/core/slow/stop-wait.ts
function stopWaitMetaKey(worktreeId) {
  return worktreeMetaKey("stopWait", worktreeId);
}
var stopWaitRow = defineRow({
  name: "stopWait",
  key: stopWaitMetaKey,
  parse: (stored3) => {
    if (!isRecord(stored3) || typeof stored3.registeredAt !== "number") return null;
    const out = { registeredAt: stored3.registeredAt };
    for (const [k, v] of Object.entries(stored3)) {
      if (k !== "registeredAt" && typeof v === "string") out[k] = v;
    }
    return out;
  },
  stored: (value) => value,
  clear: "write",
  end: { clears: true },
  registration: {
    at: "opened",
    next: () => CLEAR
  },
  tell: { as: "outside", writer: "the waiting Stop entry" }
});

// src/core/state/file-class.ts
var isRunning = (state) => state.pendingPhase === "running";
function tallyOf(own) {
  const validity = { current: 0, pending: 0, stale: 0, unknown: 0 };
  const outcome = { pass: 0, fail: 0, skip: 0, unknown: 0 };
  for (const s of own) {
    validity[s.validity]++;
    outcome[s.outcome]++;
  }
  return { count: own.length, validity, outcome, running: own.some(isRunning) };
}
var NO_STATES = tallyOf([]);

// src/core/slow/slot.ts
import { DatabaseSync as DatabaseSync7 } from "node:sqlite";

// src/core/slow/slot-holding.ts
import { DatabaseSync as DatabaseSync6 } from "node:sqlite";
var RAN_FRESH_MS = 3 * 60 * 6e4;

// src/core/state/groups.ts
function groupTextsShown(policy) {
  return policy.checks.length > 0;
}
function readCommitLine(store, worktreeId) {
  const report = newestCommitReport(store.meta, worktreeId);
  return report === null ? void 0 : commitLine(report);
}

// src/core/retry/kept.ts
var ASKED_KEY_MS = 7 * 24 * 60 * 60 * 1e3;

// src/core/state/before-edits.ts
function registeredKeysMetaKey(worktreeId) {
  return worktreeMetaKey("registeredKeys", worktreeId);
}
var registeredKeysRow = defineOwnRow({
  name: "registeredKeys",
  key: registeredKeysMetaKey,
  holds: (store, worktreeId, slotName) => Object.hasOwn(read(store, worktreeId).slots, slotName),
  forget: forgetRegisteredKeys,
  end: {
    park: "kept-beside",
    why: "kept beside registeredLeft at a drop so a resumed session keeps its key snapshot; forgotten at the 12 hour expiry"
  },
  registration: { at: "take-up" },
  tell: { as: "outside", writer: "registration take-up" }
});
var EMPTY = { snapshots: [], slots: {} };
function toKeys(value) {
  const keys = {};
  if (!isRecord(value)) return keys;
  for (const [file, key] of Object.entries(value)) if (typeof key === "string") keys[file] = key;
  return keys;
}
function read(store, worktreeId) {
  const raw = store.meta.get(registeredKeysMetaKey(worktreeId));
  if (raw === null) return EMPTY;
  try {
    const value = JSON.parse(raw);
    if (!isRecord(value) || !Array.isArray(value.snapshots) || !isRecord(value.slots)) return EMPTY;
    const snapshots = value.snapshots.map(toKeys);
    const slots2 = {};
    for (const [slot2, at] of Object.entries(value.slots)) {
      if (typeof at === "number" && snapshots[at] !== void 0) slots2[slot2] = at;
    }
    return { snapshots, slots: slots2 };
  } catch {
    return EMPTY;
  }
}
var identity = (keys) => JSON.stringify(Object.entries(keys).sort(([a], [b]) => a < b ? -1 : a > b ? 1 : 0));
function packSnapshots(named2) {
  const snapshots = [];
  const indexOf = /* @__PURE__ */ new Map();
  const slots2 = {};
  for (const [at, keys] of named2) {
    const id = identity(keys);
    let index = indexOf.get(id);
    if (index === void 0) {
      index = snapshots.push(keys) - 1;
      indexOf.set(id, index);
    }
    slots2[at] = index;
  }
  return { snapshots, slots: slots2 };
}
function forgetRegisteredKeys(store, worktreeId, slotName) {
  const key = registeredKeysMetaKey(worktreeId);
  const raw = store.meta.get(key);
  if (raw === null) return;
  let parsed2;
  try {
    parsed2 = JSON.parse(raw);
  } catch {
    return;
  }
  if (!isRecord(parsed2) || !Array.isArray(parsed2.snapshots) || !isRecord(parsed2.slots)) return;
  if (!Object.hasOwn(parsed2.slots, slotName)) return;
  const snapshotsIn = parsed2.snapshots.map(toKeys);
  const named2 = /* @__PURE__ */ new Map();
  for (const [at, index] of Object.entries(parsed2.slots)) {
    if (at === slotName) continue;
    const keys = typeof index === "number" ? snapshotsIn[index] : void 0;
    if (keys !== void 0) named2.set(at, keys);
  }
  store.meta.set(key, JSON.stringify(packSnapshots(named2)));
}

// src/core/delivery/registered.ts
function registeredMetaKey(worktreeId) {
  return worktreeMetaKey("registered", worktreeId);
}
function parkedMetaKey(worktreeId) {
  return worktreeMetaKey("registeredLeft", worktreeId);
}
var isNumber3 = (value) => typeof value === "number";
var isString = (value) => typeof value === "string";
var isGap = (value) => Array.isArray(value) && value.length === 2 && value.every(isNumber3);
function toRegistration(value) {
  if (isNumber3(value)) return { since: value, gaps: [] };
  if (!isRecord(value) || !isNumber3(value.since) || !Array.isArray(value.gaps)) return null;
  if (!value.gaps.every(isGap)) return null;
  return {
    since: value.since,
    gaps: value.gaps,
    ...isNumber3(value.scanned) ? { scanned: value.scanned } : {},
    ...isString(value.head) ? { head: value.head } : {}
  };
}
var stored2 = (r) => r.gaps.length === 0 && r.scanned === void 0 && r.head === void 0 ? r.since : r;
var registeredRow = defineRow({
  name: "registered",
  key: registeredMetaKey,
  parse: toRegistration,
  stored: (value) => value === null ? null : stored2(value),
  clear: "if-present",
  end: {
    park: "moved-into",
    why: "park moves it into registeredLeft at a drop; kept at the 12 hour expiry: the Stop of a session that comes back reads it before it registers again (src/harness/shared/stop.ts readTree, no-edit.ts); the next registration of that session rewrites it, and the next write of the row by another session drops it"
  },
  registration: { at: "take-up" },
  tell: { as: "outside", writer: "registration take-up" }
});
var registeredLeftRow = defineOwnRow({
  name: "registeredLeft",
  key: parkedMetaKey,
  holds: (store, worktreeId, slotName) => Object.hasOwn(readAll(store, parkedMetaKey(worktreeId)), slotName),
  end: {
    park: "itself",
    why: "the parked registration; outlives the session for 12 hours"
  },
  registration: { at: "take-up" },
  tell: { as: "outside", writer: "park and take-up" }
});
function parkedEditsSinces(store, worktreeId) {
  return Object.values(readAll(store, parkedMetaKey(worktreeId))).flatMap(
    (v) => isRecord(v) && isNumber3(v.editsSince) ? [v.editsSince] : []
  );
}

// src/core/code/gate/rule.ts
var UNRUN_GAPS = [
  "in-container",
  "not-prepared",
  "not-finished"
];
var UNRUN = new Set(UNRUN_GAPS);

// src/core/delivery/code-coverage-words.ts
var NOT_RUN = "no test runs it in the test's own thread";
var NOT_RUN_CHILDREN = "no test runs it, in the test's own thread or in a process or thread the test starts";
var UNMEASURED = "Squeal does not measure worker threads or child processes.";
var LOWER_BOUND = "Squeal counts what the processes and threads a test starts run as a lower bound: a process that is killed, outlives its test file or gets an environment without NODE_V8_COVERAGE is not counted.";
var UNTESTED = `untested: ${NOT_RUN}`;
var UNTESTED_CHILDREN = `untested: ${NOT_RUN_CHILDREN}`;
var MEASURED = `  Coverage counts what ran in the test's own thread. ${UNMEASURED}`;
var MEASURED_CHILDREN = `  Coverage counts what ran in the test's own thread and in the processes and threads it started. ${LOWER_BOUND}`;

// src/core/scheduler/rekeyed-record.ts
function rekeyedMetaKey(worktreeId) {
  return worktreeMetaKey("rekeyed", worktreeId);
}
var isRevision = (value) => typeof value === "number" && Number.isInteger(value);
function readRekeyed(store, worktreeId) {
  const raw = store.meta.get(rekeyedMetaKey(worktreeId));
  const entries = /* @__PURE__ */ new Map();
  let value = null;
  try {
    value = raw === null ? null : JSON.parse(raw);
  } catch {
    return entries;
  }
  if (!isRecord(value)) return entries;
  for (const [id, entry] of Object.entries(value)) {
    if (!Array.isArray(entry) || !isRevision(entry[1])) continue;
    entries.set(id, { open: isRevision(entry[0]) ? entry[0] : null, last: entry[1] });
  }
  return entries;
}
function write(store, worktreeId, entries) {
  const key = rekeyedMetaKey(worktreeId);
  if (entries.size === 0) {
    if (store.meta.get(key) !== null) store.meta.delete(key);
    return;
  }
  const row = Object.fromEntries([...entries].map(([id, e]) => [id, [e.open, e.last]]));
  store.meta.set(key, JSON.stringify(row));
}
function pruneRekeyed(store, worktreeId, upTo) {
  const entries = readRekeyed(store, worktreeId);
  const before = entries.size;
  for (const [id, entry] of entries) {
    if (entry.open === null && entry.last <= upTo) entries.delete(id);
  }
  if (entries.size !== before) write(store, worktreeId, entries);
}

// src/core/types/daemon.ts
function daemonIncarnation(daemon) {
  if (daemon?.token === void 0) return null;
  return `${daemon.squealVersion}@${daemon.startedAt}#${daemon.token}`;
}

// src/core/presence/heartbeat.ts
var HEARTBEAT_GRACE_INTERVALS = 2;
var DAEMON_START_GRACE_MS = 1e4;
var DAEMON_START_SLOW_MS = 6 * DAEMON_START_GRACE_MS;
var LATE_HEARTBEAT_NEWS_MS = 6e4;
function heartbeatGraceMs(intervalMs) {
  return HEARTBEAT_GRACE_INTERVALS * intervalMs;
}
function heartbeatAge(record, now) {
  return now - record.heartbeatAt;
}
function heartbeatFresh(record, now) {
  return heartbeatAge(record, now) <= heartbeatGraceMs(record.heartbeatIntervalMs);
}
function lastHeartbeat(row) {
  return row?.daemon?.heartbeatAt ?? row?.lastHeartbeatAt ?? null;
}
function daemonLiveness(record, now, lastHeartbeatAt = null) {
  if (record === null) return { state: "down", since: lastHeartbeatAt };
  if (heartbeatFresh(record, now)) return { state: "alive", lastHeartbeatAt: record.heartbeatAt };
  return { state: "down", since: record.heartbeatAt };
}
function worktreeLiveness(worktree, now) {
  return daemonLiveness(worktree?.daemon ?? null, now, worktree?.lastHeartbeatAt ?? null);
}

// src/core/presence/marks.ts
import { existsSync as existsSync2, readFileSync as readFileSync7, statSync as statSync3 } from "node:fs";

// src/core/daemon/lock.ts
import { mkdirSync } from "node:fs";
import { dirname as dirname4 } from "node:path";
import { DatabaseSync as DatabaseSync8 } from "node:sqlite";

// src/core/daemon/test-pause.ts
import { channel } from "node:diagnostics_channel";
var TEST_PAUSE_CHANNEL = "squeal:test-pause";
var pauses = channel(TEST_PAUSE_CHANNEL);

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
function lockDatabase(path) {
  mkdirSync(dirname4(path), { recursive: true });
  const db = new DatabaseSync8(path);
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
import { readdirSync as readdirSync3, readFileSync as readFileSync6 } from "node:fs";
import { readFile } from "node:fs/promises";
var TICKS_PER_SECOND = 100;
var COMMAND_CHARS = 120;
var PF_EXITING = 4;
function lifeOf(pid) {
  let text;
  try {
    text = readFileSync6(`/proc/${pid}/stat`, "latin1");
  } catch {
    return null;
  }
  const fields = text.slice(text.lastIndexOf(")") + 2).split(" ");
  const zombie = fields[0] === "Z" || fields[0] === "X";
  const dying = zombie || (Number(fields[6]) & PF_EXITING) !== 0;
  const entry = {
    pid,
    ppid: Number(fields[1]),
    pgrp: Number(fields[2]),
    start: Number(fields[19])
  };
  return { ...entry, dying, zombie, stopped: fields[0] === "T" || fields[0] === "t" };
}
async function commandLine(pid) {
  try {
    const text = (await readFile(`/proc/${pid}/cmdline`, "utf8")).replaceAll("\0", " ").trim();
    return text.length > COMMAND_CHARS ? `${text.slice(0, COMMAND_CHARS - 3)}...` : text;
  } catch {
    return "";
  }
}
function uptimeTicks() {
  if (process.platform !== "linux") return 0;
  try {
    return Math.floor(
      Number(readFileSync6("/proc/uptime", "utf8").split(" ")[0]) * TICKS_PER_SECOND
    );
  } catch {
    return 0;
  }
}

// src/core/presence/marks.ts
function lockFileOf(row, orElse) {
  return row === null || row === void 0 ? orElse : lockFileFor(row.commonDir, row.id);
}
function startMarkFor(lockFile) {
  return `${lockFile}.starting`;
}
function spawnMarkFor(lockFile) {
  return `${lockFile}.spawned`;
}
function stopMarkFor(lockFile) {
  return `${lockFile}.stopped`;
}
function readStopFile(lockFile) {
  try {
    return stopMarkOf(JSON.parse(readFileSync7(stopMarkFor(lockFile), "utf8")));
  } catch {
    return null;
  }
}
function stopMarkOf(mark) {
  if (!isRecord(mark) || typeof mark.at !== "number") return null;
  return {
    at: mark.at,
    tree: typeof mark.tree === "string" ? mark.tree : null,
    ...mark.untilStart === true ? { untilStart: true } : {}
  };
}
function readLockMarks(lockFile, now) {
  return {
    start: once(() => {
      const pid = markedPid(lockFile);
      if (pid === null) return null;
      const since = writtenAt(startMarkFor(lockFile), now);
      return { pid, since, stopped: processStopped(pid) };
    }),
    spawnedAt: once(() => spawnedAt(lockFile))
  };
}
function startOf(marks, now, heartbeatAt = null) {
  const start = marks.start();
  if (start !== null) {
    const { since, pid, stopped } = start;
    return { kind: "locked", since, pid, ...stopped ? { stopped: true } : {} };
  }
  const at = marks.spawnedAt();
  if (at === null || Math.abs(now - at) > DAEMON_START_GRACE_MS) return null;
  return heartbeatAt !== null && heartbeatAt >= at ? null : { kind: "spawned", since: at };
}
function processStopped(pid, platform = process.platform, life = lifeOf) {
  return platform === "linux" && life(pid)?.stopped === true;
}
function spawnedAt(lockFile) {
  try {
    const mark = JSON.parse(readFileSync7(spawnMarkFor(lockFile), "utf8"));
    if (!isRecord(mark) || typeof mark.at !== "number" || !Number.isFinite(mark.at)) return null;
    return mark.at;
  } catch {
    return null;
  }
}
function lockFree(lockFile) {
  if (!existsSync2(lockFile)) return false;
  try {
    const lock = acquireDaemonLock(lockFile);
    lock?.release();
    return lock !== null;
  } catch {
    return false;
  }
}
function markedPid(lockFile) {
  let mark;
  try {
    mark = JSON.parse(readFileSync7(startMarkFor(lockFile), "utf8"));
  } catch {
    return null;
  }
  if (!isRecord(mark)) return null;
  const { pid, startTime } = mark;
  if (typeof pid !== "number" || !Number.isInteger(pid) || pid <= 0) return null;
  if (process.platform === "linux") {
    const life = lifeOf(pid);
    return life !== null && !life.dying && life.start === startTime ? pid : null;
  }
  try {
    process.kill(pid, 0);
    return pid;
  } catch (error) {
    return error.code === "EPERM" ? pid : null;
  }
}
function writtenAt(path, now) {
  try {
    return Math.floor(statSync3(path).mtimeMs);
  } catch {
    return now;
  }
}

// src/core/presence/stored.ts
import { join as join9 } from "node:path";
function daemonExitMetaKey(worktreeId) {
  return worktreeMetaKey("daemonExit", worktreeId);
}
function daemonRestMetaKey(worktreeId) {
  return worktreeMetaKey("daemonRest", worktreeId);
}
function readRest(store, worktreeId) {
  const rest = parsed(store.meta.get(daemonRestMetaKey(worktreeId)));
  if (!isRecord(rest) || typeof rest.at !== "number") return null;
  const spawnedAt2 = typeof rest.spawnedAt === "number" ? { spawnedAt: rest.spawnedAt } : {};
  return { at: rest.at, ...spawnedAt2 };
}
function stoppedMetaKey(worktreeId) {
  return worktreeMetaKey("daemonStopped", worktreeId);
}
function readStop(store, worktreeId, lockFile) {
  const file = lockFile ?? stopLockFile(store, worktreeId);
  const inFile = file === null ? null : readStopFile(file);
  return inFile ?? readLegacyStop(store, worktreeId);
}
function readLegacyStop(store, worktreeId) {
  return stopMarkOf(parsed(store.meta.get(stoppedMetaKey(worktreeId))));
}
function stopLockFile(store, worktreeId) {
  const paths = storePathsOf(store);
  return paths === null ? null : join9(paths.locksDir, `${worktreeId}.sqlite`);
}
var SUCCESSOR_LOCK_WAIT_MS = 12e4;
var HANDOFF_BOUND_MS = SUCCESSOR_LOCK_WAIT_MS + 1e4;
function handoffMetaKey(worktreeId) {
  return worktreeMetaKey("daemonHandoff", worktreeId);
}
function handoffFrom(record) {
  return daemonIncarnation(record) ?? `${record.squealVersion}@${record.startedAt}`;
}
function readHandoff(store, worktreeId) {
  const text = store.meta.get(handoffMetaKey(worktreeId));
  if (text === null) return null;
  try {
    const claim = JSON.parse(text);
    if (!isRecord(claim)) return null;
    const { from, to, at, boundAt, attempt } = claim;
    if (typeof from !== "string" || typeof to !== "string") return null;
    if (typeof at !== "number" || typeof boundAt !== "number") return null;
    const read2 = { from, to, at, boundAt };
    return typeof attempt === "string" ? { ...read2, attempt } : read2;
  } catch {
    return null;
  }
}
function shortHandoffMetaKey(worktreeId) {
  return worktreeMetaKey("daemonHandoffShort", worktreeId);
}
function readShortHandoff(store, worktreeId) {
  const text = store.meta.get(shortHandoffMetaKey(worktreeId));
  if (text === null) return null;
  try {
    const mark = JSON.parse(text);
    if (!isRecord(mark)) return null;
    const { of, version, claimed, at } = mark;
    if (typeof of !== "string" || typeof version !== "string") return null;
    if (typeof claimed !== "string" || typeof at !== "number") return null;
    return { of, version, claimed, at };
  } catch {
    return null;
  }
}
function feedDeliveredMetaKey(worktreeId) {
  return worktreeMetaKey("feedDelivered", worktreeId);
}
function readFeedDelivered(store, worktreeId) {
  const raw = store.meta.get(feedDeliveredMetaKey(worktreeId));
  const at = raw === null ? Number.NaN : Number(raw);
  return Number.isFinite(at) ? at : null;
}
function parsed(text) {
  if (text === null) return null;
  try {
    return JSON.parse(text);
  } catch {
    return null;
  }
}

// src/core/presence/facts.ts
function readPresenceFacts(store, worktreeId, now, row, commonDir) {
  const worktree = once(() => row === void 0 ? store.worktrees.get(worktreeId) : row);
  const self = once(() => daemonIncarnation(worktree()?.daemon ?? null));
  const exitNote = once(() => {
    const incarnation = self();
    if (incarnation === null) return void 0;
    return readDaemonNotes(store, worktreeId).find((n) => n.exitOf === incarnation);
  });
  const lockFile = once(
    () => lockFileOf(
      worktree(),
      commonDir === void 0 ? void 0 : lockFileFor(commonDir, worktreeId)
    )
  );
  return {
    worktreeId,
    row: worktree,
    shutDown: once(() => {
      const incarnation = self();
      if (incarnation === null) return false;
      if (store.meta.get(daemonExitMetaKey(worktreeId)) === incarnation) return true;
      return exitNote() !== void 0;
    }),
    exitNoteAt: () => exitNote()?.at ?? null,
    claim: once(() => readHandoff(store, worktreeId)),
    short: once(() => readShortHandoff(store, worktreeId)),
    rest: once(() => readRest(store, worktreeId)),
    stop: once(() => readStop(store, worktreeId, lockFile())),
    feedDelivered: once(() => readFeedDelivered(store, worktreeId)),
    marks: once(() => {
      const file = lockFile();
      return file === void 0 ? null : readLockMarks(file, now);
    }),
    lockFree: once(() => {
      const file = lockFile();
      return file !== void 0 && lockFree(file);
    }),
    inFlight: once(() => {
      const w = worktree();
      const record = w?.daemon ?? null;
      if (w === null || record === null) return [];
      return store.runs.inFlight(w.id, record.startedAt).map((run2) => ({ id: run2.id, revision: run2.revision, testFiles: run2.testFiles }));
    })
  };
}
function restAfterHeartbeats(rest, row) {
  const heartbeat = lastHeartbeat(row) ?? Number.POSITIVE_INFINITY;
  return rest === null || rest.at < heartbeat ? null : rest;
}

// src/core/presence/findings.ts
function liveOf(facts, at) {
  const row = facts.row();
  return daemonLiveness(row?.daemon ?? null, at, row?.lastHeartbeatAt ?? null);
}
function startCurrentOf(marks, record) {
  return marks?.kind === "locked" || marks?.kind === "spawned" && record === null;
}
function heldStop(facts, heartbeat) {
  if (heartbeat.state === "alive") return null;
  const mark = facts.stop();
  if (mark === null || mark.untilStart === true) return mark;
  const last = lastHeartbeat(facts.row());
  return last !== null && last > mark.at ? null : mark;
}
function stoppingOf(facts, record, shutDown, heartbeat, marks, at) {
  if (facts.row() === null) return null;
  if (record === null) {
    const claim2 = facts.claim();
    if (claim2 === null || at >= claim2.boundAt) return null;
    const from = claim2.from.slice(0, Math.max(0, claim2.from.indexOf("@"))) || claim2.from;
    return { from, since: claim2.at, to: claim2.to, boundAt: claim2.boundAt, overdue: false };
  }
  if (!shutDown()) return null;
  if (heartbeat.state === "down") {
    const start = marks();
    if (start?.kind === "locked") return null;
    if (start === null && facts.lockFree()) return null;
  }
  const since = facts.exitNoteAt() ?? record.heartbeatAt;
  const claim = facts.claim();
  const handoff = claim !== null && claim.from === daemonIncarnation(record) ? claim : null;
  const boundAt = handoff?.boundAt ?? since + HANDOFF_BOUND_MS;
  return {
    from: record.squealVersion,
    since,
    ...handoff === null ? {} : { to: handoff.to, boundAt: handoff.boundAt },
    overdue: at >= boundAt
  };
}
function startOfMarks(record, down, stopping, marks) {
  if (!down) return null;
  const start = marks();
  if (start === null) return null;
  const mark = start.kind === "locked" ? "start" : "spawn";
  if (record === null) return stopping() === null ? { since: start.since, mark } : null;
  return start.kind === "locked" ? { since: start.since, mark } : null;
}
function restOf(facts, at) {
  const row = facts.row();
  if (row === null || row.daemon !== null) return null;
  const rest = restAfterHeartbeats(facts.rest(), row);
  if (rest === null) return null;
  const { spawnedAt: spawnedAt2 } = rest;
  if (spawnedAt2 === void 0) return { kind: "quiet" };
  return at - spawnedAt2 <= DAEMON_START_GRACE_MS ? { kind: "quiet", spawnedAt: spawnedAt2 } : { kind: "overdue" };
}
function shortOf(facts, record, shutDown, heartbeat) {
  if (heartbeat.state !== "alive" || record === null || shutDown()) return null;
  const mark = facts.short();
  if (mark === null || mark.of !== handoffFrom(record)) return null;
  const { of, version, claimed, at: since } = mark;
  return { of, version, claimed, since };
}
function lateOf(facts, record, heartbeat, stopping, at) {
  if (heartbeat.state !== "alive" || record === null || stopping() !== null) return null;
  const since = facts.feedDelivered();
  if (since === null || since < record.startedAt || at - since <= FEED_LATE_MS) return null;
  return { since };
}

// src/core/presence/decide.ts
function readPresence(store, worktreeId, now, row, commonDir) {
  return decidePresence(readPresenceFacts(store, worktreeId, now, row, commonDir), now);
}
function decidePresence(facts, at) {
  const record = once(() => facts.row()?.daemon ?? null);
  const heartbeat = once(() => liveOf(facts, at));
  const down = () => heartbeat().state === "down";
  const shutDown = once(() => daemonIncarnation(record()) !== null && facts.shutDown());
  const marks = once(() => {
    const read2 = facts.marks();
    return read2 === null ? null : startOf(read2, at, lastHeartbeat(facts.row()));
  });
  const startCurrent = once(() => startCurrentOf(marks(), record()));
  const stop = once(() => heldStop(facts, heartbeat()));
  const stopped = once(() => !startCurrent() && stop() !== null);
  const stopping = once(() => stoppingOf(facts, record(), shutDown, heartbeat(), marks, at));
  const start = once(() => startOfMarks(record(), down(), stopping, marks));
  const died = once(() => {
    if (!down() || record() === null || shutDown() || marks() !== null) return null;
    return facts.lockFree() ? { runs: facts.inFlight() } : null;
  });
  const rest = once(() => restOf(facts, at));
  const short = once(() => shortOf(facts, record(), shutDown, heartbeat()));
  const late = once(() => lateOf(facts, record(), heartbeat(), stopping, at));
  const heartbeatLate = once(() => {
    const daemon = record();
    if (!down() || daemon === null || shutDown() || start() !== null || stopped()) return null;
    return died() === null ? { ageMs: heartbeatAge(daemon, at) } : null;
  });
  return {
    facts,
    at,
    get record() {
      return record();
    },
    get heartbeat() {
      return heartbeat();
    },
    get shutDown() {
      return shutDown();
    },
    get marks() {
      return marks();
    },
    get startCurrent() {
      return startCurrent();
    },
    get stop() {
      return stop();
    },
    get stopped() {
      return stopped();
    },
    get stopping() {
      return stopping();
    },
    get start() {
      return start();
    },
    get rest() {
      return rest();
    },
    get short() {
      return short();
    },
    get late() {
      return late();
    },
    died,
    heartbeatLate
  };
}

// src/core/presence/told.ts
var STATES = /* @__PURE__ */ new Set([
  "validating",
  "stopping",
  "starting",
  "stopped by request",
  "resting",
  "heartbeat late",
  "gone"
]);
var NOTES = /* @__PURE__ */ new Set([
  "last one died",
  "handoff ended short",
  "change feed late",
  "start slow",
  "start stopped"
]);
function readTold2(value) {
  if (value === "down") return "down";
  if (!isRecord(value)) return "alive";
  const { state, notes, short, startingSince } = value;
  if (typeof state === "string" && STATES.has(state)) {
    const said = Array.isArray(notes) ? notes.filter((n) => NOTES.has(n)) : [];
    return {
      state,
      notes: said,
      ...typeof short === "string" ? { short } : {}
    };
  }
  if (typeof short === "string") return { short };
  return typeof startingSince === "number" ? { startingSince } : "alive";
}
function alreadyTold(told, now) {
  if (typeof told === "object" && "state" in told) {
    const notes = now.notes.every((note) => told.notes.includes(note));
    return told.state === now.state && notes && (now.short === void 0 || told.short === now.short);
  }
  if (now.state !== "validating") return told === "down";
  if (now.short === void 0) return told !== "down";
  return typeof told === "object" && "short" in told && told.short === now.short;
}

// src/core/presence/views.ts
function newsChange(p, told) {
  const live = withStartState(p, newsView(p, told));
  let forgetRest2 = false;
  if (live.state === "down" && live.stopped !== true) {
    if (live.startingSince !== void 0 && live.startSlow !== true && live.startStopped !== true) {
      return { change: null, forgetRest: forgetRest2 };
    }
    if (p.rest?.kind === "quiet" && live.startStopped !== true) return { change: null, forgetRest: forgetRest2 };
    forgetRest2 = p.rest?.kind === "overdue";
  }
  if (shortLate(live)) return { change: null, forgetRest: forgetRest2 };
  return { change: alreadyTold(told, toldOf(live)) ? null : live, forgetRest: forgetRest2 };
}
function shortLate(live) {
  return live.state === "down" && live.heartbeatLate !== void 0 && live.heartbeatLate.ageMs < LATE_HEARTBEAT_NEWS_MS;
}
function toldAtRegistration(live) {
  return shortLate(live) ? { state: "validating", notes: [] } : toldOf(live);
}
function withToldStart(live, told, at) {
  if (live.state === "alive" || typeof told !== "object" || !("startingSince" in told)) return live;
  if (live.startMark === "start") return live;
  const { startingSince } = told;
  const heartbeatSince = live.since !== null && live.since >= startingSince;
  if (heartbeatSince || at - startingSince > DAEMON_START_GRACE_MS) return live;
  const { heartbeatLate: _late, ...starting } = withoutStop(live);
  return { ...starting, startingSince };
}
function withStartState(p, live) {
  if (live.state !== "down" || live.startMark !== "start" || live.startingSince === void 0) {
    return live;
  }
  const marks = p.marks;
  if (marks?.kind === "locked" && marks.stopped === true) return { ...live, startStopped: true };
  return p.at - live.startingSince > DAEMON_START_SLOW_MS ? { ...live, startSlow: true } : live;
}
function withoutStop(live) {
  const { stopped: _stopped, untilStart: _untilStart, ...rest } = live;
  return rest;
}
function toldOf(live) {
  if (live.state === "alive") {
    const { short } = live;
    return short === void 0 ? { state: "validating", notes: [] } : { state: "validating", notes: ["handoff ended short"], short: short.of };
  }
  const died = live.died === void 0 ? [] : ["last one died"];
  if (live.stopping !== void 0) return { state: "stopping", notes: [] };
  if (stopOf(live) !== null) return { state: "stopped by request", notes: [] };
  if (live.startingSince !== void 0) {
    if (live.startStopped === true) return { state: "starting", notes: [...died, "start stopped"] };
    return { state: "starting", notes: live.startSlow === true ? [...died, "start slow"] : died };
  }
  if (live.resting === true) return { state: "resting", notes: [] };
  if (live.heartbeatLate !== void 0) return { state: "heartbeat late", notes: [] };
  return { state: "gone", notes: died };
}
function stopOf(live) {
  if (live?.state !== "down" || live.stopped !== true || live.startingSince !== void 0) {
    return null;
  }
  return live.untilStart === true ? "until-start" : "until-edit";
}
function aliveView(p, heartbeat, late = true) {
  let live = heartbeat;
  if (p.stopping !== null) live = { ...live, stopping: p.stopping };
  if (p.short !== null) live = { ...live, short: p.short };
  if (late && p.late !== null) live = { ...live, late: p.late };
  return live;
}
function withStop(p, live) {
  if (!p.stopped) return live;
  return { ...live, stopped: true, ...p.stop?.untilStart === true ? { untilStart: true } : {} };
}
function withRecordFacts(p, live, deathUnderStop = true) {
  if (p.record === null) {
    const stopping2 = p.stopping;
    if (stopping2 !== null) return { ...live, stopping: stopping2 };
    if (live.stopped === true || live.startingSince !== void 0) return live;
    return withStart(live, p.start);
  }
  if (!p.shutDown) {
    if (live.startingSince !== void 0) return live;
    const start2 = p.start;
    if (start2 !== null) return withStart(live, start2);
    if (!deathUnderStop && live.stopped === true) return live;
    const died = p.died();
    return died === null ? live : { ...live, died };
  }
  const start = p.start;
  if (start !== null) return withStart(live, start);
  const stopping = p.stopping;
  return stopping === null ? live : { ...live, stopping };
}
function withStart(live, start) {
  return start === null ? live : { ...live, startingSince: start.since, startMark: start.mark };
}
function withLateHeartbeat(p, live) {
  const late = p.heartbeatLate();
  return late === null ? live : { ...live, heartbeatLate: late };
}
function newsView(p, told) {
  const live = withToldStart(p.heartbeat, told, p.at);
  if (live.state === "alive") return aliveView(p, live, false);
  if (live.startingSince !== void 0) return withRecordFacts(p, live, false);
  return withLateHeartbeat(p, withRecordFacts(p, withStop(p, live), false));
}

// src/core/slow/rank.ts
var MAX_READ_BYTES = 1024 * 1024;

// src/core/delivery/harness-process.ts
import { readFileSync as readFileSync8, readlinkSync } from "node:fs";
function readProcStat(pid) {
  let text;
  try {
    text = readFileSync8(`/proc/${pid}/stat`, "utf8");
  } catch (error) {
    if (error.code === "ENOENT") return null;
    throw error;
  }
  const open = text.indexOf("(");
  const close = text.lastIndexOf(")");
  const rest = text.slice(close + 2).split(" ");
  const ppid = Number(rest[1]);
  const startTime = Number(rest[19]);
  if (open < 0 || close < open || !Number.isInteger(ppid) || !Number.isInteger(startTime)) {
    throw new Error(`unreadable /proc/${pid}/stat`);
  }
  return { comm: text.slice(open + 1, close), state: rest[0] ?? "", ppid, startTime };
}
function pidNamespace() {
  try {
    return readlinkSync("/proc/self/ns/pid");
  } catch {
    return null;
  }
}
function harnessGone(harness, namespace) {
  try {
    return harnessAlive(harness, namespace, readProcStat) === false;
  } catch {
    return false;
  }
}
function harnessAlive(harness, namespace, statOf2) {
  if (namespace === null || harness.pidNamespace !== namespace) return null;
  const stat = statOf2(harness.pid);
  return stat !== null && stat.startTime === harness.startTime && stat.state !== "Z";
}
function harnessMetaKey(worktreeId) {
  return worktreeMetaKey("harnessProcess", worktreeId);
}
var harnessProcessRow = defineRow({
  name: "harnessProcess",
  key: harnessMetaKey,
  parse: (stored3) => toHarness(stored3) ?? null,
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

// src/core/scheduler/hold-rows.ts
function mergeHoldMetaKey(worktreeId) {
  return worktreeMetaKey("mergeHold", worktreeId);
}
function commandHoldMetaKey(worktreeId) {
  return worktreeMetaKey("commandHold", worktreeId);
}
function readMergeHold(store, worktreeId, daemonStartedAt) {
  const raw = store.meta.get(mergeHoldMetaKey(worktreeId));
  if (raw === null) return null;
  try {
    const row = JSON.parse(raw);
    if (!isRecord(row) || row.v !== 1 || typeof row.since !== "number") return null;
    if (row.since < daemonStartedAt || typeof row.revision !== "number") return null;
    if (!Array.isArray(row.paths) || typeof row.count !== "number") return null;
    const paths = row.paths.filter((p) => typeof p === "string");
    return { v: 1, since: row.since, revision: row.revision, paths, count: row.count };
  } catch {
    return null;
  }
}
function readCommandHolds(store, worktreeId) {
  return parseCommandHolds(store.meta.get(commandHoldMetaKey(worktreeId)));
}
function parseCommandHolds(raw) {
  if (raw === null) return [];
  try {
    const row = JSON.parse(raw);
    if (!isRecord(row) || row.v !== 1 || !Array.isArray(row.entries)) return [];
    return row.entries.filter(isCommandHold).map(placedAsRead);
  } catch {
    return [];
  }
}
function placedAsRead(entry) {
  const { placement, remoteMachineId, ...rest } = entry;
  if (placement !== "local" && placement !== "remote") return rest;
  if (placement === "local" || typeof remoteMachineId !== "string") return { ...rest, placement };
  return { ...rest, placement, remoteMachineId };
}
function isCommandHold(entry) {
  if (!isRecord(entry)) return false;
  const { token: token2, since, until, command, wrapper, child } = entry;
  return typeof token2 === "string" && typeof since === "number" && typeof until === "number" && typeof command === "string" && (wrapper === null || toHarness(wrapper) !== void 0) && (child === null || toHarness(child) !== void 0);
}

// src/core/scheduler/queue.ts
var Group = { first: 0, catchUp: 1, second: 2 };
var GROUP_ORDER = {
  edits: [Group.first, Group.catchUp, Group.second],
  turn: [Group.catchUp, Group.second, Group.first]
};

// src/core/scheduler/rekeyed-moves.ts
var MOVES_RETENTION_MS = 60 * 6e4;

// src/core/retry/gate.ts
var LOAD_RETRY_WAIT_MS = 6e5;

// src/core/retry/text.ts
function waitedText(ms) {
  return durationText(ms, Math.floor);
}
var BOUND_TEXT = waitedText(LOAD_RETRY_WAIT_MS);

// src/core/fs/command-line.ts
var COMMAND_LINE_PATH_BYTES = 16 * 1024;

// src/core/daemon/outlived.ts
import { execFile } from "node:child_process";
import { readdirSync as readdirSync4, readFileSync as readFileSync9 } from "node:fs";
import { readFile as readFile2 } from "node:fs/promises";
import { promisify as promisify2 } from "node:util";

// src/runners/process/recorders.ts
var UNOBSERVED = JSON.stringify({ out: "" });

// src/core/daemon/outlived.ts
var PF_EXITING2 = 4;
var CHUNK = 64;
function procRow(pid) {
  let text;
  try {
    text = readFileSync9(`/proc/${pid}/stat`, "latin1");
  } catch {
    return null;
  }
  const fields = text.slice(text.lastIndexOf(")") + 2).split(" ");
  if (fields[0] === "Z" || fields[0] === "X" || (Number(fields[6]) & PF_EXITING2) !== 0) return null;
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
    const names2 = readdirSync4("/proc").filter((name2) => /^\d+$/.test(name2));
    const rows = [];
    for (let at = 0; at < names2.length; at += CHUNK) {
      if (at > 0) await new Promise((done) => setImmediate(done));
      for (const name2 of names2.slice(at, at + CHUNK)) {
        const row = procRow(Number(name2));
        if (row !== null) rows.push(row);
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
    const row = procRow(pid);
    return row?.start === start ? [row] : [];
  }),
  command: commandLine
};
var run = promisify2(execFile);
var COMMAND_CHARS2 = 120;
var PS_TIMEOUT_MS = 2e3;
var PS_MAX_BYTES = 16 * 1024 * 1024;
var PS_LINE = /^\s*(\d+)\s+(\d+)\s+(\d+)\s+(\S+)\s+\S+\s+(\S+)\s+(\S+)\s+(\S+)\s+(\S+)(.*)$/;
function psLines(text) {
  return text.split("\n").flatMap((line) => {
    const [, pid, ppid, pgrp, state, month, day, time, year, shown] = PS_LINE.exec(line) ?? [];
    if (state === void 0 || state.startsWith("Z")) return [];
    const start = Date.parse(`${month} ${day} ${year} ${time}`) / 1e3;
    if (!Number.isInteger(start)) return [];
    const row = { pid: Number(pid), ppid: Number(ppid), pgrp: Number(pgrp), session: null, start };
    return [{ row, shown: shown ?? "" }];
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
    return lines.map(({ row }) => row);
  }
  return {
    mark: (msAgo = 0) => Math.floor((Date.now() - msAgo) / 1e3) - 1,
    list,
    variable: async (pid, name2) => {
      const line = shown.get(pid);
      return line === void 0 ? null : shownValue(line, name2);
    },
    running: async (found2) => (await list()).filter(
      (row) => found2.some(({ pid, start }) => row.pid === pid && row.start === start)
    ),
    command: calls.command
  };
}
var PS = psTable({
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
      const text = stdout.trim();
      return text.length > COMMAND_CHARS2 ? `${text.slice(0, COMMAND_CHARS2 - 3)}...` : text;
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
var HOST = process.platform === "linux" ? PROC : process.platform === "darwin" ? PS : NONE;

// src/core/daemon/escaped.ts
var CHILD_VARIABLE = "SQUEAL_DAEMON_CHILD";

// src/core/ps/proc.ts
var MARK = Buffer.from(`${CHILD_VARIABLE}=`);

// src/core/capacity/marks.ts
var MARK_PREFIX = "pool.mark.";
var EXEC_MARK_PREFIX = `${MARK_PREFIX}exec.`;

// src/core/capacity/pool.ts
var MARK_REFRESH_MS = SLOT_WAITER_FRESH_MS / 3;

// src/core/scheduler/capacity.ts
var CAPACITY_RECHECK_MS = 2e3;

// src/core/scheduler/pool-wait.ts
var ASKS_AGAIN = `the daemon asks again every ${CAPACITY_RECHECK_MS / 1e3} s`;

// src/core/store/list-walks.ts
var LIST_WALKS_TABLE = "test_file_list_walks";
var LIST_WALKS_TABLE_SQL = `
CREATE TABLE ${LIST_WALKS_TABLE} (
  project TEXT NOT NULL,
  path TEXT NOT NULL,
  key TEXT NOT NULL,
  walk_hash TEXT NOT NULL,
  list_updated_at INTEGER NOT NULL,
  list_updated_by TEXT NOT NULL,
  recorded_at INTEGER NOT NULL,
  PRIMARY KEY (project, path)
) STRICT, WITHOUT ROWID;
`;
var OWN_WALKS_TABLE = "test_file_own_walks";
var OWN_WALKS_TABLE_SQL = `
CREATE TABLE ${OWN_WALKS_TABLE} (
  worktree_id TEXT NOT NULL,
  project TEXT NOT NULL,
  path TEXT NOT NULL,
  key TEXT NOT NULL,
  view TEXT NOT NULL,
  recorded_at INTEGER NOT NULL,
  PRIMARY KEY (worktree_id, project, path)
) STRICT, WITHOUT ROWID;
`;

// src/core/store/import-edges.ts
var CLOSURE_PATHS_TABLE = "test_file_closure_paths";
var CLOSURE_PATHS_TABLE_SQL = `
CREATE TABLE IF NOT EXISTS ${CLOSURE_PATHS_TABLE} (
  worktree_id TEXT NOT NULL,
  project TEXT NOT NULL,
  path TEXT NOT NULL,
  key TEXT NOT NULL,
  paths BLOB NOT NULL,
  recorded_at INTEGER NOT NULL,
  PRIMARY KEY (worktree_id, project, path, key)
) STRICT, WITHOUT ROWID;
`;

// src/core/store/list-packages.ts
var LIST_PACKAGES_TABLE = "test_file_list_package_views";
var LIST_PACKAGES_TABLE_SQL = `
CREATE TABLE ${LIST_PACKAGES_TABLE} (
  project TEXT NOT NULL,
  path TEXT NOT NULL,
  packages TEXT NOT NULL,
  view TEXT NOT NULL,
  PRIMARY KEY (project, path)
) STRICT, WITHOUT ROWID;
`;

// src/core/scheduler/runner-gate.ts
var UNGROUPED = KINDS.filter((kind) => !RUNNER_KINDS[kind].grouped).map(
  (kind) => RUNNER_KINDS[kind].key
);

// src/core/scheduler/record-tier.ts
var HERE = coreEnvironmentInputs({
  squealVersion: "",
  installedDependencies: "",
  allowlist: []
});

// src/core/delivery/late.ts
function lateMetaKey(worktreeId) {
  return worktreeMetaKey("editsLate", worktreeId);
}
var editsLateRow = defineRow({
  name: "editsLate",
  key: lateMetaKey,
  parse: (stored3) => {
    if (typeof stored3 === "number") return stored3;
    return isRecord(stored3) && typeof stored3.ended === "number" ? { ended: stored3.ended } : null;
  },
  stored: (value) => value,
  clear: "write",
  end: { with: "edits" },
  registration: {
    at: "stated",
    next: ({ store, consumer, reportsNewFailure }, current) => {
      if (!reportsNewFailure || typeof current() !== "number") return KEEP;
      return { ended: store.revisions.latest(consumer.worktreeId)?.number ?? 0 };
    }
  },
  tell: { as: "hand", step: "notes" }
});

// src/core/delivery/edits.ts
function editsMetaKey(worktreeId) {
  return worktreeMetaKey("edits", worktreeId);
}
var editsRow = defineRow({
  name: "edits",
  key: editsMetaKey,
  parse: (stored3) => {
    if (!isRecord(stored3) || typeof stored3.since !== "number") return null;
    return { since: stored3.since, said: stored3.said === true };
  },
  stored: (value) => value,
  clear: "write",
  end: {
    clears: true,
    parks: (value) => ({ said: value?.said === true, editsSince: value?.since ?? null }),
    after: prune2
  },
  registration: {
    at: "resumed",
    next: ({ header, resumed }) => ({
      since: resumed?.editsSince ?? header.revision,
      said: resumed?.said === true
    })
  },
  tell: { as: "hand", step: "notes" }
});
function prune2(store, worktreeId) {
  const sinces = Object.values(readAll(store, editsMetaKey(worktreeId))).flatMap(
    (v) => isRecord(v) && typeof v.since === "number" ? [v.since] : []
  );
  sinces.push(...parkedEditsSinces(store, worktreeId));
  pruneRekeyed(
    store,
    worktreeId,
    sinces.length === 0 ? Number.POSITIVE_INFINITY : Math.min(...sinces)
  );
}

// src/core/waiter-lock/waiter-lock.ts
import { DatabaseSync as DatabaseSync9 } from "node:sqlite";

// src/core/delivery/leaving.ts
function leavingMetaKey(worktreeId) {
  return worktreeMetaKey("leaving", worktreeId);
}
var leavingRow = defineRow({
  name: "leaving",
  key: leavingMetaKey,
  parse: (stored3) => isRecord(stored3) && typeof stored3.at === "number" ? { at: stored3.at } : null,
  stored: (value) => value,
  clear: "if-present",
  end: { clears: true },
  registration: {
    at: "opened",
    next: () => CLEAR
  },
  tell: {
    as: "state",
    heard: (at) => at.stop ? KEEP : CLEAR
  }
});

// src/core/delivery/commit-told.ts
function commitToldMetaKey(worktreeId) {
  return worktreeMetaKey("commitTold", worktreeId);
}
var commitToldRow = defineRow({
  name: "commitTold",
  key: commitToldMetaKey,
  parse: (stored3) => typeof stored3 === "string" ? stored3 : null,
  stored: (value) => value,
  clear: "if-present",
  end: { clears: true },
  registration: {
    at: "headed",
    next: ({ store, consumer, header }) => header.commitLine === void 0 ? KEEP : toldId(store, consumer.worktreeId, header.commitLine)
  },
  tell: {
    as: "news",
    probe: (at, told) => {
      const line = readCommitLine(at.store, at.consumer.worktreeId);
      if (line === void 0 || told() === toldId(at.store, at.consumer.worktreeId, line)) {
        return null;
      }
      const root = at.store.worktrees.get(at.consumer.worktreeId)?.root;
      if (root !== void 0 && groupTextsShown(readPolicy(root))) return { news: line };
      return { silently: toldId(at.store, at.consumer.worktreeId, line) };
    },
    next: (line, at) => toldId(at.store, at.consumer.worktreeId, line),
    part: () => ({ commitChanged: true })
  }
});
function toldId(store, worktreeId, line) {
  const report = readCommitReport(store.meta, worktreeId, line.commit);
  return report !== null && "updated" in report && report.updated === true ? `${line.commit}+` : line.commit;
}

// src/core/delivery/consumer-version.ts
function versionMetaKey(worktreeId) {
  return worktreeMetaKey("consumerVersion", worktreeId);
}
var consumerVersionRow = defineRow({
  name: "consumerVersion",
  key: versionMetaKey,
  parse: (stored3) => typeof stored3 === "string" ? stored3 : null,
  stored: (value) => value,
  clear: "write",
  end: { clears: true },
  registration: {
    at: "closing",
    next: ({ delivery }) => delivery.squealVersion ?? CLEAR
  },
  tell: { as: "outside", writer: "registration" }
});

// src/core/delivery/counts-owed.ts
function countsOwedMetaKey(worktreeId) {
  return worktreeMetaKey("countsOwed", worktreeId);
}
var countsOwedRow = defineRow({
  name: "countsOwed",
  key: countsOwedMetaKey,
  parse: (stored3) => stored3 === true,
  stored: (value) => value ? true : null,
  clear: "write",
  end: { clears: true },
  registration: {
    at: "headed",
    next: ({ header }) => owed(header) ? true : CLEAR
  },
  tell: {
    as: "header",
    from: "shown",
    changed: (header, told) => !owed(header) && told() ? true : null,
    records: "changed",
    next: () => CLEAR,
    part: (_change, at) => {
      const root = at.store.worktrees.get(at.consumer.worktreeId)?.root;
      const lookupOnly = root !== void 0 && readPolicy(root).baseline.onStart === "lookup-only";
      return { countsOwed: { lookupOnly } };
    }
  }
});
var owed = (header) => header.testFilesListed === false;

// src/core/status/open-runs.ts
function liveStartedAt(worktree, daemon) {
  const record = worktree?.daemon ?? null;
  return record === null || daemon.state !== "alive" ? null : record.startedAt;
}

// src/core/status/holds.ts
function readKeyedHolds(store, worktree, daemon, now, namespace = pidNamespace()) {
  if (worktree === null) return [];
  const startedAt = liveStartedAt(worktree, daemon);
  const row = startedAt === null ? null : readMergeHold(store, worktree.id, startedAt);
  const merge2 = row === null ? [] : [
    {
      id: "merge",
      hold: {
        cause: "merge",
        since: row.since,
        revision: row.revision,
        paths: row.paths,
        pathCount: Math.max(row.count, row.paths.length)
      }
    }
  ];
  const commands2 = readCommandHolds(store, worktree.id).sort((a, b) => a.since - b.since).map((entry) => {
    const recorded = [entry.wrapper, entry.child].filter((p) => p !== null);
    const gone = recorded.length > 0 && recorded.every((p) => harnessGone(p, namespace));
    const hold = {
      cause: "command",
      since: entry.since,
      command: entry.command,
      pid: entry.child?.pid ?? entry.wrapper?.pid ?? null,
      until: entry.until,
      ...gone ? { gone: true } : {},
      ...entry.until <= now ? { expired: true } : {},
      ...entry.placement === void 0 ? {} : { placement: entry.placement },
      ...entry.remoteMachineId === void 0 ? {} : { remoteMachineId: entry.remoteMachineId }
    };
    return { id: `command:${entry.token}`, hold };
  });
  return [...merge2, ...commands2];
}

// src/core/delivery/stop-news.ts
function actsAtStop(live) {
  if (live.stopping !== void 0) return live.stopping.overdue || live.stopping.to === void 0;
  return live.state === "down" || live.short !== void 0;
}
function holdActsAtStop(change2) {
  return change2.started.some((hold) => hold.cause === "merge");
}

// src/core/delivery/hold-told.ts
function holdToldMetaKey(worktreeId) {
  return worktreeMetaKey("holdTold", worktreeId);
}
function endedOf(hold) {
  return hold.cause === "merge" ? { cause: "merge" } : { cause: "command", command: hold.command, pid: hold.pid };
}
function isEnded(value) {
  if (!isRecord(value)) return false;
  if (value.cause === "merge") return true;
  const pid = value.pid;
  return value.cause === "command" && typeof value.command === "string" && (pid === void 0 || pid === null || typeof pid === "number");
}
var holdToldRow = defineRow({
  name: "holdTold",
  key: holdToldMetaKey,
  parse: (stored3) => {
    if (!Array.isArray(stored3)) return [];
    return stored3.flatMap(
      (v) => isRecord(v) && typeof v.id === "string" && isEnded(v.ended) ? [{ id: v.id, ended: v.ended }] : []
    );
  },
  stored: (value) => value.length === 0 ? null : value,
  clear: "write",
  end: { clears: true },
  registration: {
    at: "headed",
    next: ({ store, consumer, at }) => {
      const told = heldNow(store, consumer.worktreeId, at).map(
        ({ id, hold }) => ({ id, ended: endedOf(hold) })
      );
      return told.length === 0 ? CLEAR : told;
    }
  },
  tell: {
    as: "gated",
    probe: (at, told) => {
      const worktree = at.store.worktrees.get(at.consumer.worktreeId);
      const live = worktreeLiveness(worktree, at.at);
      if (live.state !== "alive") return null;
      const now = readKeyedHolds(at.store, worktree, live, at.at);
      const before = told();
      const ids = new Set(now.map((k) => k.id));
      const seen = new Set(before.map((t) => t.id));
      const ended = before.filter((t) => !ids.has(t.id)).map((t) => t.ended);
      const started = now.filter((k) => !seen.has(k.id)).map((k) => k.hold);
      return ended.length === 0 && started.length === 0 ? null : { now, ended, started };
    },
    actsAtStop: holdActsAtStop,
    next: (change2) => {
      const told = change2.now.map(({ id, hold }) => ({ id, ended: endedOf(hold) }));
      return told.length === 0 ? CLEAR : told;
    },
    part: (change2, shown) => ({ holds: holdChanges(change2, shown) })
  }
});
function heldNow(store, worktreeId, at) {
  const worktree = store.worktrees.get(worktreeId);
  return readKeyedHolds(store, worktree, worktreeLiveness(worktree, at), at);
}
function holdChanges(change2, header) {
  const holds2 = change2.now.map((k) => k.hold);
  const last = holds2.length === 0 ? change2.ended.length - 1 : -1;
  const ends = change2.ended.map(
    (ended, i) => i === last ? {
      kind: "resumed",
      ended,
      queued: header.testFilesByPhase?.queued ?? 0,
      running: header.testFilesByPhase?.running ?? 0
    } : { kind: "ended", ended, holds: holds2 }
  );
  return [...ends, ...change2.started.map((hold) => ({ kind: "on-hold", hold }))];
}

// src/core/presence/events.ts
function forgetRest(store, worktreeId) {
  store.meta.delete(daemonRestMetaKey(worktreeId));
}

// src/core/delivery/liveness.ts
function livenessMetaKey(worktreeId) {
  return worktreeMetaKey("livenessTold", worktreeId);
}
var livenessToldRow = defineRow({
  name: "livenessTold",
  key: livenessMetaKey,
  parse: readTold2,
  stored: (value) => value,
  clear: "write",
  end: { clears: true },
  registration: {
    at: "headed",
    next: ({ header, told }) => registrationLiveness(header, told)
  },
  tell: {
    as: "gated",
    probe: (at, told) => {
      const presence = readPresence(
        at.store,
        at.consumer.worktreeId,
        at.at,
        void 0,
        at.commonDir
      );
      const { change: change2, forgetRest: overdue } = newsChange(presence, told());
      if (overdue) forgetRest(at.store, at.consumer.worktreeId);
      return change2;
    },
    actsAtStop,
    next: (change2) => toldOf(change2),
    part: (change2) => ({ liveness: change2 })
  }
});
function registrationLiveness(header, told) {
  const starting = header.daemon?.state === "down" && header.daemon.startingSince !== void 0;
  const daemon = header.daemon === void 0 ? null : toldAtRegistration(header.daemon);
  const slow = header.daemon?.state === "down" && (header.daemon.startSlow === true || header.daemon.startStopped === true);
  const next = starting && !slow ? told : daemon;
  return next === null ? CLEAR : next;
}
function revisionMetaKey(worktreeId) {
  return worktreeMetaKey("revisionTold", worktreeId);
}
var revisionToldRow = defineRow({
  name: "revisionTold",
  key: revisionMetaKey,
  parse: (stored3) => typeof stored3 === "number" ? stored3 : null,
  stored: (value) => value,
  clear: "write",
  end: { clears: true },
  registration: {
    at: "headed",
    next: ({ header }) => header.revision
  },
  tell: {
    as: "header",
    from: "live",
    changed: () => null,
    records: "spoken",
    next: (header) => header.revision
  }
});

// src/core/delivery/registration-owed.ts
function registrationOwedMetaKey(worktreeId) {
  return worktreeMetaKey("registrationOwed", worktreeId);
}
var registrationOwedRow = defineRow({
  name: "registrationOwed",
  key: registrationOwedMetaKey,
  parse: (stored3) => isRecord(stored3) && typeof stored3.primer === "boolean" ? { primer: stored3.primer } : null,
  stored: (value) => value,
  clear: "if-present",
  end: { clears: true },
  registration: {
    at: "opened",
    next: ({ options }) => options.owesText === void 0 ? CLEAR : { primer: options.owesText.primer }
  },
  tell: { as: "outside", writer: "registrationSent" }
});

// src/core/delivery/slow-told.ts
function slowToldMetaKey(worktreeId) {
  return worktreeMetaKey("slowTierTold", worktreeId);
}
var slowTierToldRow = defineRow({
  name: "slowTierTold",
  key: slowToldMetaKey,
  parse: (stored3) => typeof stored3 === "string" ? stored3 : null,
  stored: (value) => value,
  clear: "write",
  end: { clears: true },
  registration: {
    at: "headed",
    next: ({ header }) => slowTierState(header.slowTier) ?? CLEAR
  },
  tell: {
    as: "header",
    from: "shown",
    changed: (header, told) => {
      const state = slowTierState(header.slowTier);
      return state !== null && told() !== state ? true : null;
    },
    records: "changed-or-stop",
    next: (header) => slowTierState(header.slowTier) ?? CLEAR,
    part: () => ({ slowTierChanged: true })
  }
});
function slowTierState(tier) {
  if (tier === void 0) return null;
  return JSON.stringify([
    tier.testFiles,
    tier.current,
    tier.pending,
    tier.notRun,
    tier.currentAt,
    tier.currentUpTo ?? null
  ]);
}
function groupKind(group) {
  if (group.current >= group.testFiles) return "current";
  if (group.pending > 0 && (group.requested ?? 0) > 0) return "queued";
  return group.pending > 0 ? "waiting" : "not run";
}
function groupsToldMetaKey(worktreeId) {
  return worktreeMetaKey("groupTiersTold", worktreeId);
}
var groupTiersToldRow = defineRow({
  name: "groupTiersTold",
  key: groupsToldMetaKey,
  parse: (stored3) => typeof stored3 === "string" ? stored3 : null,
  stored: (value) => value,
  clear: "write",
  end: { clears: true },
  registration: {
    at: "headed",
    next: ({ header }) => groupTiersState(header.groupTiers) ?? CLEAR
  },
  tell: {
    as: "header",
    from: "shown",
    changed: (header, told) => {
      if (header.groupTiers === void 0) return null;
      const seen = toldKinds(told());
      const names2 = header.groupTiers.filter((g) => seen.get(g.name) !== groupKind(g)).map((g) => g.name);
      return names2.length > 0 ? names2 : null;
    },
    records: "changed-or-stop",
    next: (header) => groupTiersState(header.groupTiers) ?? CLEAR,
    part: (names2) => ({ groupTiersChanged: names2 })
  }
});
function groupTiersState(groups2) {
  if (groups2 === void 0) return null;
  return JSON.stringify(groups2.map((group) => [group.name, groupKind(group)]));
}
function toldKinds(stored3) {
  if (typeof stored3 !== "string") return /* @__PURE__ */ new Map();
  try {
    const value = JSON.parse(stored3);
    if (!Array.isArray(value)) return /* @__PURE__ */ new Map();
    return new Map(
      value.flatMap(
        (entry) => Array.isArray(entry) && typeof entry[0] === "string" && typeof entry[1] === "string" ? [[entry[0], entry[1]]] : []
      )
    );
  } catch {
    return /* @__PURE__ */ new Map();
  }
}

// src/core/delivery/test-command-denied.ts
function testCommandDeniedMetaKey(worktreeId) {
  return worktreeMetaKey("testCommandDenied", worktreeId);
}
var testCommandDeniedRow = defineRow({
  name: "testCommandDenied",
  key: testCommandDeniedMetaKey,
  parse: (stored3) => typeof stored3 === "number" ? stored3 : null,
  stored: (value) => value,
  clear: "if-present",
  end: { clears: true },
  registration: {
    at: "opened",
    next: (o) => o.options.atStart === true ? CLEAR : KEEP
  },
  tell: { as: "outside", writer: "the hook before a tool call" }
});

// src/core/delivery/view-mark.ts
function viewMarkMetaKey(worktreeId) {
  return worktreeMetaKey("viewMark", worktreeId);
}
var viewMarkRow = defineRow({
  name: "viewMark",
  key: viewMarkMetaKey,
  parse: (stored3) => isRecord(stored3) && typeof stored3.mark === "number" && typeof stored3.at === "number" ? { mark: stored3.mark, at: stored3.at } : null,
  // The value as the writer built it: its bytes are the caller's (review 0.1.712 B2).
  stored: (value) => value,
  clear: "if-present",
  end: { clears: true },
  registration: {
    at: "seeded",
    next: ({ mark, at }) => mark === null ? CLEAR : { mark, at }
  },
  tell: { as: "hand", step: "plan" }
});

// src/core/delivery/turn.ts
function turnMetaKey(worktreeId) {
  return worktreeMetaKey("turn", worktreeId);
}
var START_IDLE = { turn: "idle", testFiles: [], newTestFiles: false };
var IN_TURN = { turn: "in-turn" };
function parse2(value) {
  if (!isRecord(value)) return START_IDLE;
  if (value.turn === "in-turn") return IN_TURN;
  const files = Array.isArray(value.testFiles) ? value.testFiles : [];
  const keys = isRecord(value.keys) ? Object.entries(value.keys).filter(
    (e) => typeof e[1] === "string" || e[1] === null
  ) : null;
  return {
    turn: "idle",
    testFiles: files.filter((f) => typeof f === "string"),
    newTestFiles: value.newTestFiles === true,
    ...keys === null ? {} : { keys: Object.fromEntries(keys) },
    ...typeof value.revision === "number" ? { revision: value.revision } : {},
    ...withHandoff(value.handoff)
  };
}
function withHandoff(value) {
  return isRecord(value) && typeof value.at === "number" ? { handoff: { at: value.at } } : {};
}
function stopHoldsOf(value) {
  const holds2 = isRecord(value) ? value.stopHolds : void 0;
  return typeof holds2 === "number" && Number.isInteger(holds2) && holds2 > 0 ? holds2 : 0;
}
var turnRow = defineRow({
  name: "turn",
  key: turnMetaKey,
  parse: parse2,
  stored: (value) => value,
  merge: (next, previous) => {
    const stopHolds2 = stopHoldsOf(previous);
    return stopHolds2 === 0 || !isRecord(next) ? next : { ...next, stopHolds: stopHolds2 };
  },
  clear: "write",
  end: { clears: true },
  registration: {
    at: "closing",
    next: ({ options }) => options.inTurn === true ? IN_TURN : CLEAR
  },
  tell: {
    as: "state",
    heard: (_at, current) => current().turn === "idle" ? IN_TURN : KEEP,
    silent: (at) => at.trim === null ? KEEP : at.trim,
    spoken: (at) => at.idle ? IN_TURN : KEEP
  }
});

// src/core/delivery/uncovered.ts
function uncoveredMetaKey(worktreeId) {
  return worktreeMetaKey("uncoveredTold", worktreeId);
}
var uncoveredToldRow = defineRow({
  name: "uncoveredTold",
  key: uncoveredMetaKey,
  parse: (stored3) => Array.isArray(stored3) ? stored3.filter((p) => typeof p === "string") : [],
  stored: (value) => value,
  clear: "if-present",
  end: {
    clears: true,
    parks: (value) => ({ uncovered: value })
  },
  registration: {
    at: "resumed",
    next: ({ resumed }) => resumed === null ? KEEP : resumed.uncovered.length > 0 ? resumed.uncovered : CLEAR
  },
  tell: { as: "outside", writer: "the hook after an edit" }
});

// src/core/status/stopping.ts
var BOUND_S = Math.round(HANDOFF_BOUND_MS / 1e3);

// src/core/status/status-detail.ts
var AGE_HOURS_FROM_MS = 2 * 36e5;

// src/core/delivery/prepared.ts
function endInOrder(items, end, undo) {
  for (const [i, item] of items.entries()) {
    try {
      end(item);
    } catch (error) {
      undo(items.slice(i + 1));
      throw error;
    }
  }
}

// src/core/daemon/log-file.ts
var DAEMON_LOG_MAX_BYTES = 4 * 1024 * 1024;

// src/core/presence/lock-events.ts
import { DatabaseSync as DatabaseSync10 } from "node:sqlite";

// src/harness/shared/hand-off.ts
var HandOff = class {
  #taken = [];
  #sending = [];
  /**
   * Takes `reports`, which wait for the verdict, the `close` of the store
   * they hold open, and with a daemon serving, what waits for their sent
   * writes (spec 021 D15).
   */
  take(reports, close, sent) {
    this.#taken.push({ reports, close, ...sent === void 0 ? {} : { sent } });
  }
  /**
   * Resolves once every write the verdicts sent to the daemon is written, or
   * failed: a failed one leaves its report owed. Never rejects.
   */
  async sent() {
    const sending = this.#sending;
    this.#sending = [];
    await Promise.allSettled(sending);
  }
  /** Whether a report waits for the verdict. */
  get pending() {
    return this.#taken.some((t) => t.reports.pending);
  }
  /** Commits every report taken, in order, and closes their stores; a failed commit abandons the rest. */
  commit() {
    this.#end((reports) => reports.commit());
  }
  /** Abandons every report taken and closes their stores. Never throws. */
  abandon() {
    this.#end((reports) => reports.abandon());
  }
  /**
   * Commits every report taken when `commit`, else abandons them. Never
   * throws: a failed commit rolled back, so its report stays owed and the
   * next eligible boundary tells it.
   */
  settle(commit) {
    if (!commit) {
      this.abandon();
      return;
    }
    try {
      this.commit();
    } catch {
    }
  }
  #end(verdict) {
    const taken = this.#taken;
    this.#taken = [];
    try {
      endInOrder(
        taken,
        (t) => endThenClose(t, verdict),
        (rest) => {
          for (const t of rest) endThenClose(t, (reports) => reports.abandon());
        }
      );
    } finally {
      for (const t of taken) if (t.sent !== void 0) this.#sending.push(t.sent());
    }
  }
};
function endThenClose(taken, end) {
  try {
    end(taken.reports);
  } finally {
    taken.close();
  }
}
var HAND_OFF_BOUND_MS = HOOK_TIMEOUT_MS;
function written(stream, text, boundMs) {
  return new Promise((resolve5, reject) => {
    const timer = setTimeout(() => reject(new Error("output not written in time")), boundMs);
    try {
      stream.write(text, (error) => {
        clearTimeout(timer);
        if (error) reject(error);
        else resolve5();
      });
    } catch (error) {
      clearTimeout(timer);
      reject(error);
    }
  });
}

// src/harness/shared/harness-process.ts
var SKIPPED = /* @__PURE__ */ new Set([
  "run",
  "sh",
  "dash",
  "bash",
  "zsh",
  "ksh",
  "mksh",
  "fish",
  "env",
  "nohup",
  "timeout"
]);
var MAX_HOPS = 4;
function findHarnessProcess(lookup = {}) {
  const read2 = lookup.read ?? readProcStat;
  const namespace = (lookup.namespace ?? pidNamespace)();
  if (namespace === null) return null;
  let pid = lookup.ppid ?? process.ppid;
  try {
    for (let hop = 0; hop < MAX_HOPS && pid > 1; hop++) {
      const stat = read2(pid);
      if (stat === null || stat.state === "Z" || stat.comm === "systemd") return null;
      if (!SKIPPED.has(stat.comm)) {
        return { pid, startTime: stat.startTime, pidNamespace: namespace };
      }
      pid = stat.ppid;
    }
  } catch {
    return null;
  }
  return null;
}

// src/core/delivery/format.ts
var SQUEAL_COMMAND = "squeal";

// src/harness/shared/primer-forms.ts
var PRIMER_FIRST = "checks in the background and tells you with your next tool call when one changes; a pass is silent.";
var FORM_TEXTS = {
  // For a harness that ships the squeal skill (Claude Code, Codex, Pi).
  skill: ({ cli, Cli }) => [
    "Read the squeal skill before you run or judge tests: it says what to do instead of a hand run, and with a failure you did not cause.",
    `${Cli("checks")} lists this repository's checks and when each runs; ${cli("status")} gives the current results.`
  ],
  // For a harness with no squeal skill (OpenCode): the skill's rules in words.
  "no-skill": ({ cli, Cli }) => [
    "Do not run the tests yourself to learn whether an edit broke something.",
    `A check that does not run after an edit: ${cli("run <check> --wait 60000")}.`,
    `A failure you did not cause, from load or a stopped service: ${cli("retry <file> --reason load|environment")}, then claim from that result.`,
    `Before you say you are done: ${cli("status --wait 60000")}.`,
    `${Cli("checks")} lists this repository's checks and when each runs.`
  ]
};
var UNNAMED_CLI = "These are commands of the CLI SQUEAL messages name.";

// src/harness/shared/primer.ts
var PRIMER_CAP_CHARS = 1500;
var PRIMER_OPENING = "Squeal runs this repository's ";
function primer(command = SQUEAL_COMMAND, options = {}) {
  const form = options.skill ?? true ? "skill" : "no-skill";
  const render = (naming) => {
    let named2 = false;
    const cli = (sub) => {
      if (naming === "none") return `\`${sub}\``;
      const full = naming === "every" || !named2;
      named2 = true;
      return full ? `\`${command} ${sub}\`` : `the CLI's \`${sub}\``;
    };
    const Cli = (sub) => {
      const text2 = cli(sub);
      return text2.startsWith("the ") ? `T${text2.slice(1)}` : text2;
    };
    return [
      `${PRIMER_OPENING}${PRIMER_FIRST}`,
      ...FORM_TEXTS[form]({ cli, Cli }),
      ...naming === "none" ? [UNNAMED_CLI] : []
    ].join(" ");
  };
  const namings = command === SQUEAL_COMMAND ? ["every"] : ["first", "none"];
  let text = "";
  for (const naming of namings) {
    text = render(naming);
    if (text.length <= PRIMER_CAP_CHARS) return text;
  }
  return text;
}
var PRIMER = primer();

// src/harness/opencode/bridge-verdict.ts
var VERDICT_SIGNAL = "SIGUSR2";
var ignore = () => {
};
function ignoreVerdictSignal() {
  if (!process.listeners(VERDICT_SIGNAL).includes(ignore)) process.on(VERDICT_SIGNAL, ignore);
}
function ackOf(request) {
  const ack = request?.ack;
  return typeof ack?.by === "number" && Number.isFinite(ack.by) ? { by: ack.by } : null;
}
function awaitSignal(boundMs) {
  let finish = () => {
  };
  const commit = new Promise((resolve5) => {
    const on = () => end(true);
    const timer = setTimeout(() => end(false), Math.max(0, boundMs));
    const end = (value) => {
      clearTimeout(timer);
      process.off(VERDICT_SIGNAL, on);
      resolve5(value);
    };
    finish = end;
    process.on(VERDICT_SIGNAL, on);
  });
  return { commit, cancel: () => finish(false) };
}

// src/harness/shared/traits.ts
function declareHarnessTraits(traits) {
  for (const tool of traits.editTools) {
    if (traits.readOnlyTools.has(tool)) {
      throw new Error(`Harness trait tool "${tool}" cannot be both an edit and read-only tool`);
    }
  }
  if (traits.waitingStop !== null) Object.freeze(traits.waitingStop);
  return Object.freeze(traits);
}

// src/harness/opencode/traits.ts
var OPENCODE_EDIT_TOOLS = /* @__PURE__ */ new Set(["edit", "write", "apply_patch"]);
var OPENCODE_READ_ONLY_TOOLS = /* @__PURE__ */ new Set([
  "read",
  "grep",
  "glob",
  "list",
  "webfetch",
  "websearch",
  "codesearch",
  "todoread",
  "todowrite",
  "skill",
  "question"
]);
var OPENCODE_TRAITS = declareHarnessTraits({
  waitingStop: null,
  registrationPrimer: false,
  skill: false,
  editTools: OPENCODE_EDIT_TOOLS,
  readOnlyTools: OPENCODE_READ_ONLY_TOOLS,
  shellTool: "bash",
  beforeTool: "every-call"
});

// src/harness/opencode/bridge.ts
function opencodeCommand(cli, node2 = process.execPath) {
  return `${shellWord(node2)} --disable-warning=ExperimentalWarning ${shellWord(cli)}`;
}
function bridgeDeps(module, host) {
  const cli = fileURLToPath(new URL("../cli/squeal.mjs", module));
  return {
    env: process.env,
    harness: OPENCODE_TRAITS,
    cli,
    command: opencodeCommand(cli),
    harnessProcess: () => findHarnessProcess({ ppid: host.pid })
  };
}
var ping = async () => ({ pong: true });
async function runBridge(stdin, module, kind, handler) {
  ignoreVerdictSignal();
  let handOff = null;
  try {
    const request = JSON.parse(stdin);
    if (request.kind !== kind) throw new Error(`not a ${kind} request`);
    const ack = ackOf(request);
    handOff = ack === null ? null : new HandOff();
    const deps = bridgeDeps(module, request);
    const answer = await handler(
      request,
      handOff === null ? deps : { ...deps, handOff }
    );
    if (ack === null || handOff === null || !handOff.pending) {
      process.stdout.write(JSON.stringify({ answer }));
      return;
    }
    await handOver(handOff, ack, `${JSON.stringify({ answer, held: true })}
`);
    await handOff.sent();
  } catch {
    handOff?.abandon();
    process.exitCode = 1;
  }
}
async function handOver(handOff, ack, line, out = process.stdout) {
  const bound = Math.min(ack.by - Date.now(), HAND_OFF_BOUND_MS);
  const verdict = awaitSignal(bound);
  try {
    await written(out, line, Math.max(0, bound));
  } catch {
    verdict.cancel();
    return handOff.abandon();
  }
  handOff.settle(await verdict.commit);
}
async function runEntry(module, kind, handler) {
  ignoreVerdictSignal();
  let stdin = "";
  try {
    stdin = readFileSync10(0, "utf8");
  } catch {
  }
  await runBridge(stdin, new URL(module), kind, handler);
}

// src/harness/opencode/entries/hooks/ping.ts
await runEntry(import.meta.url, "ping", ping);
