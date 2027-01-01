import type { TestProject, Vitest } from "vitest/node";
import { compare } from "../../core/fs/compare.js";
import type { WorktreePaths } from "../../core/fs/worktree-paths.js";
import type { AbsolutePath } from "../../core/types/common.js";
import type { EnvironmentObserved } from "../../core/types/runner.js";
import type { Look } from "./config-looks.js";
import { type ConfigRecorder, movedSince } from "./config-reads.js";
import { importClosure } from "./graph.js";
import { globalSetupFiles } from "./project.js";

/*
 * Row 032-1360: what the global setup of each project read. Vitest runs it
 * once per instance, in the process of the runner host, before the first test
 * file of the project. So a change needs a new instance. Its names are known
 * only after it ran: the run reports them (`environmentObserved`).
 */
export class SetupReads {
  /** By project, those whose setup the current instance has run. */
  readonly #read = new Map<TestProject, ReadonlyMap<AbsolutePath, readonly Look[]>>();

  #recorder: ConfigRecorder | undefined;

  /** As an instance starts, whose configuration is read from here on. */
  clear(readers: { config: ConfigRecorder; setup: ConfigRecorder } | undefined, root: string) {
    readers?.config.start(root);
    this.#recorder = readers?.setup;
    this.#read.clear();
  }

  /** What any setup of the instance read and would now find otherwise. */
  moved(): AbsolutePath[] {
    return [...this.#read.values()].flatMap((looks) => movedSince(looks));
  }

  /** Before a run with files of `projects`. Returns what ends it, once the setups of the run have. */
  async watch(
    vitest: Vitest,
    projects: Iterable<TestProject>,
    root: AbsolutePath,
  ): Promise<() => void> {
    const recorder = this.#recorder;
    if (!recorder) return () => {};
    const closures = new Map<TestProject, ReadonlySet<AbsolutePath>>();
    for (const project of new Set([vitest.getRootProject(), ...projects])) {
      if (this.#read.has(project)) continue;
      const files = globalSetupFiles(project);
      if (files.length === 0) this.#read.set(project, new Map());
      else closures.set(project, (await importClosure(project, files)).files);
    }
    if (closures.size === 0) return () => {};
    const since = Date.now();
    recorder.start(root);
    return () => {
      if (!recorder.active) return;
      recorder.end();
      for (const [project, closure] of closures)
        this.#read.set(project, recorder.readBy(closure, since));
    };
  }

  /** For the report of a run of `projects`: the root's setup ran for each of them too. */
  observed(
    vitest: Vitest,
    projects: Iterable<TestProject>,
    paths: WorktreePaths,
  ): { environmentObserved?: EnvironmentObserved[] } {
    const of = (project: TestProject) => this.#read.get(project)?.keys() ?? [];
    const observed = [...new Set(projects)].flatMap((project) => {
      const files = new Set([...of(vitest.getRootProject()), ...of(project)]);
      const names = [...files].map((file) => paths.toRelative(file) ?? file).sort(compare);
      return names.length === 0 ? [] : [{ project: project.name, paths: names }];
    });
    return observed.length === 0 ? {} : { environmentObserved: observed };
  }
}
