import { mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, relative, resolve, sep } from "node:path";
import { afterAll, beforeAll, describe, expect, it } from "vitest";

/*
 * Spec 029 D1 (row 029-07): the remote core names no vendor. Under
 * `src/core/runner-host/remote/`, a file outside `providers/` reaches the
 * providers through `providers/index.js` alone and holds no "agent37" or
 * "proxmox" string (comments aside; `ssh` stays, the one provider with a
 * top-level `target`). A provider's folder imports no other provider's
 * folder nor a top-level provider module: what they share is in
 * `providers/bootstrap/`, `providers/config.js` and, since row 026-100,
 * the proxy transport `providers/proxy.js`. Modelled on
 * `test/runners/boundaries.test.ts` (spec 016 goal 8).
 */

const ROOT = resolve(import.meta.dirname, "../../..");
const REMOTE = join(ROOT, "src/core/runner-host/remote");
const CODE = /\.[cm]?[jt]s$/;
const SPECIFIER = /\b(?:from|import|require)\s*\(?\s*["']([^"']+)["']/g;
const VENDOR = /\b(?:agent37|proxmox)\b/i;
/** Comments and string literals, in source order: a comment's quotes are not a string. */
const TOKEN =
  /\/\*[\s\S]*?\*\/|\/\/[^\n]*|"(?:\\.|[^"\\\n])*"|'(?:\\.|[^'\\\n])*'|`(?:\\.|[^`\\])*`/g;
/** What every provider folder may import under `providers/`, besides its own folder. */
const SHARED = ["bootstrap", "config.ts", "config.js", "proxy.ts", "proxy.js"];

function codeFiles(dir: string): string[] {
  return readdirSync(dir, { recursive: true, encoding: "utf8" })
    .filter((path) => CODE.test(path))
    .sort();
}

/** Each relative import of `path` under `dir`, as the absolute path it reaches. */
function importsOf(dir: string, path: string): string[] {
  const text = readFileSync(join(dir, path), "utf8");
  return [...text.matchAll(SPECIFIER)]
    .map(([, specifier]) => specifier ?? "")
    .filter((specifier) => specifier.startsWith("."))
    .map((specifier) => resolve(dir, dirname(path), specifier));
}

/** The first segment of `target` under `providers`, or null when it is outside. */
function providerPart(providers: string, target: string): string | null {
  const parts = relative(providers, target).split(sep);
  return parts[0] === ".." || parts[0] === undefined || parts[0] === "" ? null : parts[0];
}

/** Each import by a core file (outside `providers/`) of a provider module other than the registry. */
function coreReaches(remote: string): string[] {
  const providers = join(remote, "providers");
  return codeFiles(remote)
    .filter((path) => providerPart(providers, join(remote, path)) === null)
    .flatMap((path) =>
      importsOf(remote, path)
        .filter((target) => providerPart(providers, target) !== null)
        .filter((target) => relative(providers, target) !== "index.js")
        .map((target) => `${path} imports ${relative(remote, target)}`),
    );
}

/** Each import by a provider folder's file of another provider folder or a top-level provider module. */
function providerCrossings(remote: string): string[] {
  const providers = join(remote, "providers");
  const folders = readdirSync(providers, { withFileTypes: true })
    .filter((entry) => entry.isDirectory() && entry.name !== "bootstrap")
    .map((entry) => entry.name);
  return folders.flatMap((folder) =>
    codeFiles(join(providers, folder)).flatMap((path) =>
      importsOf(join(providers, folder), path)
        .filter((target) => {
          const part = providerPart(providers, target);
          return part !== null && part !== folder && !SHARED.includes(part);
        })
        .map((target) => `${join(folder, path)} imports ${relative(providers, target)}`),
    ),
  );
}

/** Each string literal naming a vendor in a core file (outside `providers/`), comments left out. */
function vendorStrings(remote: string): string[] {
  const providers = join(remote, "providers");
  return codeFiles(remote)
    .filter((path) => providerPart(providers, join(remote, path)) === null)
    .flatMap((path) =>
      [...readFileSync(join(remote, path), "utf8").matchAll(TOKEN)]
        .map(([token]) => token)
        // A comment, or a relative module path (the import rule's), is no vendor string.
        .filter((token) => !/^(?:\/|["'`]\.\.?\/)/.test(token) && VENDOR.test(token))
        .map((token) => `${path}: ${token}`),
    );
}

describe("remote provider boundaries (spec 029 D1)", () => {
  it("core reaches the providers through providers/index.js alone", () => {
    expect(coreReaches(REMOTE)).toEqual([]);
  });

  it("no provider folder imports another provider's folder or a top-level provider", () => {
    expect(providerCrossings(REMOTE)).toEqual([]);
  });

  it("core holds no vendor's name in a string", () => {
    expect(vendorStrings(REMOTE)).toEqual([]);
  });

  describe("the rules, on a scratch tree", () => {
    const scratch = mkdtempSync(join(tmpdir(), "squeal-provider-boundaries-"));
    afterAll(() => rmSync(scratch, { recursive: true, force: true }));
    const TREE: Record<string, string> = {
      "lane.ts": [
        'import { providerOf } from "./providers/index.js";',
        'import { sshProvider } from "./providers/ssh.js";',
        "// agent37 in a comment is fine",
        "/* so is 'proxmox' in a block */",
        'const kind = "ssh";',
        "const a = 'Agent37 instance';",
        "const b = `proxmox:` + kind;",
        'const url = "https://example"; // proxmox',
      ].join("\n"),
      "pools.ts": 'import { agent37Provider } from "./providers/agent37/index.js";\n',
      "providers/index.ts":
        'import { a } from "./a/index.js";\nimport { b } from "./b/index.js";\n',
      "providers/ssh.ts": "export const sshProvider = 1;\n",
      "providers/config.ts": "export const shared = 1;\n",
      "providers/a/index.ts": [
        'import { shared } from "../config.js";',
        'import { boot } from "../bootstrap/index.js";',
        'import { lane } from "../../lane.js";',
        'import { own } from "./own.js";',
        'import { x } from "../b/x.js";',
        'import { sshProvider } from "../ssh.js";',
      ].join("\n"),
      "providers/a/own.ts": 'export const own = "agent37";\n',
      "providers/b/x.ts": 'export const x = "proxmox";\n',
      "providers/bootstrap/index.ts": "export const boot = 1;\n",
    };
    beforeAll(() => {
      for (const [path, text] of Object.entries(TREE)) {
        mkdirSync(dirname(join(scratch, path)), { recursive: true });
        writeFileSync(join(scratch, path), text);
      }
    });

    it("finds each core import of a provider module other than the registry", () => {
      expect(coreReaches(scratch)).toEqual([
        `lane.ts imports ${join("providers", "ssh.js")}`,
        `pools.ts imports ${join("providers", "agent37", "index.js")}`,
      ]);
    });

    it("finds each provider folder's import of another provider", () => {
      expect(providerCrossings(scratch)).toEqual([
        `${join("a", "index.ts")} imports ${join("b", "x.js")}`,
        `${join("a", "index.ts")} imports ssh.js`,
      ]);
    });

    it("finds vendor names in core strings, not in comments or provider folders", () => {
      expect(vendorStrings(scratch)).toEqual([
        "lane.ts: 'Agent37 instance'",
        "lane.ts: `proxmox:`",
      ]);
    });
  });
});
