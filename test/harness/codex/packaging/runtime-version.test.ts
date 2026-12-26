import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { REPO_ROOT, rootVersion } from "../../../../src/harness/build.js";
import { CODEX_RUNTIME_DIR, codexRuntimeVersion } from "../../../../src/harness/codex/build.js";
import { tempDir } from "../../../store/helpers.js";

/*
 * Row 032-440 (spec 002 D7 and D8, 032 beta-7.md section 440): the fixed
 * Codex adapter runs plain runtime versions only. On the native prerelease
 * line the routine build keeps the stable Codex runtime as shipped, and
 * never builds one at the prerelease root version. Every other root that is
 * not a plain release fails the build.
 */

/** The stable runtime the native 0.2.0-beta.N line keeps, as shipped in squeal--v0.1.812. */
const STABLE_CODEX_RUNTIME = "0.1.812";
const NATIVE_PRERELEASE = /^0\.2\.0-beta\.(?:0|[1-9]\d*)$/;

/** A runtime tree whose committed `runtime.json` holds `text`, or none when `text` is null. */
function treeWith(text: string | null): string {
  const dir = tempDir("squeal-codex-runtime-version-");
  mkdirSync(dir, { recursive: true });
  if (text !== null) writeFileSync(join(dir, "runtime.json"), text);
  return dir;
}

const manifest = (version: unknown) => `${JSON.stringify({ schema: 1, version })}\n`;

describe("the Codex runtime version a routine build uses", () => {
  it("is the root version on a plain release, whatever the committed tree holds", () => {
    expect(codexRuntimeVersion("0.1.813", treeWith(manifest("0.1.812")))).toBe("0.1.813");
    expect(codexRuntimeVersion("0.1.813", treeWith(null))).toBe("0.1.813");
  });

  it("keeps the committed stable runtime on a native 0.2.0-beta.N root", () => {
    expect(codexRuntimeVersion("0.2.0-beta.125", treeWith(manifest("0.1.812")))).toBe("0.1.812");
    expect(codexRuntimeVersion("0.2.0-beta.125", treeWith(manifest("0.1.900")))).toBe("0.1.900");
  });

  it.each([
    "0.2.0-rc.1",
    "0.2.0-beta",
    "0.2.0-beta.07",
    "0.2.1-beta.1",
    "0.3.0-beta.1",
    "1.0.0-beta.1",
    "0.2.0-beta.125+x",
    "",
    "v0.1.812",
  ])("fails on the root %j, neither plain nor a native prerelease", (root) => {
    expect(() => codexRuntimeVersion(root, treeWith(manifest("0.1.812")))).toThrow(
      /neither a plain release nor a native 0\.2\.0-beta\.N prerelease/,
    );
  });

  it.each([
    ["no runtime.json", null],
    ["unreadable JSON", "{"],
    ["a prerelease runtime", manifest("0.2.0-beta.125")],
    ["no version", manifest(undefined)],
    ["a numeric version", manifest(812)],
  ])("fails on a native prerelease root when the committed tree has %s", (_, text) => {
    expect(() => codexRuntimeVersion("0.2.0-beta.125", treeWith(text))).toThrow(
      /git checkout -- plugins\/codex-runtime/,
    );
  });

  it("is what the committed runtime tree is built at, anchored apart from it", () => {
    const committed = (
      JSON.parse(readFileSync(join(CODEX_RUNTIME_DIR, "runtime.json"), "utf8")) as {
        version: string;
      }
    ).version;
    const root = rootVersion();
    if (NATIVE_PRERELEASE.test(root)) {
      // The anchor is this file's literal, not a value read back from the generated tree.
      expect(codexRuntimeVersion()).toBe(STABLE_CODEX_RUNTIME);
      expect(committed).toBe(STABLE_CODEX_RUNTIME);
    } else {
      expect(codexRuntimeVersion()).toBe(root);
      expect(committed).toBe(root);
    }
  });

  it("is the version the build entry passes explicitly", () => {
    const source = readFileSync(join(REPO_ROOT, "src/harness/codex/build.ts"), "utf8");
    expect(source).toContain("await buildCodexRuntime(CODEX_RUNTIME, codexRuntimeVersion());");
  });
});
