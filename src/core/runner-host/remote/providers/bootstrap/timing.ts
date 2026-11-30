/*
 * Spec 029 D2: the SSH bootstrap's deadlines and its abortable wait, shared
 * by every provider that bootstraps a machine over SSH (first Agent37's,
 * spec 026 D7.3.3).
 */

export interface BootstrapDeadlines {
  readonly nodeMs: number;
  readonly bundleMs: number;
  readonly sshMs: number;
}

export const BOOTSTRAP_DEADLINES: BootstrapDeadlines = {
  nodeMs: 300_000,
  bundleMs: 900_000,
  sshMs: 120_000,
};

/** `ms` passed, or `signal` aborted: then it rejects at once (row 026-20). */
export function pause(ms: number, signal?: AbortSignal): Promise<void> {
  return new Promise((resolve, reject) => {
    if (signal?.aborted === true) return reject(signal.reason);
    const timer = setTimeout(() => {
      signal?.removeEventListener("abort", stop);
      resolve();
    }, ms);
    const stop = () => {
      clearTimeout(timer);
      reject(signal?.reason);
    };
    signal?.addEventListener("abort", stop, { once: true });
  });
}
