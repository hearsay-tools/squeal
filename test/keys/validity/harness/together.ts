import { existsSync, rmSync, writeFileSync } from "node:fs";
import type { TestFileRef } from "../../../../src/core/types/keys.js";
import type { RunnerAdapter, RunnerClosure } from "../../../../src/core/types/runner.js";
import type { VitestInput } from "../case.js";
import { until } from "./shared.js";

/*
 * Row 032-994: closures asked at one time, as the engine asks 32 ahead of the
 * one it reads. A release before the row walks them in turn.
 */

type Adapter = Omit<RunnerAdapter, "traits">;

const read = (closure: Promise<RunnerClosure>, ref: TestFileRef): Promise<unknown> =>
  closure.then(
    ({ paths, packages }) => [ref.path, paths, packages],
    () => [ref.path, "refused"],
  );

type Closures = unknown[] | undefined;

/**
 * `before`, then the case's `together`: each file's paths and packages, or that
 * it was refused. The fixture's plugin writes `started` in the first walk and
 * holds it while `hold` exists; the touch comes there.
 */
export async function closuresTogether(
  adapter: Adapter,
  { together }: VitestInput,
  { started, hold }: { readonly started: string; readonly hold: string },
  before: Closures,
): Promise<Closures> {
  if (together === undefined) return before;
  writeFileSync(hold, "");
  rmSync(started, { force: true });
  try {
    const asked = Promise.all(together.closures.map((ref) => read(adapter.closure(ref), ref)));
    await until(() => existsSync(started), "a held walk to start");
    await adapter.invalidate([{ path: together.touched, kind: "touch" }]);
    rmSync(hold, { force: true });
    return [...(before ?? []), ...(await asked)];
  } finally {
    rmSync(hold, { force: true });
  }
}

/** `before`, then the same files asked of the adapter once closed: it refuses every one. */
export async function closuresClosed(
  adapter: Adapter,
  { together }: VitestInput,
  before: Closures,
): Promise<Closures> {
  if (together === undefined) return before;
  const asked = together.closures.map((ref) => read(adapter.closure(ref), ref));
  return [...(before ?? []), ...(await Promise.all(asked))];
}
