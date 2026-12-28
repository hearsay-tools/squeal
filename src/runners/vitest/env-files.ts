import { realpathSync, statSync } from "node:fs";
import { join } from "node:path";
import type { TestProject, Vitest } from "vitest/node";
import type { AbsolutePath } from "../../core/types/common.js";

/*
 * Row 032-1096: Vite reads a project's env files once, as its config
 * resolves. Their values are in what every module is transformed with, and
 * nobody can say which test uses one. So they are inputs of the whole
 * project, as its config file is: a change replaces the instance and re-keys
 * every test file. Only their names and the core's file hash leave them.
 */

/**
 * The env files that decide for `project`, there or not. As Vite's
 * `getEnvFilesForMode`, which it does not export, names them for `envDir` and
 * the mode. Also in the project's root and in the worktree's: a config that
 * calls `loadEnv` itself gives it one of these, whatever `envDir` is. A link
 * is named beside the file it leads to: an edit of either is an edit.
 */
export function envFiles(
  vitest: Vitest,
  project: TestProject,
  worktree: AbsolutePath,
): Set<AbsolutePath> {
  const files = new Set<AbsolutePath>();
  for (const { envDir, root, mode } of [vitest.vite.config, project.vite.config]) {
    for (const dir of new Set([envDir, root, worktree])) {
      if (typeof dir !== "string") continue;
      for (const name of [".env", ".env.local", `.env.${mode}`, `.env.${mode}.local`]) {
        const file = join(dir, name);
        files.add(file);
        if (isEnvFile(file)) files.add(realpathSync(file));
      }
    }
  }
  return files;
}

/** `envFiles` of every project of `vitest`. */
export function everyEnvFile(vitest: Vitest, worktree: AbsolutePath): Set<AbsolutePath> {
  return new Set(vitest.projects.flatMap((p) => [...envFiles(vitest, p, worktree)]));
}

/** Whether Vite reads anything at `file`: it takes a file and a pipe, and no folder. */
export function isEnvFile(file: AbsolutePath): boolean {
  const stat = statSync(file, { throwIfNoEntry: false });
  return stat !== undefined && (stat.isFile() || stat.isFIFO());
}

/**
 * What an instance puts into this process's own environment as it starts:
 * Vitest 4 copies each value there, and Vite then takes it before the file's.
 * The next instance would run with the old value, so it is taken back first.
 */
export class GivenVariables {
  #given: readonly (readonly [name: string, before: string | undefined, now: string])[] = [];

  /** Runs `start` and remembers what it set. */
  async during<T>(start: () => Promise<T>): Promise<T> {
    const before = { ...process.env };
    try {
      return await start();
    } finally {
      this.#given = Object.entries(process.env).flatMap(([name, now]) =>
        now === undefined || now === before[name] ? [] : [[name, before[name], now] as const],
      );
    }
  }

  /** Sets each variable back that nobody else has set since. */
  takeBack(): void {
    for (const [name, before, now] of this.#given) {
      if (process.env[name] !== now) continue;
      if (before === undefined) Reflect.deleteProperty(process.env, name);
      else process.env[name] = before;
    }
    this.#given = [];
  }
}
