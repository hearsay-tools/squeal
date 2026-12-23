// The shipping client authenticates Ready and checks the canonical frame bytes.
// Only settlement distinguishes a Busy reply from a missing observation.
export async function settleStats(client, pins, poll) {
  const target = { ...pins, endpoint: client.liveEndpoint(pins) };
  const wall = Date.now();
  const mono = performance.now();
  const ms = Math.min(5000, Math.floor(poll.remaining()));
  const budget = { by: wall + ms, end: mono + ms, signal: poll.signal };
  for (let attempt = 0; attempt < 2; attempt++) {
    if (poll.remaining() <= 0) break;
    const frame = await client.exchange(target, 7, null, budget);
    if (!Array.isArray(frame) || frame.length !== 4 || frame[0] !== 1) break;
    // exchange checks frame[1] against Ready, including at bootstrap.
    if (frame[2] === false && frame[3] === 0) {
      poll.busy();
      if (target.server === undefined || frame[1] !== target.server) break;
      continue;
    }
    const result = frame[3];
    if (frame[2] !== true || result?.server !== frame[1] || !result?.writers) break;
    return result;
  }
  throw Error("missing or invalid clone Stats during settlement");
}

const identity = (value) => typeof value === "string" && /^[a-f0-9]{32}$/.test(value);
const validPid = (value) => Number.isSafeInteger(value) && value > 0;
const record = (value) => value && typeof value === "object" && !Array.isArray(value);

// Require positive evidence before the bridge can adopt any new registration.
export function checkSettlement(result, server, pid, registrations) {
  if (
    result.ownerFailures !== 0 ||
    result.cleanupFailures !== 0 ||
    !identity(result.server) ||
    (server !== undefined && server !== result.server) ||
    !validPid(result.pid) ||
    (pid !== undefined && pid !== result.pid) ||
    !record(result.writers)
  )
    throw Error("invalid daemon owner during settlement");
  if (!Array.isArray(result.roots) || result.roots.length !== registrations.size)
    throw Error("missing or duplicate registration during settlement");
  const expected = new Set(registrations.keys());
  for (const root of result.roots) {
    if (
      !expected.delete(root?.worktree) ||
      !identity(root.registration) ||
      !record(root.trace) ||
      !Array.isArray(root.hostPids) ||
      !root.hostPids.every(validPid)
    )
      throw Error("invalid registration or telemetry during settlement");
  }
}
