/*
 * Row 032-17: one golden case of `test/contracts/status-text/`, and the
 * zone it runs in. A case with `tz` runs with `process.env.TZ` set to it,
 * and its line records the offset Node used at each instant the input
 * names (`since`, `at`), so the Rust test needs no process-wide `TZ`.
 */

export interface TextCase {
  readonly kind: string;
  readonly name: string;
  readonly input: Record<string, unknown>;
  /** The `TZ` the case runs in; none for a text that reads no local clock. */
  readonly tz?: string;
}

/** A case's kind with the TypeScript function that answers it. */
export type Kinds = Readonly<Record<string, (input: Record<string, unknown>) => unknown>>;

/** Days since 1970-01-01 of a proleptic Gregorian date (Howard Hinnant's `days_from_civil`). */
function daysFromCivil(y: number, m: number, d: number): number {
  const year = m <= 2 ? y - 1 : y;
  const era = Math.floor(year / 400);
  const yoe = year - era * 400;
  const doy = Math.floor((153 * (m + (m > 2 ? -3 : 9)) + 2) / 5) + d - 1;
  const doe = yoe * 365 + Math.floor(yoe / 4) - Math.floor(yoe / 100) + doy;
  return era * 146097 + doe - 719468;
}

/**
 * Local time minus UTC at `at`, in milliseconds, from the local getters
 * Node's clock texts read; `null` for an invalid date. Built from the
 * calendar fields, not `Date.UTC`, so it holds at the ±8.64e15 range edges.
 */
export function offsetAt(at: number): { t: number; offset: number } | null {
  const d = new Date(at);
  const t = d.getTime();
  if (Number.isNaN(t)) return null;
  const days = daysFromCivil(d.getFullYear(), d.getMonth() + 1, d.getDate());
  const ms = ((d.getHours() * 60 + d.getMinutes()) * 60 + d.getSeconds()) * 1000;
  return { t, offset: days * 86_400_000 + ms + d.getMilliseconds() - t };
}

/** The keys whose numbers a case's text may format as a clock. */
const INSTANT_KEYS = new Set(["since", "at", "estimatedEnd", "yieldsAt"]);

/** Every number under an `INSTANT_KEYS` key in `value`: the instants a case's text may format. */
export function instantsOf(value: unknown, key = ""): number[] {
  if (typeof value === "number") return INSTANT_KEYS.has(key) ? [value] : [];
  if (Array.isArray(value)) return value.flatMap((v) => instantsOf(v));
  if (value !== null && typeof value === "object") {
    return Object.entries(value).flatMap(([k, v]) => instantsOf(v, k));
  }
  return [];
}

/**
 * `JSON.stringify` with the numbers JSON has no form for, `NaN`, the
 * infinities and `-0`, as `{"$num": "NaN"}`: the Rust test reads them back
 * as the doubles they are.
 */
export function stringify(value: unknown): string {
  return JSON.stringify(value, (_key, v: unknown) => {
    if (typeof v !== "number") return v;
    if (Number.isNaN(v)) return { $num: "NaN" };
    if (v === Infinity) return { $num: "Infinity" };
    if (v === -Infinity) return { $num: "-Infinity" };
    if (Object.is(v, -0)) return { $num: "-0" };
    return v;
  });
}
