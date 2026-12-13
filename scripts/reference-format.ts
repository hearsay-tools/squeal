/*
 * Row 005-170 (spec 005 D6, `docs/specifications/005-agent-adoption/tasks/wave-48.md`, "Shared
 * format"): the strict reader of the four `reference/*.json` files the catalog is rendered from.
 * Each file is a JSON array in display order; every field is one trimmed line of text. A problem
 * names the file to edit, the entry and the field, and a file's problems are reported together.
 * The reader validates data only: it never runs an example or a command the data names.
 */

export type ReferenceKind = "commands" | "repository" | "host" | "pools";

export interface Flag {
  readonly name: string;
  readonly description: string;
}

export interface Command {
  /** The path after `squeal`, as `status` or `ci proof`; `--help` for a global form. */
  readonly name: string;
  readonly description: string;
  /** A whole command line, starting `squeal `. */
  readonly example: string;
  readonly flags: readonly Flag[];
}

export interface Setting {
  /** A dotted path, as `capacity.hostSlots`, `checks[].limits.maxWorkers` or `containers.<name>.image`. */
  readonly name: string;
  readonly description: string;
  /** A JSON literal as text where it is fixed, or words such as `required` or `automatic`. */
  readonly default: string;
}

export interface Reference {
  readonly commands: readonly Command[];
  readonly repository: readonly Setting[];
  readonly host: readonly Setting[];
  readonly pools: readonly Setting[];
}

export const REFERENCE_KINDS: readonly ReferenceKind[] = [
  "commands",
  "repository",
  "host",
  "pools",
];

export const REFERENCE_FILES: Readonly<Record<ReferenceKind, string>> = {
  commands: "reference/commands.json",
  repository: "reference/repository.json",
  host: "reference/host.json",
  pools: "reference/pools.json",
};

/** Every problem found in one or more reference files. */
export class ReferenceProblems extends Error {
  constructor(readonly problems: readonly string[]) {
    super(problems.join("\n"));
    this.name = "ReferenceProblems";
  }
}

/** The text of a description outside its inline code spans, or `null` when a span never closes. */
export function proseOf(text: string): string[] | null {
  const prose: string[] = [];
  let at = 0;
  while (at < text.length) {
    const open = text.indexOf("`", at);
    if (open === -1) break;
    prose.push(text.slice(at, open));
    const fence = /^`+/.exec(text.slice(open))?.[0] ?? "`";
    const close = findFence(text, open + fence.length, fence.length);
    if (close === -1) return null;
    at = close + fence.length;
  }
  prose.push(text.slice(at));
  return prose;
}

/** The index of the next run of exactly `length` backticks from `from`, or -1. */
export function findFence(text: string, from: number, length: number): number {
  const run = /`+/g;
  run.lastIndex = from;
  for (let match = run.exec(text); match !== null; match = run.exec(text)) {
    if (match[0].length === length) return match.index;
  }
  return -1;
}

type Field = "flagName" | "plain" | "description" | "settingName" | "commandName" | "example";

/** The problems of one field's value, without its location. */
function fieldProblems(value: unknown, kind: Field): string[] {
  if (value === undefined) return ["missing"];
  if (typeof value !== "string") return ["must be a string"];
  if (value === "") return ["must not be empty"];
  if (/[\n\r\t]/.test(value)) return ["must be one line"];
  if (value.trim() !== value) return ["has leading or trailing spaces"];
  if (kind === "description") return descriptionProblems(value);
  if (value.includes("`")) return ["must be plain text, without backticks"];
  if (kind === "settingName" && /\s/.test(value)) return ["a setting path has no spaces"];
  if (kind === "commandName" && /^squeal\s/.test(value)) return ["drop the `squeal ` prefix"];
  if (
    kind === "commandName" &&
    !/^(?:--(?:help|version)|[a-z][a-z0-9-]*(?: [a-z][a-z0-9-]*)*)$/.test(value)
  )
    return ["expected a command path such as ci proof"];
  if (kind === "flagName" && !/^(?:--[a-z][a-z0-9-]*|-[a-zA-Z])$/.test(value))
    return ["expected a flag name such as --json"];
  if (kind === "example" && !value.startsWith("squeal ")) return ["must start with `squeal `"];
  return [];
}

function descriptionProblems(text: string): string[] {
  const prose = proseOf(text);
  if (prose === null) return ["unclosed inline code"];
  const outside = prose.join("");
  if (/^\s*#/.test(text)) return ["no headings"];
  if (/\]\(|\]\[|https?:\/\//.test(outside)) return ["no Markdown links"];
  if (/<[A-Za-z/!?]/.test(outside)) return ["no HTML"];
  if (outside.includes("|")) return ["no tables: put `|` in inline code"];
  return [];
}

/** The problems of one object against its exact fields, each prefixed by `where`. */
function objectProblems(
  value: unknown,
  where: string,
  noun: string,
  fields: Readonly<Record<string, Field | "flags">>,
): string[] {
  if (typeof value !== "object" || value === null || Array.isArray(value)) {
    return [`${where}: must be an object`];
  }
  const record = value as Record<string, unknown>;
  const label =
    typeof record.name === "string" ? `${where} (${JSON.stringify(record.name)})` : where;
  const found: string[] = [];
  for (const [field, kind] of Object.entries(fields)) {
    if (kind === "flags") {
      found.push(...flagsProblems(record.flags, label));
      continue;
    }
    for (const problem of fieldProblems(record[field], kind))
      found.push(`${label}: ${field}: ${problem}`);
  }
  for (const field of Object.keys(record)) {
    if (!Object.hasOwn(fields, field)) found.push(`${label}: ${field}: not a field of a ${noun}`);
  }
  return found;
}

const FLAG_FIELDS = { name: "flagName", description: "description" } as const;
const COMMAND_FIELDS = {
  name: "commandName",
  description: "description",
  example: "example",
  flags: "flags",
} as const;
const SETTING_FIELDS = {
  name: "settingName",
  description: "description",
  default: "plain",
} as const;

function flagsProblems(flags: unknown, label: string): string[] {
  if (flags === undefined) return [`${label}: flags: missing`];
  if (!Array.isArray(flags)) return [`${label}: flags: must be an array`];
  const found = flags.flatMap((flag, i) =>
    objectProblems(flag, `${label}: flags[${i + 1}]`, "flag", FLAG_FIELDS),
  );
  return [
    ...found,
    ...duplicates(
      flags,
      (i) => `${label}: flags[${i + 1}]`,
      (i) => `flags[${i + 1}]`,
    ),
  ];
}

/** A problem for each entry whose name an earlier entry already has. */
function duplicates(
  entries: readonly unknown[],
  where: (index: number) => string,
  first: (index: number) => string,
): string[] {
  const seen = new Map<string, number>();
  const found: string[] = [];
  entries.forEach((entry, i) => {
    const name = (entry as { name?: unknown } | null)?.name;
    if (typeof name !== "string") return;
    const earlier = seen.get(name);
    if (earlier === undefined) seen.set(name, i);
    else found.push(`${where(i)} (${JSON.stringify(name)}): name: duplicates ${first(earlier)}`);
  });
  return found;
}

/** The entries of one reference file's text; throws `ReferenceProblems` naming every problem. */
export function parseReferenceFile(kind: "commands", text: string): Command[];
export function parseReferenceFile(
  kind: Exclude<ReferenceKind, "commands">,
  text: string,
): Setting[];
export function parseReferenceFile(kind: ReferenceKind, text: string): Command[] | Setting[];
export function parseReferenceFile(kind: ReferenceKind, text: string): Command[] | Setting[] {
  const file = REFERENCE_FILES[kind];
  let value: unknown;
  try {
    value = JSON.parse(text);
  } catch (error) {
    throw new ReferenceProblems([`${file}: not JSON: ${(error as Error).message}`]);
  }
  if (!Array.isArray(value)) {
    throw new ReferenceProblems([`${file}: must be a JSON array of entries, not a map`]);
  }
  if (value.length === 0) throw new ReferenceProblems([`${file}: holds no entries`]);
  const fields = kind === "commands" ? COMMAND_FIELDS : SETTING_FIELDS;
  const noun = kind === "commands" ? "command" : "setting";
  const found = [
    ...value.flatMap((entry, i) => objectProblems(entry, `${file}: entry ${i + 1}`, noun, fields)),
    ...duplicates(
      value,
      (i) => `${file}: entry ${i + 1}`,
      (i) => `entry ${i + 1}`,
    ),
  ];
  if (found.length > 0) throw new ReferenceProblems(found);
  return value as Command[] | Setting[];
}
