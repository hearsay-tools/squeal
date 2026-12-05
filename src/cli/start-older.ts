import { recordedDaemon } from "../core/daemon/ensure.js";
import { isNewerVersion, squealVersion } from "../core/daemon/version.js";
import { lateHeartbeatDetail } from "../core/status/status-detail.js";
import type { AbsolutePath } from "../core/types/common.js";
import type { StatusResult } from "../core/types/status.js";

/**
 * Row 026-108 S5 (#352): what `squeal start` adds to its first line when the
 * daemon that answered runs an older Squeal than this CLI and its heartbeat
 * is late: the version, the late heartbeat, and the command that replaces
 * it (`<command> stop && <command> start`). Nothing replaces it on its own
 * (spec 011 C9: `start` replaces only a daemon that ended its handoff
 * short). `""` otherwise: a daemon of this version, or one on time.
 */
export function olderLateText(root: AbsolutePath, status: StatusResult, command: string): string {
  if (!status.available) return "";
  const { daemon } = status;
  if (daemon.state !== "down" || daemon.heartbeatLate === undefined) return "";
  const version = recordedDaemon(root, 1_000)?.squealVersion;
  const own = squealVersion();
  if (version === undefined || !isNewerVersion(own, version)) return "";
  const late = lateHeartbeatDetail(daemon.heartbeatLate, daemon.since);
  return (
    `: it runs Squeal ${version}, older than this CLI (${own}), and its heartbeat is late: ` +
    `${late}; to replace it, run \`${command} stop && ${command} start\``
  );
}
