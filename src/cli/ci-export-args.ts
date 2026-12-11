/*
 * `squeal ci export`'s arguments (spec 018 D9; D40, row 018-93):
 * `--parts <dir|file>...`, `--out <file>`, and for a pull request's
 * carry-forward `--carry <export>...`, `--select <manifest>` and
 * `--with-input-hashes`.
 */

export const EXPORT_USAGE =
  "usage: squeal ci export --parts <dir|file>... [--out <file>]\n" +
  "       [--carry <export>...] [--select <manifest>] [--with-input-hashes]\n";

export interface ExportArgs {
  readonly parts: readonly string[];
  readonly out: string | null;
  /** D40: earlier pushes' exports whose verified passes this one carries. */
  readonly carry: readonly string[];
  /** D40: the plan of the selected run the parts come from. */
  readonly select: string | null;
  /** D40: attach `carryState` without carrying. */
  readonly withInputHashes: boolean;
}

/** The values after `args[i]` up to the next flag; `i` moves past them. */
function values(args: readonly string[], at: { i: number }): string[] {
  const out: string[] = [];
  while (at.i + 1 < args.length && !(args[at.i + 1] as string).startsWith("--")) {
    out.push(args[++at.i] as string);
  }
  return out;
}

/** One `--flag value` or `--flag=value`, or `null` when it names none. */
function single(args: readonly string[], at: { i: number }, flag: string): string | null {
  const arg = args[at.i] as string;
  const value = arg === flag ? args[++at.i] : arg.slice(flag.length + 1);
  return value === undefined || value === "" ? null : value;
}

export function parseExport(args: readonly string[]): ExportArgs | { readonly error: string } {
  const parts: string[] = [];
  const carry: string[] = [];
  let out: string | null = null;
  let select: string | null = null;
  let withInputHashes = false;
  const at = { i: 0 };
  for (; at.i < args.length; at.i++) {
    const arg = args[at.i] as string;
    const [flag] = arg.split("=", 1);
    if (flag === "--parts" || flag === "--carry") {
      const list = flag === "--parts" ? parts : carry;
      const given = arg === flag ? values(args, at) : [arg.slice(flag.length + 1)];
      if (given.length === 0 || given.includes("")) {
        return {
          error: flag === "--parts" ? "--parts names no directory" : "--carry names no export",
        };
      }
      list.push(...given);
    } else if (flag === "--out" || flag === "--select") {
      const value = single(args, at, flag);
      if (value === null) {
        return { error: flag === "--out" ? "--out names no file" : "--select names no manifest" };
      }
      if (flag === "--out") out = value;
      else select = value;
    } else if (arg === "--with-input-hashes") {
      withInputHashes = true;
    } else return { error: `unknown argument "${arg}"` };
  }
  // D40: a plan that selected nothing has no part; whether it did is read from the plan.
  if (parts.length === 0 && (carry.length === 0 || select === null)) {
    return { error: "no --parts: name the directories the shards wrote" };
  }
  return { parts, out, carry, select, withInputHashes };
}
