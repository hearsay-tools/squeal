import type { DaemonRequest } from "../types/daemon.js";
import { errorResponse, narrowOptionsOf, SOCKET_REQUESTS } from "./socket-requests.js";

/** A request line is small; anything longer is not a Squeal client. */
export const MAX_LINE_BYTES = 64 * 1024;

/**
 * Spec 021 D15 (row 021-16): a `write` line carries a batch of statements;
 * a registration writes a view per known state, about 1.5 MB at 15,000.
 * Row 021-20 (review 0.1.450 B1): a `keep` line carries one file's coverage
 * record or its results, past 64 KiB for a file that loads many sources or
 * has many checks. Row 023-40c: a `commit-ask` line carries every path a
 * change names. Only a line that starts as an entry marked `longLine` in
 * `SOCKET_REQUESTS` may grow this long.
 */
export const MAX_WRITE_LINE_BYTES = 32 * 1024 * 1024;

const LONG_LINE_STARTS: readonly string[] = Object.entries(SOCKET_REQUESTS)
  .filter(([, entry]) => entry.longLine === true)
  .map(([type]) => `{"type":"${type}",`);

/** How long the request line that begins with `start` may be. */
export function lineLimit(start: string): number {
  return LONG_LINE_STARTS.some((head) => start.startsWith(head))
    ? MAX_WRITE_LINE_BYTES
    : MAX_LINE_BYTES;
}

/** Parses one request line from `SOCKET_REQUESTS`. A string is the reason it is not a request. */
export function parseRequest(line: string): DaemonRequest | string {
  let value: unknown;
  try {
    value = JSON.parse(line);
  } catch {
    return "request is not valid JSON";
  }
  if (typeof value !== "object" || value === null) return "request is not a JSON object";
  const request = value as Record<string, unknown>;
  const { type } = request;
  if (typeof type !== "string" || !Object.hasOwn(SOCKET_REQUESTS, type)) {
    return `unknown request type ${JSON.stringify(type)}`;
  }
  return SOCKET_REQUESTS[type as DaemonRequest["type"]].parse(request);
}

export { errorResponse, narrowOptionsOf };
