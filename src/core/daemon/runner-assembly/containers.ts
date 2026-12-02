import { bundleRootFor, type ContainerWiring } from "../../runner-host/container/index.js";
import {
  type ActiveContainerProject,
  containerSummaries,
  writeContainerSummary,
} from "../../status/container-status.js";
import type { AbsolutePath } from "../../types/common.js";
import type { Policy } from "../../types/policy.js";
import { listedKinds, projectsOf } from "../../types/runner-kinds.js";
import { consentFor } from "../container-guard.js";
import { TEST_NICE } from "../low-priority.js";
import { message } from "../open.js";
import type { AssemblyHost } from "./assemble.js";

/**
 * Spec 027 D5 (row 027-06): the container route of consented container
 * projects, when the daemon starts runner hosts from a bundle it can
 * mount; absent, such a project stays unknown (review 0.1.643 B1). Each
 * target's state goes to its own status row. An earlier daemon's line is
 * cleared first, and the worktree's orphaned containers are reaped when a
 * consented target exists; without Docker that does nothing.
 */
export function containerWiring(
  host: AssemblyHost,
  stateDir: AbsolutePath,
  logRoot: AbsolutePath,
  idleMs: () => number,
  setReconcile: (reconcile: (policy: Policy) => void) => void,
): { readonly containers?: ContainerWiring } {
  const launch = host.options.runnerHost;
  const { root, worktreeId, commonDir, store } = host.opened;
  try {
    writeContainerSummary(store, worktreeId, "");
  } catch (error) {
    host.log(`could not clear the container summary: ${message(error)}`);
  }
  if (launch === undefined) return {};
  const projects = listedKinds(host.policy()).flatMap((kind) => projectsOf(host.policy(), kind));
  const consented = projects.some(
    (p) => p.container !== undefined && consentFor(root, p.container, host.options.env) !== null,
  );
  if (consented) {
    void import("../../runner-host/container/manager.js")
      .then(({ reapOrphanedContainers }) => reapOrphanedContainers(worktreeId))
      .then((removed) => {
        if (removed.length > 0) host.log(`removed ${removed.length} orphaned container(s)`);
      })
      .catch((error: unknown) => host.log(`container sweep skipped: ${message(error)}`));
  }
  // Review 0.1.644 B1: the whole bundle is mounted, so the host finds its runtime files.
  const bundleDir = bundleRootFor(launch.cli);
  if (bundleDir === null) {
    host.log(
      `containers: no container route: ${launch.cli} is not inside a complete Squeal bundle (its observe/, jest/ and pytest/ runtime files are missing)`,
    );
    return {};
  }
  const summaries = containerSummaries();
  const persist = (text: string): void => {
    host.log(`containers: ${text === "" ? "none configured" : text}`);
    try {
      writeContainerSummary(store, worktreeId, text);
    } catch (error) {
      host.log(`could not persist the container summary (${text}): ${message(error)}`);
    }
  };
  setReconcile((policy) => {
    const text = summaries.reconcile(activeContainerProjects(policy));
    if (text !== null) persist(text);
  });
  const containers: ContainerWiring = {
    containers: () => host.policy().containers,
    worktreeId,
    bundleDir,
    squealCliPath: launch.cli,
    stateDir,
    logRoot,
    commonDir,
    version: host.version,
    nice: launch.nice ?? TEST_NICE,
    idleMs,
    status: (entry) => {
      // A retired project's late report (a run that ended after the reload) is not shown.
      const configured = activeContainerProjects(host.policy()).some(
        (a) =>
          a.runner === entry.runner && a.project === entry.project && a.target === entry.target,
      );
      if (!configured) return;
      const text = summaries.set(entry);
      if (text !== null) persist(text);
    },
  };
  return { containers };
}

/** Review 0.1.644 N1: the container projects `policy` configures, by runner. */
function activeContainerProjects(policy: Policy): ActiveContainerProject[] {
  return listedKinds(policy).flatMap((runner) =>
    projectsOf(policy, runner).flatMap((p) =>
      p.container === undefined ? [] : [{ runner, project: p.name, target: p.container }],
    ),
  );
}
