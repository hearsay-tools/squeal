/*
 * Row 005-170 (spec 005 D6): the catalog's Markdown, rendered from the four reference files in
 * their source order. The same input gives the same bytes: no version, date or machine path.
 * Prose is escaped outside its inline code; names, examples and fixed defaults are inline code;
 * a `|` inside a table cell is escaped, inline code included, as GitHub-flavoured tables need.
 */
import { type Command, findFence, type Reference, type Setting } from "./reference-format.js";

const INTRO =
  "The public commands of `squeal` with their flags, and the settings of `squeal.config.json`, the host config and `pools.json` with their defaults. For the version installed here, `squeal --version` names it and `squeal <command> --help` gives its own help.";

const SETTINGS: readonly { key: "repository" | "host" | "pools"; title: string; file: string }[] = [
  {
    key: "repository",
    title: "Repository settings",
    file: "`squeal.config.json` at the repository root: this repository's checks and policy.",
  },
  {
    key: "host",
    title: "Host settings",
    file: "`~/.config/squeal/config.json`, or `$XDG_CONFIG_HOME/squeal/config.json` when `XDG_CONFIG_HOME` is an absolute path: this machine's settings for every repository.",
  },
  {
    key: "pools",
    title: "Pool settings",
    file: "`pools.json` beside the host settings: the remote machines tests may run on. Ask the user before enabling remote execution: it transfers files, provisions machines and can incur billing.",
  },
];

/** Markdown punctuation that changes how prose renders, escaped with a backslash. */
const PROSE_SPECIAL = /[\\*_[\]<>&~|]/g;

function escapeProse(text: string): string {
  return text.replace(PROSE_SPECIAL, (c) => `\\${c}`);
}

/** Prose with its inline code kept as written; `|` escaped inside code too when in a table. */
function inline(text: string, inTable: boolean): string {
  let out = "";
  let at = 0;
  while (at < text.length) {
    const open = text.indexOf("`", at);
    if (open === -1) break;
    out += escapeProse(text.slice(at, open));
    const fence = /^`+/.exec(text.slice(open))?.[0] ?? "`";
    const close = findFence(text, open + fence.length, fence.length);
    // The reader refuses an unclosed span; render it as escaped prose all the same.
    if (close === -1) return out + escapeProse(text.slice(open)).replaceAll("`", "\\`");
    const code = text.slice(open, close + fence.length);
    out += inTable ? code.replaceAll("|", "\\|") : code;
    at = close + fence.length;
  }
  return out + escapeProse(text.slice(at));
}

/** A paragraph that a leading `-`, `+` or `1.` would turn into a list. */
function paragraph(text: string): string {
  return inline(text, false).replace(/^([-+])|^(\d+)([.)])/, (_, mark, digits, end) =>
    mark === undefined ? `${digits}\\${end}` : `\\${mark}`,
  );
}

/** Plain text as inline code; the reader keeps backticks out of plain fields. */
function code(text: string, inTable: boolean): string {
  return `\`${inTable ? text.replaceAll("|", "\\|") : text}\``;
}

/** A fixed default (a JSON literal) is code; words such as `required` stay prose. */
function defaultCell(value: string): string {
  try {
    JSON.parse(value);
    return code(value, true);
  } catch {
    return inline(value, true);
  }
}

function commandSection(command: Command): string[] {
  const lines = [
    `### ${code(`squeal ${command.name}`, false)}`,
    "",
    paragraph(command.description),
    "",
    `Example: ${code(command.example, false)}`,
    "",
  ];
  if (command.flags.length === 0) return lines;
  lines.push("| Flag | Meaning |", "| --- | --- |");
  for (const flag of command.flags) {
    lines.push(`| ${code(flag.name, true)} | ${inline(flag.description, true)} |`);
  }
  lines.push("");
  return lines;
}

function settingsSection(title: string, file: string, settings: readonly Setting[]): string[] {
  const lines = [
    `## ${title}`,
    "",
    file,
    "",
    "| Setting | Default | Meaning |",
    "| --- | --- | --- |",
  ];
  for (const setting of settings) {
    lines.push(
      `| ${code(setting.name, true)} | ${defaultCell(setting.default)} | ${inline(setting.description, true)} |`,
    );
  }
  lines.push("");
  return lines;
}

/** The catalog's Markdown: one trailing newline, no trailing spaces. */
export function renderCatalog(reference: Reference): string {
  const lines = ["# Squeal reference", "", INTRO, "", "## Commands", ""];
  for (const command of reference.commands) lines.push(...commandSection(command));
  for (const { key, title, file } of SETTINGS) {
    lines.push(...settingsSection(title, file, reference[key]));
  }
  return `${lines.join("\n").replace(/\n+$/, "")}\n`;
}
