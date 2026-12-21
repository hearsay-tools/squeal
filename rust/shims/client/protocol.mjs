// The two shim subsets of squeal-hooks v1. Keep optional tuple fields
// intact: absent primer, explicit null, silent Stop and miss are distinct.
const bool = (v) => typeof v === "boolean";
const text = (v, max) => typeof v === "string" && v.length <= max;
const fact = (v, max) => text(v, max) && v.length > 0 && !v.includes("\0");
const id = (v) => fact(v, 1024) && !v.includes("\n");
const hex = (v) => typeof v === "string" && /^[a-f0-9]{32}$/.test(v);
const token = (v, tag) => typeof v === "string" && v[0] === tag && hex(v.slice(1));
export const generation = (v) => v === null || token(v, "g");
export const timestamp = (v) => Number.isSafeInteger(v) && v >= 0;
const bounded = (v, max) => timestamp(v) && v > 0 && v <= max;

function validProcess(p) {
  if (p === null) return true;
  if (!Array.isArray(p) || !bounded(p[0], 2147483647)) return false;
  return (
    p.length === 1 || (p.length === 3 && timestamp(p[1]) && fact(p[2], 128) && p[2].isWellFormed())
  );
}

export function validPins({
  endpoint,
  version,
  clone,
  server,
  root,
  harness,
  session,
  agent,
  process,
  registration,
  history: epoch,
}) {
  return (
    (epoch == null || (registration === null && token(epoch, "h"))) &&
    typeof endpoint === "string" &&
    fact(version, 512) &&
    hex(server) &&
    typeof clone === "string" &&
    /^[a-f0-9]{16}$/.test(clone) &&
    fact(root, 4096) &&
    root.startsWith("/") &&
    root.isWellFormed() &&
    Buffer.byteLength(root) <= 4096 &&
    (harness === "opencode" || (harness === "pi" && agent === "main")) &&
    id(session) &&
    id(agent) &&
    validProcess(process)
  );
}

// Exactly one of an engine registration and a history epoch (032-384).
// A history binding has no validation engine; it never stands in for one.
export const history = ({ registration, history: epoch }) =>
  registration === null && token(epoch, "h");
export function engine(pins) {
  const { registration, command, skill, harness } = pins;
  return (
    (pins.history == null ? hex(registration) : history(pins)) &&
    fact(command, 8192) &&
    (skill === null || (harness === "pi" && fact(skill, 4096)))
  );
}

const start = (reason) => ["startup", "resume", "fork", "new", "reload"].includes(reason);
export function origin(harness, value) {
  if (!Array.isArray(value)) return false;
  if (value[0] === "inTurn") return value.length === 2 && bool(value[1]);
  return harness === "pi"
    ? value.length === 2 && value[0] === "start" && start(value[1])
    : value.length === 1 && value[0] === "register";
}

function piFamily([tag, a, b], n) {
  switch (tag) {
    case "start":
      return n === 2 && start(a) && "text";
    case "run":
      return n === 1 && "run";
    case "boundary":
      return n === 3 && bool(a) && bool(b) && "text";
    case "settle":
      return n === 1 && "report";
    default:
      return false;
  }
}
function ocFamily([tag, a, b], n, main) {
  switch (tag) {
    case "register":
      return n === 1 && "register";
    case "prompt":
      return n === 2 && a === true && "delta";
    case "after":
      return n === 3 && text(a, 1024) && bool(b) && "delta";
    case "stop":
      return main && n === 3 && a === false && b === false && "report";
    default:
      return false;
  }
}
function before([, tool, command, cwd], pi) {
  return (
    text(tool, 1024) &&
    fact(cwd, 4096) &&
    (!pi || ["bash", "edit", "write"].includes(tool)) &&
    (command === null || (tool === "bash" && text(command, 131072)))
  );
}

// Return the one allowed answer family, including after any polls.
export function family({ harness, agent }, event) {
  if (!Array.isArray(event) || event.length > 4) return false;
  const pi = harness === "pi";
  const main = agent === "main";
  const [tag, a] = event;
  const n = event.length;
  switch (tag) {
    case "ping":
      return n === 1 && (pi ? "silent" : "pong");
    case "endTurn":
      return main && n === 2 && (pi ? a === false && "silent" : bool(a) && "endTurn");
    case "wait":
      return main && n === 2 && bounded(a, 3540000) && "text";
    case "before":
      return n === 4 && before(event, pi) && "reason";
    default:
      return pi ? piFamily(event, n) : ocFamily(event, n, main);
  }
}

const message = (v) => v === null || typeof v === "string";
const policyWait = (v) => v === null || (Number.isFinite(v) && v >= 0);
function delta([, value, ms, primer], n) {
  return message(value) && policyWait(ms) && (n === 3 || (n === 4 && message(primer)));
}
function register([, registered, header, primer, ms]) {
  return bool(registered) && message(header) && message(primer) && policyWait(ms);
}
function matches(expected, answer) {
  if (!Array.isArray(answer) || answer[0] !== expected) return false;
  const [, a, b] = answer;
  switch (expected) {
    case "silent":
    case "pong":
      return answer.length === 1;
    case "text":
    case "reason":
    case "report":
      return answer.length === 2 && message(a);
    case "run":
      return answer.length === 3 && message(a) && message(b);
    case "register":
      return answer.length === 5 && register(answer);
    case "delta":
      return delta(answer, answer.length);
    case "endTurn":
      return answer.length === 2 && bool(a);
    default:
      return false;
  }
}

export const miss = Object.freeze({ kind: "miss" });
const refusals = [
  "Busy",
  "Unavailable",
  "Invalid",
  "NotRegistered",
  "Conflict",
  "TooLarge",
  "Failed",
];
export function decode(frame, server, action, expected) {
  if (!Array.isArray(frame) || frame.length !== 4 || frame[0] !== 1 || frame[1] !== server)
    return miss;
  const [, , ok, data] = frame;
  if (ok === false && timestamp(data) && data < refusals.length)
    return { kind: "refused", reason: refusals[data] };
  if (
    ok !== true ||
    !Array.isArray(data?.hook) ||
    Object.keys(data).length !== 1 ||
    Buffer.byteLength(JSON.stringify(data)) > 1024 * 1024
  )
    return miss;
  if (data.hook[0] !== 1) return miss;
  if (expected && data.hook[1] === "renewed") return renewed(data.hook, action, expected);
  if (expected) return prepared(data.hook, expected);
  return control(data.hook, action);
}

// origin() and family() validate the harness and exact tuple first.
const reload = ([tag, source]) => tag === "start" && source === "reload";

function opened(source, hook) {
  const [, kind, pin] = hook;
  if (hook.length !== 3 || !token(pin, "g")) return miss;
  if (kind !== "opened" && !(kind === "kept" && reload(source))) return miss;
  return { kind, generation: pin };
}

export function validPair(event, { harness, pin, handed, kept }) {
  if (kept !== null) return harness === "pi" && kept === pin && handed === null && reload(event);
  return handed === null || (harness === "pi" && handed === pin);
}

function control(hook, action) {
  const [, kind, a, b] = hook;
  const n = hook.length;
  switch (action[0]) {
    case "open":
      return opened(action[2], hook);
    case "endSession":
    case "endConsumer":
      return kind === "ended" && n === 3 && (a === 0 || a === 1) ? { kind, count: a } : miss;
    case "verdict":
      return kind === "verdict" && n === 4 && a === action[1] && b === action[2]
        ? { kind, accepted: b }
        : miss;
    case "cancel":
      return kind === "cancelled" && n === 3 && a === action[1] ? { kind } : miss;
    default:
      return miss;
  }
}

function validEvidence([, , generation, report, answer, evidence], { harness, handed, kept }) {
  if (harness !== "pi" || generation === null) return false;
  if (evidence === "cleared") return true;
  if (evidence !== "included" || handed !== null || kept !== null || report === null) return false;
  // Check that a header could be carried. Never classify or strip the message.
  return (answer[0] === "text" && !!answer[1]) || (answer[0] === "run" && !!answer[2]);
}

// This tag asserts an included header. Check its carrier, never its wording.
// A poll may expect the same family but cannot authorize a generation change.
function renewed(hook, action, expected) {
  const [, kind, prior, generation, report, answer] = hook;
  if (
    hook.length !== 6 ||
    action[0] !== "prepare" ||
    expected.handed !== null ||
    expected.pin === null ||
    prior !== expected.pin ||
    !token(generation, "g") ||
    generation === prior ||
    !token(report, "r") ||
    !matches(expected.answer, answer)
  )
    return miss;
  const pi = expected.harness === "pi";
  const event = action[6][0];
  if (pi ? event !== "run" && event !== "boundary" : event !== "prompt" && event !== "after")
    return miss;
  if (!answer[event === "run" ? 2 : 1]) return miss;
  return { kind, prior, generation, report, answer, registration: pi ? "included" : null };
}

function prepared(hook, expected) {
  const { pin } = expected;
  const [, kind, a, b, answer] = hook;
  const n = hook.length;
  if (kind === "pending" && n === 4 && token(a, "w") && bounded(b, 1000))
    return { kind, wait: a, delay: b };
  if (
    kind !== "answer" ||
    (n !== 5 && n !== 6) ||
    !generation(a) ||
    (pin !== null && pin !== a) ||
    (b !== null && (a === null || !token(b, "r"))) ||
    !matches(expected.answer, answer)
  )
    return miss;
  if (n === 6 && !validEvidence(hook, expected)) return miss;
  return { kind, generation: a, report: b, answer, registration: n === 6 ? hook[5] : null };
}
