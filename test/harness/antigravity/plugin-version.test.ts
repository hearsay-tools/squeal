import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import {
  ANTIGRAVITY_PLUGIN_DIR,
  antigravityPluginVersion,
} from "../../../src/harness/antigravity/build.js";
import { REPO_ROOT, rootVersion } from "../../../src/harness/build.js";

/*
 * Row 032-447 (spec 024 D1, 032 beta-7.md section 447): a version copy in
 * `PLUGIN_DATA` is kept only for a plain version, so the native 0.2.0-beta.169
 * release keeps the Antigravity plugin of squeal--v0.1.812, as it keeps the
 * Codex runtime (032-440). Only that exact root maps; every other root builds
 * at itself, as before.
 */

/** The stable plugin beta.169 keeps, as shipped in squeal--v0.1.812. */
const STABLE_ANTIGRAVITY = "0.1.812";

describe("the Antigravity plugin version a routine build uses", () => {
  it("is the stable 0.1.812 on the native 0.2.0-beta.169 root", () => {
    expect(antigravityPluginVersion("0.2.0-beta.169")).toBe(STABLE_ANTIGRAVITY);
  });

  it.each(["0.1.812", "0.1.813", "0.2.0", "0.2.0-beta.81", "0.2.0-beta.170", "0.2.0-beta.1690"])(
    "is the root itself on %j",
    (root) => {
      expect(antigravityPluginVersion(root)).toBe(root);
    },
  );

  it("is what the committed plugin is built at, anchored apart from it", () => {
    const committed = (
      JSON.parse(readFileSync(join(ANTIGRAVITY_PLUGIN_DIR, "plugin.json"), "utf8")) as {
        version: string;
      }
    ).version;
    const expected = rootVersion() === "0.2.0-beta.169" ? STABLE_ANTIGRAVITY : rootVersion();
    expect(antigravityPluginVersion()).toBe(expected);
    expect(committed).toBe(expected);
  });

  it("is the version the build entry builds at", () => {
    const source = readFileSync(join(REPO_ROOT, "src/harness/antigravity/build.ts"), "utf8");
    expect(source).toContain("version: string = antigravityPluginVersion(),");
    expect(source).toContain("await buildPlugin(plugin, version);");
    expect(source).toMatch(/\n {2}await buildAntigravityPlugin\(\);\n/);
  });
});
