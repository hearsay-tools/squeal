import { existsSync, readFileSync } from "node:fs";
import { dirname, relative, resolve } from "node:path";
import { init, parse } from "es-module-lexer";
import { beforeAll, describe, expect, it } from "vitest";

type StaticImport = Extract<
  ReturnType<typeof parse>[0][number],
  { type: "static" | "reexport-star" }
>;

/*
 * Row 011-480 (design `runner-assembly.md`): `src/cli/main.ts` imports
 * `src/core/daemon/daemon.ts` statically, so any static import that loads a
 * module from `daemon.ts` runs at the start of every `squeal` command. Heavy
 * runner-assembly modules stay behind `import()` inside `Daemon.#run`.
 */

const ROOT = resolve(import.meta.dirname, "../..");
const MAIN = resolve(ROOT, "src/cli/main.ts");
const DAEMON = resolve(ROOT, "src/core/daemon/daemon.ts");

function stripComments(text: string): string {
  return text.replace(/\/\*[\s\S]*?\*\//g, "").replace(/\/\/[^\n]*/g, "");
}

function isTypeOnlyClause(code: string, imp: StaticImport): boolean {
  if (imp.typeOnly) return true;
  const header = stripComments(code.slice(imp.importStart, imp.start)).trim();
  const match = /^(?:import|export)\s*\{([^}]*)\}\s*from\s*["']$/.exec(header);
  if (match === null) return false;
  const names = (match[1] ?? "")
    .split(",")
    .map((part) => part.trim())
    .filter((part) => part.length > 0);
  return names.length > 0 && names.every((name) => /^type\s+(?!as\b)\S/.test(name));
}

/** Static import/re-export specifiers of `filePath` that evaluate a module at load time. */
function staticModuleImports(filePath: string): string[] {
  const code = readFileSync(filePath, "utf8");
  const [imports] = parse(code, filePath);
  const specifiers: string[] = [];
  for (const imp of imports) {
    if (imp.type !== "static" && imp.type !== "reexport-star") continue;
    if (typeof imp.specifier !== "string") continue;
    if (isTypeOnlyClause(code, imp)) continue;
    specifiers.push(imp.specifier);
  }
  return specifiers;
}

function resolveRelativeSource(fromFile: string, specifier: string): string | null {
  if (!specifier.startsWith(".")) return null;
  const target = resolve(dirname(fromFile), specifier);
  if (target.endsWith(".js")) {
    const ts = `${target.slice(0, -3)}.ts`;
    if (existsSync(ts)) return ts;
  }
  return existsSync(target) ? target : null;
}

/** Breadth-first walk of static module imports from `entry`, mapping repo-relative path to shortest chain. */
function walkStaticImports(entry: string): Map<string, readonly string[]> {
  const startRel = relative(ROOT, entry);
  const chains = new Map<string, readonly string[]>([[startRel, [startRel]]]);
  const queue: string[] = [entry];
  for (let current = queue.shift(); current !== undefined; current = queue.shift()) {
    const currentChain = chains.get(relative(ROOT, current)) ?? [];
    for (const specifier of staticModuleImports(current)) {
      const target = resolveRelativeSource(current, specifier);
      if (target === null) continue;
      const targetRel = relative(ROOT, target);
      if (chains.has(targetRel)) continue;
      chains.set(targetRel, [...currentChain, targetRel]);
      queue.push(target);
    }
  }
  return chains;
}

/**
 * Heavy modules that `src/cli/main.ts` does not reach through static imports today.
 * CORNER: five paths from the row 011-480 brief (`src/runners/`, `src/core/daemon-loop/`,
 * `src/core/scheduler/runner-gate.ts`, `src/core/daemon/runner.ts`,
 * `src/core/daemon/vitest-options.ts`) are already reached statically today and are
 * omitted here and reported with their chains in the row 011-480 handoff.
 */
const UNREACHED_FROM_MAIN = [
  "src/core/daemon-loop/index.ts",
  "src/core/runner-host/remote/daemon-lane.ts",
  "src/core/runner-host/vitest-host.ts",
  "src/core/daemon/composite-runner.ts",
  "src/core/daemon/process-runners.ts",
  "src/core/daemon/node-test-runners.ts",
  "src/core/daemon/pytest-runners.ts",
  "src/core/daemon/jest-runners.ts",
  "src/core/daemon/slow-instance.ts",
  "src/core/daemon/runner-assembly/",
] as const;

const DAEMON_STATIC_IMPORTS = [
  "../code/store/schema.js",
  "../fs/git-layout.js",
  "../notes.js",
  "../presence/events.js",
  "../presence/facts.js",
  "../presence/lock-events.js",
  "../scheduler/clock.js",
  "../scheduler/hold-rows.js",
  "../shared/imports-seen.js",
  "../slow/slot.js",
  "../status/git-head.js",
  "../store-process/relay.js",
  "../store/busy.js",
  "../store/connection.js",
  // Row 025-56: `HeldConnections`, the idle release's connections; one module, type imports only.
  "../store/held.js",
  "../store/open.js",
  "../store/paths.js",
  "../store/state-born.js",
  // Row 025-56: `connectionOf` for the idle release's hold of the main store's connection;
  // `../store/open.js` loads it already, so no module more (measured 2026-12-11).
  "../store/store.js",
  "../store/write-markers.js",
  "../types/daemon.js",
  "../types/policy.js",
  "./bootstrapped.js",
  "./busy-writes.js",
  "./commit-mode.js",
  "./commit-start.js",
  "./config-file.js",
  "./desk.js",
  "./escaped.js",
  "./full-check.js",
  "./idle-gc.js",
  "./import-request.js",
  "./keep-request.js",
  "./last-use.js",
  "./lifecycle.js",
  // Row 025-46: `runner.nice` at daemon start; node built-ins and a type module only.
  "./low-priority.js",
  "./notes.js",
  "./open.js",
  "./paths.js",
  "./policy.js",
  "./promotion-log.js",
  "./required-commands.js",
  "./run-group.js",
  "./run-groups-stop.js",
  "./run-groups-watch.js",
  "./run-groups.js",
  "./run-slow.js",
  "./running.js",
  "./scratch.js",
  "./store-fault.js",
  "./test-pause.js",
  "./user-config.js",
  "./version.js",
  "./write-batch.js",
  "./write-wait.js",
  "node:crypto",
  "node:path",
  "node:timers/promises",
  "node:url",
] as const;

describe("static imports loaded by every squeal command (row 011-480)", () => {
  beforeAll(async () => {
    await init();
  });

  it("does not reach heavy runner or assembly modules statically from src/cli/main.ts", () => {
    const chains = walkStaticImports(MAIN);
    const reached: string[] = [];
    for (const [path, chain] of chains) {
      const forbidden = UNREACHED_FROM_MAIN.some((entry) =>
        entry.endsWith("/") ? path.startsWith(entry) : path === entry,
      );
      if (forbidden) reached.push(`${path} via ${chain.join(" -> ")}`);
    }
    expect(reached.sort()).toEqual([]);
  });

  it("keeps daemon.ts's static module imports to the pinned light list", () => {
    const actual = [...new Set(staticModuleImports(DAEMON))].sort();
    expect(
      actual,
      "a static import here runs at every `squeal` command; use `import()` inside `#run`, or add a light module to this list on purpose",
    ).toEqual([...DAEMON_STATIC_IMPORTS]);
  });
});
