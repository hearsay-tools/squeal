import { createRequire as __squealCreateRequire } from "node:module";
const require = __squealCreateRequire(import.meta.url);

// src/harness/opencode/bridge.ts
import { readFileSync as readFileSync8 } from "node:fs";
import { fileURLToPath } from "node:url";

// src/core/fs/json.ts
function isRecord(value) {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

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

// src/core/keys/glob.ts
function globToRegExp(glob) {
  if (glob.startsWith("!")) throw new Error(`squeal: negated input glob is not supported: ${glob}`);
  if (glob.startsWith("/")) throw new Error(`squeal: input glob must be relative: ${glob}`);
  const source = glob.startsWith("./") ? glob.slice(2) : glob;
  return new RegExp(`^${compile(source, glob)}$`, "s");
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

// src/core/daemon/check-groups.ts
var CHECK_MOMENTS = ["edit", "pause", "stop", "commit", "manual"];
var CHECK_RUNNERS = ["vitest", "nodeTest", "pytest"];
var DEFAULT_GROUP_NAMES = ["tests", "slow"];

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
  runner: { tierSize: 4, backlogTierSize: 200, timeoutMs: 6e5, hostIdleMinutes: null },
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
  shared: { ref: null, lookAgain: { everySeconds: 30, forSeconds: 600 } },
  node: "project",
  requires: { commands: [] },
  remote: { allowed: true, needsRepository: [], alwaysLocal: [], setup: null }
};

// src/core/fs/errors.ts
function isMissing(error) {
  const code = error?.code;
  return code === "ENOENT" || code === "ENOTDIR" || code === "EISDIR";
}

// src/core/daemon/config-file.ts
var positiveInteger = (v) => Number.isInteger(v) && v > 0 ? null : "a positive integer";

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
var oneOf = (values) => must(`one of ${values.map((v) => `"${v}"`).join(", ")}`, (v) => values.includes(v));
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
var TEST_RULES = object({
  ...COMMON,
  runner: oneOf(CHECK_RUNNERS),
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
var setup = (value) => value === null || typeof value === "string" && insideRoot2(value) ? null : 'null or a repository-relative path to a script, such as ".squeal/remote-setup.sh"';
var REMOTE_SHAPE = {
  requires: { commands },
  remote: { allowed: boolean3, needsRepository, alwaysLocal, setup }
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
        (key) => !["project", "tests", "paths"].includes(key)
      );
      if (unknown.length) throw new Error(`unknown fields: ${unknown.join(", ")}`);
      if (typeof rule.project !== "string") throw new Error("project must be a string");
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
        paths: [...new Set(rule.paths.map(normalizeRuntimePath))].sort()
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
var boolean5 = (v) => typeof v === "boolean" ? null : "true or false";
var strings2 = (v) => Array.isArray(v) && v.every((s) => typeof s === "string") ? null : "an array of strings";
var inputs = (v) => {
  const isList = strings2(v) === null;
  if (!isList && !(isRecord(v) && Object.values(v).every((globs5) => strings2(globs5) === null))) {
    return "an array of strings, or an object from test-file glob to an array of strings";
  }
  const globs4 = isList ? v : Object.entries(v).flatMap(([test, input]) => [test, ...input]);
  return compiles(globs4);
};
var atLeastZero2 = (v) => isNumber2(v) && v >= 0 ? null : "a number >= 0";
var aboveZero3 = (v) => isNumber2(v) && v > 0 ? null : "a number > 0";
var orNull = (leaf) => (v) => {
  const expected = v === null ? null : leaf(v);
  return expected === null || typeof expected === "object" ? expected : `${expected}, or null`;
};
var oneOf2 = (...values) => (v) => values.includes(v) ? null : `one of ${values.map((s) => `"${s}"`).join(", ")}`;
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
  baseline: { onStart: oneOf2("lookup-then-run-missing", "lookup-only") },
  inputs,
  runtimeFiles,
  observe: { runtimeInputs: boolean5 },
  env: { allowlist: strings2 },
  runner: {
    tierSize: positiveInteger,
    backlogTierSize: positiveInteger,
    timeoutMs: orNull(positiveInteger),
    // Spec 021 D20.4 (row 021-26).
    hostIdleMinutes: orNull(hostIdleMinutes)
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
    rank: oneOf2("tokens", "duration"),
    // Spec 004 D2, D7 as amended 2026-10-18 (row 004-80).
    trigger: oneOf2("continuous", "idle"),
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
  ...CODE_SHAPE,
  ...LINT_SHAPE,
  ...SHARED_SHAPE,
  ...REMOTE_SHAPE,
  ...GATE_SHAPE,
  ...NODE_SHAPE
};
var UNSET_EXITS = {
  ...DEFAULT_POLICY,
  daemon: { ...DEFAULT_POLICY.daemon, idleExitMinutes: Number.NaN, unusedExitMinutes: Number.NaN }
};
function isNumber2(value) {
  return typeof value === "number" && Number.isFinite(value);
}

// src/core/store/mark.ts
import { DatabaseSync } from "node:sqlite";

// src/core/store/connection.ts
import { AsyncLocalStorage } from "node:async_hooks";
var slices = new AsyncLocalStorage();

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

// src/core/store/codec.ts
var CHECK_COLUMNS = "c.project AS check_project, c.test_path AS check_test_path, c.kind AS check_kind, c.full_name AS check_full_name";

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
import { readFileSync, realpathSync, statSync } from "node:fs";
import { dirname, join as join2, resolve } from "node:path";

// src/core/fs/paths.ts
import { isAbsolute as isAbsolute3, join, relative, sep } from "node:path";
function toRelative(root, abs) {
  const rel = relative(root, abs);
  if (rel === "" || rel === ".." || rel.startsWith(`..${sep}`) || isAbsolute3(rel)) return null;
  return sep === "/" ? rel : rel.split(sep).join("/");
}
function toAbsolute(root, rel) {
  return join(root, ...rel.split("/"));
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
    const dir = project.cwd === void 0 ? dirname(config) : toAbsolute(root, project.cwd);
    if (realPath(dir) !== cwd || realPath(dirname(config)) !== cwd) return [];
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
  const candidates = CONFIG_NAMES.map((name2) => join2(dir, name2)).filter(isFile);
  const manifest = join2(dir, "package.json");
  if (isFile(manifest)) {
    let parsed;
    try {
      parsed = JSON.parse(readFileSync(manifest, "utf8"));
    } catch {
      return false;
    }
    if (isRecord(parsed) && Object.hasOwn(parsed, "jest")) candidates.push(manifest);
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
  if (first?.includes("/") === true && resolve(dir, first) === join2(dir, "node_modules/.bin/jest"))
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
    const path = join2(listing.root, ref2.path);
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
    const manifest = JSON.parse(readFileSync(join2(dir, "package.json"), "utf8"));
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
import { join as join4, resolve as resolve3 } from "node:path";

// src/runners/pytest/environment/discover.ts
import { existsSync, readdirSync, readFileSync as readFileSync2, statSync as statSync2 } from "node:fs";
import { basename, dirname as dirname2, isAbsolute as isAbsolute4, join as join3, relative as relative2, resolve as resolve2 } from "node:path";
function projectDir(root, project) {
  return project.cwd === void 0 ? root : toAbsolute(root, project.cwd);
}
function discoverEnvironment(root, project) {
  const cwd = projectDir(root, project);
  if (project.python !== void 0) {
    const declared = resolve2(cwd, project.python);
    if (isDirectory(declared)) return found("declared", declared, join3(declared, "bin", "python"));
    if (existsSync(declared)) return found("declared", dirname2(dirname2(declared)), declared);
    const target = basename(declared).startsWith("python") ? dirname2(dirname2(declared)) : declared;
    return none(root, cwd, [declared], target);
  }
  const venv = join3(cwd, ".venv");
  if (existsSync(join3(venv, "pyvenv.cfg"))) return found("venv", venv, join3(venv, "bin", "python"));
  const pdm = pdmPython(root, cwd);
  if (pdm !== null) return found("pdm-python", dirname2(dirname2(pdm)), pdm);
  return none(root, cwd, [venv, join3(cwd, ".pdm-python")], venv);
}
function found(source, env, python) {
  return { kind: "found", source, env, python };
}
function pdmPython(root, cwd) {
  let text;
  try {
    text = readFileSync2(join3(cwd, ".pdm-python"), "utf8").trim();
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
  for (let dir = cwd; ; dir = dirname2(dir)) {
    dirs.push(dir);
    if (toRelative(root, dir) === null) break;
  }
  for (const dir of dirs) {
    const hit = LOCKFILES.find(([file]) => existsSync(join3(dir, file)));
    if (hit !== void 0)
      return { kind: "none", looked, command: hit[1], from: join3(dir, hit[0]) };
  }
  for (const dir of dirs) {
    const files = requirementsIn(dir).map((file) => join3(dir, file));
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
  const inEnv = (name2) => env !== null && first?.includes("/") === true && resolve3(dir, first) === join4(env, "bin", name2);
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
import { readFileSync as readFileSync4 } from "node:fs";
import { isAbsolute as isAbsolute5, join as join6, relative as relative3, resolve as resolve4 } from "node:path";

// src/core/daemon/runner.ts
import { readdirSync as readdirSync2, readFileSync as readFileSync3 } from "node:fs";
import { join as join5, posix as posix4 } from "node:path";

// src/core/types/runner-traits.ts
function declareTraits(stated = {}) {
  const { omittedTestFiles, slowWidth, tierWidth, tierPart, besideBacklog, backlogSlot: backlogSlot2 } = stated;
  const { focuses, lane } = stated;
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
    lane: (testFile) => lane?.(testFile) ?? ""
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
  return listsVitest(readManifest2(join5(root, "package.json")));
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
    return JSON.parse(readFileSync3(path, "utf8"));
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
    const hits = vitest.filter((ref2) => matchesFilter(join6(root, ref2.path), filter, root));
    if (hits.length === 0) return null;
    for (const ref2 of hits) selected2.add(ref2);
  }
  return vitest.filter((ref2) => selected2.has(ref2));
}
function matchesFilter(file, filter, root) {
  if (isAbsolute5(filter) && file.startsWith(filter)) return true;
  const testFile = relative3(root, file).toLocaleLowerCase();
  const rel = relative3(root, resolve4(root, filter));
  const relativePath = filter.endsWith("/") ? join6(rel, "/") : rel;
  return testFile.includes(filter.toLocaleLowerCase()) || testFile.includes(relativePath.toLocaleLowerCase());
}
function rootScripts(root) {
  try {
    const manifest = JSON.parse(readFileSync4(join6(root, "package.json"), "utf8"));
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

// src/core/lint/store/open.ts
import { DatabaseSync as DatabaseSync4 } from "node:sqlite";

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

// src/core/presence/heartbeat.ts
var DAEMON_START_GRACE_MS = 1e4;
var DAEMON_START_SLOW_MS = 6 * DAEMON_START_GRACE_MS;

// src/core/daemon/lock.ts
import { DatabaseSync as DatabaseSync5 } from "node:sqlite";

// src/core/daemon/test-pause.ts
import { channel } from "node:diagnostics_channel";
var TEST_PAUSE_CHANNEL = "squeal:test-pause";
var pauses = channel(TEST_PAUSE_CHANNEL);

// src/core/daemon/terminate.ts
import { readdirSync as readdirSync3, readFileSync as readFileSync5 } from "node:fs";
import { readFile } from "node:fs/promises";
var TICKS_PER_SECOND = 100;
var COMMAND_CHARS = 120;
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
      Number(readFileSync5("/proc/uptime", "utf8").split(" ")[0]) * TICKS_PER_SECOND
    );
  } catch {
    return 0;
  }
}

// src/core/presence/stored.ts
var SUCCESSOR_LOCK_WAIT_MS = 12e4;
var HANDOFF_BOUND_MS = SUCCESSOR_LOCK_WAIT_MS + 1e4;

// src/core/types/watcher.ts
var WATCHER_TIMINGS = {
  quietMs: 100,
  maxBatchMs: 500,
  reconcileIntervalMs: 3e4
};

// src/core/status/feed-late.ts
var FEED_LATE_MS = 2 * WATCHER_TIMINGS.reconcileIntervalMs;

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

// src/core/runner-host/remote/summary.ts
var NEXT_CHECK_TEXT = "disk measured again at the first run or wait from";
var FORCE_TEXT = "or at once after squeal remote sleep";
var NEXT_CHECK = new RegExp(`; ${NEXT_CHECK_TEXT} (\\S+?)(, ${FORCE_TEXT})?(?:;|$)`);

// src/core/status/remote-status.ts
var DORMANT_REASON = "dormant (starts on first code edit or squeal run)";
var DORMANT_UNLISTED = `tests not listed: remote ${DORMANT_REASON}`;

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
var LINT_KEYS = ["findings", "notDetermined", "running"];
var TOOL_KEYS = ["files", ...LINT_KEYS];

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
  clear: "write"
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

// src/core/retry/kept.ts
var ASKED_KEY_MS = 7 * 24 * 60 * 60 * 1e3;

// src/core/state/before-edits.ts
function registeredKeysMetaKey(worktreeId) {
  return worktreeMetaKey("registeredKeys", worktreeId);
}
var registeredKeysRow = defineOwnRow({
  name: "registeredKeys",
  key: registeredKeysMetaKey,
  holds: (store, worktreeId, slotName) => Object.hasOwn(read(store, worktreeId).slots, slotName)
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
  clear: "if-present"
});
var registeredLeftRow = defineOwnRow({
  name: "registeredLeft",
  key: parkedMetaKey,
  holds: (store, worktreeId, slotName) => Object.hasOwn(readAll(store, parkedMetaKey(worktreeId)), slotName)
});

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

// src/core/delivery/commit-told.ts
function commitToldMetaKey(worktreeId) {
  return worktreeMetaKey("commitTold", worktreeId);
}
var commitToldRow = defineRow({
  name: "commitTold",
  key: commitToldMetaKey,
  parse: (stored3) => typeof stored3 === "string" ? stored3 : null,
  stored: (value) => value,
  clear: "if-present"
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
  clear: "write"
});

// src/core/slow/rank.ts
var MAX_READ_BYTES = 1024 * 1024;

// src/core/delivery/harness-process.ts
import { readFileSync as readFileSync6, readlinkSync } from "node:fs";
function readProcStat(pid) {
  let text;
  try {
    text = readFileSync6(`/proc/${pid}/stat`, "utf8");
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
function harnessMetaKey(worktreeId) {
  return worktreeMetaKey("harnessProcess", worktreeId);
}
var harnessProcessRow = defineRow({
  name: "harnessProcess",
  key: harnessMetaKey,
  parse: (stored3) => toHarness(stored3) ?? null,
  stored: (value) => value,
  clear: "write"
});
function toHarness(value) {
  if (!isRecord(value)) return void 0;
  const { pid, startTime, pidNamespace: pidNamespace2 } = value;
  return typeof pid === "number" && typeof startTime === "number" && typeof pidNamespace2 === "string" ? { pid, startTime, pidNamespace: pidNamespace2 } : void 0;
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

// src/core/daemon/outlived.ts
import { execFile } from "node:child_process";
import { readdirSync as readdirSync4, readFileSync as readFileSync7 } from "node:fs";
import { readFile as readFile2 } from "node:fs/promises";
import { promisify as promisify2 } from "node:util";

// src/runners/process/recorders.ts
var UNOBSERVED = JSON.stringify({ out: "" });

// src/core/daemon/outlived.ts
var PF_EXITING = 4;
var CHUNK = 64;
function procRow(pid) {
  let text;
  try {
    text = readFileSync7(`/proc/${pid}/stat`, "latin1");
  } catch {
    return null;
  }
  const fields = text.slice(text.lastIndexOf(")") + 2).split(" ");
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

// src/core/capacity/pool.ts
var MARK_REFRESH_MS = SLOT_WAITER_FRESH_MS / 3;

// src/core/scheduler/capacity.ts
var CAPACITY_RECHECK_MS = 2e3;

// src/core/scheduler/pool-wait.ts
var ASKS_AGAIN = `the daemon asks again every ${CAPACITY_RECHECK_MS / 1e3} s`;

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
  clear: "write"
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
  clear: "write"
});

// src/core/waiter-lock/waiter-lock.ts
import { DatabaseSync as DatabaseSync8 } from "node:sqlite";

// src/core/delivery/consumer-version.ts
function versionMetaKey(worktreeId) {
  return worktreeMetaKey("consumerVersion", worktreeId);
}
var consumerVersionRow = defineRow({
  name: "consumerVersion",
  key: versionMetaKey,
  parse: (stored3) => typeof stored3 === "string" ? stored3 : null,
  stored: (value) => value,
  clear: "write"
});

// src/core/delivery/hold-told.ts
function holdToldMetaKey(worktreeId) {
  return worktreeMetaKey("holdTold", worktreeId);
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
  clear: "write"
});

// src/core/delivery/leaving.ts
function leavingMetaKey(worktreeId) {
  return worktreeMetaKey("leaving", worktreeId);
}
var leavingRow = defineRow({
  name: "leaving",
  key: leavingMetaKey,
  parse: (stored3) => isRecord(stored3) && typeof stored3.at === "number" ? { at: stored3.at } : null,
  stored: (value) => value,
  clear: "if-present"
});

// src/core/delivery/liveness.ts
function livenessMetaKey(worktreeId) {
  return worktreeMetaKey("livenessTold", worktreeId);
}
var livenessToldRow = defineRow({
  name: "livenessTold",
  key: livenessMetaKey,
  parse: readTold2,
  stored: (value) => value,
  clear: "write"
});
function revisionMetaKey(worktreeId) {
  return worktreeMetaKey("revisionTold", worktreeId);
}
var revisionToldRow = defineRow({
  name: "revisionTold",
  key: revisionMetaKey,
  parse: (stored3) => typeof stored3 === "number" ? stored3 : null,
  stored: (value) => value,
  clear: "write"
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
  clear: "write"
});
function groupsToldMetaKey(worktreeId) {
  return worktreeMetaKey("groupTiersTold", worktreeId);
}
var groupTiersToldRow = defineRow({
  name: "groupTiersTold",
  key: groupsToldMetaKey,
  parse: (stored3) => typeof stored3 === "string" ? stored3 : null,
  stored: (value) => value,
  clear: "write"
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
  clear: "if-present"
});

// src/core/delivery/turn.ts
function turnMetaKey(worktreeId) {
  return worktreeMetaKey("turn", worktreeId);
}
var START_IDLE = { turn: "idle", testFiles: [], newTestFiles: false };
var IN_TURN = { turn: "in-turn" };
function parse(value) {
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
  parse,
  stored: (value) => value,
  merge: (next, previous) => {
    const stopHolds2 = stopHoldsOf(previous);
    return stopHolds2 === 0 || !isRecord(next) ? next : { ...next, stopHolds: stopHolds2 };
  },
  clear: "write"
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
  clear: "if-present"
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

// src/core/delivery/registration-owed.ts
function registrationOwedMetaKey(worktreeId) {
  return worktreeMetaKey("registrationOwed", worktreeId);
}
var registrationOwedRow = defineRow({
  name: "registrationOwed",
  key: registrationOwedMetaKey,
  parse: (stored3) => isRecord(stored3) && typeof stored3.primer === "boolean" ? { primer: stored3.primer } : null,
  stored: (value) => value,
  clear: "if-present"
});

// src/core/status/open.ts
import { DatabaseSync as DatabaseSync9 } from "node:sqlite";
var SLEEP = new Int32Array(new SharedArrayBuffer(4));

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
    stdin = readFileSync8(0, "utf8");
  } catch {
  }
  await runBridge(stdin, new URL(module), kind, handler);
}

// src/harness/opencode/entries/hooks/ping.ts
await runEntry(import.meta.url, "ping", ping);
