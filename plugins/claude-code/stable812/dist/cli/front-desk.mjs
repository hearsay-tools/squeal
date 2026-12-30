import { createRequire as __squealCreateRequire } from "node:module";
const require = __squealCreateRequire(import.meta.url);

// src/core/daemon/front-desk.ts
import { parentPort } from "node:worker_threads";

// src/core/types/common.ts
var PAYLOAD_SCHEMA_VERSION = 1;

// src/core/daemon/commit-desk.ts
var FIRST = { setup: { phase: "install" }, asks: [] };
var CommitDesk = class {
  #snapshot = FIRST;
  #forwarded = /* @__PURE__ */ new Set();
  /** Row 023-94: the wakes forwarded; the main thread ends them in this order. */
  #wakes = 0;
  /** The worker loads this file with types stripped: no parameter properties. */
  #forward;
  #forwardWake;
  /** `forwardWake`, row 023-94: a wake's way to the main thread; absent, a wake ends never. */
  constructor(forward, forwardWake = () => {
  }) {
    this.#forward = forward;
    this.#forwardWake = forwardWake;
  }
  /** Row 023-94: forwards a wake to the main thread and answers its number at once. */
  wake() {
    this.#wakes += 1;
    this.#forwardWake({ type: "commit-wake" });
    return {
      schemaVersion: PAYLOAD_SCHEMA_VERSION,
      ok: true,
      type: "commit-wake",
      wake: this.#wakes
    };
  }
  /** The main thread's snapshot, at each change. */
  set(snapshot) {
    this.#snapshot = snapshot;
    for (const ask of snapshot.asks) this.#forwarded.delete(ask.owner);
  }
  ask(request) {
    const known = this.#snapshot.asks.some((ask) => ask.owner === request.owner);
    if (!known && !this.#forwarded.has(request.owner)) {
      this.#forwarded.add(request.owner);
      this.#forward(request);
    }
    return {
      schemaVersion: PAYLOAD_SCHEMA_VERSION,
      ok: true,
      type: "commit-ask",
      owner: request.owner
    };
  }
  read(request) {
    const waiting = [...this.#forwarded].map(
      (owner) => ({
        owner,
        phase: "waiting",
        files: [],
        readers: {},
        problems: []
      })
    );
    const { owners } = request;
    const asks = [...this.#snapshot.asks, ...waiting].filter(
      (ask) => owners === void 0 || owners.includes(ask.owner)
    );
    return {
      schemaVersion: PAYLOAD_SCHEMA_VERSION,
      ok: true,
      type: "commit-read",
      setup: this.#snapshot.setup,
      asks,
      ...this.#snapshot.incomplete === void 0 ? {} : { incomplete: this.#snapshot.incomplete },
      ...this.#snapshot.wakesEnded === void 0 ? {} : { wakesEnded: this.#snapshot.wakesEnded },
      ...this.#snapshot.openFailed === void 0 ? {} : { openFailed: this.#snapshot.openFailed }
    };
  }
};

// src/core/daemon/request-desk.ts
import { randomUUID as randomUUID3 } from "node:crypto";

// src/core/types/daemon.ts
function daemonIncarnation(daemon) {
  if (daemon?.token === void 0) return null;
  return `${daemon.squealVersion}@${daemon.startedAt}#${daemon.token}`;
}

// src/core/daemon/keep-protocol.ts
var MAX_RECORDS = 1e5;
var OUTCOMES = /* @__PURE__ */ new Set(["pass", "fail", "skip"]);
var PHASES = /* @__PURE__ */ new Set(["load", "after-tests", "setup"]);
var STAGES = /* @__PURE__ */ new Set(["body", "hook", "timeout", "other"]);
var RECORD_FIELDS = [
  "check",
  "key",
  "outcome",
  "durationMs",
  "location",
  "fingerprint",
  "summary",
  "errors",
  "provenance"
];
function parseKeep(request) {
  const { id, worktreeId, storeSchema } = request;
  if (!isText(id) || id.length > 128)
    return '"id" must be a non-empty string of 128 characters at most';
  if (!isText(worktreeId)) return '"worktreeId" must be a non-empty string';
  if (!Number.isInteger(storeSchema)) return '"storeSchema" must be an integer';
  const write = parseKeepWrite(request.write, worktreeId);
  if (typeof write === "string") return write;
  return {
    type: "keep",
    id,
    worktreeId,
    storeSchema,
    write
  };
}
function parseKeepWrite(value, worktreeId) {
  if (!isFields(value)) return '"write" must be an object';
  switch (value.kind) {
    case "coverage": {
      const extra = unknownField(value, ["kind", "key", "record"]);
      if (extra !== null) return `"write.${extra}" is not a field of a coverage write`;
      if (!isKey(value.key)) return '"write.key" must be a result key';
      const record = coverageRecord(value.record);
      if (record !== null) return `"write.record" ${record}`;
      return { kind: "coverage", key: value.key, record: value.record };
    }
    case "results":
      return parseResults(value, worktreeId);
    case "seen":
      return parseSeen(value);
    default:
      return '"write.kind" must be "coverage", "results" or "seen"';
  }
}
function parseSeen(value) {
  const extra = unknownField(value, ["kind", "seen"]);
  if (extra !== null) return `"write.${extra}" is not a field of a seen write`;
  const { seen } = value;
  if (!Array.isArray(seen) || seen.length === 0 || seen.length > MAX_RECORDS) {
    return `"write.seen" must be a list of 1 to ${MAX_RECORDS} test files' reads`;
  }
  for (const [at, one] of seen.entries()) {
    const why = seenReads(one);
    if (why !== null) return `"write.seen[${at}]" ${why}`;
  }
  return { kind: "seen", seen };
}
function seenReads(value) {
  if (!isFields(value)) return "must be an object";
  const extra = unknownField(value, ["ref", "add", "direct", "modules"]);
  if (extra !== null) return `has the unknown field "${extra}"`;
  const { ref } = value;
  if (!isFields(ref) || typeof ref.project !== "string" || !isPath(ref.path) || unknownField(ref, ["project", "path"]) !== null) {
    return '"ref" must name a project and a test file';
  }
  for (const field of ["add", "direct", "modules"]) {
    if (!isPathList(value[field])) return `"${field}" must be a list of relative paths`;
  }
  return null;
}
function parseResults(value, worktreeId) {
  const extra = unknownField(value, ["kind", "key", "records", "paths", "environmentFiles"]);
  if (extra !== null) return `"write.${extra}" is not a field of a results write`;
  const { key, records, paths, environmentFiles } = value;
  if (!isKey(key)) return '"write.key" must be a result key';
  if (!isPathList(paths)) return '"write.paths" must be a list of relative paths';
  if (!isPathList(environmentFiles))
    return '"write.environmentFiles" must be a list of relative paths';
  if (!Array.isArray(records) || records.length === 0 || records.length > MAX_RECORDS) {
    return `"write.records" must be a list of 1 to ${MAX_RECORDS} results`;
  }
  const seen = /* @__PURE__ */ new Set();
  for (const [at, record] of records.entries()) {
    const why = resultRecord(record, key, worktreeId);
    if (why !== null) return `"write.records[${at}]" ${why}`;
    const other = otherFileOrRun(record, records[0]);
    if (other !== null) return `"write.records[${at}]" is ${other}`;
    const id = JSON.stringify(record.check);
    if (seen.has(id)) return `"write.records[${at}]" repeats a check`;
    seen.add(id);
  }
  return {
    kind: "results",
    key,
    records,
    paths,
    environmentFiles
  };
}
function otherFileOrRun(record, first) {
  const { check, provenance } = record;
  if (check.project !== first.check.project || check.testPath !== first.check.testPath) {
    return "another test file's";
  }
  const fields = ["worktreeId", "revision", "commit", "dirty", "runId", "recordedAt"];
  return fields.every((f) => provenance[f] === first.provenance[f]) ? null : "another run's";
}
function resultRecord(value, key, worktreeId) {
  if (!isFields(value)) return "must be an object";
  const extra = unknownField(value, RECORD_FIELDS);
  if (extra !== null) return `has the unknown field "${extra}"`;
  const check = checkId(value.check);
  if (check !== null) return `"check" ${check}`;
  if (value.key !== key) return "is at another key";
  if (!OUTCOMES.has(value.outcome)) return '"outcome" must be pass, fail or skip';
  if (!isCount(value.durationMs, true)) return '"durationMs" must be a duration';
  if (value.location !== null && !isLocation(value.location))
    return '"location" must be a location or null';
  if (!isTextOrNull(value.fingerprint)) return '"fingerprint" must be a string or null';
  if (!isTextOrNull(value.summary)) return '"summary" must be a string or null';
  if (!Array.isArray(value.errors)) return '"errors" must be a list';
  for (const [at, error] of value.errors.entries()) {
    const why = checkError(error);
    if (why !== null) return `"errors[${at}]" ${why}`;
  }
  return gateProvenance(value.provenance, worktreeId);
}
function checkId(value) {
  if (!isFields(value)) return "must be an object";
  const { kind, project, testPath, fullName } = value;
  if (typeof project !== "string" || !isPath(testPath))
    return "must name a project and a test file";
  if (kind === "file")
    return unknownField(value, ["kind", "project", "testPath"]) === null ? null : "has an unknown field";
  if (kind !== "test") return 'must be of kind "test" or "file"';
  if (typeof fullName !== "string") return '"fullName" must be a string';
  return unknownField(value, ["kind", "project", "testPath", "fullName"]) === null ? null : "has an unknown field";
}
function checkError(value) {
  return errorFields(value) ?? evidenceError(value);
}
function errorFields(value) {
  if (!isFields(value)) return "must be an object";
  const fields = [
    "name",
    "message",
    "stack",
    "location",
    "diff",
    "loadAverage",
    "code",
    "causes",
    "phase",
    "recorder",
    "stage",
    "assertionEvidence"
  ];
  const extra = unknownField(value, fields);
  if (extra !== null) return `has the unknown field "${extra}"`;
  const { name, message, stack, location: location2, diff, loadAverage, code, causes, phase: phase2, recorder } = value;
  if (typeof name !== "string" || typeof message !== "string")
    return "must have a name and a message";
  if (!isTextOrNull(stack) || !isTextOrNull(diff))
    return '"stack" and "diff" must be strings or null';
  if (location2 !== null && !isLocation(location2)) return '"location" must be a location or null';
  if (loadAverage !== void 0 && !isCount(loadAverage, true))
    return '"loadAverage" must be a number';
  if (code !== void 0 && typeof code !== "string") return '"code" must be a string';
  if (recorder !== void 0 && typeof recorder !== "string") return '"recorder" must be a string';
  if (phase2 !== void 0 && !PHASES.has(phase2))
    return '"phase" must be load, after-tests or setup';
  if (causes === void 0) return null;
  const valid = (c) => isFields(c) && typeof c.message === "string" && (c.code === void 0 || typeof c.code === "string") && unknownField(c, ["message", "code"]) === null;
  return Array.isArray(causes) && causes.every(valid) ? null : '"causes" must be a list of causes';
}
function evidenceError(value) {
  if (value.stage !== void 0 && !STAGES.has(value.stage))
    return '"stage" must be body, hook, timeout or other';
  if (value.assertionEvidence !== void 0 && value.assertionEvidence !== true)
    return '"assertionEvidence" must be true';
  return null;
}
function gateProvenance(value, worktreeId) {
  if (!isFields(value)) return '"provenance" must be an object';
  const fields = ["worktreeId", "revision", "commit", "dirty", "runId", "recordedAt"];
  if (unknownField(value, fields) !== null) return '"provenance" has an unknown field';
  const { revision, commit, dirty, runId, recordedAt } = value;
  if (value.worktreeId !== worktreeId) return '"provenance.worktreeId" must be this worktree';
  if (!isCount(revision, false)) return '"provenance.revision" must be a revision';
  if (commit !== null && !(typeof commit === "string" && /^[0-9a-f]{40,64}$/.test(commit))) {
    return '"provenance.commit" must be a commit or null';
  }
  if (typeof dirty !== "boolean") return '"provenance.dirty" must be true or false';
  if (typeof runId !== "string" || !/^gate-[0-9a-f-]{36}$/.test(runId))
    return '"provenance.runId" must be a gate run';
  if (!isCount(recordedAt, false)) return '"provenance.recordedAt" must be a time';
  return null;
}
function coverageRecord(value) {
  if (!isFields(value) || value.v !== 1) return "must be a version 1 coverage record";
  if (unknownField(value, ["v", "sources", "unread"]) !== null) return "has an unknown field";
  if (!isPathList(value.unread)) return '"unread" must be a list of relative paths';
  if (!Array.isArray(value.sources)) return '"sources" must be a list';
  for (const [at, source] of value.sources.entries()) {
    if (!isFields(source)) return `"sources[${at}]" must be an object`;
    if (unknownField(source, ["path", "blob", "lines", "covered", "functions"]) !== null) {
      return `"sources[${at}]" has an unknown field`;
    }
    const { path, blob, lines, covered, functions } = source;
    if (!isPath(path)) return `"sources[${at}].path" must be a relative path`;
    if (typeof blob !== "string" || !/^[0-9a-f]{40,64}$/.test(blob)) {
      return `"sources[${at}].blob" must be a blob id`;
    }
    if (!isBase64(lines) || !isBase64(covered)) return `"sources[${at}]" lines must be bitsets`;
    if (!Array.isArray(functions) || !functions.every(isFunctionSpan)) {
      return `"sources[${at}].functions" must be a list of spans`;
    }
  }
  return null;
}
function isFunctionSpan(value) {
  return Array.isArray(value) && value.length === 5 && value.slice(0, 4).every((n) => isCount(n, false)) && (value[4] === 0 || value[4] === 1);
}
function isLocation(value) {
  return isFields(value) && isPath(value.path) && isCount(value.line, false) && isCount(value.column, false) && unknownField(value, ["path", "line", "column"]) === null;
}
function unknownField(value, known) {
  return Object.keys(value).find((field) => !known.includes(field)) ?? null;
}
function isFields(value) {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}
function isText(value) {
  return typeof value === "string" && value.length > 0;
}
function isTextOrNull(value) {
  return value === null || typeof value === "string";
}
function isCount(value, fraction) {
  if (typeof value !== "number" || !Number.isFinite(value) || value < 0) return false;
  return fraction || Number.isInteger(value);
}
function isKey(value) {
  return typeof value === "string" && /^[0-9a-f]{64}$/.test(value);
}
function isPath(value) {
  return isText(value) && !value.startsWith("/") && !value.includes("\0");
}
function isPathList(value) {
  return Array.isArray(value) && value.every(isPath);
}
function isBase64(value) {
  return typeof value === "string" && /^[A-Za-z0-9+/]*={0,2}$/.test(value);
}

// src/core/daemon/run-group.ts
import { randomUUID } from "node:crypto";
var GROUP_NOT_SUPPORTED = "squeal run <group> is not supported by this daemon, which predates check groups; `squeal stop`, then `squeal start`, starts the installed version";
var NARROW_NOT_SUPPORTED = "squeal run <group> <path>... is not supported by this daemon, which predates narrow runs, and it ran nothing; `squeal stop`, then `squeal start`, starts the installed version";
var MainSteps = class {
  #running = /* @__PURE__ */ new Map();
  set(operation, since) {
    if (since === null) this.#running.delete(operation);
    else this.#running.set(operation, since);
  }
  current() {
    let oldest = null;
    for (const [operation, since] of this.#running) {
      if (oldest === null || since < oldest.since) oldest = { operation, since };
    }
    return oldest;
  }
};
function groupRequests(requestGroup, max, step = () => null, now = Date.now) {
  const requests = /* @__PURE__ */ new Map();
  const holderOf = (request) => {
    const { held } = request;
    if (request.requested !== null || request.unknown || request.error !== null) return null;
    const at = now();
    const since = (from) => Math.max(0, at - from);
    const running = step();
    const stepped = {
      step: running === null ? null : { operation: running.operation, heldMs: since(running.since) }
    };
    if (held === void 0) return { kind: "unanswered", heldMs: since(request.at), ...stepped };
    if (held === null) return { kind: "unknown", ...stepped };
    if (held.kind === "startup") return { kind: "startup", heldMs: since(held.since), ...stepped };
    if (held.kind === "listing") return { ...held, ...stepped };
    const { operation } = held;
    return { kind: "scheduler", operation, heldMs: since(held.since), ...stepped };
  };
  const answer2 = (requestId, request) => {
    const { requested } = request;
    return {
      schemaVersion: PAYLOAD_SCHEMA_VERSION,
      ok: true,
      type: "run-group",
      requestId,
      group: request.group,
      requested: requested === null ? null : {
        revision: requested.revision,
        queued: requested.queued,
        // Row 011-325: the id of its covered files, when the scheduler recorded them.
        ...requested.coveredId === void 0 ? {} : { coveredId: requested.coveredId },
        // Row 011-324: why it queued nothing, while an install is awaited.
        ...requested.installWait === void 0 ? {} : { installWait: requested.installWait }
      },
      unknown: request.unknown,
      error: request.error,
      holder: holderOf(request),
      ...requested?.narrow === void 0 ? {} : { narrow: requested.narrow }
    };
  };
  return {
    start(group, paths, options) {
      const requestId = randomUUID();
      const request = {
        group,
        paths,
        at: now(),
        requested: null,
        unknown: false,
        error: null,
        held: void 0
      };
      requests.set(requestId, request);
      for (const old of requests.keys()) {
        if (requests.size <= max) break;
        requests.delete(old);
      }
      const held = (holder) => {
        request.held = holder;
      };
      const missing = new Error(paths === void 0 ? GROUP_NOT_SUPPORTED : NARROW_NOT_SUPPORTED);
      (requestGroup?.(group, held, paths, options) ?? Promise.reject(missing)).then(
        (requested) => {
          if (requested === null) request.unknown = true;
          else request.requested = requested;
        },
        (error) => {
          request.error = error instanceof Error ? error.message : String(error);
        }
      );
      return answer2(requestId, request);
    },
    status(requestId) {
      const request = requests.get(requestId);
      return request === void 0 ? null : answer2(requestId, request);
    },
    // Review wave-23 B2: the narrow requests still waiting for the scheduler, for `ping`.
    recorded() {
      const waiting = [...requests].filter(
        ([, r]) => r.paths !== void 0 && holderOf(r) !== null
      );
      return waiting.map(([requestId, r]) => ({ requestId, group: r.group, paths: r.paths ?? [] }));
    }
  };
}

// src/core/daemon/requests-port.ts
var NO_EXEC = "this daemon runs no squeal exec";
var PORT_METHODS = {
  onActivity: { kind: "tell" },
  onNudge: { kind: "tell" },
  onStop: { kind: "tell" },
  onStepDown: { kind: "tell" },
  commitAsk: { kind: "tell" },
  requestRetries: { kind: "send" },
  requestPromotion: { kind: "send" },
  requestFocus: { kind: "send" },
  requestResume: { kind: "send" },
  requestFullSuite: { kind: "ask" },
  requestSlowSuite: { kind: "ask" },
  requestSync: { kind: "ask" },
  requestGroup: { kind: "ask", missing: GROUP_NOT_SUPPORTED },
  requestHold: { kind: "ask", missing: "this daemon cannot hold" },
  requestRemoteSleep: { kind: "ask", missing: "this daemon has no remote lane to sleep" },
  requestExecBegin: { kind: "ask", missing: NO_EXEC },
  requestExecEnd: { kind: "ask", missing: NO_EXEC },
  requestWrite: { kind: "ask", missing: "this daemon takes no writes" },
  requestImport: { kind: "ask", missing: "this daemon takes no imports" },
  requestKeep: { kind: "ask", missing: "this daemon takes no kept files" }
};

// src/core/daemon/run-slow.ts
var SLOW_NOT_SUPPORTED = "run --slow is not supported by this daemon";

// src/core/daemon/socket-request-builders.ts
import { randomUUID as randomUUID2 } from "node:crypto";
var MAX_REQUESTS = 32;
function errorResponse(error) {
  return { schemaVersion: PAYLOAD_SCHEMA_VERSION, ok: false, error };
}
function createSocketState(sessions) {
  return { sessions, remembered: /* @__PURE__ */ new Map() };
}
function bucketOf(state, key) {
  let bucket = state.remembered.get(key);
  if (bucket === void 0) {
    bucket = /* @__PURE__ */ new Map();
    state.remembered.set(key, bucket);
  }
  return bucket;
}
function remember(requests, requestId, entry) {
  requests.set(requestId, entry);
  for (const old of requests.keys()) {
    if (requests.size <= MAX_REQUESTS) break;
    requests.delete(old);
  }
}
function session(entry) {
  return entry;
}
function bare(type) {
  return () => ({ type });
}
function statusParser(type) {
  return (raw) => {
    if (typeof raw.requestId !== "string") return '"requestId" must be a string';
    return { type, requestId: raw.requestId };
  };
}
function remembered(spec) {
  return {
    parse: spec.parse,
    handle(request, context, state) {
      if (spec.stopping === "refuse" && context.phase() === "stopping") {
        return errorResponse("daemon is stopping");
      }
      const fn = context[spec.method];
      if (fn === void 0 && spec.absent !== void 0 && "now" in spec.absent) {
        return errorResponse(spec.absent.now);
      }
      if (spec.activity) context.onActivity();
      const requestId = randomUUID2();
      const settled = { value: null, error: null };
      remember(bucketOf(state, spec.type), requestId, {
        answer: (ctx) => spec.answer(requestId, settled, ctx)
      });
      const pending = fn !== void 0 ? spec.call(fn, request) : Promise.reject(
        new Error(
          spec.absent !== void 0 && "later" in spec.absent ? spec.absent.later : `missing ${String(spec.method)}`
        )
      );
      pending.then(
        (value) => {
          settled.value = value;
        },
        (error) => {
          settled.error = error instanceof Error ? error.message : String(error);
        }
      );
      return spec.answer(requestId, settled, context);
    }
  };
}
function statusOf(target) {
  return {
    parse: statusParser(`${target}-status`),
    handle(request, context, state) {
      const { requestId } = request;
      const entry = state.remembered.get(target)?.get(requestId);
      if (entry === void 0) return errorResponse(`unknown request id ${requestId}`);
      return entry.answer(context);
    }
  };
}
function signal(spec) {
  return {
    parse: spec.parse,
    handle(request, context) {
      const fn = context[spec.method];
      if (fn === void 0 && spec.absent !== void 0) {
        return errorResponse(spec.absent.now);
      }
      if (spec.activity) context.onActivity();
      if (fn !== void 0) {
        const out = spec.call(fn, request);
        if (out !== null && typeof out === "object" && "catch" in out && typeof out.catch === "function") {
          out.catch(() => {
          });
        }
      }
      return { schemaVersion: PAYLOAD_SCHEMA_VERSION, ok: true, type: spec.type };
    }
  };
}

// src/core/fs/json.ts
function isRecord(value) {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

// src/core/daemon/version.ts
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

// src/core/daemon/write-protocol.ts
import { isAbsolute } from "node:path";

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
function worktreeMetaKey(row, worktreeId) {
  return `${WORKTREE_META_ROWS[row].prefix}${worktreeId}`;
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

// src/core/store/repos/states.ts
var SELECT_STATES = `SELECT s.*, ${CHECK_COLUMNS} FROM known_states s JOIN checks c ON c.id = s.check_id`;

// src/core/daemon/write-batch.ts
function parseBatch(value) {
  if (typeof value !== "object" || value === null) return '"batch" must be an object';
  const { sqls, rows } = value;
  if (!Array.isArray(sqls) || !sqls.every((s) => typeof s === "string")) {
    return '"batch.sqls" must be a list of strings';
  }
  for (const sql of sqls) {
    const refused = refusedStatement(sql);
    if (refused !== null) return refused;
  }
  if (!Array.isArray(rows)) return '"batch.rows" must be a list';
  for (const row of rows) {
    if (!Array.isArray(row) || !isIndex(row[0], sqls.length) || !row.slice(1).every(isParam)) {
      return '"batch.rows" must hold [statement index, ...parameters]';
    }
  }
  return { sqls, rows };
}
function isIndex(value, length) {
  return Number.isInteger(value) && value >= 0 && value < length;
}
function isParam(value) {
  if (value === null || typeof value === "string") return true;
  if (typeof value === "number") return Number.isFinite(value);
  if (typeof value !== "object") return false;
  const keys = Object.keys(value);
  const record = value;
  if (keys.length !== 1) return false;
  if (keys[0] === "bigint")
    return typeof record.bigint === "string" && /^-?\d+$/.test(record.bigint);
  return keys[0] === "bytes" && typeof record.bytes === "string";
}
var WRITES = /* @__PURE__ */ new Set(["INSERT", "REPLACE", "UPDATE", "DELETE"]);
var CONFLICTS = /* @__PURE__ */ new Set(["ROLLBACK", "ABORT", "REPLACE", "FAIL", "IGNORE"]);
function refusedStatement(sql) {
  const tokens = tokenize(sql);
  if (tokens === null) return "a statement has an unterminated quote or comment";
  const first = tokens[0];
  if (first?.kind !== "word" || !WRITES.has(first.upper)) {
    return `only INSERT, REPLACE, UPDATE and DELETE are written, not ${JSON.stringify(sql.trim().slice(0, 40))}`;
  }
  const end = tokens.findIndex((t) => t.kind === "end");
  if (end >= 0 && tokens.slice(end + 1).some((t) => t.kind !== "end")) {
    return "one statement per entry: a statement follows the first";
  }
  const table = targetOf(tokens);
  if (table === null) return `no table named in ${JSON.stringify(sql.trim().slice(0, 40))}`;
  if (table.qualified) return `a table named with its schema is not written: ${table.name}`;
  if (table.name.toLowerCase().startsWith("sqlite_")) {
    return `SQLite's own table ${table.name} is not written`;
  }
  return null;
}
function targetOf(tokens) {
  const upper = (i) => tokens[i]?.kind === "word" ? tokens[i]?.upper ?? "" : "";
  const verb = upper(0);
  let at = 1;
  if ((verb === "INSERT" || verb === "UPDATE") && upper(at) === "OR" && CONFLICTS.has(upper(2))) {
    at += 2;
  }
  if (verb === "INSERT" || verb === "REPLACE") {
    if (upper(at) !== "INTO") return null;
    at++;
  }
  if (verb === "DELETE") {
    if (upper(at) !== "FROM") return null;
    at++;
  }
  const name = tokens[at];
  if (name === void 0 || name.kind !== "word" && name.kind !== "name") return null;
  return { name: name.text, qualified: tokens[at + 1]?.kind === "dot" };
}
function tokenize(sql) {
  const tokens = [];
  const push = (kind, text) => tokens.push({ kind, text, upper: text.toUpperCase() });
  let i = 0;
  while (i < sql.length) {
    const c = sql[i];
    if (/\s/.test(c)) i++;
    else if (sql.startsWith("--", i)) {
      const nl = sql.indexOf("\n", i);
      i = nl < 0 ? sql.length : nl + 1;
    } else if (sql.startsWith("/*", i)) {
      const close = sql.indexOf("*/", i + 2);
      if (close < 0) return null;
      i = close + 2;
    } else if (c === "'" || c === '"' || c === "`" || c === "[") {
      const end = quoteEnd(sql, i);
      if (end < 0) return null;
      push(c === "'" ? "other" : "name", sql.slice(i + 1, end - 1));
      i = end;
    } else if (/[A-Za-z_]/.test(c)) {
      const word = /^[A-Za-z_][A-Za-z0-9_$]*/.exec(sql.slice(i))?.[0] ?? c;
      push("word", word);
      i += word.length;
    } else {
      push(c === ";" ? "end" : c === "." ? "dot" : "other", c);
      i++;
    }
  }
  return tokens;
}
function quoteEnd(sql, start) {
  const closer = sql[start] === "[" ? "]" : sql[start];
  let from = start + 1;
  for (; ; ) {
    const k = sql.indexOf(closer, from);
    if (k < 0) return -1;
    if (closer === "]" || sql[k + 1] !== closer) return k + 1;
    from = k + 2;
  }
}

// src/core/daemon/write-protocol.ts
function parseLease(request) {
  if (!isText2(request.worktreeId)) return '"worktreeId" must be a non-empty string';
  if (typeof request.holder !== "string") return '"holder" must be a string';
  const process2 = parseProcess(request.process);
  if (typeof process2 === "string") return process2;
  if (request.token !== void 0 && !isText2(request.token)) {
    return '"token" must be a non-empty string';
  }
  return {
    type: "lease",
    worktreeId: request.worktreeId,
    holder: request.holder,
    ...process2 === null ? {} : { process: process2 },
    ...request.token === void 0 ? {} : { token: request.token }
  };
}
function parseRelease(request) {
  if (!isText2(request.worktreeId)) return '"worktreeId" must be a non-empty string';
  if (!isText2(request.token)) return '"token" must be a non-empty string';
  return {
    type: "release",
    worktreeId: request.worktreeId,
    token: request.token,
    ...request.leaving === true ? { leaving: true } : {}
  };
}
function parseWriteCancel(request) {
  if (!isText2(request.worktreeId)) return '"worktreeId" must be a non-empty string';
  if (!isText2(request.seq)) return '"seq" must be a non-empty string';
  return { type: "write-cancel", worktreeId: request.worktreeId, seq: request.seq };
}
function parseWrite(request) {
  const { worktreeId, storeSchema, token, release } = request;
  if (!isText2(worktreeId)) return '"worktreeId" must be a non-empty string';
  if (!Number.isInteger(storeSchema)) return '"storeSchema" must be an integer';
  if (token !== null && !isText2(token)) return '"token" must be a non-empty string or null';
  if (typeof release !== "boolean") return '"release" must be true or false';
  const batch = parseBatch(request.batch);
  if (typeof batch === "string") return batch;
  const queued = parseQueued(request);
  if (typeof queued === "string") return queued;
  return {
    type: "write",
    worktreeId,
    storeSchema,
    token,
    release,
    batch,
    ...queued
  };
}
var KINDS = /* @__PURE__ */ new Set(["edit", "record", "prune"]);
function parseQueued(request) {
  const { kind, splittable, seq } = request;
  if (kind !== void 0 && !KINDS.has(kind)) {
    return '"kind" must be "edit", "record" or "prune"';
  }
  if (splittable !== void 0 && typeof splittable !== "boolean") {
    return '"splittable" must be true or false';
  }
  if (seq !== void 0 && !isText2(seq)) return '"seq" must be a non-empty string';
  return {
    ...kind === void 0 ? {} : { kind },
    ...splittable === void 0 ? {} : { splittable },
    ...seq === void 0 ? {} : { seq }
  };
}
function parseImport(request) {
  const { worktreeId, storeSchema, file, fileHash, dryRun } = request;
  if (!isText2(worktreeId)) return '"worktreeId" must be a non-empty string';
  if (!Number.isInteger(storeSchema)) return '"storeSchema" must be an integer';
  if (!isText2(file) || !isAbsolute(file)) return '"file" must be an absolute path';
  if (typeof fileHash !== "string" || !/^[0-9a-f]{64}$/.test(fileHash)) {
    return '"fileHash" must be a SHA-256 in hex';
  }
  if (typeof dryRun !== "boolean") return '"dryRun" must be true or false';
  return {
    type: "import",
    worktreeId,
    storeSchema,
    file,
    fileHash,
    dryRun
  };
}
function parseProcess(value) {
  if (value === void 0) return null;
  const { pid, startTime, pidNamespace: pidNamespace2 } = value ?? {};
  if (!Number.isInteger(pid) || pid <= 0) return '"process.pid" must be a pid';
  if (startTime !== null && !Number.isInteger(startTime)) {
    return '"process.startTime" must be an integer or null';
  }
  if (pidNamespace2 !== null && typeof pidNamespace2 !== "string") {
    return '"process.pidNamespace" must be a string or null';
  }
  return { pid, startTime, pidNamespace: pidNamespace2 };
}
function isText2(value) {
  return typeof value === "string" && value.length > 0;
}

// src/core/daemon/socket-requests.ts
var NO_WRITES = "this daemon takes no writes";
var NO_IMPORTS = "this daemon takes no imports";
var NO_KEEPS = "this daemon takes no kept files";
function narrowOptionsOf(request) {
  return {
    ...request.lead === true ? { lead: true } : {},
    // Row 023-36 (T3): so the daemon flags the accepted request's files.
    ...request.at === true ? { at: true } : {}
  };
}
function writeSession(parse, longLine) {
  return session({
    parse,
    ...longLine ? { longLine } : {},
    handle: (request, context, { sessions }) => sessions.writes?.answer(request, context.phase()) ?? errorResponse(NO_WRITES)
  });
}
function commitSession(context, run) {
  const desk = context.commitDesk;
  if (desk === void 0) return errorResponse("this daemon serves no commit worktree");
  if (context.phase() === "stopping") return errorResponse("daemon is stopping");
  context.onActivity();
  return run(desk);
}
function pingAnswer(context, recorded) {
  return {
    schemaVersion: PAYLOAD_SCHEMA_VERSION,
    ok: true,
    type: "ping",
    pid: process.pid,
    worktreeId: context.worktreeId,
    root: context.root,
    squealVersion: context.squealVersion,
    phase: context.phase(),
    startedAt: context.startedAt,
    ...recorded.length === 0 ? {} : { recorded }
  };
}
var SOCKET_REQUESTS = {
  ping: session({
    parse: bare("ping"),
    handle: (_request, context, { sessions }) => pingAnswer(context, sessions.groups.recorded())
  }),
  nudge: signal({
    type: "nudge",
    method: "onNudge",
    parse: bare("nudge"),
    activity: true,
    call: (fn) => fn()
  }),
  retry: signal({
    type: "retry",
    method: "requestRetries",
    parse: bare("retry"),
    activity: true,
    call: (fn) => fn()
  }),
  "run-all": remembered({
    type: "run-all",
    method: "requestFullSuite",
    parse: parseRunAll,
    stopping: "refuse",
    activity: true,
    call: (fn, r) => fn({
      force: r.force === true,
      observeIgnored: r.observeIgnored === true,
      ...r.lane === void 0 ? {} : { lane: r.lane }
    }),
    answer: (requestId, settled) => {
      const base = {
        schemaVersion: PAYLOAD_SCHEMA_VERSION,
        ok: true,
        type: "run-all",
        requestId,
        error: settled.error
      };
      if (settled.value === null) return { ...base, checkpoint: null };
      const { owner, coveredId, ...checkpoint } = settled.value;
      return { ...base, checkpoint, owner, ...coveredId === void 0 ? {} : { coveredId } };
    }
  }),
  "run-all-status": statusOf("run-all"),
  "run-slow": remembered({
    type: "run-slow",
    method: "requestSlowSuite",
    parse: bare("run-slow"),
    stopping: "refuse",
    activity: true,
    absent: { later: SLOW_NOT_SUPPORTED },
    call: (fn) => fn(),
    answer: (requestId, settled) => ({
      schemaVersion: PAYLOAD_SCHEMA_VERSION,
      ok: true,
      type: "run-slow",
      requestId,
      requested: settled.value,
      error: settled.error
    })
  }),
  "run-slow-status": statusOf("run-slow"),
  "run-group": session({
    parse: (raw) => isText3(raw.group) ? { type: "run-group", group: raw.group } : '"group" must be a non-empty string',
    handle(request, context, { sessions }) {
      if (context.phase() === "stopping") return errorResponse("daemon is stopping");
      context.onActivity();
      return sessions.groups.start(request.group);
    }
  }),
  "run-group-paths": session({
    parse: parseGroupPaths,
    handle(request, context, { sessions }) {
      if (context.phase() === "stopping") return errorResponse("daemon is stopping");
      context.onActivity();
      return sessions.groups.start(request.group, request.paths, narrowOptionsOf(request));
    }
  }),
  "run-group-status": session({
    parse: statusParser("run-group-status"),
    handle: (request, _context, { sessions }) => sessions.groups.status(request.requestId) ?? errorResponse(`unknown request id ${request.requestId}`)
  }),
  sync: remembered({
    type: "sync",
    method: "requestSync",
    parse: (raw) => parseSync(raw.paths, raw.read),
    stopping: "refuse",
    // A wait (`status --wait`) is use (D10 as amended, task 001-415).
    activity: true,
    absent: { now: "this daemon cannot sync" },
    call: (fn, r) => fn(r.paths, r.read),
    answer: (requestId, settled, context) => ({
      schemaVersion: PAYLOAD_SCHEMA_VERSION,
      ok: true,
      type: "sync",
      requestId,
      revision: settled.value?.revision ?? null,
      error: settled.error,
      moves: true,
      incarnation: daemonIncarnation(context),
      ...settled.value?.readers === void 0 ? {} : { readers: settled.value.readers }
    })
  }),
  "sync-status": statusOf("sync"),
  promote: signal({
    type: "promote",
    method: "requestPromotion",
    parse: parsePromote,
    activity: true,
    absent: { now: "this daemon cannot promote" },
    call: (fn, r) => fn(r.testFiles, r.withinMs, r.wakeCatchUp, r.selected)
  }),
  focus: signal({
    type: "focus",
    method: "requestFocus",
    parse: parseFocus,
    activity: true,
    absent: { now: "this daemon cannot focus" },
    call: (fn, r) => fn(r.testFiles, r.texts, r.withinMs)
  }),
  stop: signal({
    type: "stop",
    method: "onStop",
    parse: bare("stop"),
    activity: false,
    call: (fn) => fn()
  }),
  "step-down": session({
    parse: (raw) => typeof raw.version === "string" ? { type: "step-down", version: raw.version } : '"version" must be a string',
    handle(request, context) {
      const steppingDown = isNewerVersion(request.version, context.squealVersion);
      if (steppingDown) context.onStepDown(request.version);
      return {
        schemaVersion: PAYLOAD_SCHEMA_VERSION,
        ok: true,
        type: "step-down",
        squealVersion: context.squealVersion,
        steppingDown
      };
    }
  }),
  hold: remembered({
    type: "hold",
    method: "requestHold",
    parse: bare("hold"),
    stopping: "refuse",
    activity: false,
    absent: { now: "this daemon cannot hold" },
    call: (fn) => fn(),
    answer: (requestId, settled) => ({
      schemaVersion: PAYLOAD_SCHEMA_VERSION,
      ok: true,
      type: "hold",
      requestId,
      settled: settled.value !== null || settled.error !== null,
      holding: settled.value,
      error: settled.error
    })
  }),
  "hold-status": statusOf("hold"),
  resume: signal({
    type: "resume",
    method: "requestResume",
    parse: bare("resume"),
    activity: false,
    absent: { now: "this daemon cannot hold" },
    call: (fn) => fn()
  }),
  lease: writeSession(parseLease),
  release: writeSession(parseRelease),
  write: writeSession(parseWrite, true),
  "write-status": writeSession(statusParser("write-status")),
  "write-cancel": writeSession(parseWriteCancel),
  import: session({
    parse: parseImport,
    handle: (request, context, { sessions }) => sessions.imports?.take(request, context.phase()) ?? errorResponse(NO_IMPORTS)
  }),
  "import-status": session({
    parse: statusParser("import-status"),
    handle: (request, _context, { sessions }) => sessions.imports?.status(request.requestId) ?? errorResponse(NO_IMPORTS)
  }),
  keep: session({
    parse: parseKeep,
    longLine: true,
    handle: (request, context, { sessions }) => sessions.keeps?.take(request, context.phase()) ?? errorResponse(NO_KEEPS)
  }),
  "keep-status": session({
    parse: statusParser("keep-status"),
    handle: (request, _context, { sessions }) => sessions.keeps?.status(request.requestId) ?? errorResponse(NO_KEEPS)
  }),
  "commit-ask": session({
    parse: parseCommitAsk,
    longLine: true,
    handle: (request, context) => commitSession(context, (desk) => desk.ask(request))
  }),
  "commit-read": session({
    parse: parseCommitRead,
    handle: (request, context) => commitSession(context, (desk) => desk.read(request))
  }),
  "commit-wake": session({
    parse: bare("commit-wake"),
    handle: (_request, context) => commitSession(context, (desk) => desk.wake())
  }),
  "remote-sleep": remembered({
    type: "remote-sleep",
    method: "requestRemoteSleep",
    parse: bare("remote-sleep"),
    stopping: "refuse",
    activity: false,
    absent: { now: "this daemon has no remote lane to sleep" },
    call: (fn) => fn(),
    answer: (requestId, settled) => ({
      schemaVersion: PAYLOAD_SCHEMA_VERSION,
      ok: true,
      type: "remote-sleep",
      requestId,
      settled: settled.value !== null || settled.error !== null,
      outcome: settled.value,
      error: settled.error
    })
  }),
  "remote-sleep-status": statusOf("remote-sleep"),
  // Spec 030 D3 (row 030-03): `squeal exec`'s begin and end, remembered like `remote-sleep`.
  "exec-begin": remembered({
    type: "exec-begin",
    method: "requestExecBegin",
    parse: tokenParser("exec-begin"),
    stopping: "refuse",
    activity: false,
    absent: { now: NO_EXEC },
    call: (fn, request) => fn(request.token),
    answer: (requestId, settled) => ({
      schemaVersion: PAYLOAD_SCHEMA_VERSION,
      ok: true,
      type: "exec-begin",
      requestId,
      settled: settled.value !== null || settled.error !== null,
      outcome: settled.value,
      error: settled.error
    })
  }),
  "exec-begin-status": statusOf("exec-begin"),
  "exec-end": remembered({
    type: "exec-end",
    method: "requestExecEnd",
    parse: tokenParser("exec-end"),
    // A stopping daemon's exit closes the channel anyway; the end is still answered.
    stopping: "refuse",
    activity: false,
    absent: { now: NO_EXEC },
    call: (fn, request) => fn(request.token),
    answer: (requestId, settled) => ({
      schemaVersion: PAYLOAD_SCHEMA_VERSION,
      ok: true,
      type: "exec-end",
      requestId,
      settled: settled.value !== null || settled.error !== null,
      outcome: settled.value,
      error: settled.error
    })
  }),
  "exec-end-status": statusOf("exec-end")
};
function dispatchSocketRequest(request, context, state) {
  const entry = SOCKET_REQUESTS[request.type];
  return entry.handle(request, context, state);
}
function parseRunAll(request) {
  if (request.force !== void 0 && typeof request.force !== "boolean") {
    return '"force" must be true or false';
  }
  if (request.observeIgnored !== void 0 && typeof request.observeIgnored !== "boolean") {
    return '"observeIgnored" must be true or false';
  }
  if (request.lane !== void 0 && request.lane !== "fast" && request.lane !== "slow") {
    return '"lane" must be "fast" or "slow"';
  }
  return {
    type: "run-all",
    force: request.force === true,
    ...request.observeIgnored === true ? { observeIgnored: true } : {},
    ...request.lane === void 0 ? {} : { lane: request.lane }
  };
}
function parsePromote(request) {
  const { testFiles, withinMs, wakeCatchUp, selected } = request;
  if (!Array.isArray(testFiles) || !testFiles.every(isTestFileRef)) {
    return '"testFiles" must be a list of { project, path } strings';
  }
  if (typeof withinMs !== "number" || !Number.isFinite(withinMs) || withinMs < 0) {
    return '"withinMs" must be a number of milliseconds';
  }
  if (wakeCatchUp !== void 0 && typeof wakeCatchUp !== "boolean") {
    return '"wakeCatchUp" must be a boolean';
  }
  if (selected !== void 0 && !(Number.isInteger(selected) && selected >= 0)) {
    return '"selected" must be a count of test files';
  }
  const refs = testFiles.map(({ project, path }) => ({ project, path }));
  const wake = wakeCatchUp === true ? { wakeCatchUp: true } : {};
  const count = selected === void 0 ? {} : { selected };
  return { type: "promote", testFiles: refs, withinMs, ...wake, ...count };
}
function parseFocus(request) {
  const { testFiles, texts, withinMs } = request;
  if (!Array.isArray(testFiles) || !testFiles.every(isTestFileRef)) {
    return '"testFiles" must be a list of { project, path } strings';
  }
  if (!Array.isArray(texts) || texts.length === 0 || !texts.every(isText3)) {
    return '"texts" must be a list of non-empty strings';
  }
  if (typeof withinMs !== "number" || !Number.isFinite(withinMs) || withinMs < 0) {
    return '"withinMs" must be a number of milliseconds';
  }
  const refs = testFiles.map(({ project, path }) => ({ project, path }));
  return { type: "focus", testFiles: refs, texts: [...texts], withinMs };
}
function parseCommitAsk(request) {
  const { owner, changed, named, allMissing, root } = request;
  if (root !== void 0 && !isText3(root)) return '"root" must be a non-empty string';
  if (!isText3(owner)) return '"owner" must be a non-empty string';
  if (!Array.isArray(changed) || !changed.every(isText3))
    return '"changed" must be a list of non-empty strings';
  if (!Array.isArray(named) || !named.every(isText3))
    return '"named" must be a list of non-empty strings';
  if (typeof allMissing !== "boolean") return '"allMissing" must be true or false';
  return {
    type: "commit-ask",
    owner,
    changed,
    named,
    allMissing,
    ...root === void 0 ? {} : { root }
  };
}
function parseCommitRead(request) {
  const { owners } = request;
  if (owners === void 0) return { type: "commit-read" };
  if (!Array.isArray(owners) || !owners.every(isText3))
    return '"owners" must be a list of non-empty strings';
  return { type: "commit-read", owners: [...owners] };
}
function parseSync(paths, read) {
  if (read !== void 0 && read !== "snapshot" && read !== "wait") {
    return '"read" must be "snapshot" or "wait"';
  }
  const kind = read === "snapshot" ? { read: "snapshot" } : {};
  if (paths === void 0) return { type: "sync", ...kind };
  if (!Array.isArray(paths) || !paths.every(isText3)) {
    return '"paths" must be a list of non-empty strings';
  }
  return { type: "sync", paths: [...paths], ...kind };
}
function parseGroupPaths(request) {
  const { group, paths, at, lead } = request;
  if (!isText3(group)) return '"group" must be a non-empty string';
  if (!Array.isArray(paths) || paths.length === 0 || !paths.every(isText3)) {
    return '"paths" must be a non-empty list of non-empty strings';
  }
  if (at !== void 0 && at !== true) return '"at" must be true when given';
  if (lead !== void 0 && lead !== true) return '"lead" must be true when given';
  return {
    type: "run-group-paths",
    group,
    paths: [...paths],
    ...at === true ? { at } : {},
    ...lead === true ? { lead } : {}
  };
}
function tokenParser(type) {
  return (raw) => isText3(raw.token) ? { type, token: raw.token } : '"token" must be a non-empty string';
}
function isTestFileRef(value) {
  if (typeof value !== "object" || value === null) return false;
  const { project, path } = value;
  return typeof project === "string" && typeof path === "string";
}
function isText3(value) {
  return typeof value === "string" && value.length > 0;
}

// src/core/daemon/protocol.ts
var MAX_LINE_BYTES = 64 * 1024;
var MAX_WRITE_LINE_BYTES = 32 * 1024 * 1024;
var LONG_LINE_STARTS = Object.entries(SOCKET_REQUESTS).filter(([, entry]) => entry.longLine === true).map(([type]) => `{"type":"${type}",`);
function lineLimit(start) {
  return LONG_LINE_STARTS.some((head) => start.startsWith(head)) ? MAX_WRITE_LINE_BYTES : MAX_LINE_BYTES;
}
function parseRequest(line) {
  let value;
  try {
    value = JSON.parse(line);
  } catch {
    return "request is not valid JSON";
  }
  if (typeof value !== "object" || value === null) return "request is not a JSON object";
  const request = value;
  const { type } = request;
  if (typeof type !== "string" || !Object.hasOwn(SOCKET_REQUESTS, type)) {
    return `unknown request type ${JSON.stringify(type)}`;
  }
  return SOCKET_REQUESTS[type].parse(request);
}

// src/core/daemon/request-desk.ts
var REMEMBERED = 16;
var RequestDesk = class {
  #context;
  #states = /* @__PURE__ */ new Map();
  constructor(context) {
    this.#context = context;
  }
  /** Takes `request`, unless it names another worktree or store schema, or the daemon stops. */
  take(request, phase2) {
    const { worktreeId, storeSchema } = this.#context;
    if (phase2 === "stopping") return errorResponse("daemon is stopping");
    if (request.worktreeId !== worktreeId) {
      return errorResponse(`this daemon serves worktree ${worktreeId}, not ${request.worktreeId}`);
    }
    if (request.storeSchema !== storeSchema) {
      return errorResponse(
        `the daemon's store is at schema ${storeSchema}, not ${request.storeSchema}`
      );
    }
    const requestId = this.#context.idOf?.(request) ?? randomUUID3();
    const taken = this.#states.get(requestId);
    if (taken !== void 0) return this.#answer(requestId, taken.outcome);
    const state = { outcome: null };
    this.#states.set(requestId, state);
    const remembered2 = this.#context.remembered ?? REMEMBERED;
    for (const old of this.#states.keys()) {
      if (this.#states.size <= remembered2) break;
      this.#states.delete(old);
    }
    this.#context.run(request).then(
      (outcome) => {
        state.outcome = outcome;
      },
      (error) => {
        state.outcome = { failed: error instanceof Error ? error.message : String(error) };
      }
    );
    return this.#answer(requestId, state.outcome);
  }
  /** How request `requestId` goes. */
  status(requestId) {
    const state = this.#states.get(requestId);
    if (state === void 0) return errorResponse(`unknown request id ${requestId}`);
    return this.#answer(requestId, state.outcome);
  }
  #answer(requestId, outcome) {
    const { type } = this.#context;
    return { schemaVersion: PAYLOAD_SCHEMA_VERSION, ok: true, type, requestId, outcome };
  }
};

// src/core/daemon/write-desk.ts
import { randomUUID as randomUUID4 } from "node:crypto";

// src/core/delivery/harness-process.ts
import { readFileSync, readlinkSync } from "node:fs";

// src/core/delivery/session-rows/row.ts
var CLEAR = /* @__PURE__ */ Symbol("session-row:clear");
function defineRow(row) {
  return row;
}

// src/core/delivery/harness-process.ts
function readProcStat(pid) {
  let text;
  try {
    text = readFileSync(`/proc/${pid}/stat`, "utf8");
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
function harnessAlive(harness, namespace, statOf) {
  if (namespace === null || harness.pidNamespace !== namespace) return null;
  const stat = statOf(harness.pid);
  return stat !== null && stat.startTime === harness.startTime && stat.state !== "Z";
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

// src/core/daemon/write-desk.ts
var LEASE_TTL_MS = 5e3;
var STOPPING = "daemon is stopping";
var REMEMBERED2 = 64;
var WriteDesk = class {
  #context;
  #lease = null;
  #issued = /* @__PURE__ */ new Set();
  /** Tokens released before they were issued: a lease asked under one is not granted (row 011-439). */
  #withdrawn = /* @__PURE__ */ new Set();
  #writes = /* @__PURE__ */ new Map();
  constructor(context) {
    this.#context = context;
  }
  /**
   * The answer to `request`. A stopping daemon takes no new lease or write:
   * its client writes itself, except while another client holds the lease,
   * whose report must stay its own (review 0.1.442 B3).
   */
  answer(request, phase2) {
    switch (request.type) {
      case "lease": {
        if (phase2 !== "stopping") return this.lease(request);
        const current = this.#current();
        return current === null ? errorResponse(STOPPING) : this.#leaseAnswer(null, current.holder);
      }
      case "write":
        return phase2 === "stopping" ? errorResponse(STOPPING) : this.write(request);
      case "release":
        return this.release(request);
      case "write-status":
        return this.status(request);
      case "write-cancel":
        return errorResponse("a daemon cancels no write");
    }
  }
  lease(request) {
    const other = this.#otherWorktree(request.worktreeId);
    if (other !== null) return other;
    if (request.token !== void 0 && this.#withdrawn.has(request.token)) {
      return errorResponse("the lease was released before it was granted");
    }
    const current = this.#current();
    if (current !== null) return this.#leaseAnswer(null, current.holder);
    const asked = request.token;
    const token = asked === void 0 || this.#issued.has(asked) ? randomUUID4() : asked;
    this.#lease = {
      token,
      holder: request.holder,
      process: request.process,
      until: this.#now() + LEASE_TTL_MS,
      pending: 0,
      releasing: false
    };
    remember2(this.#issued, token);
    return this.#leaseAnswer(token, null);
  }
  /** Spec 021 D22.2 (row 021-36): whether a client holds the lease now, its process alive. */
  get leased() {
    return this.#current() !== null;
  }
  /**
   * Ends the lease `request.token` holds. A token not issued yet is
   * withdrawn (row 011-439): its client stopped waiting for the lease's
   * answer, so a lease asked under it later is not granted, and one granted
   * before ends here. Neither is left with no write and no release.
   */
  release(request) {
    const other = this.#otherWorktree(request.worktreeId);
    if (other !== null) return other;
    const refused = this.#unknownToken(request.token);
    if (refused !== null) {
      remember2(this.#withdrawn, request.token);
      return refused;
    }
    const lease = this.#lease;
    if (lease?.token === request.token) {
      if (lease.pending > 0) lease.releasing = true;
      else this.#lease = null;
    }
    return { schemaVersion: PAYLOAD_SCHEMA_VERSION, ok: true, type: "release" };
  }
  write(request) {
    const refused = this.#otherWorktree(request.worktreeId) ?? (request.token === null ? null : this.#unknownToken(request.token));
    if (refused !== null) return refused;
    if (request.storeSchema !== this.#context.storeSchema) {
      return errorResponse(
        `the daemon's store is at schema ${this.#context.storeSchema}, not ${request.storeSchema}`
      );
    }
    const lease = this.#lease?.token === request.token ? this.#lease : null;
    if (lease !== null) {
      lease.until = this.#now() + LEASE_TTL_MS;
      lease.pending++;
      if (request.release) lease.releasing = true;
    }
    const requestId = randomUUID4();
    const state = { written: null, error: null };
    this.#writes.set(requestId, state);
    for (const old of this.#writes.keys()) {
      if (this.#writes.size <= REMEMBERED2) break;
      this.#writes.delete(old);
    }
    const settle = (error) => {
      state.written = error === null;
      state.error = error;
      if (lease === null) return;
      lease.pending--;
      lease.until = this.#now() + LEASE_TTL_MS;
      if (lease.releasing && lease.pending === 0 && this.#lease === lease) this.#lease = null;
    };
    this.#context.requestWrite(request.batch, request).then(
      () => settle(null),
      (error) => settle(error instanceof Error ? error.message : String(error))
    );
    return writeAnswer(requestId, state);
  }
  status(request) {
    const state = this.#writes.get(request.requestId);
    if (state === void 0) return errorResponse(`unknown request id ${request.requestId}`);
    return writeAnswer(request.requestId, state);
  }
  /**
   * The lease in force. One with no write waiting ends as soon as its
   * process is surely gone, also within its time: a hook its harness killed
   * leaves no lease for the next hook to wait out (row 011-393). Past its
   * time it is kept while its process lives, for another `LEASE_TTL_MS`,
   * and else has ended.
   */
  #current() {
    const lease = this.#lease;
    if (lease === null || lease.pending > 0) return lease;
    const alive = this.#context.alive ?? leaseProcessAlive;
    const lives = lease.process === void 0 ? null : alive(lease.process);
    if (lives === false) {
      this.#lease = null;
      return null;
    }
    if (this.#now() < lease.until) return lease;
    if (lives === true) {
      lease.until = this.#now() + LEASE_TTL_MS;
      return lease;
    }
    this.#lease = null;
    return null;
  }
  #otherWorktree(worktreeId) {
    if (worktreeId === this.#context.worktreeId) return null;
    return errorResponse(
      `this daemon serves worktree ${this.#context.worktreeId}, not ${worktreeId}`
    );
  }
  #unknownToken(token) {
    return this.#issued.has(token) ? null : errorResponse("unknown lease token");
  }
  #leaseAnswer(token, holder) {
    return {
      schemaVersion: PAYLOAD_SCHEMA_VERSION,
      ok: true,
      type: "lease",
      token,
      ttlMs: LEASE_TTL_MS,
      holder
    };
  }
  #now() {
    return (this.#context.now ?? (() => performance.now()))();
  }
};
function writeAnswer(requestId, state) {
  return {
    schemaVersion: PAYLOAD_SCHEMA_VERSION,
    ok: true,
    type: "write",
    requestId,
    written: state.written,
    error: state.error
  };
}
function remember2(set, value) {
  set.add(value);
  for (const old of set) {
    if (set.size <= REMEMBERED2) break;
    set.delete(old);
  }
}

// src/core/daemon/handlers.ts
var KEEPS_REMEMBERED = 1024;
function createHandlers(context) {
  const { requestWrite, requestImport, requestKeep, storeSchema, worktreeId } = context;
  const state = createSocketState({
    groups: groupRequests(context.requestGroup, MAX_REQUESTS, context.mainStep),
    writes: requestWrite === void 0 || storeSchema === void 0 ? null : new WriteDesk({ worktreeId, storeSchema, requestWrite }),
    imports: requestImport === void 0 || storeSchema === void 0 ? null : new RequestDesk({ type: "import", worktreeId, storeSchema, run: requestImport }),
    keeps: requestKeep === void 0 || storeSchema === void 0 ? null : new RequestDesk({
      type: "keep",
      worktreeId,
      storeSchema,
      run: requestKeep,
      // Review 0.1.450 B2: a lost answer is asked again by the gate's own id.
      idOf: (request) => request.id,
      remembered: KEEPS_REMEMBERED
    })
  });
  return (request) => dispatchSocketRequest(request, context, state);
}

// src/core/daemon/requests-rpc.ts
function rpcClient(post2) {
  let nextId = 1;
  const pending = /* @__PURE__ */ new Map();
  const port2 = {};
  for (const [method, rule] of Object.entries(PORT_METHODS)) {
    if (rule.kind === "tell") {
      port2[method] = (...args) => {
        post2({ type: "call", method, id: null, args, sentAt: Date.now() });
      };
    } else if (rule.kind === "send") {
      port2[method] = (...args) => {
        post2({ type: "call", method, id: null, args, sentAt: Date.now() });
        return Promise.resolve();
      };
    } else {
      port2[method] = (...rawArgs) => new Promise((resolve, reject) => {
        const id = nextId++;
        const args = [...rawArgs];
        let progress = null;
        let slots = null;
        for (let i = 0; i < args.length; i += 1) {
          const arg = args[i];
          if (typeof arg !== "function") continue;
          progress ??= {};
          slots ??= [];
          progress[i] = arg;
          slots.push(i);
          args[i] = void 0;
        }
        pending.set(id, { resolve, reject, progress });
        post2({
          type: "call",
          method,
          id,
          args,
          ...slots === null ? {} : { progress: slots },
          sentAt: Date.now()
        });
      });
    }
  }
  return {
    port: port2,
    settle(reply) {
      if (reply.type === "progress") {
        pending.get(reply.id)?.progress?.[reply.slot]?.(reply.event);
        return;
      }
      const entry = pending.get(reply.id);
      pending.delete(reply.id);
      if (entry === void 0) return;
      if (reply.ok) entry.resolve(reply.value);
      else entry.reject(new Error(reply.error));
    }
  };
}

// src/core/daemon/server.ts
import { randomBytes } from "node:crypto";
import { chmodSync, mkdirSync, renameSync, rmSync, statSync } from "node:fs";
import { createServer } from "node:net";
import { basename, dirname, join } from "node:path";
var IDLE_CONNECTION_MS = 2e3;
async function createDaemonServer(socketPath, handle) {
  mkdirSync(dirname(socketPath), { recursive: true, mode: 448 });
  const connections = /* @__PURE__ */ new Set();
  const server2 = createServer((socket) => {
    connections.add(socket);
    socket.on("close", () => connections.delete(socket));
    serve(socket, handle);
  });
  const bound = await bindAt(server2, socketPath);
  let closing = null;
  return {
    socketPath,
    close() {
      closing ??= new Promise((resolve) => {
        if (stillBound(socketPath, bound)) rmSync(socketPath, { force: true });
        server2.close(() => resolve());
        for (const socket of connections) socket.destroy();
      });
      return closing;
    }
  };
}
async function bindAt(server2, socketPath) {
  const name = `.${randomBytes(8).toString("hex")}`.slice(
    0,
    Math.max(2, basename(socketPath).length)
  );
  const staging = join(dirname(socketPath), name);
  await new Promise((resolve, reject) => {
    server2.once("error", reject);
    server2.listen(staging, () => {
      server2.off("error", reject);
      resolve();
    });
  });
  try {
    chmodSync(staging, 384);
    const { dev, ino } = statSync(staging);
    renameSync(staging, socketPath);
    return { dev, ino };
  } catch (error) {
    await new Promise((resolve) => server2.close(() => resolve()));
    throw error;
  }
}
function stillBound(socketPath, bound) {
  try {
    const { dev, ino } = statSync(socketPath);
    return dev === bound.dev && ino === bound.ino;
  } catch {
    return false;
  }
}
function serve(socket, handle) {
  let buffer = "";
  socket.setEncoding("utf8");
  socket.setTimeout(IDLE_CONNECTION_MS, () => socket.destroy());
  socket.on("error", () => socket.destroy());
  socket.on("data", (chunk) => {
    buffer += chunk;
    const end = buffer.indexOf("\n");
    if (end < 0) {
      if (buffer.length > lineLimit(buffer)) answer(socket, errorResponse("request too long"));
      return;
    }
    const request = parseRequest(buffer.slice(0, end));
    buffer = "";
    if (typeof request === "string") {
      answer(socket, errorResponse(request));
      return;
    }
    let response;
    try {
      response = handle(request);
    } catch (error) {
      response = errorResponse(`daemon error: ${String(error)}`);
    }
    answer(socket, response);
  });
}
function answer(socket, response) {
  socket.removeAllListeners("data");
  socket.end(`${JSON.stringify(response)}
`);
}

// src/core/daemon/front-desk.ts
var port = parentPort;
if (port === null) throw new Error("squeal front desk: not a worker thread");
var post = (message) => port.postMessage(message);
var phase = "starting";
var steps = new MainSteps();
var rpc = rpcClient((call) => post(call));
var server = null;
var commitDesk = null;
function bind(identity) {
  const { commitAsk, requestWrite, requestImport, requestKeep, ...common } = rpc.port;
  commitDesk = identity.commit === true ? new CommitDesk(commitAsk, commitAsk) : null;
  const handle = createHandlers({
    ...common,
    worktreeId: identity.worktreeId,
    root: identity.root,
    squealVersion: identity.squealVersion,
    startedAt: identity.startedAt,
    token: identity.token,
    phase: () => phase,
    mainStep: () => steps.current(),
    // Row 023-40c: a commit daemon's asks, answered here from the main thread's last snapshot.
    ...commitDesk === null ? {} : { commitDesk },
    ...identity.storeSchema === void 0 ? {} : { storeSchema: identity.storeSchema, requestWrite, requestImport, requestKeep }
  });
  createDaemonServer(identity.socketPath, handle).then(
    (bound) => {
      server = bound;
      post({ type: "listening" });
    },
    (error) => post({ type: "failed", error: String(error) })
  );
}
port.on("message", (message) => {
  try {
    receive(message);
  } catch (error) {
    console.error(`squeal front desk: ${String(error)}`);
  }
});
function receive(message) {
  switch (message.type) {
    case "bind":
      bind(message.identity);
      return;
    case "phase":
      phase = message.phase;
      return;
    case "commit-state":
      commitDesk?.set(message.snapshot);
      return;
    case "main-step":
      steps.set(message.operation, message.since);
      return;
    case "reply":
    case "progress":
      rpc.settle(message);
      return;
    case "close":
      phase = "stopping";
      void (server?.close() ?? Promise.resolve()).catch((error) => console.error(`squeal front desk: ${String(error)}`)).then(() => post({ type: "closed" }));
      return;
  }
}
