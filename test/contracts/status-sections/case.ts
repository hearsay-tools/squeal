/*
 * Row 032-14: one golden line of `test/contracts/status-sections/`: the
 * section's kind, the case's name, what the Rust function takes (the
 * stores' rows and the plain values other rows compute), and the snapshot
 * fields TypeScript's function gives, as `snapshot()` spreads them.
 */

export interface GoldenCase {
  readonly kind: string;
  readonly name: string;
  readonly input: Readonly<Record<string, unknown>>;
  readonly output: unknown;
}

/** A group of cases, written to its own `.jsonl` file. */
export interface CaseGroup {
  /** The file name, `<group>.jsonl`. */
  readonly group: string;
  /** Every kind the group's file may hold; the Rust test fails on any other. */
  readonly kinds: readonly string[];
  readonly cases: () => Promise<readonly GoldenCase[]>;
}

/**
 * `value` as JSON with `undefined` members dropped, as `JSON.stringify`
 * drops them, so a case's output is the payload `status --json` prints.
 */
export function plain(value: unknown): unknown {
  return value === undefined ? undefined : JSON.parse(JSON.stringify(value));
}
