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
  let lastResult: Awaited<ReturnType<typeof sshRun>> | undefined;
  let lastDiagnostic: Awaited<ReturnType<typeof sshRun>> | undefined;
  const expired = (attempts: number) =>
    new Error(
      sshFailure(
        `SSH to ${target.destination} did not answer within ${deadlineMs} ms (${attempts} attempts)`,
        lastDiagnostic ?? (lastResult as Awaited<ReturnType<typeof sshRun>>),
      ),
    );
  for (let attempt = 1; ; attempt++) {
    signal?.throwIfAborted();
    const left = deadline - Date.now();
    if (attempt > 1 && left <= 0) throw expired(attempt - 1);
    const result = await sshRun(probe, "true", {
      deadlineMs: Math.max(1, left),
      ...(signal === undefined ? {} : { signal }),
    });
    signal?.throwIfAborted();
    if (result.code === 0) return;
    lastResult = result;
    if (result.failure === undefined) lastDiagnostic = result;
    const remaining = deadline - Date.now();
    if (remaining <= 0) throw expired(attempt);
    // Review 0.1.698 B3: one deadline owns expiry; clamp backoff so remaining budget still probes.
    const sleepMs = Math.min(wait, Math.floor(remaining / 2));
    if (sleepMs > 0) await pause(sleepMs, signal);
    wait = Math.min(wait * 2, maxPause);
  }
}
