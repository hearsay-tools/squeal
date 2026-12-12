/* One line of `ci.jsonl` after the header (`generate.ts`). */

export interface ContractLine {
  readonly kind: "withheld-record" | "withheld-export" | "git-names" | "end-child-start";
  readonly name: string;
  readonly input: unknown;
  readonly output: unknown;
}

/**
 * `value` as one JSON line: DEL, C1 and U+2028/U+2029, which some line
 * readers take for line ends, escaped as `\uXXXX` like C0; other text as is.
 */
export function stringify(value: unknown): string {
  return [...JSON.stringify(value)]
    .map((c) => {
      const code = c.codePointAt(0) ?? 0;
      const separator = (code >= 0x7f && code <= 0x9f) || code === 0x2028 || code === 0x2029;
      return separator ? `\\u${code.toString(16).padStart(4, "0")}` : c;
    })
    .join("");
}
