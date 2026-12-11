/*
 * Row 018-94: a parser for the YAML the README's workflows use, so tests
 * read them as GitHub does rather than as text. No YAML library is a direct
 * dependency and `actionlint` is not installed where tests run. It knows
 * block mappings, `- ` sequences, `|` literal blocks, `[a, b]` flow lists,
 * quoted and plain scalars, and comment lines; anything else throws, so a
 * recipe that leaves the subset fails here instead of passing unread.
 */

export type Yaml = string | null | Yaml[] | { [key: string]: Yaml };

interface Line {
  readonly indent: number;
  readonly text: string;
  /** 1-based line number in the document. */
  readonly at: number;
}

const KEY = /^([A-Za-z0-9_.-]+):(?:\s+(.*))?$/;

function scalar(text: string, at: number): Yaml {
  if (text.startsWith("[") && text.endsWith("]")) {
    const inner = text.slice(1, -1).trim();
    return inner === "" ? [] : inner.split(",").map((item) => scalar(item.trim(), at));
  }
  if (text.startsWith('"')) {
    if (!text.endsWith('"') || text.length < 2) throw new Error(`line ${at}: unclosed "`);
    return JSON.parse(text) as string;
  }
  if (text.startsWith("'")) {
    if (!text.endsWith("'") || text.length < 2) throw new Error(`line ${at}: unclosed '`);
    return text.slice(1, -1).replace(/''/g, "'");
  }
  if (/^[{&*!%@`|>]/.test(text) && !text.startsWith("${{")) {
    throw new Error(`line ${at}: "${text}" is outside the parsed subset`);
  }
  return text;
}

class Parser {
  private i = 0;
  constructor(
    private readonly lines: Line[],
    private readonly raw: readonly string[],
  ) {}

  private peek(): Line | undefined {
    return this.lines[this.i];
  }

  /** The first line not parsed yet. */
  next(): Line | undefined {
    return this.peek();
  }

  block(indent: number): Yaml {
    const first = this.peek();
    if (first === undefined || first.indent < indent) return null;
    if (first.indent > indent) throw new Error(`line ${first.at}: unexpected indent`);
    return first.text.startsWith("- ") ? this.sequence(indent) : this.mapping(indent);
  }

  private sequence(indent: number): Yaml[] {
    const items: Yaml[] = [];
    for (
      let line = this.peek();
      line?.indent === indent && line.text.startsWith("- ");
      line = this.peek()
    ) {
      const rest = line.text.slice(2);
      if (KEY.test(rest)) {
        // The item is a mapping whose first key shares the dash's line.
        this.lines[this.i] = { indent: indent + 2, text: rest, at: line.at };
        items.push(this.mapping(indent + 2));
      } else {
        this.i++;
        items.push(scalar(rest, line.at));
      }
    }
    return items;
  }

  private mapping(indent: number): { [key: string]: Yaml } {
    const map: { [key: string]: Yaml } = {};
    for (let line = this.peek(); line?.indent === indent; line = this.peek()) {
      const match = KEY.exec(line.text);
      if (match === null) {
        throw new Error(`line ${line.at}: expected "key: value", got "${line.text}"`);
      }
      const [, key = "", value] = match;
      if (key in map) throw new Error(`line ${line.at}: duplicate key ${key}`);
      this.i++;
      if (value === "|") map[key] = this.literal(indent, line.at);
      else if (value === undefined || value === "") {
        const next = this.peek();
        map[key] = next !== undefined && next.indent > indent ? this.block(next.indent) : null;
      } else map[key] = scalar(value, line.at);
    }
    return map;
  }

  /** A `|` block: the raw lines after line `at` indented past `indent`, the block's indent removed. */
  private literal(indent: number, at: number): string {
    const body: string[] = [];
    let row = at; // 0-based index of the line after line `at`
    let cut: number | null = null;
    while (row < this.raw.length) {
      const text = this.raw[row] as string;
      const lead = text.length - text.trimStart().length;
      if (text.trim() !== "" && lead <= indent) break;
      if (text.trim() !== "") cut ??= lead;
      body.push(text.slice(cut ?? 0));
      row++;
    }
    while ((this.peek()?.at ?? Number.POSITIVE_INFINITY) <= row) this.i++;
    while (body.length > 0 && body[body.length - 1] === "") body.pop();
    return `${body.join("\n")}\n`;
  }
}

/** The document `text` parsed; throws on YAML outside the subset. */
export function parseYaml(text: string): Yaml {
  const raw = text.split("\n");
  const lines: Line[] = [];
  raw.forEach((line, n) => {
    if (line.includes("\t")) throw new Error(`line ${n + 1}: tab`);
    const trimmed = line.trim();
    if (trimmed === "" || trimmed.startsWith("#")) return;
    lines.push({ indent: line.length - line.trimStart().length, text: trimmed, at: n + 1 });
  });
  const parser = new Parser(lines, raw);
  const doc = parser.block(0);
  const left = parser.next();
  if (left !== undefined) throw new Error(`line ${left.at}: not parsed`);
  return doc;
}
