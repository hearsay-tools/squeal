import { existsSync } from "node:fs";
import { join } from "node:path";
import type { TestProject, Vitest } from "vitest/node";
import type { AbsolutePath } from "../../core/types/common.js";
import type { InvalidatedPath } from "../../core/types/runner.js";
import type { UrlMemory } from "./asked-imports.js";

type Server = TestProject["vite"];

/** Whether `file` lies in the server's public folder. */
export function isPublic({ config }: Server, file: AbsolutePath): boolean {
  return config.publicDir !== "" && file.startsWith(join(config.publicDir, "/"));
}

/**
 * Row 032-883: the module of a file in the public folder goes by its URL,
 * so `invalidateFile` with its path finds none. And Vite resolves such a URL by
 * a list of the folder that it reads at the start and corrects from its
 * watcher, which Squeal does not run: each add and delete is told here. A file
 * of the root can have the same URL, and Vite gives out the module that a URL
 * had, so where one comes or goes that both places know, the URL is forgotten.
 */
export async function invalidatePublic(
  vitest: Vitest,
  paths: readonly { readonly kind: InvalidatedPath["kind"]; readonly abs: AbsolutePath }[],
): Promise<void> {
  for (const server of new Set(vitest.projects.map((project) => project.vite))) {
    const { publicDir, root } = server.config;
    if (publicDir === "") continue;
    const inRoot = join(root, "/").length - 1;
    const shared = new Set<string>();
    for (const { abs, kind } of paths) {
      if (isPublic(server, abs)) {
        const url = abs.slice(publicDir.length);
        if (kind !== "change") {
          await tell(server, abs, kind === "add" ? "add" : "unlink");
          shared.add(url);
        }
        vitest.invalidateFile(url);
      }
      if (kind === "change" || !abs.startsWith(join(root, "/"))) continue;
      const url = abs.slice(inRoot);
      if (hasModule(server, url) || existsSync(join(publicDir, url))) shared.add(url);
    }
    if (shared.size > 0) forget(server, shared);
  }
}

/** Whether `url` was a public file's: only such a module has its URL for a file. */
const hasModule = (server: Server, url: string) =>
  Object.values(server.environments).some((e) => e.moduleGraph.getModulesByFile(url) !== undefined);

/** The next request for one of `urls` resolves it again. */
function forget(server: Server, urls: ReadonlySet<string>): void {
  for (const { moduleGraph } of Object.values(server.environments)) {
    const memory = moduleGraph as unknown as UrlMemory;
    for (const known of [memory.urlToModuleMap, memory._unresolvedUrlToModuleMap]) {
      if (!(known instanceof Map)) continue;
      for (const url of [...known.keys()]) {
        if (urls.has(url.replace(/[?#].*$/s, ""))) known.delete(url);
      }
    }
    for (const url of urls) {
      for (const { id } of moduleGraph.getModulesByFile(url) ?? []) {
        if (id !== null) moduleGraph.idToModuleMap.delete(id);
      }
      moduleGraph.fileToModulesMap.delete(url);
    }
  }
}

/**
 * Resolves once Vite's listener has corrected its list: it does so after the
 * `watchChange` hooks, whose promises are the only sign of it.
 */
async function tell(server: Server, file: AbsolutePath, event: "add" | "unlink"): Promise<void> {
  const hooks: Promise<unknown>[] = [];
  const restore = Object.values(server.environments).map(({ pluginContainer }) => {
    const { watchChange } = pluginContainer;
    pluginContainer.watchChange = (...args) => {
      const done = watchChange.apply(pluginContainer, args);
      hooks.push(done);
      return done;
    };
    return () => {
      pluginContainer.watchChange = watchChange;
    };
  });
  try {
    server.watcher.emit(event, file);
  } finally {
    for (const put of restore) put();
  }
  await Promise.allSettled(hooks);
  await new Promise(setImmediate);
}
