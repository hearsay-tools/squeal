import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath, pathToFileURL } from "node:url";
import { type Kinds, offsetAt, stringify, type TextCase } from "../status-text/case.js";
import { DAEMON_KINDS, daemonCases } from "./daemon-cases.js";
import { LINE_KINDS, lineCases } from "./line-cases.js";
import { OUTSTANDING_KINDS, outstandingCases } from "./outstanding-cases.js";
import { STEP_KINDS, stepCases } from "./step-cases.js";

/*
 * Row 032-19 (spec 032, Wave 3b): `work.jsonl`, the golden file of the
 * work lines of text `status`, one line per case,
 * `{"kind","name","input","zone"?,"output"}`, each output from the real
 * TypeScript function. A function that throws records
 * `{"throws": String(error)}`. A case with a zone ran with
 * `process.env.TZ` set to `zone.tz`; `zone.offsets` holds the offset Node
 * used at every number of the input (`[t, offset]`, `t` the date's time
 * value), so the Rust test answers any clock the text reads and fails on
 * any other. `squeal-text`'s `tests/work_golden.rs` must give the same.
 *
 * Node applies a `TZ` change only on the main thread, so the drift test
 * (`status-work.test.ts`) runs this file in a child process. After a
 * deliberate change: `pnpm exec tsx test/contracts/status-work/generate.ts --write`.
 */

export const GOLDEN = fileURLToPath(new URL("work.jsonl", import.meta.url));

const KINDS: Kinds = { ...DAEMON_KINDS, ...STEP_KINDS, ...LINE_KINDS, ...OUTSTANDING_KINDS };

function inZone<T>(tz: string | undefined, run: () => T): T {
  if (tz === undefined) return run();
  const before = process.env.TZ;
  process.env.TZ = tz;
  try {
    return run();
  } finally {
    if (before === undefined) delete process.env.TZ;
    else process.env.TZ = before;
  }
}

function assertZonesApply(): void {
  const at = Date.UTC(2026, 0, 1);
  const kolkata = inZone("Asia/Kolkata", () => offsetAt(at)?.offset);
  const utc = inZone("UTC", () => offsetAt(at)?.offset);
  if (kolkata !== 19_800_000 || utc !== 0) {
    throw new Error("process.env.TZ does not apply here; run the generator on a main thread");
  }
}

/** Every number in `value`: the instants a case's text may format as a clock. */
function numbersOf(value: unknown): number[] {
  if (typeof value === "number") return [value];
  if (Array.isArray(value)) return value.flatMap(numbersOf);
  if (value !== null && typeof value === "object") return Object.values(value).flatMap(numbersOf);
  return [];
}

function outputOf(fn: (input: Record<string, unknown>) => unknown, input: Record<string, unknown>) {
  try {
    const output = fn(input);
    return output === undefined ? null : output;
  } catch (error) {
    return { throws: String(error) };
  }
}

function caseLine(c: TextCase): string {
  const fn = KINDS[c.kind];
  if (fn === undefined) throw new Error(`no function for kind ${c.kind}`);
  return inZone(c.tz, () => {
    const output = outputOf(fn, c.input);
    const line: Record<string, unknown> = { kind: c.kind, name: c.name, input: c.input };
    if (c.tz !== undefined) {
      const seen = new Map<number, number>();
      for (const at of numbersOf(c.input)) {
        const o = offsetAt(at);
        if (o !== null) seen.set(o.t, o.offset);
      }
      line.zone = { tz: c.tz, offsets: [...seen] };
    }
    line.output = output;
    return stringify(line);
  });
}

export function generate(): string {
  assertZonesApply();
  const cases = [...daemonCases(), ...stepCases(), ...lineCases(), ...outstandingCases()];
  const seen = new Set<string>();
  for (const c of cases) {
    const id = `${c.kind}/${c.name}`;
    if (seen.has(id)) throw new Error(`two cases named ${id}`);
    seen.add(id);
  }
  const header = stringify({ contract: "status-work", kinds: Object.keys(KINDS) });
  return `${[header, ...cases.map(caseLine)].join("\n")}\n`;
}

export function stored(): string {
  return readFileSync(GOLDEN, "utf8");
}

if (process.argv[1] !== undefined && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const text = generate();
  if (process.argv.includes("--write")) writeFileSync(GOLDEN, text);
  else process.stdout.write(text);
}
