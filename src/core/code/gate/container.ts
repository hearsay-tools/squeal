import { plural } from "../../text.js";
import type { RelativePath } from "../../types/common.js";
import type { TestFileRef } from "../../types/keys.js";
import { evidenceOf } from "./evidence.js";
import type { Picked } from "./prerun.js";
import type { Runner } from "./runners.js";
import type { TestFileEvidence } from "./types.js";

/*
 * Spec 020 D20 (row 020-75): holds out every node:test entry that names a
 * container target before stored lookup, planning or any run, so its test
 * files never run on this machine and never touch the host's stores.
 */

/** D20: one node:test entry whose selected files were held out for a container target. */
export interface ContainerHold {
  readonly project: string;
  readonly target: string;
  readonly notRun: readonly RelativePath[];
}

/** What `heldInContainer` separates from `picked`. */
export interface HeldInContainer<P extends Picked & { readonly runner: Runner }> {
  /** Evidence of each held file, keyed by the selection's refs; never runs. */
  readonly known: Map<TestFileRef, TestFileEvidence>;
  /** The picks that do not name a container target. */
  readonly unheld: P[];
  /** Per container entry with at least one selected file, its target and held paths. */
  readonly containers: ContainerHold[];
}

/**
 * D20: separates container-backed node:test picks from `picked`, emits one
 * note per entry with a selected file, and builds each held file's evidence
 * (reading its static closure once, with no run) marked `inContainer`.
 */
export async function heldInContainer<P extends Picked & { readonly runner: Runner }>(
  picked: readonly P[],
  at: { readonly children: boolean; readonly note: (text: string) => void },
): Promise<HeldInContainer<P>> {
  const known = new Map<TestFileRef, TestFileEvidence>();
  const unheld: P[] = [];
  const containers: ContainerHold[] = [];
  for (const pick of picked) {
    const { project } = pick.runner;
    const target = project?.container;
    if (project === undefined || target === undefined) {
      unheld.push(pick);
      continue;
    }
    if (pick.run.length === 0) continue;
    at.note(
      `node:test project ${JSON.stringify(project.name)} runs in container target ${JSON.stringify(target)}: the gate does not run its ${plural(pick.run.length, "selected test file")} on this machine`,
    );
    const notRun: RelativePath[] = [];
    for (const ref of pick.run) {
      const evidence = await evidenceOf(pick.runner, ref, null, new Map(), at.children);
      known.set(ref, { ...evidence, inContainer: target });
      notRun.push(ref.path);
    }
    containers.push({ project: project.name, target, notRun });
  }
  return { known, unheld, containers };
}
