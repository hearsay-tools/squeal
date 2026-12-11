// Throwaway probe: the real TS key functions vs an independent re-implementation of the byte
// layout (as a Rust port would write it), over 011-35's golden inputs plus edge cases.
// Run: node --import ./ts-loader.mjs golden-keys.mjs <repo root>
import { createHash } from "node:crypto";
import { pathToFileURL } from "node:url";
const root = process.argv[2];
const m = (p) => import(pathToFileURL(`${root}/${p}`).href);
const { checkKey } = await m("src/core/keys/check-key.ts");
const { environmentHash } = await m("src/core/keys/environment-hash.ts");
const { KEY_FORMAT_VERSION } = await m("src/core/keys/key-format.ts");
const { blobHash } = await m("src/core/hash/blob.ts");

// --- independent re-implementation, from the documented layout only ---
const sha256hex = (s) => createHash("sha256").update(s).digest("hex");
const cu = (a, b) => (a < b ? -1 : a > b ? 1 : 0); // UTF-16 code-unit order
function envHashSpec(core, runner, hashOf, format) {
  const files = [...new Set(runner.files)].sort(cu).map((p) => [p, hashOf(p)]);
  const env = Object.entries(core.env).sort(([a], [b]) => cu(a, b));
  return sha256hex(JSON.stringify(["squeal-environment/1", format, core.nodeVersion, core.platform, core.arch,
    core.installedDependencies, env, runner.project, runner.runnerName, runner.runnerVersion,
    runner.adapterVersion, runner.resolvedConfig, files]));
}
function checkKeySpec(env, testFile, paths, hashOf, deps = "") {
  const segs = paths.map((p) => { const h = hashOf(p); if (h === null) return "";
    return `${p}\0${p.endsWith("/") ? "names on disk " : ""}${h}\0`; }).join("");
  return sha256hex(JSON.stringify(["squeal-check-key/2", env, testFile.project, testFile.path, deps]) + "\0" + segs);
}
// --- inputs: test/keys/validity/cases/key/golden.ts, copied ---
const h = (p) => createHash("sha256").update(`content of ${p}`).digest("hex").slice(0, 40);
const paths = ["vitest.config.ts", "test/setup.ts", "src/a.ts", "src/b.ts", "test/a.test.ts"];
const hashes = { ...Object.fromEntries(paths.map((p) => [p, h(p)])), "src/missing.ts": null, "data/": h("data/") };
const hashOf = (p) => hashes[p] ?? null;
const core = { squealVersion: "0.1.0", nodeVersion: "v24.21.0", platform: "linux", arch: "x64",
  installedDependencies: "deps-fingerprint", env: { CI: "1", NODE_ENV: "test" } };
const runner = { project: "app", runnerName: "vitest", runnerVersion: "3.2.4", adapterVersion: "3",
  resolvedConfig: '{"root":"."}', files: ["vitest.config.ts", "test/setup.ts"] };
const testFile = { project: "app", path: "test/a.test.ts" };
const closure = (ps) => ({ testFile, paths: ps, complete: true, method: "static imports plus declared inputs" });
const cases = [
  ["golden", ["src/a.ts", "src/b.ts", "src/missing.ts", "test/a.test.ts"], ""],
  ["golden+deps", ["src/a.ts", "src/b.ts", "src/missing.ts", "test/a.test.ts"], "pkg@1.0.0"],
  ["listing segment", ["data/", "src/a.ts", "test/a.test.ts"], ""],
];
console.log(`KEY_FORMAT_VERSION=${KEY_FORMAT_VERSION}`);
const env = environmentHash(core, runner, hashOf);
const envS = envHashSpec(core, runner, hashOf, KEY_FORMAT_VERSION);
console.log(`env ts=${env} spec=${envS} ${env === envS ? "SAME" : "DIFF"}`);
for (const [name, ps, deps] of cases) {
  const k = checkKey(env, closure(ps), hashOf, deps), s = checkKeySpec(env, testFile, ps, hashOf, deps);
  console.log(`${name}: ts=${k} ${k === s ? "SAME" : "DIFF spec=" + s}`);
}
// Edge: env value and resolvedConfig with characters whose JSON escaping a port must match.
const tricky = { ...core, env: { A: 'q"\\\n\t\u0001\u007f é😀/' } };
const trickyRunner = { ...runner, resolvedConfig: '{"a":" "}\u0000' };
const e2 = environmentHash(tricky, trickyRunner, hashOf), s2 = envHashSpec(tricky, trickyRunner, hashOf, KEY_FORMAT_VERSION);
console.log(`escaping env ts=${e2} ${e2 === s2 ? "SAME" : "DIFF"}; JSON of value: ${JSON.stringify(tricky.env.A)}`);
// Git blob hash: empty file must be git's well-known e69de29b...
console.log(`blob(empty,sha1)=${blobHash(new Uint8Array(), "sha1")} blob("hi\\n",sha256)=${blobHash(Buffer.from("hi\n"), "sha256")}`);
// Sort order: UTF-16 code units vs UTF-8 bytes (what Rust's str Ord gives).
const names = ["a～", "a\u{1F600}", "a"];
const byCU = [...names].sort(cu), byBytes = [...names].sort((a, b) => Buffer.compare(Buffer.from(a), Buffer.from(b)));
console.log(`code-unit order: ${byCU.map((s) => s.codePointAt(1).toString(16))}; byte order: ${byBytes.map((s) => s.codePointAt(1).toString(16))}`);
// JS regex \s (used by code bodyHash and lint lineHash) vs Unicode White_Space: U+FEFF.
console.log(`JS /\\s/ matches U+FEFF: ${/\s/.test("﻿")}, U+0085: ${/\s/.test("\u0085")}, U+180E: ${/\s/.test("᠎")}`);
