import { mkdirSync, readFileSync, realpathSync, writeFileSync } from "node:fs";
import { dirname } from "node:path";
import { loadPolicy, POLICY_FILE } from "../../core/daemon/policy.js";
import { dockerToken } from "../../core/daemon/policy-containers.js";
import { resolveCommonDir } from "../../core/fs/git-layout.js";
import {
  type ContainerConsent,
  containerConsentFor,
  loadContainerConsent,
} from "../../core/runner-host/container/consent.js";
import type { AbsolutePath } from "../../core/types/common.js";
import type { CliIo } from "../main.js";
import { CONTAINER_RISK, containerConsentEntry, withConsentEntry } from "./containers.js";

/*
 * Row 027-08 (spec 027 D4, the human's option A, 2026-12-04):
 * `squeal setup --allow-container <target>` writes this repository's
 * consent to the user's `containers.json` and states the risk. Only a
 * target `squeal.config.json` declares; the entry this repository already
 * has (by root or remote URL) is extended, every other entry kept. A file
 * that is not a JSON object is never overwritten.
 */

export interface AllowContainers {
  readonly targets: readonly string[];
  readonly composeProject?: string;
}

const PLACEHOLDER = "{composeProject}";

/** Exit 0 when written, 1 when the file cannot be read or written, 2 on a usage error. */
export function allowContainers(root: AbsolutePath, given: AllowContainers, io: CliIo): number {
  const fail = (code: number, why: string) => {
    io.stderr(`squeal setup: ${why}; nothing changed\n`);
    return code;
  };
  const settings = loadContainerConsent((io.env ?? process.env) as NodeJS.ProcessEnv);
  const found = containerConsentFor(settings, root, resolveCommonDir(root) ?? root);
  const next = nextConsent(root, given, found?.consent);
  if (typeof next === "string") return fail(2, next);
  const key = found?.key ?? realpathSync(root);
  let text: string;
  try {
    text = withConsentEntry(readOrNull(settings.path), key, next);
  } catch (error) {
    return fail(1, `cannot read ${settings.path}: ${reasonOf(error)}; fix it by hand`);
  }
  try {
    mkdirSync(dirname(settings.path), { recursive: true });
    writeFileSync(settings.path, text);
  } catch (error) {
    return fail(1, `cannot write ${settings.path}: ${reasonOf(error)}`);
  }
  io.stdout(`${CONTAINER_RISK}\n`);
  io.stdout(
    `squeal setup: allowed container target ${given.targets.join(", ")} for ${key} in ${settings.path}\n`,
  );
  return 0;
}

/**
 * The entry `given` makes from `was`, this repository's current one; a
 * string is the usage error. A disabled entry's targets were never allowed;
 * an enabled `"all"` stays `"all"`; `networkOverride` is kept.
 */
function nextConsent(
  root: AbsolutePath,
  given: AllowContainers,
  was: ContainerConsent | undefined,
): ContainerConsent | string {
  if (given.composeProject !== undefined && !dockerToken(given.composeProject)) {
    return `--compose-project takes a name with no space or leading "-"`;
  }
  const declared = loadPolicy(root).policy.containers;
  // Review wave-45 B2: own keys only, so `constructor` or `__proto__` is undeclared too.
  const undeclared = given.targets.filter((t) => !Object.hasOwn(declared, t));
  if (undeclared.length > 0) {
    const names = Object.keys(declared).sort();
    const has = names.length === 0 ? "it declares none" : `it declares ${names.join(", ")}`;
    return `${POLICY_FILE} declares no container target ${undeclared.map((t) => JSON.stringify(t)).join(", ")} (${has})`;
  }
  const composeProject = given.composeProject ?? was?.composeProject;
  const unfilled = given.targets.filter((t) => {
    const target = declared[t];
    const network = was?.networkOverride ?? target?.network;
    return target?.image.includes(PLACEHOLDER) || network?.includes(PLACEHOLDER);
  });
  if (composeProject === undefined && unfilled.length > 0) {
    return `${unfilled.join(", ")} names ${PLACEHOLDER} in its image or network; add --compose-project <name>, the Compose project it runs under`;
  }
  const kept = was?.enabled === true ? was.targets : [];
  const entry = containerConsentEntry({
    optIn: true,
    targets: kept === "all" ? given.targets : [...new Set([...kept, ...given.targets])],
    ...(composeProject === undefined ? {} : { composeProject }),
    ...(was?.networkOverride === undefined ? {} : { networkOverride: was.networkOverride }),
  });
  if (entry === null) return "--allow-container names no target";
  return kept === "all" ? { ...entry, targets: "all" } : entry;
}

const reasonOf = (error: unknown) => (error instanceof Error ? error.message : String(error));

/** The file's text, `null` when it does not exist; any other read error throws. */
function readOrNull(path: string): string | null {
  try {
    return readFileSync(path, "utf8");
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code === "ENOENT") return null;
    throw error;
  }
}
