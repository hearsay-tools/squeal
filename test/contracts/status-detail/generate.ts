import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath, pathToFileURL } from "node:url";
import { type Kinds, stringify, type TextCase } from "../status-text/case.js";
import { CONFIG_KINDS, configCases } from "./config-cases.js";
import { DETAIL_KINDS, detailCases } from "./detail-cases.js";
import { LINE_KINDS, lineCases } from "./lines-cases.js";

/*
 * Row 032-21 (spec 032, Wave 3b): `detail.jsonl`, the golden file of the
 * detail and configuration lines of text `status`, one line per case,
 * `{"kind","name","input","collation"?,"output"}`, each output from the
 * real TypeScript function, or `{"throws": "<error>"}` where it throws (a
 * time `toISOString` cannot print). `collation` holds `[a, b, sign]` of
 * `a.localeCompare(b)` for each pair of command lines the case's daemon
 * notes name: the one environment read the block makes, injected in Rust as
 * the zone is. `squeal-text`'s `tests/detail.rs` must give the same.
 *
 * The drift test (`status-detail.test.ts`) runs this file in a child process
 * with `LC_ALL=C`, so the collation is the same on every host. After a
 * deliberate change: `LC_ALL=C pnpm exec tsx test/contracts/status-detail/generate.ts --write`.
 */

export const GOLDEN = fileURLToPath(new URL("detail.jsonl", import.meta.url));

const KINDS: Kinds = { ...LINE_KINDS, ...CONFIG_KINDS, ...DETAIL_KINDS };

/** The command lines of the input's daemon notes, each once. */
function commandsOf(input: Record<string, unknown>): string[] {
  const s = input.s as { daemonNotes?: { stopped?: { commands: string[] } }[] } | undefined;
  const all = (s?.daemonNotes ?? []).flatMap((n) => n.stopped?.commands ?? []);
  return [...new Set(all)];
}

function caseLine(c: TextCase): string {
  const fn = KINDS[c.kind];
  if (fn === undefined) throw new Error(`no function for kind ${c.kind}`);
  let output: unknown;
  try {
    output = fn(c.input);
  } catch (error) {
    output = { throws: String(error) };
  }
  const line: Record<string, unknown> = { kind: c.kind, name: c.name, input: c.input };
  const commands = commandsOf(c.input);
  if (commands.length > 1) {
    line.collation = commands.flatMap((a) =>
      commands.filter((b) => b !== a).map((b) => [a, b, Math.sign(a.localeCompare(b))]),
    );
  }
  line.output = output === undefined ? null : output;
  return stringify(line);
}

export function generate(): string {
  const cases = [...lineCases(), ...configCases(), ...detailCases()];
  const seen = new Set<string>();
  for (const c of cases) {
    const id = `${c.kind}/${c.name}`;
    if (seen.has(id)) throw new Error(`two cases named ${id}`);
    seen.add(id);
  }
  const header = stringify({ contract: "status-detail", kinds: Object.keys(KINDS) });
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
