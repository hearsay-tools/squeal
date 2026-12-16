// Only immediate transactions match the TS write-lock log. Keep all holds
// (including deferred reads) in the separate diagnostic report.
export function writeMetrics(c) {
  if (c.backend === "ts")
    return {
      "store.longWrites": c.logs.store.longWrites,
      "store.longWrite.maxMs": Math.max(0, ...(c.logs.store.longWriteHoldsMs ?? [])),
    };
  const writers = ["main", "code", "lint"].map((name) => c.shutdown.writers[name]);
  for (const w of writers) {
    if (![w.writeHoldsOver250ms, w.writeMaxHoldUs].every((x) => Number.isSafeInteger(x) && x >= 0))
      throw Error("missing immediate writer counters");
  }
  return {
    "store.longWrites": writers.reduce((n, w) => n + w.writeHoldsOver250ms, 0),
    "store.longWrite.maxMs": Math.max(
      ...writers.map((w) => (w.writeHoldsOver250ms ? w.writeMaxHoldUs / 1000 : 0)),
    ),
  };
}
export function diagnostic(c) {
  if (c.logs)
    return {
      lockFailures: c.logs.store.lockFailures,
      storeExecutionMs: c.logs.storeProcess.busyMs,
      hookWriteWait: c.logs.hookWriteWait,
      sqliteBusyUs: null,
    };
  const writers = c.shutdown.writers;
  const sum = (k) => Object.values(writers).reduce((n, w) => n + w[k], 0);
  return {
    windows: writerWindows(c),
    sqliteBusyUs: sum("busyUs"),
    busyAttempts: sum("busyAttempts"),
    checkpointBusy: sum("checkpointBusy"),
    committedChanges: sum("committedChanges"),
    waitUs: sum("waitUs"),
    holdsOver250ms: sum("holdsOver250ms"),
    recentHolds: Object.fromEntries(Object.entries(writers).map(([k, w]) => [k, w.recentHolds])),
    maxHoldUs: Math.max(...Object.values(writers).map((w) => w.maxHoldUs)),
  };
}
function writerWindows(c) {
  let previous = c.before?.writers;
  if (!previous) return null;
  const windows = {};
  for (const [label, writers] of [
    ...c.postStop.map((b) => [`stop+${b.seconds}`, b.stats.writers]),
    ["drain", c.shutdown.writers],
  ]) {
    windows[label] = {};
    for (const name of ["main", "code", "lint"]) {
      const counters = [
        "commits",
        "committedChanges",
        "busyAttempts",
        "busyUs",
        "waitUs",
        "checkpointBusy",
        "holdsOver250ms",
        "writeHoldsOver250ms",
      ];
      windows[label][name] = Object.fromEntries(
        counters.map((k) => [k, writers[name][k] - previous[name][k]]),
      );
    }
    previous = writers;
  }
  return windows;
}
