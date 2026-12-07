import { bytes, columnDuration, percent, UNKNOWN } from "./render-units.js";
import type { PsHeldCommand } from "./shape.js";

/*
 * Spec 030 D6.1 (row 030-05): the `Held commands` block of `squeal ps`'s
 * text, one line per `squeal exec` or `squeal hold` that runs now: its pid,
 * worktree, placement, its local costs, the host permit it holds, the time
 * left on its hold and its command. A remote command's compute is the
 * remote machine's, so its line names no local CPU or memory for it.
 */

/** The block; none when no command is held, so the text is as before. */
export function heldCommandBlock(held: readonly PsHeldCommand[]): string[] {
  if (held.length === 0) return [];
  return ["", "Held commands", ...held.map(heldLine)];
}

function heldLine(h: PsHeldCommand): string {
  const parts = [
    `pid ${h.pid ?? UNKNOWN}`,
    worktreeOf(h),
    placementOf(h),
    ...(h.placement === "remote"
      ? ["CPU and memory on the remote"]
      : [`CPU ${percent(h.cpuPct)}`, `memory ${bytes(h.privateBytes, true)}`]),
    h.permitIndex !== null
      ? `permit ${h.permitIndex}`
      : h.placement === "remote"
        ? "no local permit"
        : "no permit held",
    ...(h.remainingMs === null ? [] : [`${columnDuration(h.remainingMs)} left`]),
  ];
  return `  ${parts.join(" · ")} · \`${h.command}\``;
}

function worktreeOf(h: PsHeldCommand): string {
  if (h.root !== null) return h.root;
  return h.worktreeId === null ? "worktree unknown" : `worktree ${h.worktreeId.slice(0, 8)}`;
}

function placementOf(h: PsHeldCommand): string {
  if (h.placement === "local") return "local";
  if (h.placement === "remote") return `remote ${h.remoteMachineId ?? "machine unknown"}`;
  return "placement not recorded";
}
