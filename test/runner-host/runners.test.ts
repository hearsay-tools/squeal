import { chmodSync, existsSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { reapStalePytestRuntime } from "../../src/core/runner-host/runners.js";

const PREFIX = "squeal-pytest-runtime-";
const roots: string[] = [];

afterEach(() => {
  for (const root of roots.splice(0)) rmSync(root, { recursive: true, force: true });
});

describe("packaged pytest runtime cleanup", () => {
  it("removes dead hosts but keeps a live host's folder", () => {
    const root = mkdtempSync(join(tmpdir(), "squeal-pytest-runtime-test-"));
    roots.push(root);
    const dead = mkdtempSync(join(root, `${PREFIX}2147483647-`));
    const live = mkdtempSync(join(root, `${PREFIX}${process.pid}-`));

    reapStalePytestRuntime(root);

    expect(existsSync(dead)).toBe(false);
    expect(existsSync(live)).toBe(true);
  });

  it("does not fail when a stale folder cannot be removed", () => {
    if (process.platform === "win32") return;
    const root = mkdtempSync(join(tmpdir(), "squeal-pytest-runtime-test-"));
    roots.push(root);
    const blocked = mkdtempSync(join(root, `${PREFIX}2147483647-`));

    chmodSync(root, 0o500);
    try {
      expect(() => reapStalePytestRuntime(root)).not.toThrow();
      expect(existsSync(blocked)).toBe(true);
    } finally {
      chmodSync(root, 0o700);
    }
  });
});
