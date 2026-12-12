import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath, pathToFileURL } from "node:url";
import { instantsOf, type Kinds, offsetAt, stringify, type TextCase } from "./case.js";
import { GROUP_ID_KINDS, groupIdCases } from "./group-id-cases.js";
import { RETRY_KINDS, retryCases } from "./retry-cases.js";
import { TIER_KINDS, tierCases } from "./tier-cases.js";
import { WORD_KINDS, wordCases } from "./words-cases.js";

/*
 * Row 032-17 (spec 032, Wave 3): `text.jsonl`, the status text helpers'
 * golden file, one line per case, `{"kind","name","input","zone"?,"output"}`,
 * each output from the real TypeScript function. A case with a zone ran
 * with `process.env.TZ` set to `zone.tz`; `zone.offsets` holds the offset
 * Node used, in milliseconds, at each instant of the input (`[t, offset]`,
 * `t` the date's time value). `squeal-text`'s `tests/golden.rs` must give
 * the same, but for `groupId`, which `squeal-states`' `standing_groups.rs`
 * replays.
 *
 * Node applies a `TZ` change only on the main thread, so the drift test
 * (`status-text.test.ts`) runs this file in a child process. After a
 * deliberate change: `pnpm exec tsx test/contracts/status-text/generate.ts --write`.
 */

export const GOLDEN = fileURLToPath(new URL("text.jsonl", import.meta.url));

const KINDS: Kinds = { ...WORD_KINDS, ...TIER_KINDS, ...RETRY_KINDS, ...GROUP_ID_KINDS };

/** Runs `run` with `TZ` set to `tz`, then restores it. */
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

/** Fails where a `TZ` change does not reach `Date` (a worker thread): the zones would be wrong. */
function assertZonesApply(): void {
  const at = Date.UTC(2026, 0, 1);
  const kolkata = inZone("Asia/Kolkata", () => offsetAt(at)?.offset);
  const utc = inZone("UTC", () => offsetAt(at)?.offset);
  if (kolkata !== 19_800_000 || utc !== 0) {
    throw new Error("process.env.TZ does not apply here; run the generator on a main thread");
  }
}

function caseLine(c: TextCase): string {
  const fn = KINDS[c.kind];
  if (fn === undefined) throw new Error(`no function for kind ${c.kind}`);
  return inZone(c.tz, () => {
    const output = fn(c.input);
    const line: Record<string, unknown> = { kind: c.kind, name: c.name, input: c.input };
    if (c.tz !== undefined) {
      const seen = new Map<number, number>();
      for (const at of instantsOf(c.input)) {
        const o = offsetAt(at);
        if (o !== null) seen.set(o.t, o.offset);
      }
      line.zone = { tz: c.tz, offsets: [...seen] };
    }
    line.output = output === undefined ? null : output;
    return stringify(line);
  });
}

export function generate(): string {
  assertZonesApply();
  const cases = [...wordCases(), ...tierCases(), ...retryCases(), ...groupIdCases()];
  const seen = new Set<string>();
  for (const c of cases) {
    const id = `${c.kind}/${c.name}`;
    if (seen.has(id)) throw new Error(`two cases named ${id}`);
    seen.add(id);
  }
  const header = stringify({ contract: "status-text", kinds: Object.keys(KINDS) });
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
