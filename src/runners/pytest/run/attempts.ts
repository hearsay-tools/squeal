import type { PhaseEvent } from "./events.js";

type Stream = readonly PhaseEvent[];

/** 032-754: only the last attempt can finish this test. A complete failure
 * keeps its own errors regardless of earlier attempts. A pass requires the
 * enclosing body's call, a closing teardown and no failure on any reporter
 * (joinPhases checks the other copies). An unfinished retry has no result. */
function finalAttempt(phases: Stream): Stream | null {
  const { start, cleanPrefix } = retryBoundary(phases);
  const attempt = phases.slice(start);
  const setup = attempt.find((p) => p.when === "setup");
  if (attempt.at(-1)?.when !== "teardown") return null;
  if (!setup) {
    const body = attempt.slice(0, -1);
    const ownCalls = body.filter((p) => p.when === "call" && !p.subtest);
    const ownCall = ownCalls[0];
    return body.every((p) => p.when === "call")
        && ownCall !== undefined
        && ownCalls.length === 1
        && ownCall.outcome === "failed"
      ? attempt
      : null;
  }
  if (attempt.slice(0, -1).some((p) => p !== setup && p.when !== "call")) return null;
  // pytest-retry shares setup across calls. A retried call is not a verdict.
  const body = attempt.at(-2);
  if (
    setup.outcome === "passed"
      ? body?.when !== "call" || body.subtest || body.outcome === "retried"
      : attempt.length !== 2
  )
    return null;
  if (attempt.slice(0, attempt.indexOf(setup)).some((p) => p.outcome === "retried")) return null;
  if (!cleanPrefix && !attempt.some((p) => p.outcome === "failed")) return null;
  return attempt;
}

function retryBoundary(phases: Stream): { start: number; cleanPrefix: boolean } {
  const last = phases.findLastIndex((p) => p.outcome === "rerun");
  let start = last + 1;
  // rerunfailures may flush the discarded teardown after its marker,
  // and log subtests before the next buffered setup.
  if (last >= 0 && phases[start]?.when === "teardown") start++;
  let cleanPrefix = !phases.slice(0, start).some((p) => p.outcome === "failed");
  // flaky can hide the call, or both setup and call until min_passes.
  for (let i = start; i < phases.length - 1; i++) {
    if (phases[i]?.when !== "teardown") continue;
    const prior = phases.slice(start, i);
    if (
      phases[i]?.outcome !== "passed" ||
      prior.some((p, n) => p.outcome !== "passed" || p.when !== (n === 0 ? "setup" : "call"))
    )
      cleanPrefix = false;
    start = i + 1;
  }
  return { start, cleanPrefix };
}

export interface Attempt {
  readonly reports: Stream;
  readonly timed: Stream;
}

/** 032-754: ordinary files keep 0.1.812's first reports and total time,
 * except a pass must have a complete body and no contradictory failure.
 * Neither an unfinished neighbour nor a missing session can veto them.
 * A recording without pids has a single reporter. */
export function attempts(phases: Stream): Attempt[] {
  const streams = new Map<number | undefined, PhaseEvent[]>();
  for (const phase of phases) {
    if (
      phase.outcome === "retried"
        ? phase.when !== "call"
        : !["passed", "failed", "skipped", "rerun"].includes(phase.outcome)
    )
      return [];
    const stream = streams.get(phase.pid);
    if (stream) stream.push(phase);
    else streams.set(phase.pid, [phase]);
  }
  const reporters = [...streams.values()];
  const duplicate = reporters.find(duplicateFailure);
  if (duplicate) return [{ reports: duplicate, timed: phases }];
  if (!reporters.some(repeated)) return ordinary(phases, reporters);

  const complete: Attempt[] = [];
  for (const timed of reporters) {
    const reports = finalAttempt(timed);
    if (reports) complete.push({ reports, timed });
  }
  return complete;
}

/** One controller can witness both executions of a duplicated id, even
 * when workers disagree. Count only complete executions, not hidden retries
 * or copies on separate reporters. Any of those executions can fail. */
function duplicateFailure(stream: Stream): boolean {
  if (!stream.some((p) => p.outcome === "failed")) return false;
  if (stream.some((p) => p.outcome === "rerun" || p.outcome === "retried")) return false;
  const setups = stream.filter((p) => p.when === "setup");
  if (setups.length < 2) return false;
  const bodies = stream.filter((p) => p.when === "call" && !p.subtest);
  const ends = stream.filter((p) => p.when === "teardown");
  return (
    ends.length === setups.length &&
    bodies.length === setups.filter((p) => p.outcome === "passed").length
  );
}

/** An xdist controller can report multiple executions of one id (--dist each
 * or duplicate ids). Their calls can interleave before either teardown.
 * A teardown without a body can instead be flaky suppressing a retry. */
function repeated(stream: Stream): boolean {
  let calls = 0;
  let setups = 0;
  for (const phase of stream) {
    if (phase.subtest || phase.outcome === "rerun" || phase.outcome === "retried") return true;
    if (phase.when === "setup" && phase.outcome === "passed") setups++;
    if (phase.when === "call") calls++;
    if (
      phase.when === "teardown" &&
      phase !== stream.at(-1) &&
      calls === 0 &&
      (setups > 0 || phase === stream[0])
    )
      return true;
  }
  return calls > 1 && calls > setups;
}

function ordinary(phases: Stream, reporters: readonly Stream[]): Attempt[] {
  const setup = phases.find((p) => p.when === "setup");
  // A skipped or failed setup has no call, even if a duplicate execution does.
  const call =
    !setup || setup.outcome === "passed" ? phases.find((p) => p.when === "call") : undefined;
  const teardown = phases.find((p) => p.when === "teardown");
  const reports = [setup, call, teardown].filter((p) => p !== undefined);
  const passing = reports.every(
    (p) => p.outcome !== "failed" && (p.when === "teardown" || p.outcome !== "skipped"),
  );
  if (!teardown || (passing && !reporters.some(hasBody))) return [];
  return [{ reports, timed: phases }];
}

/** No joining a setup on one process to a call or teardown on another. */
function hasBody(stream: Stream): boolean {
  let setup = false;
  let call = false;
  for (const p of stream) {
    if (p.when === "setup" && p.outcome === "passed") setup = true;
    if (p.when === "call" && setup && p.outcome === "passed") call = true;
    if (p.when === "teardown" && call) return true;
  }
  return false;
}
