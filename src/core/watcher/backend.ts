import { createRequire } from "node:module";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import type { AbsolutePath } from "../types/common.js";
import type { WatcherBackend } from "../types/watcher.js";
import { chokidarBackend } from "./chokidar-backend.js";
import { dirBackend } from "./dir-backend.js";
import { createParcelBackend, loadOwnParcel, type Parcel } from "./parcel-backend.js";

export interface WatcherBackendOptions {
  /**
   * Temporary Linux opt-out (`watcher.legacy`): `true` keeps chokidar (one watch per file and
   * directory). Ignored on macOS and other platforms.
   */
  readonly legacy?: boolean;
}

/**
 * Directory-only backend on Linux (spec 025 Wave 9), chokidar when `legacy` is `true` or on
 * other non-macOS platforms, and `@parcel/watcher` on macOS (spec 001 D2).
 */
export function createWatcherBackend(
  platform: NodeJS.Platform,
  options?: WatcherBackendOptions,
): WatcherBackend {
  if (platform === "darwin") return createParcelBackend(loadParcel);
  if (platform === "linux" && options?.legacy !== true) return dirBackend;
  return chokidarBackend;
}

/**
 * Squeal's own @parcel/watcher, else the one the project at `root` resolves,
 * loaded only when a watch starts. Review wave 3, N11: the plugin's CLI
 * bundle has no `node_modules` above it, so there only the project can
 * provide the native module.
 */
async function loadParcel(root: AbsolutePath): Promise<Parcel> {
  try {
    return await loadOwnParcel();
  } catch (own) {
    let resolved: string;
    try {
      resolved = createRequire(join(root, "package.json")).resolve("@parcel/watcher");
    } catch {
      throw own;
    }
    return ((await import(pathToFileURL(resolved).href)) as { default: Parcel }).default;
  }
}
