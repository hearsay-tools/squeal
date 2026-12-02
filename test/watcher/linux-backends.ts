import type { WatcherBackend } from "../../src/core/types/watcher.js";
import { chokidarBackend } from "../../src/core/watcher/chokidar-backend.js";
import { dirBackend } from "../../src/core/watcher/dir-backend.js";

export interface LinuxBackendEntry {
  readonly name: string;
  readonly make: () => WatcherBackend;
}

/**
 * Linux watcher backends exercised by the shared edit-case suite.
 */
export const LINUX_BACKENDS: readonly LinuxBackendEntry[] = [
  { name: "chokidar", make: () => chokidarBackend },
  { name: "dir", make: () => dirBackend },
];
