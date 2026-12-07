import type { RelativePath } from "../types/common.js";

/*
 * Spec 015 D11: the name rules `squeal impact` keeps. As amended 2026-12-07
 * (row 015-135), the helper and sibling heuristics are gone: the
 * `/squeal:optimize` skill reads the code itself.
 */

/** A config file of the runner, whose imports a setup chain may start at. */
export function isConfigPath(path: RelativePath): boolean {
  return /(?:^|\/)(?:vitest|vite)\.(?:config|workspace)\.[^/]+$/.test(path);
}

/**
 * A module a test file can import. Any other closure path no import edge
 * reaches (a snapshot, a fixture the runner keys) is read at run time, so
 * it never reads as an import.
 */
export function isModulePath(path: RelativePath): boolean {
  return /\.(?:[mc]?[jt]s|[jt]sx|py)$/.test(path);
}
