import type { Case } from "../case.js";
import { ABSENT } from "./accept/absent.js";
import { FORMER } from "./accept/former.js";
import { HEAL } from "./accept/heal.js";
import { IMPORTED } from "./accept/imported.js";
import { INHERIT } from "./accept/inherit.js";
import { RETIRED } from "./accept/retired.js";
import { SLOW_INHERIT } from "./accept/slow.js";
import { UNKNOWN_AFTER } from "./accept/unknown.js";
import { OWN_COMPILE_CACHE } from "./adapter/compile-cache.js";
import { VITEST_ENVIRONMENT } from "./adapter/environment.js";
import { FILE_BACK } from "./adapter/file-back.js";
import { LINKED_OUTSIDE } from "./adapter/linked-outside.js";
import { NODE_TEST_RUNS } from "./adapter/node-test.js";
import { NODE_TEST_NAMED } from "./adapter/node-test-named.js";
import { NODE_TEST_PROMISES } from "./adapter/node-test-promises.js";
import { PYTEST_RUNS } from "./adapter/pytest.js";
import { PYTEST_EDITABLE } from "./adapter/pytest-editable.js";
import { PYTEST_NAMED } from "./adapter/pytest-named.js";
import { PYTEST_PDM } from "./adapter/pytest-pdm.js";
import { PYTEST_SLOTS, SLOT_POLICY } from "./adapter/pytest-slots.js";
import { VITEST_RUNS } from "./adapter/vitest.js";
import { VITEST_COMPUTED_IMPORTS } from "./adapter/vitest-computed-imports.js";
import { VITEST_ENV_FILES } from "./adapter/vitest-env-files.js";
import { VITEST_EXTENSIONS } from "./adapter/vitest-extensions.js";
import { VITEST_FAILED_IMPORTS } from "./adapter/vitest-failed-imports.js";
import { VITEST_GLOBS } from "./adapter/vitest-globs.js";
import { VITEST_INCLUDE_SOURCE } from "./adapter/vitest-include-source.js";
import { VITEST_LEADS } from "./adapter/vitest-leads.js";
import { VITEST_LEFT_OUT } from "./adapter/vitest-left-out.js";
import { VITEST_LINKED_MODULES } from "./adapter/vitest-linked-modules.js";
import { VITEST_MISSED_IMPORTS } from "./adapter/vitest-missed-imports.js";
import { VITEST_OWN_ROOT } from "./adapter/vitest-own-root.js";
import { VITEST_OWN_TEMPORARY } from "./adapter/vitest-own-temporary.js";
import { VITEST_PUBLIC_FILES } from "./adapter/vitest-public-files.js";
import { VITEST_RECLOSURE } from "./adapter/vitest-reclosure.js";
import { VITEST_RELATED } from "./adapter/vitest-related.js";
import { VITEST_REQUIRED_FOLDER } from "./adapter/vitest-required-folder.js";
import { VITEST_RESOLUTION } from "./adapter/vitest-resolution.js";
import { VITEST_SETUP } from "./adapter/vitest-setup.js";
import { VITEST_TOGETHER } from "./adapter/vitest-together.js";
import { VITEST_TSCONFIG } from "./adapter/vitest-tsconfig.js";
import { VITEST_VIRTUAL_READS } from "./adapter/vitest-virtual-reads.js";
import { CHECK_GROUPS } from "./assemble/check-groups.js";
import { DECLARED } from "./assemble/declared.js";
import { DEFERRED_IMPORT } from "./assemble/deferred-import.js";
import { DESCRIBED } from "./assemble/described.js";
import { ELSEWHERE } from "./assemble/elsewhere.js";
import { GATE_GROUPS } from "./assemble/gate-groups.js";
import { GLOB_LISTINGS } from "./assemble/globs.js";
import { INHERITED } from "./assemble/inherited.js";
import { PREPARE } from "./assemble/prepare.js";
import { PROOF_IGNORE } from "./assemble/proof-ignore.js";
import { REFUSED_OBSERVED } from "./assemble/refused.js";
import { REFUSED_WRITES } from "./assemble/refused-write.js";
import { REMOTE_KEY } from "./assemble/remote-key.js";
import { REWRITTEN } from "./assemble/rewritten.js";
import { RUNTIME_FILES } from "./assemble/runtime.js";
import { RUNTIME_CREATED } from "./assemble/runtime-created.js";
import { RUNTIME_MISSING } from "./assemble/runtime-missing.js";
import { SHARED_REF } from "./assemble/shared-ref.js";
import { TENTATIVE } from "./assemble/tentative.js";
import { TEST_NEEDS } from "./assemble/test-needs.js";
import { WALKED } from "./assemble/walked.js";
import { GOLDEN_KEYS } from "./key/golden.js";
import { INSTALLED_KEYS } from "./key/installed.js";
import { PNPM_KEYS } from "./key/pnpm.js";
import { IGNORED_LISTING } from "./listing/ignored.js";
import { LEAVING_LISTING } from "./listing/leaves.js";
import { RECURSIVE_LISTING } from "./listing/recursive.js";
import { REWRITTEN_SCRATCH } from "./listing/rewritten.js";
import { TOOL_ARTIFACTS } from "./listing/tool-artifacts.js";
import { NODE_TEST_COPIES, OBSERVED_COPIES, VITEST_COPIES } from "./observe/copied.js";
import { FAILED_IMPORTS } from "./observe/failed-import.js";
import { NODE_TEST_FORGOTTEN, OBSERVED_FORGOTTEN, VITEST_FORGOTTEN } from "./observe/forgotten.js";
import { LEFT_FOLDERS } from "./observe/left.js";
import { OBSERVED_OUTSIDE } from "./observe/outside.js";
import { OBSERVED_PROMISES } from "./observe/promises.js";
import { OBSERVED_READS } from "./observe/reads.js";
import { OBSERVED_RESET } from "./observe/reset.js";
import { OBSERVED_REWRITES } from "./observe/rewrites.js";
import { OBSERVED_STARTED } from "./observe/started.js";
import { OBSERVED_WRITTEN } from "./observe/written.js";
import { CONTAINER_POLICY } from "./policy-containers.js";
import { JEST_POLICY } from "./policy-jest.js";
import { PRUNE_KEYS } from "./prune/keys.js";
import { PRUNE_SLICES } from "./prune/slices.js";
import { GOLDEN_ROWS } from "./rows/golden.js";
import { STORE_READS } from "./store/reads.js";
import { RUNTIME_STORES } from "./store/runtime.js";
import { STORE_TIERS } from "./store/tier.js";

/**
 * The corpus: every case, run at both trees when the comparison fires. A case
 * joins with the change that needs it, under `cases/<kind>/`, and is not
 * deleted while its kind exists.
 */
export const CASES: readonly Case[] = [
  ...GOLDEN_KEYS,
  ...INSTALLED_KEYS,
  ...PNPM_KEYS,
  ...GOLDEN_ROWS,
  ...OBSERVED_READS,
  ...OBSERVED_WRITTEN,
  ...OBSERVED_OUTSIDE,
  ...OBSERVED_PROMISES,
  ...OBSERVED_FORGOTTEN,
  ...OBSERVED_REWRITES,
  ...OBSERVED_STARTED,
  ...FAILED_IMPORTS,
  ...LEFT_FOLDERS,
  ...OBSERVED_COPIES,
  ...OBSERVED_RESET,
  ...INHERIT,
  ...IMPORTED,
  ...RETIRED,
  ...SLOW_INHERIT,
  ...UNKNOWN_AFTER,
  ...HEAL,
  ...FORMER,
  ...ABSENT,
  ...DECLARED,
  ...CHECK_GROUPS,
  ...PREPARE,
  ...GATE_GROUPS,
  ...SHARED_REF,
  ...PROOF_IGNORE,
  ...TEST_NEEDS,
  ...RUNTIME_FILES,
  ...RUNTIME_MISSING,
  ...RUNTIME_CREATED,
  ...TENTATIVE,
  ...DEFERRED_IMPORT,
  ...INHERITED,
  ...REWRITTEN,
  ...ELSEWHERE,
  ...REFUSED_OBSERVED,
  ...DESCRIBED,
  ...REMOTE_KEY,
  ...IGNORED_LISTING,
  ...STORE_TIERS,
  ...STORE_READS,
  ...RUNTIME_STORES,
  ...VITEST_RUNS,
  ...VITEST_FAILED_IMPORTS,
  ...VITEST_VIRTUAL_READS,
  ...VITEST_COMPUTED_IMPORTS,
  ...VITEST_MISSED_IMPORTS,
  ...VITEST_ENVIRONMENT,
  ...PYTEST_RUNS,
  ...PYTEST_NAMED,
  ...PYTEST_PDM,
  ...PYTEST_SLOTS,
  ...SLOT_POLICY,
  ...CONTAINER_POLICY,
  ...JEST_POLICY,
  ...PYTEST_EDITABLE,
  ...NODE_TEST_RUNS,
  ...NODE_TEST_NAMED,
  ...FILE_BACK,
  ...LINKED_OUTSIDE,
  ...NODE_TEST_PROMISES,
  ...NODE_TEST_FORGOTTEN,
  ...VITEST_FORGOTTEN,
  ...NODE_TEST_COPIES,
  ...VITEST_COPIES,
  ...OWN_COMPILE_CACHE,
  ...LEAVING_LISTING,
  ...RECURSIVE_LISTING,
  ...REWRITTEN_SCRATCH,
  ...TOOL_ARTIFACTS,
  ...REFUSED_WRITES,
  ...PRUNE_SLICES,
  ...PRUNE_KEYS,
  ...WALKED,
  ...GLOB_LISTINGS,
  ...VITEST_GLOBS,
  ...VITEST_OWN_ROOT,
  ...VITEST_OWN_TEMPORARY,
  ...VITEST_REQUIRED_FOLDER,
  ...VITEST_RESOLUTION,
  ...VITEST_RECLOSURE,
  ...VITEST_TOGETHER,
  ...VITEST_TSCONFIG,
  ...VITEST_INCLUDE_SOURCE,
  ...VITEST_PUBLIC_FILES,
  ...VITEST_RELATED,
  ...VITEST_LEFT_OUT,
  ...VITEST_LINKED_MODULES,
  ...VITEST_ENV_FILES,
  ...VITEST_EXTENSIONS,
  ...VITEST_LEADS,
  ...VITEST_SETUP,
];
