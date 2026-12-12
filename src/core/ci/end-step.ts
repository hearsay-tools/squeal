import type { ObjectFormat } from "../hash/blob.js";
import type { AbsolutePath, RelativePath } from "../types/common.js";
import {
  type Certify,
  certifyAtEnd,
  clockStepped,
  type EndRead,
  type Instant,
  instant,
  SETTLED_MS,
  SETTLED_VARIABLE,
  testSettledMs,
} from "./certify.js";
import { type Endpoints, type EndpointsOptions, endReads, GAVE_UP, gaveUp } from "./endpoints.js";

/*
 * Row 018-107 (review 0.1.803-r2 B6, N3, N4): `ci record`'s end step, once
 * the command and the second endpoint hashes are done. Each path a hooked
 * read took a signature of is certified against its end read, which the
 * second endpoint hashes take in their child, for every such path
 * (`endpointsAfter`); without them (`HEAD` moved, no commit), `endReads`
 * takes it in a child under the same limit. `ci record`'s own process reads
 * no file of the checkout, so a read the operating system never ends holds
 * only a child it kills (D30, D20.2). Once an end gave up or failed, no
 * further read starts, and every path without an end read cancels its
 * reads (D31 touched).
 */

/** What the end step certifies against. */
export interface EndStep {
  readonly root: AbsolutePath;
  readonly format: ObjectFormat;
  /** The paths the command's hooked reads took signatures of. */
  readonly signed: readonly RelativePath[];
  /** The second endpoint hashes, or why there are none. */
  readonly endpoints: Endpoints | string;
  readonly options: EndpointsOptions;
  /** The moment before the command started (`instant`). */
  readonly from: Instant;
  /** `ci record`'s environment: `SETTLED_VARIABLE`. */
  readonly env: NodeJS.ProcessEnv;
  /** This moment; default `instant`. */
  readonly now?: () => Instant;
}

/** The command's reads certified at the end, and a note for each thing a person can act on. */
export async function certifyEnd(
  step: EndStep,
): Promise<{ readonly certify: Certify; readonly notes: string[] }> {
  const { endpoints } = step;
  const notes: string[] = [];
  const taken = typeof endpoints === "string" ? new Map<RelativePath, EndRead>() : endpoints.ends;
  const rest = step.signed.filter((path) => !taken.has(path));
  const read =
    typeof endpoints === "string" && gaveUp(endpoints)
      ? new Map<RelativePath, EndRead>()
      : await readRest(step, rest);
  if (typeof read === "string") notes.push(`no end reads: ${read}`);
  const ends = typeof read === "string" ? new Map<RelativePath, EndRead>() : read;
  const to = (step.now ?? instant)();
  if (clockStepped(step.from, to)) {
    const apart = Math.abs(to.wall - step.from.wall - (to.mono - step.from.mono)) / 1000;
    notes.push(
      `the system clock moved ${apart.toFixed(1)} s apart from elapsed time during the command, so no file read is certified by its times`,
    );
  }
  const settledMs = testSettledMs(step.env);
  if (settledMs !== undefined && settledMs < SETTLED_MS) {
    notes.push(
      `${SETTLED_VARIABLE}=${step.env[SETTLED_VARIABLE]} is set, which is for Squeal's own tests: it takes a file read as unchanged sooner than ${SETTLED_MS} ms after the file last changed; unset it in CI`,
    );
  }
  const certify = certifyAtEnd({
    end: (path) => taken.get(path) ?? ends.get(path),
    run: { from: step.from, to },
    ...(settledMs === undefined ? {} : { settledMs }),
  });
  return { certify, notes };
}

/** `rest`'s end reads in a child under the limit, or why none: it gave up or failed. */
async function readRest(
  step: EndStep,
  rest: readonly RelativePath[],
): Promise<ReadonlyMap<RelativePath, EndRead> | string> {
  try {
    return await endReads(step.root, step.format, rest, step.options);
  } catch (error) {
    return `${GAVE_UP}failed (${error instanceof Error ? error.message : String(error)})`;
  }
}
