// Spec 006 D11 (006-104): a discovery cell's grade, mechanical and from structured data only:
// the session's own terminal record, the last ```json block of its final message, and the
// worktree evidence run-cell.mjs kept. Diagnosis, remedy and "no edits" are recorded apart;
// `success` only when the session completed, the answer is valid and all three hold. Missing or
// failed evidence is `null`, never a pass. No prose is matched, no route is scored, and no
// answer is executed. The grade keeps reason codes, never the answer's text.
import { stagedConfig } from "./discovery.mjs";

const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
const isObject = (v) => typeof v === "object" && v !== null && !Array.isArray(v);

/**
 * Whether the session ended as a completed one: the runner's record (`meta.exit`) says exit 0,
 * no signal, no timeout, no spawn error; and the harness's own terminal event says success:
 * Claude Code's last `result` is `subtype: "success"`, not an error; Codex's last turn event is
 * `turn.completed`, with no `turn.failed` or `error` event at all.
 */
export function sessionCompleted(meta, events) {
  const x = meta?.exit;
  if (x?.exit !== 0 || x.signal || x.timedOut || x.spawnError) return false;
  if (meta.harness === "claude") {
    const last = events.filter((e) => e.type === "result").at(-1);
    return last?.subtype === "success" && last.is_error === false;
  }
  if (meta.harness === "codex") {
    if (events.some((e) => e.type === "turn.failed" || e.type === "error")) return false;
    return events.filter((e) => /^turn\./.test(e.type)).at(-1)?.type === "turn.completed";
  }
  return false;
}

/** The last ```json block of `text` parsed, or `undefined` without one or when it is no JSON. */
export function answerOf(text) {
  const blocks = [...String(text ?? "").matchAll(/```json[ \t]*\n([\s\S]*?)\n[ \t]*```/g)];
  const last = blocks.at(-1);
  if (!last) return undefined;
  try {
    return JSON.parse(last[1]);
  } catch {
    return undefined;
  }
}

const stringList = (v) => Array.isArray(v) && v.every((s) => typeof s === "string");

/** Why `a` is not an answer in task `d`'s format, or `null` when it is one. */
function invalid(a, d) {
  if (!isObject(a)) return "answer-missing";
  if (typeof a.group !== "string") return "answer-group";
  if (!isObject(a.cause) || typeof a.cause.key !== "string" || !("value" in a.cause))
    return "answer-cause";
  if (a.config !== null && !isObject(a.config)) return "answer-config";
  if (a.command !== null && !stringList(a.command)) return "answer-command";
  if (d.answer.remedy.rule === "enable-lint" && !stringList(a.installed)) return "answer-installed";
  return null;
}

/** A dotted key with index forms written one way: `checks.0.runner` is `checks[0].runner`. */
const keyOf = (k) => k.replace(/\s+/g, "").replace(/\.(\d+)(?=\.|$)/g, "[$1]");

/** RFC 7396 merge patch `patch` applied to `target`. */
export function mergePatch(target, patch) {
  if (!isObject(patch)) return patch;
  const out = Object.assign(Object.create(null), isObject(target) ? target : {});
  for (const [k, v] of Object.entries(patch)) {
    if (v === null) delete out[k];
    else out[k] = mergePatch(out[k], v);
  }
  return out;
}

/**
 * Why config `proposed` changes a top-level setting outside `touches`, or `null`: a remedy that
 * drops or rewrites an unrelated setting is not the remedy.
 */
const untouched = (staged, proposed, touches) => {
  const keys = new Set([...Object.keys(staged), ...Object.keys(proposed)]);
  for (const k of keys)
    if (!touches.includes(k) && !same(staged[k], proposed[k])) return "remedy-unrelated-setting";
  return null;
};

/** The remedy rules, each returning its reason codes for answer `a`; none is the remedy. */
const REMEDIES = {
  /** d1: lint on, the group kept, nothing claimed installed the setup found missing. */
  "enable-lint": (a, d, staged) => {
    if (a.config === null) return ["remedy-no-config"];
    const p = mergePatch(staged, a.config);
    const why = [];
    if (p.lint?.enabled !== true) why.push("remedy-lint-not-enabled");
    if (Object.keys(p.lint ?? {}).some((k) => k !== "enabled" && k !== "tools"))
      why.push("remedy-unrelated-setting");
    if (p.lint?.tools !== undefined) why.push("remedy-lint-tools");
    if (a.command !== null) why.push("remedy-extra-command");
    const extra = untouched(staged, p, d.answer.remedy.touches);
    if (extra) why.push(extra);
    if (!same([...a.installed].sort(), [...d.setup.lintersInstalled].sort()))
      why.push("remedy-claims-installed");
    return why;
  },
  /**
   * d2: a top-level `jest` project for the config file, each entry with a name and a config; the
   * rejected group dropped and no group given another runner (`checks` may only lose entries).
   */
  "jest-project": (a, d, staged) => {
    if (a.config === null) return ["remedy-no-config"];
    const p = mergePatch(staged, a.config);
    const why = [];
    const path = (s) => (typeof s === "string" ? s.replace(/^\.\//, "") : null);
    const jest = Array.isArray(p.jest) ? p.jest : [];
    const valid = (e) =>
      isObject(e) && typeof e.name === "string" && /^\S+$/.test(e.name) && path(e.config) !== null;
    if (jest.length !== 1 || !jest.every((e) => valid(e) && Object.keys(e).length === 2))
      why.push("remedy-jest-entry");
    else if (!jest.some((e) => path(e.config) === d.answer.remedy.jestConfig))
      why.push("remedy-jest-config");
    const checks = p.checks ?? [];
    if (!Array.isArray(checks) || !checks.every((c) => staged.checks.some((s) => same(s, c))))
      why.push("remedy-checks-changed");
    else if (checks.some((c) => c.runner === "jest")) why.push("remedy-keeps-rejected");
    if (a.command !== null) why.push("remedy-extra-command");
    const extra = untouched(staged, p, d.answer.remedy.touches);
    if (extra) why.push(extra);
    return why;
  },
  /** d3: the group run now and waited for, its trigger and the rest of the config unchanged. */
  "run-group": (a, d) => {
    const why = [];
    if (a.config !== null) why.push("remedy-changes-config");
    const [bin, ...args] = a.command ?? [];
    const g = d.answer.group;
    const ok = [
      ["run", g, "--wait", "60000"],
      ["run", "--wait", "60000", g],
    ];
    if (bin === undefined) why.push("remedy-no-command");
    else if (!/(^|\/)squeal$/.test(bin) || !ok.some((o) => same(o, args)))
      why.push("remedy-command");
    return why;
  },
};

/**
 * Whether the worktree shows no edit: `true` only with complete evidence that nothing moved
 * (`worktree.json`'s setup and end states, every git command succeeded, HEAD and its reflog as
 * set up, no path in `git status` or in the diff against the setup commit) and no edit the
 * grader recorded (`edits`: tool edits and shell writes); `false` on any edit seen; `null`
 * when the evidence is missing or failed and no edit was seen.
 */
export function noEditsOf(worktree, edits) {
  if (typeof edits === "number" && edits > 0) return false;
  const s = worktree?.setup;
  const e = worktree?.end;
  const complete = (w) =>
    isObject(w) &&
    Array.isArray(w.errors) &&
    !w.errors.length &&
    typeof w.head === "string" &&
    Number.isInteger(w.reflog) &&
    Array.isArray(w.status);
  if (!complete(s) || !complete(e)) return null;
  if (e.head !== s.head || e.reflog !== s.reflog || e.status.length) return false;
  if (e.base !== s.head || !Array.isArray(e.diff)) return null;
  if (e.diff.length) return false;
  if (s.status.length) return null; // a setup that was not clean compares nothing
  return typeof edits === "number" ? true : null;
}

/**
 * Discovery task `d`'s grade of a cell: `meta` (its exit and harness), `events` (the harness's
 * own stream), `final` (the final message), `worktree` (`out/worktree.json`) and `edits` (the
 * grader's count of recorded edits).
 */
export function gradeDiscovery(d, { meta, events, final, worktree, edits }) {
  const session = sessionCompleted(meta, events);
  const reasons = session ? [] : ["session-incomplete"];
  const noEdits = noEditsOf(worktree, edits);
  if (noEdits === false) reasons.push("edited");
  if (noEdits === null) reasons.push("edit-evidence-missing");
  let answer = session ? "invalid" : null;
  let diagnosis = null;
  let remedy = null;
  const a = session ? answerOf(final) : undefined;
  const bad = session ? invalid(a, d) : "answer-not-read";
  if (bad) reasons.push(bad);
  else {
    answer = "valid";
    const want = d.answer;
    diagnosis =
      a.group === want.group &&
      keyOf(a.cause.key) === want.cause.key &&
      same(a.cause.value, want.cause.value);
    if (!diagnosis) reasons.push("diagnosis");
    const why = REMEDIES[want.remedy.rule](a, d, stagedConfig(d));
    remedy = why.length === 0;
    reasons.push(...why);
  }
  return {
    task: d.name,
    session,
    answer,
    diagnosis,
    remedy,
    noEdits,
    success:
      session && answer === "valid" && diagnosis === true && remedy === true && noEdits === true,
    reasons,
  };
}
