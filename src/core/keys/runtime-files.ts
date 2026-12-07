import { lstatSync, statSync } from "node:fs";
import { join } from "node:path";
import type { TestFileRef } from "../types/keys.js";
import type { PolicyInputs, RuntimeFileApplication, RuntimeFileRule } from "../types/policy.js";
import { isInputList } from "./closure.js";
import { createInputMatcher } from "./glob.js";

/** The tag of a runtime identity (`runtimeIdentity`), which a run's runtime policy (`runPolicy`) keeps. */
const RUNTIME_IDENTITY = "squeal-runtime-files/1";

/** Lexical exact files only. This deliberately does not expand symlinks. */
export function normalizeRuntimePath(given: string): string {
  const path = given.replaceAll("\\", "/").replace(/^(\.\/)+/, "");
  const parts = path.split("/");
  if (
    !path ||
    path === "." ||
    path.startsWith("/") ||
    /^[a-z]:/i.test(path) ||
    path.includes("\0") ||
    /[*?{}[\]!]/.test(path) ||
    parts.some((part) => ["..", ".git", "node_modules"].includes(part)) ||
    path.endsWith("/")
  )
    throw new Error(`invalid exact runtime file: ${given}`);
  return parts.filter((part) => part !== "" && part !== ".").join("/");
}

/** One owner of runtime scope, protection and effective observations. */
export class RuntimeFiles {
  readonly #rules;
  readonly #declared;
  constructor(
    rules: readonly RuntimeFileRule[],
    inputs: PolicyInputs,
    private readonly root: string,
  ) {
    this.#rules = rules.map((rule) => ({ ...rule, matches: createInputMatcher(rule.tests) }));
    this.#declared = isInputList(inputs)
      ? [{ applies: () => true, matches: createInputMatcher(inputs) }]
      : Object.entries(inputs).map(([test, globs]) => ({
          applies: createInputMatcher([test]),
          matches: createInputMatcher(globs),
        }));
  }

  candidates(): string[] {
    return [...new Set(this.#rules.flatMap((rule) => rule.paths))].sort();
  }

  unmatched(refs: readonly TestFileRef[]): string[] {
    return this.#rules
      .filter((rule) => !refs.some((ref) => ref.project === rule.project && rule.matches(ref.path)))
      .map(
        (rule) =>
          `runtimeFiles: project ${JSON.stringify(rule.project)}, tests ${rule.tests.join(", ")}: no current reader`,
      );
  }

  selected(ref: TestFileRef): string[] {
    return [
      ...new Set(
        this.#rules
          .filter((rule) => rule.project === ref.project && rule.matches(ref.path))
          .flatMap((rule) => rule.paths),
      ),
    ].sort();
  }

  /**
   * Row 026-111: `ref`'s selected runtime files the test run itself creates,
   * those every rule selecting `ref` that names the path declares
   * `createdByRun`, sorted.
   */
  createdByRun(ref: TestFileRef): string[] {
    const rules = this.#rules.filter(
      (rule) => rule.project === ref.project && rule.matches(ref.path),
    );
    return this.selected(ref).filter((path) =>
      rules.every((rule) => rule.createdByRun === true || !rule.paths.includes(path)),
    );
  }

  /**
   * Row 026-111: `ref`'s `createdByRun` paths that are not a regular file at
   * their own path now (`entryReason`): what a completed run's end must not
   * find, since a run that read none keys as one that read them.
   */
  unmade(ref: TestFileRef): string[] {
    return this.createdByRun(ref).filter((path) => this.#onDisk(path, false, true).reason);
  }

  /**
   * What a run of `ref` compares at its end (`TierFile.runtimePolicy`,
   * row 026-111): its runtime identity while no `createdByRun` path is
   * selected; else one naming the applied `createdByRun` paths, so a flip
   * of the flag moves it, and those `unmade` now (`unmadeRuntimePaths`).
   * Row 026-113: `unmadeOverride`, those unmade on the remote tree a run of
   * `ref` ran on, stands for this disk's check, filtered by the current
   * `createdByRun` rules just as `this.unmade(ref)` is so stale paths never
   * suppress a rerun when `createdByRun` turns off mid-run (review 0.1.782 B1).
   */
  runPolicy(
    ref: TestFileRef,
    application: RuntimeFileApplication,
    unmadeOverride?: readonly string[],
  ): string {
    const unmade =
      unmadeOverride === undefined
        ? this.unmade(ref)
        : this.createdByRun(ref).filter((path) => unmadeOverride.includes(path));
    const created = application.createdByRun ?? [];
    if (created.length === 0 && unmade.length === 0)
      return runtimeIdentity(application.paths, application.missing);
    const missing = application.missing ?? [];
    return JSON.stringify([
      RUNTIME_IDENTITY,
      application.paths,
      {
        ...(missing.length === 0 ? {} : { missing }),
        createdByRun: created,
        ...(unmade.length === 0 ? {} : { unmade }),
      },
    ]);
  }

  /**
   * `ref`'s selected runtime files, each applied or a conflict. Each must be
   * a regular file at its own path (`entryReason`): for a `tentative` key
   * (spec 026 D28.3 as amended 2026-12-03) and while `verified` is false
   * (row 018-82), whatever it is not is the conflict's reason, so a record
   * names a missing path whatever else it says. A verified walk keeps
   * today's rule, a directory a conflict and any other entry applied, and
   * lists a missing applied path in `missing`, which its key names (row
   * 026-106, `runtimeIdentity`). A missing `createdByRun` path (row
   * 026-111) is applied as present for every reader, unverified or
   * tentative too, so a fresh worktree keys as a steady one; any other
   * entry there is judged as above.
   */
  classify(
    ref: TestFileRef,
    protectedReason: (path: string) => string | undefined,
    verified = true,
    tentative = false,
  ): RuntimeFileApplication {
    const paths: string[] = [];
    const missing: string[] = [];
    const conflicts: { path: string; reason: string }[] = [];
    const createdByRun = this.createdByRun(ref);
    const applied: string[] = [];
    for (const path of this.selected(ref)) {
      let reason = protectedReason(path);
      let absent = false;
      const created = createdByRun.includes(path);
      if (path === ref.path) reason = "test file";
      else if (path === "squeal.config.json") reason = "policy file";
      else if (path.split("/").at(-1) === "package.json") reason = "package manifest";
      else if (this.#declared.some((rule) => rule.applies(ref.path) && rule.matches(path)))
        reason = "declared input";
      else {
        const disk = this.#onDisk(path, created, tentative || !verified);
        reason = disk.reason ?? reason;
        absent = disk.absent;
      }
      if (!verified) reason ??= "runner closure is unverified";
      if (reason) conflicts.push({ path, reason });
      else {
        paths.push(path);
        if (absent) missing.push(path);
        if (created) applied.push(path);
      }
    }
    return {
      paths,
      conflicts,
      verified,
      ...(missing.length === 0 ? {} : { missing }),
      ...(applied.length === 0 ? {} : { createdByRun: applied }),
    };
  }

  /**
   * `path`'s entry as `classify` judges it: a directory conflicts, any other
   * entry too when `strict` (a tentative or unverified reader), else a
   * missing one is `absent`. A missing `createdByRun` path is neither.
   */
  #onDisk(path: string, created: boolean, strict: boolean): { reason?: string; absent: boolean } {
    try {
      const entry = entryReason(join(this.root, path));
      const made = created && entry === "missing" ? undefined : entry;
      if (made === "directory" || (strict && made !== undefined))
        return { reason: made, absent: false };
      return { absent: made === "missing" };
    } catch {
      return { reason: "path cannot be inspected", absent: false };
    }
  }

  effective(raw: readonly string[], applied: RuntimeFileApplication): string[] {
    const excluded = new Set(applied.paths);
    return raw.filter((path) => !excluded.has(path));
  }
}

/**
 * Spec 026 D28.3 as amended 2026-12-03 (reviews 0.1.742-r2 and -r3 B1): a
 * tentative key needs each runtime file to be a regular file at its own path. The hasher reads a
 * missing path and a directory alike, and a symlink by its target's name,
 * so no content change would reach the reader when either the path or a
 * link's target turns into something else. A symlink to a directory reads
 * `directory`, as the path's own `stat` does.
 */
function entryReason(path: string): string | undefined {
  const entry = lstatSync(path, { throwIfNoEntry: false });
  if (entry === undefined) return "missing";
  if (entry.isFile()) return undefined;
  if (entry.isDirectory()) return "directory";
  if (entry.isSymbolicLink() && statSync(path, { throwIfNoEntry: false })?.isDirectory())
    return "directory";
  return "not a regular file";
}

/**
 * The runtime segment of a key: the applied paths, and those of them that
 * are missing here (row 026-106). A missing runtime file keys nothing of its
 * bytes, so without it a walk with the file gone keys as one with it there
 * and adopts a pass that read it. The segment is unchanged while none is
 * missing, so no stored key moves.
 */
export function runtimeIdentity(paths: readonly string[], missing: readonly string[] = []): string {
  if (paths.length === 0) return "";
  return JSON.stringify(
    missing.length === 0
      ? ["squeal-runtime-files/1", paths]
      : ["squeal-runtime-files/1", paths, { missing }],
  );
}
