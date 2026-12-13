/**
 * Row 005-167 (spec 005 D6, `tasks/wave-48.md` "Shared format"): the
 * strict reader of `reference/commands.json`. It fails closed: every
 * problem is named, and a catalog with one is not compared.
 */

export const CATALOG_FILE = "reference/commands.json";

export interface CatalogFlag {
  readonly name: string;
  readonly description: string;
}

export interface CatalogCommand {
  /** `status`, `ci proof`, `--help`: no `squeal ` prefix. */
  readonly name: string;
  readonly description: string;
  /** A safe concrete command line starting `squeal `. */
  readonly example: string;
  readonly flags: readonly CatalogFlag[];
}

const COMMAND_KEYS = ["name", "description", "example", "flags"];
const FLAG_KEYS = ["name", "description"];

const NAME = /^(?:--(?:help|version)|[a-z][a-z0-9-]*(?: [a-z][a-z0-9-]*)*)$/;
const FLAG_NAME = /^(?:--[a-z][a-z0-9-]*|-[a-zA-Z])$/;

function isObject(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

/** What a one-line description must not hold: tables, links, HTML, headings, line breaks. */
export function textProblem(text: string): string | null {
  if (text.trim() === "") return "is empty";
  if (text !== text.trim()) return "has leading or trailing space";
  if (/[\r\n\t]/.test(text)) return "is not one line";
  if (((text.match(/`/g) ?? []).length & 1) === 1) return "has an unclosed backtick";
  // Inline code may hold `<dir>` or `load|environment`; the prose around it may not.
  const prose = text.replace(/`[^`]*`/g, "code");
  if (/\|/.test(prose)) return "holds a table";
  if (/\]\(|https?:\/\//.test(prose)) return "holds a link";
  if (/<\/?[a-zA-Z][^>]*>/.test(prose)) return "holds HTML";
  if (/^#/.test(prose)) return "starts like a heading";
  return null;
}

/** A plain string: no Markdown around it, one line. */
function plainProblem(text: string): string | null {
  if (text.trim() === "" || text !== text.trim()) return "must be a non-empty trimmed string";
  if (/[`\r\n\t]/.test(text)) return "must be plain text on one line, without backticks";
  return null;
}

export function parseCatalog(
  text: string,
): { readonly catalog: readonly CatalogCommand[] } | { readonly errors: readonly string[] } {
  let parsed: unknown;
  try {
    parsed = JSON.parse(text);
  } catch (error) {
    return { errors: [`${CATALOG_FILE}: not valid JSON (${(error as Error).message})`] };
  }
  if (!Array.isArray(parsed) || parsed.length === 0) {
    return { errors: [`${CATALOG_FILE}: must be a non-empty JSON array of commands`] };
  }
  const errors: string[] = [];
  const names = new Set<string>();
  parsed.forEach((entry, index) => {
    const at = `${CATALOG_FILE} [${index}]`;
    errors.push(...commandErrors(at, entry));
    if (isObject(entry) && typeof entry.name === "string") {
      if (names.has(entry.name)) errors.push(`${at}: repeats command "${entry.name}"`);
      names.add(entry.name);
    }
  });
  return errors.length > 0 ? { errors } : { catalog: parsed as CatalogCommand[] };
}

function commandErrors(at: string, entry: unknown): string[] {
  if (!isObject(entry)) return [`${at}: must be an object`];
  const errors = unknownKeys(at, entry, COMMAND_KEYS);
  const { name, description, example, flags } = entry;
  if (typeof name !== "string" || !NAME.test(name) || name.startsWith("squeal ")) {
    errors.push(
      `${at}: "name" must be a command path such as "ci proof", got ${JSON.stringify(name)}`,
    );
  }
  const named = `${at} ${typeof name === "string" ? name : ""}`.trimEnd();
  const described = typeof description === "string" ? textProblem(description) : "is not a string";
  if (described !== null) errors.push(`${named}: "description" ${described}`);
  const plain = typeof example === "string" ? plainProblem(example) : "must be a string";
  if (plain !== null) errors.push(`${named}: "example" ${plain}`);
  else if (!(example as string).startsWith("squeal ")) {
    errors.push(`${named}: "example" must start with "squeal "`);
  }
  if (flags === undefined) return errors;
  if (!Array.isArray(flags)) {
    errors.push(`${named}: "flags" must be an array`);
    return errors;
  }
  const seen = new Set<unknown>();
  flags.forEach((flag, index) => {
    const flagAt = `${named} flags[${index}]`;
    if (!isObject(flag)) {
      errors.push(`${flagAt}: must be an object`);
      return;
    }
    errors.push(...unknownKeys(flagAt, flag, FLAG_KEYS));
    if (typeof flag.name !== "string" || !FLAG_NAME.test(flag.name)) {
      errors.push(
        `${flagAt}: "name" must be a flag such as "--json", got ${JSON.stringify(flag.name)}`,
      );
    } else if (seen.has(flag.name)) errors.push(`${flagAt}: repeats flag "${flag.name}"`);
    seen.add(flag.name);
    const flagText =
      typeof flag.description === "string" ? textProblem(flag.description) : "is not a string";
    if (flagText !== null) errors.push(`${flagAt}: "description" ${flagText}`);
  });
  return errors;
}

function unknownKeys(
  at: string,
  value: Record<string, unknown>,
  keys: readonly string[],
): string[] {
  const errors = Object.keys(value)
    .filter((key) => !keys.includes(key))
    .map((key) => `${at}: unknown key "${key}"`);
  for (const key of keys) if (!(key in value)) errors.push(`${at}: missing key "${key}"`);
  return errors;
}
