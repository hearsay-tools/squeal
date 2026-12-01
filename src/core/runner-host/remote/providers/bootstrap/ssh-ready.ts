import { type SshTarget, sshFailure, sshRun } from "../../ssh.js";
import { pause } from "./timing.js";

/*
 * Spec 029 D2.2: a machine whose API reads `running` may have no address
 * or no `sshd` yet (Proxmox: DHCP and `sshd` come after the start,
 * `proxmox-api-and-live.md` Q3). `waitForSsh` runs `true` there until SSH
 * answers, the deadline passes or `signal` aborts.
 */

export interface SshReadyOptions {
  readonly deadlineMs: number;
  readonly signal?: AbortSignal;
  /** The first wait between attempts; it doubles up to `maxPauseMs`. Default 500 ms. */
  readonly pauseMs?: number;
  /** Default 2 s. */
  readonly maxPauseMs?: number;
  /** `ConnectTimeout` of each attempt, in seconds. Default 5. */
  readonly connectSeconds?: number;
}

/** `target` with a connect timeout of `seconds`, before its own flags. */
function withConnectTimeout(target: SshTarget, seconds: number): SshTarget {
  return { ...target, args: ["-o", `ConnectTimeout=${seconds}`, ...(target.args ?? [])] };
}

/**
 * Resolves once `ssh <target> true` exits 0. Rejects with the last
 * attempt's failure once `deadlineMs` passed, and with `signal`'s reason
 * once it aborted.
 */
export async function waitForSsh(target: SshTarget, options: SshReadyOptions): Promise<void> {
  const { deadlineMs, signal } = options;
  const probe = withConnectTimeout(target, options.connectSeconds ?? 5);
  const maxPause = options.maxPauseMs ?? 2_000;
  let wait = options.pauseMs ?? 500;
  const deadline = Date.now() + deadlineMs;
  const minSliceMs = 10;
  let lastDiagnostic: Awaited<ReturnType<typeof sshRun>> | undefined;
  for (let attempt = 1; ; attempt++) {
    signal?.throwIfAborted();
    const left = deadline - Date.now();
    const result = await sshRun(probe, "true", {
      deadlineMs: Math.max(1, left),
      ...(signal === undefined ? {} : { signal }),
    });
    signal?.throwIfAborted();
    if (result.code === 0) return;
    if (result.failure === undefined) lastDiagnostic = result;
    const remaining = deadline - Date.now();
    if (remaining <= minSliceMs) {
      throw new Error(
        sshFailure(
          `SSH to ${target.destination} did not answer within ${deadlineMs} ms (${attempt} attempts)`,
          lastDiagnostic ?? result,
        ),
      );
    }
    // Review 0.1.698 B3: clamp the pause so a final probe still runs inside the deadline.
    const sleepMs = Math.min(wait, Math.max(1, Math.floor(remaining / 2)));
    await pause(sleepMs, signal);
    wait = Math.min(wait * 2, maxPause);
  }
}
