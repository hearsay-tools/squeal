import { createHash } from "node:crypto";

/*
 * Spec 032 D4: one golden vector, a TypeScript function's output over a fixed
 * input, which `rust/crates/squeal-keys` must reproduce. `kind` names the
 * function, `name` the case. Bytes, as an input or an output, are lowercase
 * hex; text stays JSON text.
 */

export interface Vector {
  readonly kind: string;
  readonly name: string;
  readonly input: unknown;
  readonly output: unknown;
}

/** UTF-8 bytes of `text` (or `bytes` themselves) as lowercase hex. */
export function hex(value: string | Uint8Array): string {
  return Buffer.from(value as Uint8Array).toString("hex");
}

/** A `hashOf` over a fixed table: a listed path's hash, `null` for an absent file. */
export function hashTable(
  hashes: Readonly<Record<string, string | null>>,
): (path: string) => string | null {
  return (path) => hashes[path] ?? null;
}

/**
 * The edge characters of D4. `ASTRAL` sorts before `PRIVATE` and `FULLWIDTH`
 * by UTF-16 code units (a surrogate is U+D83D) and after both by UTF-8 bytes.
 */
export const ASTRAL = "\u{1F600}";
export const PRIVATE = "";
export const FULLWIDTH = "～";
/** JavaScript's `\s` matches U+FEFF and not U+0085; Unicode `White_Space` is the reverse. */
export const BOM = "﻿";
export const NEXT_LINE = "\u0085";

/** A made-up sha1-length file hash for `path`, as the validity corpus's golden case writes them. */
export function fakeHash(path: string): string {
  return createHash("sha256").update(`content of ${path}`).digest("hex").slice(0, 40);
}
