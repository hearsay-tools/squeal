/**
 * Row 015-132 (spec 015 D8, the human 2026-12-04): how long, by the clock,
 * the records' writer keeps storing the records of stored results once the
 * daemon closes it (`CoverageWriter.close`). Its own module, so the daemon
 * names it without loading the writer before its heavy modules load.
 */
export const SHUTDOWN_DRAIN_MS = 10_000;
