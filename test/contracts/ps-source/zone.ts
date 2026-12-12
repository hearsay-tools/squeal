/*
 * Row 032-18: the time zone a macOS case ran in, as data: its offsets from
 * UTC over a window of years, each change found by bisection to the
 * millisecond, read from Node with `TZ` set. The Rust test reads the same
 * table, so `cargo test` needs no process-wide `TZ`.
 */

export interface ZoneRecord {
  readonly name: string;
  /** The window, epoch ms: the Rust test refuses an instant outside it. */
  readonly from: number;
  readonly to: number;
  /** `[since, offsetMs]`, the first at `from`. */
  readonly offsets: readonly (readonly [number, number])[];
}

const HOUR = 3_600_000;

/** Runs `body` with `process.env.TZ` set to `name`, which Node reads at once. */
export function inZone<T>(name: string, body: () => T): T {
  const before = process.env.TZ;
  process.env.TZ = name;
  try {
    return body();
  } finally {
    if (before === undefined) delete process.env.TZ;
    else process.env.TZ = before;
  }
}

/** The offsets of the current `TZ` from the start of `fromYear` to the end of `toYear`, UTC. */
export function recordZone(name: string, fromYear: number, toYear: number): ZoneRecord {
  const offset = (t: number) => -new Date(t).getTimezoneOffset() * 60_000;
  const from = Date.UTC(fromYear, 0, 1);
  const to = Date.UTC(toYear + 1, 0, 1);
  const offsets: [number, number][] = [[from, offset(from)]];
  for (let t = from; t < to; t += HOUR) {
    const next = Math.min(t + HOUR, to);
    if (offset(next) === offset(t)) continue;
    let [lo, hi] = [t, next];
    while (hi - lo > 1) {
      const mid = Math.floor((lo + hi) / 2);
      if (offset(mid) === offset(t)) lo = mid;
      else hi = mid;
    }
    offsets.push([hi, offset(hi)]);
  }
  return { name, from, to, offsets };
}
