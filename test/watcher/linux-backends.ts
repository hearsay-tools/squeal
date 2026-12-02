import type { WatcherBackend } from "../../src/core/types/watcher.js";
import { chokidarBackend } from "../../src/core/watcher/chokidar-backend.js";

export interface LinuxBackendEntry {
  readonly name: string;
  readonly make: () => WatcherBackend;
}

/**
 * Linux watcher backends exercised by the shared edit-case suite.
 * Row 025-38 adds the directory-only backend here.
 */
export const LINUX_BACKENDS: readonly LinuxBackendEntry[] = [
  { name: "chokidar", make: () => chokidarBackend },
];
