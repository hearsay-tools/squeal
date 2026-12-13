import {
  decode,
  engine,
  family,
  generation,
  miss,
  origin,
  timestamp,
  validPair,
  validPins,
} from "./protocol.mjs";
import { exchange } from "./socket.mjs";

// Keep one absolute budget through prepare, every poll, and the vote. Never
// grant extra time for delayed callbacks or a backwards wall-clock change.
function budget({ by, signal }, wait) {
  const now = Date.now();
  if (!timestamp(by) || (!wait && by - now > 120000)) return null;
  if (wait) by = Math.min(by, now + wait);
  return { by, signal, end: performance.now() + (by - now), background: !!wait };
}
function live(b) {
  return b && !b.signal?.aborted && b.by > Date.now() && b.end > performance.now();
}
function sleep(ms, { signal, background }) {
  return new Promise((resolve) => {
    function done() {
      clearTimeout(timer);
      signal?.removeEventListener("abort", done);
      resolve();
    }
    const timer = setTimeout(done, ms);
    if (background) timer.unref();
    signal?.addEventListener("abort", done, { once: true });
  });
}

/** A single, immutable consumer binding. See NOTES.md for calls and tuple types. */
export function createClient(input) {
  const pins = { ...input };
  if (!validPins(pins)) throw new TypeError("Invalid hook client binding");
  if (pins.process) pins.process = pins.process.slice();
  const { harness, session, agent, server } = pins;

  async function send(tag, action, b, expected) {
    if (!live(b)) return miss;
    const frame = await exchange(pins, tag, [1, harness, session, agent, action], b);
    const result = decode(frame, server, action, expected);
    return live(b) ? result : miss;
  }

  function prepared({ answer, generation, report, registration }, b) {
    let used = false;
    async function vote(accepted) {
      if (used || typeof accepted !== "boolean") return miss;
      used = true;
      return send(9, ["verdict", report, accepted], b);
    }
    return {
      kind: "answer",
      answer,
      generation,
      registration,
      vote: report === null ? null : vote,
    };
  }

  async function prepare(event, options) {
    const answer = family(pins, event);
    const { startedMs, generation: pin, handed = null, kept = null, renew } = options;
    if (!answer || !engine(pins) || !generation(pin) || !timestamp(startedMs)) return miss;
    const expected = { answer, pin, harness, handed, kept };
    if (!validPair(event, expected)) return miss;
    const b = budget(options, event[0] === "wait" ? event[1] : null);
    const action = [
      "prepare",
      pin,
      startedMs,
      pins.process,
      pins.command,
      pins.skill,
      event.slice(),
    ];
    if (handed !== null) action.push(handed);
    if (kept !== null) action.push("kept");
    let result = await send(9, action, b, expected);
    if (result.kind === "pending") result = await follow(result, b, expected);
    if (!live(b)) return miss;
    if (result.kind === "renewed") {
      // Only the owner can still recognize this binding. No await between
      // its compare-and-swap and exposing the new generation's vote.
      if (
        typeof renew !== "function" ||
        renew(result.prior, result.generation) !== true ||
        !live(b)
      )
        return miss;
      return { ...prepared(result, b), renewedFrom: result.prior };
    }
    return result.kind === "answer" ? prepared(result, b) : result;
  }

  async function follow(result, b, expected) {
    let wait;
    const seen = new Set();
    while (result.kind === "pending" && live(b)) {
      wait = result.wait;
      // A checked-out continuation is single-use, even across intervening polls.
      if (seen.has(wait)) return miss;
      seen.add(wait);
      const remaining = Math.min(b.by - Date.now(), b.end - performance.now());
      if (remaining <= result.delay) {
        // No poll can fit. Release this continuation within the original
        // deadline, without starting a second cancel on lost acknowledgement.
        await send(9, ["cancel", wait], b);
        return miss;
      }
      await sleep(result.delay, b);
      result = await send(9, ["poll", wait], b, expected);
    }
    if (wait && b.signal?.aborted) {
      // Do not block disposal on cancellation. No new budget, no replay.
      void send(9, ["cancel", wait], { ...b, background: true, signal: undefined });
    }
    return result.kind === "pending" ? miss : result;
  }

  return {
    async open(source, options) {
      if (!origin(harness, source)) return miss;
      return send(10, ["open", pins.process, source.slice()], budget(options));
    },
    async end(target, options) {
      const valid =
        target === "endSession"
          ? agent === "main"
          : target === "endConsumer" && harness === "opencode";
      if (!valid || !generation(options.generation)) return miss;
      return send(10, [target, options.generation], budget(options));
    },
    prepare,
  };
}
