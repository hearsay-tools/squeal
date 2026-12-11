import type { Case } from "../../case.js";

/*
 * Spec 018 D41 (row 018-90): `ci.proof.ignore` decides only what
 * `squeal ci proof` may leave out of a tree comparison, never what a key is,
 * so a repository that sets it keys as one that does not. The values reach
 * each rule of the leaf: an ordered list with `!`, a glob that cannot
 * compile, and a value that is not a list.
 */

const TEST = "test/app.test.ts";

const files = (ignore: unknown) => ({
  "squeal.config.json": `${JSON.stringify({ ci: { proof: { ignore } } })}\n`,
  "src/app.ts": "export const app = 1;\n",
  [TEST]: "import '../src/app';\n",
});

const closures = [{ path: TEST, imports: ["src/app.ts"] }];

const values: readonly [string, unknown][] = [
  ["an ordered list with a ! glob", ["docs/**", "!docs/**/probes/**"]],
  ["a bare !", ["docs/**", "!"]],
  ["a value that is not a list", "docs/**"],
];

export const PROOF_IGNORE: readonly Case[] = values.map(([what, ignore]) => ({
  kind: "assemble",
  name: `a repository with ci.proof.ignore set to ${what}`,
  why: "018-90: ci.proof.ignore only steers ci proof, so the keys equal the last release's, which does not know the key",
  input: { files: files(ignore), closures },
}));
